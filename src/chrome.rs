// Vector controls use the same geometry at every system scale.
const NAV: Color = Color::from_rgb(19, 31, 53);
const BORDER: Color = Color::from_rgb(221, 228, 237);
const TINT: Color = Color::from_rgb(229, 239, 255);
const SKY: Color = Color::from_rgb(109, 227, 203);
fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("strong".into()))
}
fn secondary(ui: &Ui) -> Color {
    if ui.visuals().dark_mode {
        Color::from_rgb(166, 186, 209)
    } else {
        MUTED
    }
}
fn warning_color(ui: &Ui) -> Color {
    if ui.visuals().dark_mode {
        Color::from_rgb(255, 192, 115)
    } else {
        Color::from_rgb(151, 67, 9)
    }
}
fn accent(ui: &Ui) -> Color {
    if ui.visuals().dark_mode {
        SKY
    } else {
        BLUE
    }
}
fn edge(ui: &Ui) -> Color {
    if ui.visuals().dark_mode {
        Color::from_rgb(55, 73, 96)
    } else {
        BORDER
    }
}
fn tile(p: &egui::Painter, rect: Rect, fg: Color) {
    let unit = rect.width() / 4.;
    for (y, mask) in [5, 9, 7, 12].iter().enumerate() {
        for x in 0..4 {
            let on = mask & (1 << x) != 0;
            p.rect_filled(
                Rect::from_min_size(
                    rect.min + vec2(unit * x as f32, unit * y as f32),
                    vec2(unit * 0.78, unit * 0.78),
                ),
                (unit * 0.2) as u8,
                if on { fg } else { fg.gamma_multiply(0.21) },
            );
        }
    }
}
#[derive(Clone, Copy)]
enum Mark {
    Folder,
    Doc,
    Find,
    Split,
    Save,
    Settings,
    Guide,
    Side,
    Download,
    Bars,
    Grid,
    Pencil,
    Tag,
    Wave,
    Fields,
    Close,
    Play,
    Text,
    Hex,
    Arrow,
    Plus,
}
fn glyph(p: &egui::Painter, c: Pos2, icon: Mark, color: Color) {
    let s = Stroke::new(1.55, color);
    let ln = |a, b, d, e| {
        p.line_segment([c + vec2(a, b), c + vec2(d, e)], s);
    };
    let boxy = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_min_size(c + vec2(x, y), vec2(w, h)),
            2.,
            s,
            egui::StrokeKind::Middle,
        );
    };
    let dot = |x, y, r| {
        p.circle_filled(c + vec2(x, y), r, color);
    };
    match icon {
        Mark::Folder => {
            boxy(-8., -4., 16., 10.);
            ln(-8., -4., -8., -7.);
            ln(-8., -7., -2., -7.);
            ln(-2., -7., 1., -4.);
        }
        Mark::Find => {
            p.circle_stroke(c - vec2(1.5, 1.5), 5.7, s);
            ln(2.6, 2.6, 7., 7.);
        }
        Mark::Doc => {
            boxy(-5.8, -7.4, 11.6, 14.8);
            ln(-3., -3., 3., -3.);
            ln(-3., 0., 3., 0.);
            ln(-3., 3., 1., 3.);
        }
        Mark::Guide => {
            p.circle_stroke(c, 7.4, s);
            p.circle_stroke(c - vec2(0., 2.4), 2., s);
            ln(0., 0., 0., 1.5);
            dot(0., 4., 0.9);
        }
        Mark::Split => {
            boxy(-7.6, -6., 6., 12.);
            boxy(1.6, -6., 6., 12.);
        }
        Mark::Side => {
            boxy(-7.8, -6., 15.6, 12.);
            ln(-2.5, -6., -2.5, 6.);
        }
        Mark::Settings => {
            for y in [-5., 0., 5.] {
                let x = if y == 0. { 3. } else { -3. };
                ln(-8., y, x - 2., y);
                ln(x + 2., y, 8., y);
                p.circle_stroke(c + vec2(x, y), 1.8, s);
            }
        }
        Mark::Save => {
            boxy(-7., -7., 14., 14.);
            boxy(-4., 1., 8., 6.);
            ln(-3., -4., 2., -4.);
        }
        Mark::Download => {
            ln(0., -7., 0., 3.);
            ln(-4., -1., 0., 3.);
            ln(4., -1., 0., 3.);
            ln(-7., 6., 7., 6.);
        }
        Mark::Bars => {
            for (x, y) in [(-6., 0.), (-2., -6.), (2., -3.), (6., -7.)] {
                ln(x, y, x, 6.);
            }
        }
        Mark::Grid => {
            for (x, y) in [(-6., -6.), (1., -6.), (-6., 1.), (1., 1.)] {
                boxy(x, y, 5., 5.);
            }
        }
        Mark::Pencil => {
            ln(-6., 3., 3., -6.);
            ln(-3., 6., 6., -3.);
            ln(-6., 3., -7., 7.);
            ln(-7., 7., -3., 6.);
            ln(3., -6., 6., -3.);
            ln(0., -3., 3., 0.);
        }
        Mark::Tag => {
            ln(-5., -7., 5., -7.);
            ln(-5., -7., -5., 7.);
            ln(5., -7., 5., 7.);
            ln(-5., 7., 0., 3.);
            ln(5., 7., 0., 3.);
        }
        Mark::Wave => {
            ln(-8., 0., -4., 0.);
            ln(-4., 0., -2., -6.);
            ln(-2., -6., 2., 6.);
            ln(2., 6., 4., 0.);
            ln(4., 0., 8., 0.);
        }
        Mark::Fields => {
            boxy(-7., -6., 14., 12.);
            ln(-7., -2., 7., -2.);
            ln(-2., -2., -2., 6.);
            ln(-7., 2., 7., 2.);
        }
        Mark::Close => {
            ln(-4.5, -4.5, 4.5, 4.5);
            ln(-4.5, 4.5, 4.5, -4.5);
        }
        Mark::Arrow => {
            ln(-6., 0., 6., 0.);
            ln(1., -5., 6., 0.);
            ln(1., 5., 6., 0.);
        }
        Mark::Plus => {
            ln(-5., 0., 5., 0.);
            ln(0., -5., 0., 5.);
        }
        Mark::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![c + vec2(-4., -6.), c + vec2(6., 0.), c + vec2(-4., 6.)],
                color,
                Stroke::NONE,
            ));
        }
        Mark::Text => {
            ln(-6., -6., 6., -6.);
            ln(0., -6., 0., 6.);
            ln(-3., 6., 3., 6.);
        }
        Mark::Hex => {
            for v in [-3., 3.] {
                ln(-7., v, 7., v);
                ln(v + 1., -7., v - 1., 7.);
            }
        }
    }
}
fn glyph_button(ui: &mut Ui, icon: Mark, tip: &str, color: Color) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(28., 28.), Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(r, 6., color.gamma_multiply(0.13));
    }
    glyph(ui.painter(), r.center(), icon, color);
    response
        .on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn primary(ui: &mut Ui, icon: Mark, title: &str, w: f32, h: f32) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    p.rect_filled(
        r,
        7.,
        if response.hovered() || response.has_focus() {
            Color::from_rgb(25, 72, 186)
        } else {
            BLUE
        },
    );
    let text = p.layout_no_wrap(title.to_owned(), FontId::proportional(14.), Color::WHITE);
    let x = r.center().x - (text.size().x + 25.) / 2.;
    glyph(p, pos2(x + 8., r.center().y), icon, Color::WHITE);
    p.galley(
        pos2(x + 25., r.center().y - text.size().y / 2.).round_to_pixels(p.pixels_per_point()),
        text,
        Color::WHITE,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn nav_tab(ui: &mut Ui, name: &str, icon: Mark, active: bool, show_icon: bool, h: f32) -> bool {
    let fg = if active { accent(ui) } else { secondary(ui) };
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), FontId::proportional(14.), fg);
    let pad = if show_icon { 12. } else { 7. };
    let label = if show_icon { 23. } else { 0. };
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + pad * 2. + label, h), Sense::click());
    let p = ui.painter();
    if response.hovered() || response.has_focus() {
        p.rect_filled(rect.shrink2(vec2(2., 5.)), 6., fg.gamma_multiply(0.08));
    }
    if active {
        p.rect_filled(
            Rect::from_min_size(
                rect.left_bottom() + vec2(5., -3.),
                vec2(rect.width() - 10., 3.),
            ),
            1.,
            fg,
        );
    }
    if show_icon {
        glyph(p, rect.left_center() + vec2(pad + 8., 0.), icon, fg);
    }
    p.galley(
        (rect.left_center() + vec2(pad + label, -galley.size().y / 2.))
            .round_to_pixels(p.pixels_per_point()),
        galley,
        fg,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn rule(ui: &mut Ui) {
    let r = ui.allocate_space(vec2(ui.available_width(), 1.)).1;
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1., edge(ui)));
}
fn file_size(bits: u64) -> String {
    let n = bits.div_ceil(8);
    if n >= 1 << 30 {
        format!("{:.2} GiB", n as f64 / (1u64 << 30) as f64)
    } else if n >= 1 << 20 {
        format!("{:.2} MiB", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{n} B")
    }
}
fn brand(ui: &mut Ui) {
    let rect = ui.allocate_exact_size(vec2(134., 40.), Sense::hover()).0;
    tile(
        ui.painter(),
        Rect::from_center_size(rect.left_center() + vec2(13., 0.), vec2(25., 25.)),
        SKY,
    );
    ui.painter().text(
        rect.left_center() + vec2(35., 0.),
        egui::Align2::LEFT_CENTER,
        "BitRaster",
        bold(21.),
        Color::WHITE,
    );
}
impl App {
    fn menubar(&mut self, ctx: &Context, cmd: &mut Option<u8>, path: &mut Option<PathBuf>) {
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(NAV)
                    .inner_margin(egui::Margin::symmetric(16, 4)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.set_min_height(40.);
                    brand(ui);
                    let text = Color::from_rgb(219, 229, 245);
                    let compact = ui.available_width() < 690.;
                    ui.spacing_mut().item_spacing.x = if compact { 1. } else { 6. };
                    ui.spacing_mut().button_padding.x = if compact { 5. } else { 10. };
                    let v = &mut ui.visuals_mut().widgets;
                    for w in [&mut v.hovered, &mut v.open, &mut v.active] {
                        w.weak_bg_fill = Color::from_rgb(46, 64, 94);
                        w.bg_fill = w.weak_bg_fill;
                        w.bg_stroke = Stroke::NONE;
                    }
                    for &(name, items) in MENUS {
                        ui.menu_button(RichText::new(name).color(text), |ui| {
                            ui.set_style(ctx.style());
                            ui.spacing_mut().item_spacing.y = 2.;
                            ui.set_min_width(197.);
                            for &(id, label) in items {
                                let (title, keys) = label.split_once("   ").unwrap_or((label, ""));
                                let keys = if cfg!(target_os = "macos") {
                                    keys.replace("Ctrl+", "Cmd+")
                                } else {
                                    keys.to_owned()
                                };
                                if ui
                                    .add(egui::Button::new(title).frame(false).shortcut_text(keys))
                                    .clicked()
                                {
                                    *cmd = Some(id);
                                    ui.close_menu();
                                }
                            }
                            if name == "文件" && !self.store.prefs.recent.is_empty() {
                                ui.separator();
                                ui.menu_button("最近打开", |ui| {
                                    for p in &self.store.prefs.recent {
                                        if ui.button(p).clicked() {
                                            *path = Some(PathBuf::from(p));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glyph_button(ui, Mark::Guide, "使用指南   F1", text) {
                            *cmd = Some(60)
                        }
                        if glyph_button(ui, Mark::Settings, "偏好设置", text) {
                            *cmd = Some(50)
                        }
                        if !self.tabs.is_empty()
                            && glyph_button(ui, Mark::Side, "切换文件列表", text)
                        {
                            *cmd = Some(20)
                        }
                        if ui.available_width() > 150. {
                            ui.add_space(13.);
                            ui.label(
                                RichText::new(format!("v{VERSION}"))
                                    .color(Color::from_rgb(148, 169, 200))
                                    .size(13.),
                            );
                        }
                    });
                });
            });
    }
    fn files(&mut self, ctx: &Context, cmd: &mut Option<u8>) -> Res<()> {
        if self.tabs.is_empty() || !self.sidebar {
            return Ok(());
        }
        let mut compare = None;
        let mut close = None;
        let max = (ctx.screen_rect().width() - 592.).clamp(150., 360.);
        let panel = egui::SidePanel::left("files")
            .resizable(true)
            .default_width(self.store.prefs.global.num("sidebar_width", 216, 360) as f32)
            .width_range(144.0..=max)
            .frame(
                egui::Frame::new()
                    .fill(PAPER)
                    .inner_margin(egui::Margin::symmetric(12, 14))
                    .stroke(Stroke::new(1., BORDER)),
            )
            .show(ctx, |ui| {
                if primary(ui, Mark::Folder, "打开文件", ui.available_width(), 37.) {
                    *cmd = Some(1)
                }
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    ui.label(RichText::new("已打开").size(13.).color(MUTED));
                    ui.label(
                        RichText::new(format!("{}", self.tabs.len()))
                            .font(bold(13.))
                            .color(MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glyph_button(ui, Mark::Plus, "打开遥测示例", MUTED) {
                            *cmd = Some(2);
                        }
                    });
                });
                let actions = if ui.available_height() > 380. {
                    190.
                } else {
                    0.
                };
                let list_height = (ui.available_height() - actions).max(80.);
                egui::ScrollArea::vertical()
                    .id_salt("open-files")
                    .max_height(list_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.;
                        for (i, t) in self.tabs.iter().enumerate() {
                            let selected = i == self.index;
                            let width = ui.available_width();
                            let (r, res) = ui.allocate_exact_size(vec2(width, 56.), Sense::click());
                            let p = ui.painter();
                            let ink = if selected { BLUE } else { INK };
                            if selected || res.hovered() {
                                p.rect_filled(
                                    r,
                                    7.,
                                    if selected {
                                        Color::from_rgb(224, 235, 255)
                                    } else {
                                        Color::from_rgb(235, 240, 248)
                                    },
                                );
                            }
                            glyph(
                                p,
                                r.min + vec2(18., 19.),
                                Mark::Doc,
                                if selected { BLUE } else { MUTED },
                            );
                            let cp = p.with_clip_rect(r.shrink2(vec2(6., 0.)));
                            let title = t.name();
                            let text = cp.layout(
                                title,
                                if selected {
                                    bold(14.)
                                } else {
                                    FontId::proportional(14.)
                                },
                                ink,
                                (width - 44.).max(28.),
                            );
                            cp.with_clip_rect(Rect::from_min_size(r.min, vec2(r.width(), 28.)))
                                .galley(
                                    (r.min
                                        + vec2(
                                            34.,
                                            19. - text
                                                .rows
                                                .first()
                                                .map_or(0., |row| row.rect.height() * 0.5),
                                        ))
                                    .round_to_pixels(p.pixels_per_point()),
                                    text,
                                    ink,
                                );
                            cp.text(
                                r.min + vec2(34., 38.),
                                egui::Align2::LEFT_CENTER,
                                file_size(t.bits()),
                                FontId::proportional(12.5),
                                MUTED,
                            );
                            match file_actions(&res, t, selected) {
                                Some(FileAction::Activate) => self.index = i,
                                Some(FileAction::Compare) => compare = Some(t.doc.path.clone()),
                                Some(FileAction::Command(8))
                                    if !selected && !t.doc.history.dirty() && t.job.is_none() =>
                                {
                                    close = Some(i)
                                }
                                Some(FileAction::Command(id)) => {
                                    self.index = i;
                                    *cmd = Some(id);
                                }
                                None => {}
                            }
                            if res
                                .on_hover_text(t.doc.path.to_string_lossy())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.index = i;
                                self.status = format!("已切换到  {}", t.name());
                            }
                        }
                    });
                if actions > 0. {
                    rule(ui);
                    ui.add_space(2.);
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (mark, name, shortcut, id) in [
                        (Mark::Find, "查找", "Ctrl F", 30),
                        (Mark::Split, "并排对照", "", 64),
                        (Mark::Tag, "书签", "Ctrl D", 46),
                        (Mark::Save, "数据另存为", "", 4),
                    ] {
                        let (r, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::click());
                        let p = ui.painter();
                        if response.hovered() {
                            p.rect_filled(r, 6., TINT);
                        }
                        glyph(p, r.left_center() + vec2(18., 0.), mark, MUTED);
                        p.text(
                            r.left_center() + vec2(38., 0.),
                            egui::Align2::LEFT_CENTER,
                            name,
                            FontId::proportional(14.),
                            INK,
                        );
                        if r.width() > 154. {
                            p.text(
                                r.right_center() - vec2(10., 0.),
                                egui::Align2::RIGHT_CENTER,
                                if cfg!(target_os = "macos") {
                                    shortcut.replace("Ctrl", "Cmd")
                                } else {
                                    shortcut.into()
                                },
                                FontId::proportional(12.),
                                MUTED,
                            );
                        }
                        if response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            *cmd = Some(id)
                        }
                    }
                }
            });
        self.store
            .prefs
            .global
            .set("sidebar_width", panel.response.rect.width().round());
        if let Some(i) = close {
            self.close_at(i);
        }
        if let Some(path) = compare {
            self.pick = Some(Pick::Compare);
            self.selected(path)?;
        }
        Ok(())
    }
    fn welcome(&self, ui: &mut Ui, cmd: &mut Option<u8>, path: &mut Option<PathBuf>) {
        let w = ui.available_width();
        let h = ui.available_height();
        ui.add_space(((h - 390.) * 0.41).max(4.));
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(396., 88.), Sense::hover());
            let source = include_bytes!("../samples/telemetry.bin");
            for y in 0..11 {
                for x in 0..49 {
                    let on = source[y * 16 + 4 + x / 8] & (128 >> (x % 8)) != 0;
                    let a = [BLUE, TEAL, PAIRS[2].1, PAIRS[3].1, BLUE, TEAL, PAIRS[2].1][x / 8];
                    let color = if on {
                        a
                    } else {
                        Color::from_rgb(228, 235, 247)
                    };
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            r.min + vec2(x as f32 * 8., y as f32 * 8.),
                            vec2(6., 6.),
                        ),
                        1.,
                        color,
                    );
                }
            }
            ui.add_space(10.);
            ui.label(RichText::new("BitRaster").font(bold(36.)).color(INK));
            ui.label(
                RichText::new("拖入采集文件，查看位流、识别帧结构或比对误码。")
                    .color(MUTED)
                    .size(15.),
            );
        });
        ui.add_space(18.);
        ui.horizontal(|ui| {
            ui.add_space(((w - 324.) / 2.).max(0.));
            if primary(ui, Mark::Folder, "打开文件", 148., 40.) {
                *cmd = Some(1);
            }
            if ui
                .add_sized([148., 40.], egui::Button::new("打开遥测示例"))
                .clicked()
            {
                *cmd = Some(2);
            }
        });
        ui.add_space(18.);
        ui.vertical_centered(|ui| {
            if ui.link("查看使用指南   F1").clicked() {
                *cmd = Some(60)
            }
            if !self.store.prefs.recent.is_empty() {
                ui.add_space(17.);
                ui.colored_label(MUTED, "最近打开");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for p in self.store.prefs.recent.iter().take(4) {
                        if ui.link(p).clicked() {
                            *path = Some(p.into())
                        }
                    }
                });
            }
        });
    }
}
