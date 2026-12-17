// Windowed painting: one texel per bit. Zoom, rulers, cursor and selection
// overlays never change the contents of the cached texture.
#[derive(Default)]
struct Paint {
    key: Option<ViewKey>,
    uv: TextureOrigin,
    wheel: Wheel,
    selecting: Option<(u64, bool)>,
    command: Option<u8>,
    texture: Option<egui::TextureHandle>,
    image: Option<Arc<egui::ColorImage>>,
    lines: Vec<String>,
    visible: usize,
    rows: usize,
    loads: u64,
    hover: Option<u64>,
    trace_key: Option<(u64, u64, usize, u64)>,
    trace: Vec<f64>,
    field_key: Option<(u64, u64)>,
    field_values: std::collections::HashMap<usize, String>,
}
type ViewKey = (GridSpec, bitraster::BitFormat, usize, usize, u64, usize);

// Merge adjacent scanlines before drawing. The normal case is a rectangle
// or a wrapped range with two partial ends. Tint once per band, keeping
// opaque strokes entirely outside the selection even at one pixel per bit.
#[derive(Default)]
struct BitmapBands(Vec<Rect>);

impl BitmapBands {
    fn push(&mut self, r: Rect) {
        if let Some(last) = self.0.last_mut() {
            if last.x_range() == r.x_range() && last.bottom() == r.top() {
                last.max.y = r.bottom();
                return;
            }
        }
        self.0.push(r);
    }
    fn fill(&self, layer: usize) -> egui::Mesh {
        let mut mesh = egui::Mesh::default();
        // For hairline selections keep every original sample, including
        // the one pixel in the center of the locator.
        if matches!(self.0.as_slice(),[r] if r.width().min(r.height())<=2.) {
            return mesh;
        }
        // Premultiply in the display color space used by the painter. Even
        // in the strongest tint, black and white retain 171 levels of range.
        let tint = if layer == 0 {
            Color::from_rgba_premultiplied(0, 37, 84, 84)
        } else {
            Color::from_rgba_premultiplied(0, 23, 54, 54)
        };
        for &r in &self.0 {
            mesh.add_colored_rect(r, tint);
        }
        mesh
    }

    // The bands are sorted and never overlap vertically. Subtract their
    // union from the expanded rectangle so even the short ends of a wrapped
    // selection keep all their data pixels.
    fn outside(&self, mesh: &mut egui::Mesh, rect: Rect, color: Color) {
        let mut draw = |r: Rect| {
            if r.is_positive() {
                mesh.add_colored_rect(r, color);
            }
        };
        let mut rest = rect;
        for band in &self.0 {
            let overlap = rest.intersect(*band);
            if overlap.is_positive() {
                let (above, down) = rest.split_top_bottom_at_y(overlap.top());
                let (middle, below) = down.split_top_bottom_at_y(overlap.bottom());
                draw(above);
                draw(middle.split_left_right_at_x(overlap.left()).0);
                draw(middle.split_left_right_at_x(overlap.right()).1);
                rest = below;
            }
        }
        draw(rest);
    }
    fn outline(&self, origin: Pos2, pinpoint: bool) -> egui::Mesh {
        let mut mesh = egui::Mesh::default();
        let edge = Color::from_rgb(0, 91, 233);
        for (width, color) in [(3., Color::WHITE), (2., edge)] {
            for &r in &self.0 {
                self.outside(&mut mesh, r.expand(width), color);
            }
            if let [r] = self.0.as_slice() {
                if pinpoint && r.width() <= 4. && r.height() <= 4. {
                    let c = r.center();
                    let line = 2. * width - 3.;
                    for size in [vec2(25., line), vec2(line, 25.)] {
                        self.outside(&mut mesh, Rect::from_center_size(c, size), color);
                    }
                }
            }
        }
        for r in &self.0 {
            let marker = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
            mesh.add_colored_rect(
                marker(origin.x - 7., r.top(), origin.x - 3., r.bottom()),
                edge,
            );
            mesh.add_colored_rect(
                marker(r.left(), origin.y - 7., r.right(), origin.y - 3.),
                edge,
            );
        }
        mesh
    }
}

// A row contains a space after every full octet except the last. Use the
// actual laid-out glyph edges, including kerning and device-pixel rounding.
fn binary_hit(line: &egui::Galley, x: f32) -> Option<usize> {
    let row = line.rows.first()?;
    let i = row
        .glyphs
        .partition_point(|g| g.pos.x <= x)
        .checked_sub(1)?;
    (x < row.x_offset(i + 1) && row.glyphs[i].chr != ' ').then_some(i - i / 9)
}

// Texture coordinates wrap at the edges. A move changes the UV origin and
// replaces only the strips uncovered by the move, including diagonal moves.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
struct TextureOrigin {
    x: usize,
    y: usize,
}

impl TextureOrigin {
    fn uv(self, cols: usize, rows: usize) -> Rect {
        Rect::from_min_size(
            pos2(self.x as f32 / cols as f32, self.y as f32 / rows as f32),
            vec2(1., 1.),
        )
    }
    fn moved(self, old: ViewKey, next: ViewKey) -> Option<(Self, Vec<([usize; 2], GridSpec)>)> {
        let (prev, fmt, mode, layer, version, unit) = old;
        let spec = next.0;
        let shifted = GridSpec {
            top: spec.top,
            column: spec.column,
            ..prev
        };
        if (shifted, fmt, mode, layer, version, unit) != next || mode != 0 {
            return None;
        }
        let pitch = spec.pitch();
        if prev.top.abs_diff(spec.top) % pitch != 0 {
            return None;
        }
        let w = spec.cols;
        let h = spec.rows;
        let dx = prev.column.abs_diff(spec.column);
        let dy = prev.top.abs_diff(spec.top) / pitch;
        if dx >= w || dy >= h as u64 {
            return None;
        }
        let dy = dy as usize;
        let right = spec.column >= prev.column;
        let down = spec.top >= prev.top;
        let origin = Self {
            x: (self.x + if right { dx } else { w - dx }) % w,
            y: (self.y + if down { dy } else { h - dy }) % h,
        };
        // Split each logical strip at physical texture boundaries. Read all
        // pieces before modifying the texture so a failed read leaves it intact.
        let mut strips = Vec::with_capacity(4);
        let mut strip = |x: usize, y: usize, width: usize, height: usize| {
            if width == 0 || height == 0 {
                return;
            }
            let px = (x + origin.x) % w;
            let py = (y + origin.y) % h;
            let a = width.min(w - px);
            let b = height.min(h - py);
            for (oy, ty, rows) in [(0, py, b), (b, 0, height - b)] {
                for (ox, tx, cols) in [(0, px, a), (a, 0, width - a)] {
                    if rows != 0 && cols != 0 {
                        strips.push((
                            [tx, ty],
                            GridSpec {
                                top: spec.row_start(y + oy),
                                column: spec.column + x + ox,
                                cols,
                                rows,
                                ..spec
                            },
                        ));
                    }
                }
            }
        };
        strip(0, if down { h - dy } else { 0 }, w, dy);
        strip(
            if right { w - dx } else { 0 },
            if down { 0 } else { dy },
            dx,
            h - dy,
        );
        Some((origin, strips))
    }
}

impl Paint {
    fn bitmap_pixels(&self) -> Option<std::borrow::Cow<'_, [Color]>> {
        let image = self.image.as_ref()?;
        let [w, h] = image.size;
        let TextureOrigin { x, y } = self.uv;
        if x == 0 && y == 0 {
            return Some(std::borrow::Cow::Borrowed(&image.pixels));
        }
        let mut pixels = Vec::with_capacity(w * h);
        for i in 0..h {
            let at = (y + i) % h * w;
            pixels.extend_from_slice(&image.pixels[at + x..at + w]);
            pixels.extend_from_slice(&image.pixels[at..at + x]);
        }
        Some(std::borrow::Cow::Owned(pixels))
    }
}

#[derive(Default)]
struct Wheel {
    remainder: egui::Vec2,
    zoom: f32,
    previous: Option<(usize, usize)>,
}
impl Wheel {
    fn steps(&mut self, delta: egui::Vec2, unit: egui::Vec2) -> (isize, i64) {
        // Preserve fractions across touchpad events instead of discarding slow
        // horizontal movement or rounding each vertical event up to one row.
        self.remainder += delta;
        let x = (self.remainder.x / unit.x).trunc();
        let y = (self.remainder.y / unit.y).trunc();
        self.remainder -= vec2(x * unit.x, y * unit.y);
        (x as isize, y as i64)
    }
    fn zoom_step(&mut self, delta: f32, discrete: bool) -> isize {
        if discrete || delta.abs() >= 12. {
            self.zoom = 0.;
            return delta.signum() as isize;
        }
        self.zoom += delta;
        let step = (self.zoom / 12.).trunc();
        self.zoom -= step * 12.;
        step as isize
    }
}
fn anchored(start: u64, point: f32, old: f32, new: f32) -> u64 {
    start
        .saturating_add((point / old) as u64)
        .saturating_sub((point / new) as u64)
}

fn bar(
    ui: &Ui,
    rect: Rect,
    vertical: bool,
    value: u64,
    last: u64,
    page: u64,
    interactive: bool,
) -> u64 {
    if last == 0 {
        return 0;
    }
    let space = if vertical {
        rect.height()
    } else {
        rect.width()
    };
    let length = (space * page as f32 / (last as f32 + page as f32))
        .max(30.)
        .min(space);
    let r = ui.interact(
        rect,
        ui.id().with(("scroll", vertical)),
        if interactive {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let travel = (space - length).max(1.);
    let local = |p: Pos2| {
        if vertical {
            p.y - rect.top()
        } else {
            p.x - rect.left()
        }
    };
    let id = r.id.with("grab");
    let mut new = value;
    if interactive && (r.is_pointer_button_down_on() || r.drag_stopped() || r.clicked()) {
        let (pos, press, pressed) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.pointer.primary_pressed(),
            )
        });
        if let Some(pos) = pos {
            let grab = ui.data_mut(|d| {
                if !pressed {
                    if let Some(grab) = d.get_temp::<(f32, u64)>(id) {
                        return grab;
                    }
                }
                let start = local(press.unwrap_or(pos));
                let left = travel * (value as f64 / last as f64) as f32;
                let at = if (left..=left + length).contains(&start) {
                    value
                } else {
                    (((start - length * 0.5) / travel).clamp(0., 1.) as f64 * last as f64).round()
                        as u64
                };
                d.insert_temp(id, (start, at));
                (start, at)
            });
            // Keep the exact integer position when grabbing a long file.
            let movement = ((local(pos) - grab.0) as f64 / travel as f64 * last as f64).round();
            new = grab.1.saturating_add_signed(movement as i64).min(last);
        }
    }
    if !r.is_pointer_button_down_on() {
        ui.data_mut(|d| d.remove::<(f32, u64)>(id));
    }
    let shift = (space - length) * new as f32 / last as f32;
    let (start, size) = if vertical {
        (vec2(2., shift), vec2(rect.width() - 4., length))
    } else {
        (vec2(shift, 2.), vec2(length, rect.height() - 4.))
    };
    ui.painter().rect_filled(rect, 3., PAPER);
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min + start, size),
        4.,
        if r.hovered() {
            MUTED
        } else {
            Color::from_rgb(177, 194, 214)
        },
    );
    new.min(last)
}
fn shade(c: Color) -> u32 {
    u32::from_be_bytes([0, c.r(), c.g(), c.b()])
}
impl Tab {
    fn bitmap_region(&mut self, spec: GridSpec) -> Res<egui::ColorImage> {
        let fmt = self.scope().fmt;
        let layer = self.doc.lab.mode;
        let g = Grid::load(&mut self.doc.raw, spec, fmt)?;
        let peer = match (layer, self.reference.as_mut()) {
            (2, Some(b)) => {
                let mut other = spec;
                other.bit_len = b.bit_len();
                Some(Grid::load(b, other, fmt)?)
            }
            _ => None,
        };
        let previous = if layer == 1 {
            let bit = if spec.top >= spec.pitch() {
                spec.top - spec.pitch()
            } else {
                spec.top
            };
            Some(Grid::load(
                &mut self.doc.raw,
                GridSpec {
                    top: bit,
                    rows: 1,
                    ..spec
                },
                fmt,
            )?)
        } else {
            None
        };
        let basis = if layer == 3 {
            Some(Grid::load(
                &mut self.doc.raw,
                GridSpec {
                    top: self.doc.lab.base,
                    rows: 1,
                    ..spec
                },
                fmt,
            )?)
        } else {
            None
        };
        let pair = match self.palette {
            1 => (Color::from_rgb(18, 34, 55), Color::from_rgb(75, 229, 176)),
            2 => (Color::from_rgb(21, 50, 84), Color::from_rgb(246, 179, 65)),
            3 => (Color::WHITE, Color::BLACK),
            _ => (Color::BLACK, Color::WHITE),
        };
        let mut pixels = Vec::with_capacity(g.values.len());
        if layer == 4 {
            let mut palette = vec![pair; spec.cols];
            for (i, f) in self.doc.lab.fields.iter().enumerate() {
                let lo = (f.start.div_ceil(spec.stride) as usize)
                    .saturating_sub(spec.column)
                    .min(spec.cols);
                let hi = ((f.start + f.width as u64).div_ceil(spec.stride) as usize)
                    .saturating_sub(spec.column)
                    .min(spec.cols);
                if lo < hi {
                    palette[lo..hi].fill(PAIRS[i % PAIRS.len()]);
                }
            }
            for row in g.values.chunks_exact(spec.cols) {
                pixels.extend(
                    row.iter()
                        .zip(&palette)
                        .map(|(&bit, &(off, on))| match bit {
                            0 => off,
                            1 => on,
                            _ => PAPER,
                        }),
                );
            }
        } else if previous.is_none() && basis.is_none() && peer.is_none() {
            let colors = [pair.0, pair.1, PAPER];
            pixels.extend(g.values.iter().map(|&v| colors[v as usize]));
        } else {
            let changed = Color::from_rgb(219, 73, 33);
            for (y, row) in g.values.chunks_exact(spec.cols).enumerate() {
                let compare = if let Some(p) = &previous {
                    if y == 0 {
                        &p.values[..]
                    } else {
                        &g.values[(y - 1) * spec.cols..y * spec.cols]
                    }
                } else if let Some(p) = &basis {
                    &p.values[..]
                } else {
                    &peer.as_ref().unwrap().values[y * spec.cols..(y + 1) * spec.cols]
                };
                pixels.extend(row.iter().zip(compare).map(|(&bit, &other)| {
                    if bit <= 1 && other <= 1 && bit != other {
                        changed
                    } else {
                        PAPER
                    }
                }));
            }
        }
        // Mark just the visible part of each cached strip. This keeps the cost of a
        // stationary viewport independent of the number of stored error coordinates.
        if self.show_errors {
            if let Output::Measured(report) = self.report.as_ref() {
                let errors = &report.errors;
                for y in 0..spec.rows {
                    let Some(first) = spec.position(0, y) else {
                        break;
                    };
                    let end = first.saturating_add((spec.cols as u64).saturating_mul(spec.stride));
                    let start = errors.partition_point(|&at| at < first);
                    for &at in errors[start..].iter().take_while(|&&at| at < end) {
                        let delta = at - first;
                        if delta % spec.stride == 0 {
                            let index = y * spec.cols + (delta / spec.stride) as usize;
                            pixels[index] = if g.values[index] == 0 {
                                Color::from_rgb(189, 0, 49)
                            } else {
                                Color::from_rgb(255, 107, 114)
                            };
                        }
                    }
                }
            }
        }
        Ok(egui::ColorImage {
            size: [spec.cols, spec.rows],
            pixels,
        })
    }
    fn update_bitmap(&mut self, ctx: &Context, key: ViewKey) -> Res<()> {
        let options = egui::TextureOptions::NEAREST_REPEAT;
        let moved = self.paint.key.and_then(|old| self.paint.uv.moved(old, key));
        if let Some((origin, strips)) = moved {
            let patches = strips
                .into_iter()
                .map(|(pos, region)| self.bitmap_region(region).map(|img| (pos, img)))
                .collect::<Res<Vec<_>>>()?;
            let paint = &mut self.paint;
            let image = Arc::make_mut(paint.image.as_mut().unwrap());
            let texture = paint.texture.as_mut().unwrap();
            for ([x, y], patch) in patches {
                let width = patch.size[0];
                for (i, row) in patch.pixels.chunks_exact(width).enumerate() {
                    let dst = (y + i) * image.size[0] + x;
                    image.pixels[dst..dst + width].copy_from_slice(row);
                }
                texture.set_partial([x, y], patch, options);
            }
            paint.uv = origin;
        } else {
            let image = Arc::new(self.bitmap_region(key.0)?);
            let paint = &mut self.paint;
            paint.uv = TextureOrigin::default();
            paint.image = Some(image.clone());
            paint.lines.clear();
            if let Some(tex) = paint.texture.as_mut() {
                tex.set(image, options);
            } else {
                paint.texture = Some(ctx.load_texture("viewport", image, options));
            }
        }
        Ok(())
    }
    fn load_view(&mut self, ctx: &Context, spec: GridSpec, mode: View) -> Res<()> {
        let fmt = self.scope().fmt;
        let layer = self.doc.lab.mode;
        let marked = self.show_errors && matches!(self.report.as_ref(), Output::Measured(_));
        let key = (
            spec,
            fmt,
            self.v.mode,
            layer * 2 + usize::from(marked),
            self.generation,
            self.v.unit,
        );
        if self.paint.key == Some(key) {
            return Ok(());
        }
        if self.v.mode == 0 {
            self.update_bitmap(ctx, key)?;
        } else {
            let paint = &mut self.paint;
            paint.image = None;
            paint.texture = None;
            paint.lines = view::render(
                &mut self.doc.raw,
                spec,
                mode,
                fmt,
                OffsetFormat::ALL[self.v.unit],
            )?
            .lines()
            .map(str::to_owned)
            .collect();
        }
        let paint = &mut self.paint;
        paint.loads += 1;
        paint.visible = spec.cols;
        paint.rows = spec.rows;
        paint.key = Some(key);
        Ok(())
    }
    fn canvases(&mut self, ui: &mut Ui) -> Res<()> {
        if self.peer.is_none() {
            return self.canvas(ui, true);
        }
        let mut close = false;
        let result = ui.columns(2, |c| -> Res<()> {
            c[0].horizontal(|ui| {
                ui.add(egui::Label::new(self.name()).truncate());
            });
            self.canvas(&mut c[0], true)?;
            let peer = self.peer.as_mut().unwrap();
            c[1].horizontal(|ui| {
                close = ui.small_button("关闭对照").clicked();
                ui.add(egui::Label::new(format!("只读   {}", peer.name())).truncate());
            });
            peer.v = self.v;
            peer.origin = self.origin;
            peer.top = self.top;
            peer.col = self.col;
            peer.caret = self.caret;
            peer.sel = self.sel;
            if peer.palette != self.palette || peer.doc.lab.mode != 0 {
                peer.palette = self.palette;
                peer.doc.lab.mode = 0;
                peer.generation += 1;
            }
            if peer.top >= peer.bits() {
                c[1].label("对照文件已结束");
                return Ok(());
            }
            peer.canvas(&mut c[1], false)
        });
        if close {
            self.peer = None;
        }
        result
    }
    fn canvas(&mut self, ui: &mut Ui, interactive: bool) -> Res<()> {
        let (outer, response) = ui.allocate_exact_size(
            ui.available_size(),
            if interactive {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        if outer.width() < 245. || outer.height() < 75. {
            return Ok(());
        }
        let mode = [
            View::Bitmap,
            View::Binary,
            View::Hex,
            View::Text,
            View::HexAscii,
        ][self.v.mode];
        let bitmap = self.v.mode == 0;
        let font = FontId::monospace(if bitmap || outer.width() < 900. {
            14.
        } else {
            15.
        });
        let scale = ui.painter().pixels_per_point();
        let cw = ui
            .fonts(|f| f.glyph_width(&font, '0'))
            .round_to_pixels(scale);
        let pitch = self.pitch();
        let mut cell = ZOOMS[self.v.zoom] as f32;
        let unit = self.unit();
        let left = if bitmap {
            if outer.width() < 880. {
                86.
            } else {
                124.
            }
        } else {
            unit.field_width() as f32 * cw + 8.
        };
        let data = Rect::from_min_max(
            (outer.min + vec2(left, 29.)).round_to_pixels(scale),
            outer.max - vec2(14., 14.),
        );
        let last = self.bits().saturating_sub(self.origin.saturating_add(1)) / pitch;
        let mut line = self.top.saturating_sub(self.origin) / pitch;
        let wheel = &mut self.paint.wheel;
        if wheel.previous != Some((self.v.mode, self.v.zoom)) {
            *wheel = Wheel {
                previous: Some((self.v.mode, self.v.zoom)),
                ..Wheel::default()
            };
        }
        let mut delta = egui::Vec2::ZERO;
        if let Some(point) = response.hover_pos().filter(|_| interactive) {
            let (scroll, cmd, discrete) = ui.input(|i| {
                (
                    i.raw_scroll_delta,
                    i.modifiers.command || i.modifiers.ctrl,
                    i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page,
                                ..
                            }
                        )
                    }),
                )
            });
            if bitmap && cmd && scroll.y != 0. {
                let step = wheel.zoom_step(scroll.y, discrete);
                let zoom = self.v.zoom.saturating_add_signed(step).min(ZOOMS.len() - 1);
                if zoom != self.v.zoom {
                    let next = ZOOMS[zoom] as f32;
                    let offset = point - data.min;
                    line = anchored(line, offset.y, cell, next);
                    self.col = anchored(self.col as u64, offset.x, cell, next) as usize;
                    self.v.zoom = zoom;
                    cell = next;
                    wheel.remainder = egui::Vec2::ZERO;
                    wheel.previous = Some((self.v.mode, zoom));
                    ui.ctx().request_repaint();
                }
            } else {
                delta = -scroll;
            }
        }
        let dy = if bitmap {
            cell
        } else {
            23_f32.round_to_pixels(scale)
        };
        let rows = (data.height() / dy).floor().clamp(1., 8192.) as usize;
        let cols = (if bitmap {
            (data.width() / cell) as usize
        } else {
            mode.text_columns((outer.width() / cw) as usize - 2, unit)
        })
        .max(1)
        .min(self.v.width)
        .min(16_777_216 / rows);
        let xmax = self.v.width - cols;
        let nbytes = cols.div_ceil(8);
        let ascii = matches!(mode, View::HexAscii);
        let has_hex = matches!(mode, View::Hex | View::HexAscii);
        let reserve = if ascii { (nbytes + 6) as f32 * cw } else { cw };
        let gap = ((data.width() - reserve) / nbytes as f32).clamp(3. * cw, 5.6 * cw);
        let ascii_start = (data.left() + gap * nbytes as f32 + 3. * cw).round_to_pixels(scale);
        let q = mode.column_quantum();
        if delta != egui::Vec2::ZERO {
            let dx = match mode {
                View::Bitmap => cell,
                View::Text => cw,
                View::Binary => 9. * cw,
                _ => gap,
            };
            let (x, y) = wheel.steps(delta, vec2(dx, dy));
            self.col = self.col.saturating_add_signed(x.saturating_mul(q as isize));
            line = line.saturating_add_signed(y);
        }
        let bottom = Rect::from_min_max(
            pos2(data.left(), outer.bottom() - 12.),
            pos2(data.right(), outer.bottom()),
        );
        let side = Rect::from_min_max(
            pos2(outer.right() - 12., data.top()),
            pos2(outer.right(), data.bottom()),
        );
        self.col = bar(
            ui,
            bottom,
            false,
            self.col.min(xmax) as u64,
            xmax as u64,
            cols as u64,
            interactive,
        ) as usize
            / q
            * q;
        let index = bar(
            ui,
            side,
            true,
            line.min(last),
            last,
            rows as u64,
            interactive,
        );
        let new_top = self.origin + index * pitch;
        if self.top != new_top && self.panel == Panel::Fields {
            ui.ctx().request_repaint();
        }
        self.top = new_top;
        let spec = GridSpec {
            base: 0,
            bit_len: self.bits(),
            top: self.top,
            width: self.v.width,
            stride: self.v.stride,
            column: self.col,
            cols,
            rows,
        };
        self.load_view(ui.ctx(), spec, mode)?;
        let p = ui
            .painter()
            .with_clip_rect(Rect::from_min_max(outer.min, data.max));
        p.rect_filled(
            Rect::from_min_max(outer.min, data.min + vec2(0., data.height())),
            0.,
            PAPER,
        );
        p.rect_filled(
            Rect::from_min_size(outer.min, vec2(outer.width(), 27.)),
            0.,
            Color::from_rgb(229, 237, 249),
        );
        let txt = |x, y, s: String, c| {
            p.text(pos2(x, y), egui::Align2::LEFT_CENTER, s, font.clone(), c);
        };
        let low = outer.left() + 8.;
        let top = outer.top() + 13.;
        let mut hover = None;
        let button = egui::PointerButton::Primary;
        let (press, point, down, pressed, mods) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.modifiers,
            )
        });
        let selecting = interactive
            && (response.dragged_by(button)
                || response.drag_stopped_by(button)
                || response.is_pointer_button_down_on() && down);
        let pointer = if selecting {
            point
        } else {
            response.hover_pos()
        };
        let pressed_bit;
        let mut binary_lines = Vec::new();
        if bitmap {
            txt(low, top, unit.ruler_label().into(), MUTED);
            let step = 8 * ((74. / (cell * 8.)).ceil() as usize);
            for i in (0..cols).step_by(step) {
                let label = (self.col + i).to_string();
                let x = data.left() + i as f32 * cell;
                if x + cw * label.len() as f32 <= data.right() {
                    txt(x, top, label, MUTED);
                }
            }
            for i in (0..rows).step_by((21. / cell).ceil() as usize) {
                let Some(bit) = spec.position(0, i) else {
                    break;
                };
                if data.top() + i as f32 * cell + 18. > data.bottom() {
                    break;
                }
                txt(
                    low,
                    data.top() + i as f32 * cell + 9.,
                    unit.format(bit, false),
                    MUTED,
                );
            }
            let target =
                Rect::from_min_size(data.min, vec2(cols as f32 * cell, rows as f32 * cell));
            if let Some(tex) = &self.paint.texture {
                p.image(tex.id(), target, self.paint.uv.uv(cols, rows), Color::WHITE);
            }
            if self.v.grid && cell >= 3. {
                let pen = Stroke::new(1., Color::from_rgba_unmultiplied(120, 145, 176, 125));
                for i in (self.col.abs_diff(self.col.div_ceil(8) * 8)..=cols).step_by(8) {
                    p.vline(data.left() + i as f32 * cell, target.y_range(), pen);
                }
                for i in (0..=rows).step_by(8) {
                    p.hline(target.x_range(), data.top() + i as f32 * cell, pen);
                }
            }
            let hit = |mouse: Pos2| {
                spec.position(
                    ((mouse.x - data.left()) / cell) as usize,
                    ((mouse.y - data.top()) / cell) as usize,
                )
            };
            pressed_bit = press.filter(|p| target.contains(*p)).and_then(hit);
            if let Some(mouse) =
                pointer.filter(|a| target.contains(*a) || selecting && pressed_bit.is_some())
            {
                hover = hit(target.shrink(0.01).clamp(mouse));
            }
        } else {
            if has_hex {
                txt(low, top, unit.heading().into(), MUTED);
                for k in 0..nbytes {
                    let j = self.col / 8 + k;
                    if j < 256 {
                        txt(data.left() + k as f32 * gap, top, format!("{j:02X}"), MUTED);
                    } else if k == 0 {
                        txt(data.left(), top, "HEX".into(), MUTED);
                    }
                }
                if ascii {
                    txt(ascii_start, top, "ASCII".into(), MUTED);
                    p.vline(
                        ascii_start - 1.7 * cw,
                        data.y_range(),
                        Stroke::new(1., BORDER),
                    );
                }
            } else {
                txt(low, top, unit.heading().into(), MUTED);
                txt(
                    data.left(),
                    top,
                    if matches!(mode, View::Binary) {
                        "BITS"
                    } else {
                        "TEXT"
                    }
                    .into(),
                    MUTED,
                );
            }
            // A HEX page repeats the same 256 labels. Share their laid-out
            // glyphs for this pass, without retaining font atlas UVs across DPI changes.
            let mut labels: [Option<Arc<egui::Galley>>; 256] = std::array::from_fn(|_| None);
            for (i, line) in self.paint.lines.iter().enumerate() {
                let y = data.top() + i as f32 * dy;
                if i % 2 != 0 {
                    p.rect_filled(
                        Rect::from_min_size(pos2(data.left(), y), vec2(data.width(), dy)),
                        0.,
                        PAPER,
                    );
                }
                let (a, b) = line.split_at(unit.field_width());
                txt(low, y + dy * 0.5, a.trim().into(), MUTED);
                if has_hex {
                    for k in 0..nbytes {
                        let Some(word) = b.get(3 * k..3 * k + 2) else {
                            break;
                        };
                        if word.starts_with(' ') {
                            break;
                        }
                        let color = if word == "00" {
                            MUTED
                        } else if k / 4 % 2 == 0 {
                            INK
                        } else {
                            Color::from_rgb(35, 82, 156)
                        };
                        let Ok(byte) = u8::from_str_radix(word, 16) else {
                            break;
                        };
                        let galley = labels[byte as usize].get_or_insert_with(|| {
                            p.layout_no_wrap(word.to_owned(), font.clone(), Color::PLACEHOLDER)
                        });
                        let pos = pos2(
                            data.left() + k as f32 * gap,
                            y + dy * 0.5 - galley.size().y * 0.5,
                        );
                        p.galley(pos.round_to_pixels(scale), galley.clone(), color);
                    }
                    if ascii {
                        if let Some(s) = b.get(nbytes * 3 + 3..) {
                            txt(
                                ascii_start,
                                y + dy * 0.5,
                                s.rsplit_once('|').map_or_else(
                                    || s.into(),
                                    |(data, tail)| format!("{data}{tail}"),
                                ),
                                TEAL,
                            );
                        }
                    } else if let Some((_, tail)) = b.split_once("  [") {
                        let k = b
                            .split_ascii_whitespace()
                            .take_while(|s| !s.starts_with('['))
                            .count();
                        txt(
                            data.left() + k as f32 * gap,
                            y + dy * 0.5,
                            format!("[{tail}"),
                            MUTED,
                        );
                    }
                } else if matches!(mode, View::Binary) {
                    let line = p.layout_no_wrap(b.to_owned(), font.clone(), INK);
                    let pos = pos2(data.left(), y + (dy - line.size().y) * 0.5);
                    p.galley(pos.round_to_pixels(scale), line.clone(), INK);
                    binary_lines.push(line);
                } else {
                    txt(data.left(), y + dy * 0.5, b.into(), INK);
                }
            }
            let hit = |mouse: Pos2| {
                let row = ((mouse.y - data.top()) / dy) as usize;
                let n = ((mouse.x - data.left()) / cw) as usize;
                let x = match mode {
                    View::Binary => binary_hit(binary_lines.get(row)?, mouse.x - data.left())?,
                    View::Text => n * 8,
                    View::HexAscii if mouse.x >= ascii_start => {
                        ((mouse.x - ascii_start) / cw) as usize * 8
                    }
                    _ => ((mouse.x - data.left()) / gap) as usize * 8,
                };
                spec.position(x, row)
            };
            pressed_bit = press.filter(|p| data.contains(*p)).and_then(hit);
            hover = pointer.filter(|p| data.contains(*p)).and_then(hit);
        }
        if pressed || !selecting && !response.clicked() {
            self.paint.selecting = None;
        }
        if selecting || response.clicked() {
            if let Some(bit) = hover {
                let (first, rect) = *self.paint.selecting.get_or_insert_with(|| {
                    (
                        if mods.shift {
                            self.caret
                        } else {
                            pressed_bit.unwrap_or(bit)
                        },
                        mods.alt,
                    )
                });
                self.sel = Some(self.cell_range(first, bit, rect));
                if self.caret != bit {
                    self.caret = bit;
                    self.fmt_offset();
                    ui.ctx().request_repaint();
                }
                if response.double_clicked() {
                    self.set_origin(bit);
                    ui.ctx().request_repaint();
                }
            }
        }
        if !down {
            self.paint.selecting = None;
        }
        if interactive && (response.secondary_clicked() || response.context_menu_opened()) {
            let mut result = Ok(());
            context_actions(&response, |ui| {
                if response.secondary_clicked() {
                    let gutter = pointer
                        .filter(|p| p.x < data.left() && data.y_range().contains(p.y))
                        .map(|p| spec.row_start(((p.y - data.top()) / dy) as usize))
                        .filter(|&at| at < self.bits());
                    let Some(bit) = hover.or(gutter) else {
                        ui.close_menu();
                        return;
                    };
                    self.select_target(bit, gutter.is_some());
                    ui.ctx().request_repaint();
                }
                result = self.data_actions(ui);
            });
            result?;
        }
        if self.paint.hover != hover {
            self.paint.hover = hover;
            ui.ctx().request_repaint();
        }
        let sel = self.sel.unwrap_or(Selection {
            first: self.caret,
            last: self.caret,
            rect: false,
        });
        let bounds = sel.bounds();
        let (l, r) = (
            bounds.start.saturating_sub(self.origin) % pitch,
            (bounds.end - 1).saturating_sub(self.origin) % pitch,
        );
        let mut bands = BitmapBands::default();
        let highlight = |rect: Rect| {
            p.rect_filled(rect, 0., Color::from_rgba_unmultiplied(253, 148, 36, 60));
            p.rect_stroke(
                rect,
                0.,
                Stroke::new(1., Color::from_rgb(236, 120, 20)),
                egui::StrokeKind::Inside,
            );
        };
        for y in 0..rows {
            let start = spec.row_start(y);
            if start >= bounds.end || start >= spec.bit_len {
                break;
            }
            if start.saturating_add(pitch) <= bounds.start {
                continue;
            }
            let (a, b) = if sel.rect {
                (l.min(r), l.max(r) + 1)
            } else {
                (
                    bounds.start.saturating_sub(start),
                    bounds.end.saturating_sub(start),
                )
            };
            let a = (a / self.v.stride) as usize;
            let b = b.min(spec.bit_len - start).div_ceil(self.v.stride) as usize;
            let a = a.saturating_sub(self.col).min(cols);
            let b = b.saturating_sub(self.col).min(cols);
            if b <= a {
                continue;
            }
            let top = data.top() + y as f32 * dy;
            let bottom = data.top() + (y + 1) as f32 * dy;
            let rect_at = |x0: f32, x1: f32| {
                Rect::from_min_max(pos2(data.left() + x0, top), pos2(data.left() + x1, bottom))
            };
            if bitmap {
                bands.push(rect_at(a as f32 * cell, b as f32 * cell));
                continue;
            }
            if matches!(mode, View::Binary) {
                let Some(row) = binary_lines.get(y).and_then(|line| line.rows.first()) else {
                    continue;
                };
                for byte in a / 8..b.div_ceil(8) {
                    let left = row.x_offset(a.max(byte * 8) + byte);
                    let right = row.x_offset(b.min(byte * 8 + 8) + byte);
                    if right > left {
                        highlight(rect_at(left, right));
                    }
                }
                continue;
            }
            let step = if matches!(mode, View::Text) { cw } else { gap };
            let right = b.div_ceil(8) * 8;
            let rect = rect_at((a / 8) as f32 * step, (right / 8) as f32 * step);
            highlight(rect);
            if ascii {
                highlight(Rect::from_min_size(
                    pos2(ascii_start + (a / 8) as f32 * cw, rect.top()),
                    vec2((right / 8 - a / 8) as f32 * cw, rect.height()),
                ));
            }
        }
        if !bands.0.is_empty() {
            if self.sel.is_some() {
                let tint = bands.fill(self.doc.lab.mode);
                if !tint.is_empty() {
                    p.add(tint);
                }
            }
            ui.painter_at(outer)
                .add(bands.outline(data.min, self.sel.is_some() && sel.first == sel.last));
        }
        Ok(())
    }
}
