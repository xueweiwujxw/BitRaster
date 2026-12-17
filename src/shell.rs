const MENUS: &[(&str, &[(u8, &str)])] = &[
    (
        "文件",
        &[
            (1, "打开…   Ctrl+O"),
            (2, "打开示例"),
            (3, "继续上次文件"),
            (4, "数据另存为…   Ctrl+Shift+S"),
            (5, "提取数据…   Ctrl+E"),
            (6, "保存分析工程…"),
            (7, "跟踪追加数据"),
            (8, "关闭文件   Ctrl+W"),
            (9, "退出"),
        ],
    ),
    (
        "编辑",
        &[
            (10, "编辑位串 / HEX   F2"),
            (11, "撤销   Ctrl+Z"),
            (12, "重做   Ctrl+Y"),
            (13, "复制位串   Ctrl+C"),
            (30, "查找同步字   Ctrl+F"),
        ],
    ),
    (
        "查看",
        &[
            (14, "定位   Ctrl+G"),
            (15, "设为行首   Ctrl+B"),
            (16, "设为差分基准"),
            (17, "选择差分参考…"),
            (18, "导出 BMP…"),
            (19, "显示 / 隐藏分析区   F6"),
            (66, "切换深色分析区"),
            (50, "位图配色…"),
        ],
    ),
    (
        "分析",
        &[
            (30, "查找全部   Ctrl+Shift+F"),
            (31, "同步字与帧长候选"),
            (32, "同步码误码率"),
            (33, "参考文件对齐与误码率"),
            (34, "PRBS 锁定与误码率"),
            (81, "自定义误码率…"),
            (35, "检测位滑移与重同步"),
            (36, "推测字段布局"),
            (37, "检查当前计数器"),
            (38, "全部帧列统计"),
            (39, "测量选区   Ctrl+M"),
            (40, "搜索帧长"),
        ],
    ),
    (
        "字段",
        &[
            (41, "字段与曲线"),
            (80, "协议模板…"),
            (42, "从选区定义字段   F4"),
            (43, "导入字段模板…"),
            (44, "保存字段模板…"),
            (45, "导出每帧字段 CSV…"),
            (46, "书签与注释   Ctrl+D"),
        ],
    ),
    (
        "变换",
        &[
            (47, "设置变换与预览"),
            (61, "批量处理已打开的文件…"),
            (62, "按列表顺序拼接磁盘原件…"),
            (63, "按字节拆分…"),
        ],
    ),
    (
        "窗口",
        &[
            (20, "显示 / 隐藏文件列表"),
            (64, "并排对照文件…"),
            (65, "关闭对照"),
        ],
    ),
    (
        "设置",
        &[
            (50, "偏好设置   Ctrl+,"),
            (51, "固定当前显示参数"),
            (52, "新文件沿用上次显示"),
            (53, "导出配置预设…"),
            (54, "应用配置预设…"),
            (55, "清空最近记录"),
            (56, "恢复初始设置…"),
        ],
    ),
    (
        "帮助",
        &[
            (60, "使用指南   F1"),
            (2, "打开遥测示例"),
            (83, "打开协议与误码示例"),
        ],
    ),
];
fn key(ctx: &Context) -> Option<u8> {
    use egui::Key::*;
    if ctx.wants_keyboard_input() {
        return None;
    }
    ctx.input(|i| {
        let cmd = i.modifiers.command;
        let keys = if cmd {
            &[
                (O, if i.modifiers.shift { 3 } else { 1 }),
                (S, 4),
                (W, 8),
                (E, 5),
                (Z, if i.modifiers.shift { 12 } else { 11 }),
                (Y, 12),
                (C, 13),
                (F, 30),
                (G, 14),
                (Comma, 50),
                (B, 15),
                (M, 39),
                (D, 46),
                (Num1, 70),
                (Num2, 71),
                (Num3, 72),
                (Num4, 73),
                (Num5, 74),
                (Num0, 75),
            ][..]
        } else {
            &[
                (F1, 60),
                (F2, 10),
                (F4, 42),
                (F6, 19),
                (PageDown, 76),
                (PageUp, 77),
                (Home, 78),
                (End, 79),
            ][..]
        };
        keys.iter()
            .find(|(k, _)| i.key_pressed(*k))
            .map(|(_, a)| *a)
    })
}
impl App {
    fn command(&mut self, id: u8, ctx: &Context) -> Res<()> {
        if matches!(id, 61 | 62)
            && self
                .tabs
                .iter()
                .any(|t| t.doc.history.dirty() || t.doc.history.undo())
        {
            return Err(err(
                "批量处理和拼接读取磁盘原件，请先另存并重新打开编辑后的文件",
            ));
        }
        let file = match id {
            62 => Some(Pick::Join),
            64 => Some(Pick::Compare),
            1 => Some(Pick::Open),
            4 => Some(Pick::Save),
            6 => Some(Pick::Project),
            17 => Some(Pick::Peer),
            18 => Some(Pick::Bitmap),
            43 => Some(Pick::Template),
            44 => Some(Pick::Fields),
            45 => Some(Pick::Columns),
            53 => Some(Pick::SavePreset),
            54 => Some(Pick::LoadPreset),
            _ => None,
        };
        if let Some(kind) = file {
            if id != 1 && self.tabs.is_empty() {
                return Err(err("请先打开文件"));
            }
            self.browse(kind);
            return Ok(());
        }
        match id {
            2 => return self.open(&sample()),
            83 => {
                let doc = protocol::Template::parse(&textfile(
                    &sample().with_file_name("payload.toml"),
                )?)?;
                self.open(&sample().with_file_name("payload.bin"))?;
                let t = &mut self.tabs[self.index];
                if t.doc.history.dirty() || t.job.is_some() {
                    return Err(err("请先保存示例修改或等待当前任务结束。"));
                }
                t.switch_view(0);
                t.v.zoom = 0;
                t.open_designer(true, false);
                if let Some(d) = &mut t.designer {
                    d.doc = doc;
                    d.tx_path.clear();
                }
                self.status = "点击运行比较，预期 65 个错误位，5 个错误帧".into();
            }
            3 => {
                let v = self
                    .store
                    .prefs
                    .recent
                    .first()
                    .ok_or_else(|| err("暂无最近记录"))?
                    .clone();
                return self.open(Path::new(&v));
            }
            9 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            20 => self.sidebar = !self.sidebar,
            50 => {
                self.options = true;
                self.help = false;
            }
            52 => {
                self.store.prefs.global.set("pinned", false);
                self.status = "新文件将沿用当前显示参数".into()
            }
            55 => {
                self.store.prefs.recent.clear();
                self.store.prefs.global.del("directory");
                self.status = "已清空最近记录".into()
            }
            56 => self.ask = Some(Ask::Reset),
            60 => {
                self.help = true;
                self.options = false;
            }
            66 => {
                let g = &mut self.store.prefs.global;
                g.set("dark", !g.flag("dark", false));
            }
            _ => {
                let t = self
                    .tabs
                    .get_mut(self.index)
                    .ok_or_else(|| err("请先打开文件"))?;
                match id {
                    80..=82 => t.open_designer(id == 81, id == 82),
                    5 => {
                        t.panel = Panel::Extract;
                        t.form.start = t.caret;
                        t.form.width = t.form.width.min(t.pitch());
                    }
                    7 => {
                        t.follow = !t.follow;
                        self.status = if t.follow {
                            "正在跟踪文件追加"
                        } else {
                            "已停止跟踪"
                        }
                        .into()
                    }
                    8 => {
                        if t.doc.history.dirty() || t.job.is_some() {
                            self.ask = Some(Ask::Close)
                        } else {
                            self.close()
                        }
                    }
                    10 => {
                        t.panel = Panel::Edit;
                        t.form.remove = t.region().width;
                    }
                    11 | 12 => t.history(id == 12)?,
                    13 => t.copy(ctx)?,
                    14 => self.focus = Some("offset"),
                    15 => t.set_origin(t.caret),
                    16 => t.set_baseline(t.top),
                    19 => t.toggle_panel(),
                    30..=40 => {
                        t.panel = Panel::Results;
                        t.form.action = (id - 30) as usize;
                        if id == 30 {
                            self.focus = Some("find")
                        }
                        if id == 35 && t.form.radius == 0 {
                            t.form.radius = 8
                        }
                        if (36..=39).contains(&id) {
                            t.start(Work::Analyze)?
                        }
                    }
                    41 => t.panel = Panel::Fields,
                    42 => t.new_field(),
                    46 => t.panel = Panel::Marks,
                    47 => t.panel = Panel::Transform,
                    61 => {
                        t.panel = Panel::Transform;
                        if t.doc.lab.chain.trim().is_empty() {
                            return Err(err("请先设置变换步骤，再选择批量处理"));
                        }
                        self.ask = Some(Ask::Batch);
                    }
                    63 => t.panel = Panel::Extract,
                    65 => t.peer = None,
                    51 => {
                        self.store.prefs.global.set("preset", t.v.save().encode());
                        self.store.prefs.global.set("pinned", true);
                        self.status = "新文件将使用固定显示参数".into()
                    }
                    70..=74 => t.switch_view((id - 70) as usize),
                    75 => t.v.zoom = 3,
                    76..=79 => {
                        let jump = t.pitch().saturating_mul(t.paint.rows as u64);
                        let last = t.bits().saturating_sub(1);
                        t.jump(match id {
                            76 => t.top.saturating_add(jump).min(last),
                            77 => t.top.saturating_sub(jump).max(t.origin),
                            78 => 0,
                            _ => last,
                        })?
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn dialogs(&mut self, ctx: &Context) -> Res<()> {
        if self.picker.state() == DialogState::Open {
            self.picker.update(ctx);
            if let Some(p) = self.picker.take_picked() {
                self.selected(p)?;
            }
        }
        if self.options || self.help {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.options = false;
                self.help = false;
            } else {
                ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Background,
                    egui::Id::new("dialog-shade"),
                ))
                .rect_filled(
                    ctx.screen_rect(),
                    0.,
                    Color::from_rgba_unmultiplied(12, 27, 49, 85),
                );
            }
        }
        if self.options {
            egui::Window::new("偏好设置")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
                .default_width(435.)
                .resizable(false)
                .open(&mut self.options)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.;
                    ui.colored_label(BLUE, "启动与会话");
                    let g = &mut self.store.prefs.global;
                    for (k, s, default) in [
                        ("recent", "记录最近打开的文件", true),
                        ("resume", "启动时继续上次文件", false),
                        ("remember", "按文件记忆视图、定位、字段和书签", true),
                        ("params", "保留查找内容和变换参数", true),
                        ("window", "记住窗口大小和面板尺寸", true),
                    ] {
                        let mut v = g.flag(k, default);
                        if ui.checkbox(&mut v, s).changed() {
                            g.set(k, v)
                        }
                    }
                    ui.separator();
                    ui.colored_label(BLUE, "显示");
                    let mut colors = g.num("colors", 0, 3) as usize;
                    ui.horizontal(|ui| {
                        ui.label("原始位图配色");
                        if combo(
                            ui,
                            "colors",
                            &mut colors,
                            &["黑底白点", "薄荷绿", "琥珀", "白底黑点"],
                            134.,
                        ) {
                            g.set("colors", colors);
                            for t in &mut self.tabs {
                                t.palette = colors;
                                t.generation += 1;
                            }
                        }
                    });
                    let mut dark = g.flag("dark", false);
                    if ui.checkbox(&mut dark, "深色分析区").changed() {
                        g.set("dark", dark);
                    }
                    rule(ui);
                    ui.weak("设置自动保存，编辑后的数据需要另存。");
                    ui.monospace(self.store.file.to_string_lossy());
                });
        }
        if self.help {
            egui::Window::new(format!("BitRaster   ·   使用指南   {VERSION}"))
                .id(egui::Id::new("help"))
                .open(&mut self.help)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
                .default_size([730., 515.])
                .max_height((ctx.screen_rect().height() - 100.).max(200.))
                .show(ctx, |ui| {
                    text_input(
                        ui,
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("搜索快捷键、配置、误码率…")
                            .desired_width(f32::INFINITY),
                    );
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for section in include_str!("../assets/guide.txt")
                            .split("# ")
                            .filter(|s| s.contains(&self.filter))
                        {
                            if let Some((title, body)) = section.split_once('\n') {
                                ui.colored_label(BLUE, RichText::new(title).size(17.));
                                ui.label(body.trim());
                                ui.add_space(14.);
                            }
                        }
                    });
                });
        }
        if let Some(mode) = self.ask {
            egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
                ui.heading(if mode == Ask::Batch {
                    "批量变换列表中所有磁盘原件？"
                } else if mode == Ask::Reset {
                    "恢复初始设置？"
                } else {
                    "丢弃未保存的修改或停止当前任务？"
                });
                if mode == Ask::Batch {
                    ui.label(format!(
                        "共 {} 个文件。每个文件最多 16 MiB，输出文件追加 .out，保留已完成的结果。",
                        self.tabs.len()
                    ));
                    ui.label(&self.tabs[self.index].doc.lab.chain);
                }
                ui.horizontal(|ui| {
                    if ui.button("取消").clicked() {
                        self.ask = None
                    }
                    if action(ui, "确定") {
                        self.ask = None;
                        match mode {
                            Ask::Batch => {
                                let paths = self.tabs.iter().map(|t| t.doc.path.clone()).collect();
                                if let Err(e) = self.tabs[self.index].start(Work::Batch(paths)) {
                                    self.status = e.to_string();
                                }
                            }
                            Ask::Close => self.close(),
                            Ask::Exit => {
                                self.exit = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                            }
                            Ask::Reset => {
                                self.store.prefs = Default::default();
                                self.sidebar = true;
                                for t in &mut self.tabs {
                                    t.v = Values::default().display();
                                    t.set_origin(0);
                                    t.form = Default::default();
                                    t.palette = 0;
                                    t.doc.lab.mode = 0
                                }
                                self.status = "已恢复默认显示，保留打开文件的字段和书签".into()
                            }
                        }
                    }
                });
            });
        }
        Ok(())
    }
    fn draw(&mut self, ctx: &Context) -> Res<()> {
        let g = &mut self.store.prefs.global;
        if g.flag("window", true) && !self.smoke {
            let (maximized, size) = ctx.input(|i| {
                (
                    i.viewport().maximized.unwrap_or(false),
                    i.viewport().inner_rect,
                )
            });
            if let Some(rect) = size.filter(|r| r.width() >= 780. && r.height() >= 500.) {
                let [w, h, _] = window_size(g);
                let (w, h) = if maximized {
                    (w, h)
                } else {
                    (rect.width(), rect.height())
                };
                g.set(
                    "size",
                    format!("{} {} {}", w.round(), h.round(), u8::from(maximized)),
                );
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit {
            if self
                .tabs
                .iter()
                .any(|t| t.doc.history.dirty() || t.job.is_some())
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ask = Some(Ask::Exit)
            } else {
                self.save_prefs()?
            }
        }
        if self.ask.is_none()
            && !self
                .tabs
                .get(self.index)
                .is_some_and(|t| t.designer.is_some())
            && self.picker.state() != DialogState::Open
        {
            for p in ctx
                .input(|i| i.raw.dropped_files.clone())
                .into_iter()
                .filter_map(|x| x.path)
            {
                self.open(&p)?
            }
            if let Some(k) = key(ctx) {
                self.command(k, ctx)?
            }
        }
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some(msg) = t.poll(ctx)? {
                if i == self.index {
                    self.status = msg
                }
            }
            if t.follow {
                ctx.request_repaint_after(Duration::from_millis(850));
                t.follow()?
            }
        }
        let mut command = None;
        let mut path = None;
        let mut pick = None;
        let mut error = None;
        self.menubar(ctx, &mut command, &mut path);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(PAPER)
                    .inner_margin(egui::Margin::symmetric(14, 0))
                    .stroke(Stroke::new(1., BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(30.);
                    let c = ui.allocate_space(vec2(7., 9.)).1.center();
                    ui.painter().circle_filled(
                        c,
                        3.3,
                        if self.tabs.iter().any(|t| t.job.is_some()) {
                            BLUE
                        } else {
                            TEAL
                        },
                    );
                    let mut status = self.status.clone();
                    if let Some(t) = self.tabs.get(self.index) {
                        if let Some(bit) = t.paint.hover {
                            status = format!(
                                "指针 {}    ·    第 {} 列",
                                t.unit().format(bit, false),
                                bit.saturating_sub(t.origin) % t.pitch() / t.v.stride
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for v in [
                                format!("{} 位", t.bits()),
                                format!("{} 位 / 行", t.v.width),
                                format!("光标  {}", t.unit().format(t.caret, false)),
                                if t.v.lsb { "LSB".into() } else { "MSB".into() },
                            ] {
                                ui.label(RichText::new(v).size(13.).color(MUTED));
                                ui.add_space(5.);
                            }
                            if t.v.mode == 0 && t.sel.is_some() && ui.available_width() > 220. {
                                let r = t.region();
                                let summary = if r.rows > 1 {
                                    format!("选区  {} × {} 位", r.width, r.rows)
                                } else {
                                    format!("选区  {} 位", r.width)
                                };
                                ui.label(RichText::new(summary).size(13.).color(BLUE));
                                ui.add_space(5.);
                            }
                            ui.allocate_ui_with_layout(
                                vec2(ui.available_width(), 26.),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&status).color(MUTED).size(13.),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(status);
                                },
                            );
                        });
                    } else {
                        ui.add(egui::Label::new(status).truncate());
                    }
                });
            });
        self.files(ctx, &mut command)?;
        if let Some(t) = self.tabs.get_mut(self.index) {
            egui::TopBottomPanel::top("view-controls")
                .frame(
                    egui::Frame::new()
                        .fill(Color::WHITE)
                        .inner_margin(egui::Margin::symmetric(14, 0)),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    let wide = ui.available_width() > 932.;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = if wide { 4. } else { 1. };
                        if wide {
                            for (i, title, icon) in [
                                (4, "HEX + 文本", Mark::Fields),
                                (2, "HEX", Mark::Hex),
                                (1, "二进制", Mark::Wave),
                                (3, "文本", Mark::Text),
                                (0, "比特位图", Mark::Grid),
                            ] {
                                if nav_tab(ui, title, icon, t.v.mode == i, true, 47.) {
                                    t.switch_view(i);
                                    ctx.request_repaint();
                                }
                            }
                        } else {
                            ui.set_min_height(44.);
                            let mut mode = t.v.mode;
                            if combo(ui, "view", &mut mode, &VIEWS, 140.) {
                                t.switch_view(mode);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 13.;
                            if ui
                                .selectable_label(t.panel != Panel::None, "分析区   F6")
                                .clicked()
                            {
                                t.toggle_panel();
                            }
                            let inv = ui.checkbox(&mut t.v.invert, "反相").changed();
                            let lsb = ui.checkbox(&mut t.v.lsb, "低位在前").changed();
                            if inv || lsb {
                                t.invalidate();
                            }
                            if !self.sidebar && glyph_button(ui, Mark::Folder, "打开文件", BLUE)
                            {
                                command = Some(1);
                            }
                        });
                    });
                    rule(ui);
                    ui.add_space(9.);
                    ui.spacing_mut().item_spacing.y = 6.;
                    if let Err(e) = t.tools(ui, &mut self.focus, &mut pick) {
                        error = Some(e);
                    }
                    ui.add_space(3.);
                });
            if t.panel != Panel::None {
                let panel = egui::TopBottomPanel::bottom("analysis")
                    .resizable(true)
                    .default_height(self.store.prefs.global.num("height", 333, 8192) as f32)
                    .min_height(132.)
                    .max_height((ctx.available_rect().height() - 151.).max(132.))
                    .frame(
                        egui::Frame::new()
                            .fill(Color::WHITE)
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 16,
                                top: 0,
                                bottom: 9,
                            }),
                    )
                    .show(ctx, |ui| {
                        if self.store.prefs.global.flag("dark", false) {
                            ui.visuals_mut().clone_from(&egui::Visuals::dark());
                            ui.painter().rect_filled(
                                ui.max_rect().expand2(vec2(16., 9.)),
                                0.,
                                ui.visuals().panel_fill,
                            );
                        }
                        let height = ui.available_height();
                        egui::ScrollArea::vertical()
                            .id_salt("inspector-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_max_height(height);
                                if let Err(e) = t.panel(ui, &mut pick, &mut self.focus) {
                                    error = Some(e);
                                }
                            });
                    });
                self.store
                    .prefs
                    .global
                    .set("height", panel.response.rect.height().round());
            }
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color::WHITE)
                        .inner_margin(egui::Margin::symmetric(12, 4)),
                )
                .show(ctx, |ui| {
                    if let Err(e) = t.canvases(ui) {
                        error = Some(e)
                    }
                    if let Some(id) = t.paint.command.take() {
                        command = Some(id);
                    }
                });
        } else {
            egui::CentralPanel::default().show(ctx, |ui| self.welcome(ui, &mut command, &mut path));
        }
        if self.picker.state() != DialogState::Open && self.ask.is_none() {
            if let Some(t) = self.tabs.get_mut(self.index) {
                t.draw_designer(ctx, &mut pick);
            }
        }
        if let Some(id) = command {
            self.command(id, ctx)?;
        }
        if let Some(p) = path {
            self.open(&p)?;
        }
        if let Some(p) = pick {
            self.browse(p)
        }
        if let Some(e) = error {
            self.status = e.to_string()
        }
        self.dialogs(ctx)?;
        if !self.smoke {
            if ctx.input(|i| !i.events.is_empty() || i.pointer.any_down()) {
                self.last_input = Instant::now();
            }
            let idle = Duration::from_millis(300).saturating_sub(self.last_input.elapsed());
            let due = Duration::from_secs(3).saturating_sub(self.last_save.elapsed());
            let wait = due.max(idle);
            if wait.is_zero() {
                // A sync to disk must not interrupt a continuous drag or wheel gesture.
                self.last_save = Instant::now();
                ctx.request_repaint_after(Duration::from_secs(3));
                self.save_prefs()?;
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        Ok(())
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Err(e) = self.draw(ctx) {
            if self.smoke {
                panic!("{e}")
            }
            self.status = e.to_string()
        }
        if self.smoke {
            self.ticks += 1;
            let t = &mut self.tabs[0];
            match self.ticks {
                2 => {
                    assert!(t.paint.image.is_some());
                    assert_eq!(t.doc.lab.fields.len(), 7);
                    t.v.mode = 4;
                }
                3 => {
                    assert!(!t.paint.lines.is_empty());
                    t.v.mode = 0;
                }
                4 => {
                    assert!(t.paint.texture.is_some());
                    assert!(t.paint.loads >= 3);
                    self.status = t.paint.loads.to_string();
                }
                5 => {
                    assert_eq!(
                        t.paint.loads.to_string(),
                        self.status,
                        "unexpected viewport reload"
                    );
                    self.open(&sample().with_file_name("payload.bin")).unwrap();
                    let preview = &mut self.tabs[self.index];
                    preview.v.mode = 0;
                    preview.form.protocol = Some(Arc::new(
                        protocol::Template::parse(
                            &textfile(&sample().with_file_name("payload.toml")).unwrap(),
                        )
                        .unwrap(),
                    ));
                    preview.open_designer(true, false);
                }
                7 => {
                    let preview = &mut self.tabs[self.index];
                    preview.designer = None;
                    preview.form.action = 12;
                    preview.run_protocol().unwrap();
                }
                8.. if self.tabs[self.index].job.is_none() => {
                    let preview = &self.tabs[self.index];
                    assert!(
                        matches!(preview.report.as_ref(),Output::Measured(r) if r.all.n==237568 && r.all.errors==65 && r.fer.errors==5)
                    );
                    assert!(preview.paint.texture.is_some());
                    println!("BitRaster UI smoke passed");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            ctx.request_repaint();
        }
    }
    #[cfg(not(windows))]
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.save_prefs();
    }
    #[cfg(windows)]
    fn on_exit(&mut self) {
        let _ = self.save_prefs();
    }
}
