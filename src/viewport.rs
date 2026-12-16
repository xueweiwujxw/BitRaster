// Windowed painting: one texel per bit. Zoom, rulers, cursor and selection
// overlays never change the contents of the cached texture.
#[derive(Default)]
struct Paint {
    key: Option<(GridSpec, bitraster::BitFormat, usize, usize, u64, usize)>,
    texture: Option<egui::TextureHandle>,
    image: Option<Arc<egui::ColorImage>>,
    lines: Vec<String>,
    visible: usize,
    rows: usize,
    loads: u64,
    hover: Option<u64>,
    trace_key: Option<(u64, u64, usize, u64)>,
    trace: Vec<f64>,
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
    let new = if let Some(pos) = r.interact_pointer_pos().filter(|_| interactive) {
        let center = if vertical {
            pos.y - rect.top()
        } else {
            pos.x - rect.left()
        };
        (((center - length * 0.5) / (space - length).max(1.)).clamp(0., 1.) as f64 * last as f64)
            .round() as u64
    } else {
        value
    };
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
    fn load_view(&mut self, ctx: &Context, spec: GridSpec, mode: View) -> Res<()> {
        let fmt = self.scope().fmt;
        let layer = self.doc.lab.mode;
        let key = (spec, fmt, self.v.mode, layer, self.generation, self.v.unit);
        if self.paint.key == Some(key) {
            return Ok(());
        }
        let paint = &mut self.paint;
        paint.loads += 1;
        if self.v.mode == 0 {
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
            let mut palette = vec![pair; spec.cols];
            if layer == 4 {
                for (i, f) in self.doc.lab.fields.iter().enumerate() {
                    let a = f.start.div_ceil(spec.stride) as usize;
                    let b = (f.start + f.width as u64).div_ceil(spec.stride) as usize;
                    let lo = a.saturating_sub(spec.column).min(spec.cols);
                    let hi = b.saturating_sub(spec.column).min(spec.cols);
                    if lo < hi {
                        palette[lo..hi].fill(PAIRS[i % PAIRS.len()])
                    }
                }
            }
            let mut pixels = Vec::with_capacity(g.values.len());
            for (i, &bit) in g.values.iter().enumerate() {
                let x = i % spec.cols;
                let cmp = if let Some(p) = &previous {
                    Some(if i >= spec.cols {
                        g.values[i - spec.cols]
                    } else {
                        p.values[x]
                    })
                } else if let Some(p) = &basis {
                    Some(p.values[x])
                } else {
                    peer.as_ref().map(|p| p.values[i])
                };
                let color = if bit > 1 || cmp == Some(2) {
                    PAPER
                } else if let Some(y) = cmp {
                    if y != bit {
                        Color::from_rgb(219, 73, 33)
                    } else {
                        PAPER
                    }
                } else if bit == 1 {
                    palette[x].1
                } else {
                    palette[x].0
                };
                pixels.push(color);
            }
            // Reuse the same pixel allocation for upload and optional BMP output.
            let image = Arc::new(egui::ColorImage {
                size: [spec.cols, spec.rows],
                pixels,
            });
            paint.image = Some(image.clone());
            paint.lines.clear();
            if let Some(tex) = paint.texture.as_mut() {
                tex.set(image, egui::TextureOptions::NEAREST)
            } else {
                paint.texture =
                    Some(ctx.load_texture("viewport", image, egui::TextureOptions::NEAREST))
            }
        } else {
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
        let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
        let pitch = self.pitch();
        let cell = ZOOMS[self.v.zoom] as f32;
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
        let data = Rect::from_min_max(outer.min + vec2(left, 29.), outer.max - vec2(14., 14.));
        let dy = if bitmap { cell } else { 23. };
        let rows = (data.height() / dy).floor().clamp(1., 8192.) as usize;
        let cols = (if bitmap {
            (data.width() / cell) as usize
        } else {
            mode.text_columns((outer.width() / cw) as usize - 2, unit)
        })
        .max(1)
        .min(self.v.width)
        .min(16_777_216 / rows);
        let last = self.bits().saturating_sub(self.origin.saturating_add(1)) / pitch;
        let mut line = self.top.saturating_sub(self.origin) / pitch;
        let xmax = self.v.width - cols;
        let nbytes = cols.div_ceil(8);
        let ascii = matches!(mode, View::HexAscii);
        let has_hex = matches!(mode, View::Hex | View::HexAscii);
        let reserve = if ascii { (nbytes + 6) as f32 * cw } else { cw };
        let gap = ((data.width() - reserve) / nbytes as f32).clamp(3. * cw, 5.6 * cw);
        let ascii_start = data.left() + gap * nbytes as f32 + 3. * cw;
        if interactive && response.hovered() {
            let (scroll, mods) = ui.input(|i| (i.raw_scroll_delta, i.modifiers));
            if bitmap && mods.command && scroll.y != 0. {
                self.v.zoom = self
                    .v
                    .zoom
                    .saturating_add_signed(scroll.y.signum() as isize)
                    .min(ZOOMS.len() - 1);
            } else if mods.shift || scroll.x != 0. {
                let delta = if scroll.x != 0. { scroll.x } else { scroll.y };
                self.col = self
                    .col
                    .saturating_add_signed((-delta / cell).round() as isize);
            } else if scroll.y != 0. {
                line = line.saturating_add_signed(
                    ((-scroll.y / dy).abs().ceil() * -scroll.y.signum()) as i64,
                )
            }
        }
        let bottom = Rect::from_min_max(
            pos2(data.left(), outer.bottom() - 12.),
            pos2(data.right(), outer.bottom()),
        );
        let side = Rect::from_min_max(
            pos2(outer.right() - 12., data.top()),
            pos2(outer.right(), data.bottom()),
        );
        let q = if bitmap { 1 } else { 8 };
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
        self.top = self.origin + index * pitch;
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
                p.image(
                    tex.id(),
                    target,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color::WHITE,
                );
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
            if let Some(mouse) = response.hover_pos().filter(|a| target.contains(*a)) {
                hover = spec.position(
                    ((mouse.x - data.left()) / cell) as usize,
                    ((mouse.y - data.top()) / cell) as usize,
                );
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
                txt(low, top, mode.heading(cols, unit, self.col), MUTED);
            }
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
                txt(low, y + 11., a.trim().into(), MUTED);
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
                        txt(data.left() + k as f32 * gap, y + 11., word.into(), color);
                    }
                    if ascii {
                        if let Some(s) = b.get(nbytes * 3 + 3..) {
                            txt(
                                ascii_start,
                                y + 11.,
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
                            y + 11.,
                            format!("[{tail}"),
                            MUTED,
                        );
                    }
                } else {
                    txt(data.left(), y + 11., b.into(), INK);
                }
            }
            if let Some(mouse) = response.hover_pos().filter(|a| data.contains(*a)) {
                let n = ((mouse.x - data.left()) / cw) as usize;
                let x = match mode {
                    View::Binary => n / 9 * 8 + (n % 9).min(7),
                    View::Text => n * 8,
                    View::HexAscii if mouse.x >= ascii_start => {
                        ((mouse.x - ascii_start) / cw) as usize * 8
                    }
                    _ => ((mouse.x - data.left()) / gap) as usize * 8,
                };
                hover = spec.position(x, ((mouse.y - data.top()) / dy) as usize);
            }
        }
        if let Some(bit) = hover {
            if response.clicked() || response.drag_started() || response.dragged() {
                let anchor = if response.dragged() {
                    self.sel.map_or(bit, |v| v.first)
                } else if ui.input(|i| i.modifiers.shift) {
                    self.caret
                } else {
                    bit
                };
                self.sel = Some(Selection {
                    first: anchor,
                    last: bit,
                    rect: ui.input(|i| i.modifiers.alt),
                });
                self.caret = bit;
                self.fmt_offset();
            }
            if response.double_clicked() {
                self.set_origin(bit)
            }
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
        for y in 0..rows {
            let start = spec.row_start(y);
            if start >= bounds.end {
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
            let b = b.div_ceil(self.v.stride) as usize;
            let a = a.saturating_sub(self.col).min(cols);
            let b = b.saturating_sub(self.col).min(cols);
            if b <= a {
                continue;
            }
            let units = |x: usize| match mode {
                View::Bitmap => x as f32 * cell,
                View::Binary => (x + x / 8) as f32 * cw,
                View::Text => (x / 8) as f32 * cw,
                _ => (x / 8) as f32 * gap,
            };
            let right = if bitmap || matches!(mode, View::Binary) {
                b
            } else {
                b.div_ceil(8) * 8
            };
            let rect = Rect::from_min_size(
                data.min + vec2(units(a), y as f32 * dy),
                vec2((units(right) - units(a)).max(2.), dy.max(2.)),
            );
            p.rect_filled(rect, 0., Color::from_rgba_unmultiplied(253, 148, 36, 60));
            p.rect_stroke(
                rect,
                0.,
                Stroke::new(1., Color::from_rgb(236, 120, 20)),
                egui::StrokeKind::Outside,
            );
        }
        Ok(())
    }
}
