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
    ("帮助", &[(60, "使用指南   F1"), (2, "打开遥测示例")]),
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
            50 => self.options = true,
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
            60 => self.help = true,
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
                    16 => {
                        t.doc.lab.base = t.top;
                        t.doc.lab.mode = 3;
                        t.v.mode = 0;
                        t.generation += 1
                    }
                    19 => {
                        t.panel = if t.panel == Panel::None {
                            Panel::Results
                        } else {
                            Panel::None
                        }
                    }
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
                    70..=74 => {
                        t.v.mode = (id - 70) as usize;
                        if id != 70 && t.v.stride != 1 {
                            t.v.stride = 1;
                            t.invalidate()
                        }
                    }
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
        if self.options {
            egui::Window::new("偏好设置")
                .collapsible(false)
                .resizable(false)
                .open(&mut self.options)
                .show(ctx, |ui| {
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
                    ui.label("设置自动保存，编辑后的数据需要另存。");
                    ui.monospace(self.store.file.to_string_lossy());
                });
        }
        if self.help {
            egui::Window::new(format!("BitRaster   ·   使用指南   {VERSION}"))
                .id(egui::Id::new("help"))
                .open(&mut self.help)
                .default_size([640., 460.])
                .show(ctx, |ui| {
                    ui.add(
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
                                ui.heading(title);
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
        if self.ask.is_none() && self.picker.state() != DialogState::Open {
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
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.label(RichText::new("BitRaster").strong().size(18.).color(BLUE));
                ui.separator();
                for &(name, items) in MENUS {
                    ui.menu_button(name, |ui| {
                        for &(id, text) in items {
                            let label = if cfg!(target_os = "macos") {
                                std::borrow::Cow::Owned(text.replace("Ctrl+", "Cmd+"))
                            } else {
                                std::borrow::Cow::Borrowed(text)
                            };
                            if ui.button(label.as_ref()).clicked() {
                                command = Some(id);
                                ui.close_menu()
                            }
                        }
                        if name == "文件" {
                            ui.menu_button("最近打开", |ui| {
                                for p in &self.store.prefs.recent {
                                    if ui.button(p).clicked() {
                                        path = Some(PathBuf::from(p));
                                        ui.close_menu()
                                    }
                                }
                            });
                        }
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if action(ui, "打开文件…") {
                    command = Some(1)
                }
                if let Some(t) = self.tabs.get_mut(self.index) {
                    let old = t.v.mode;
                    combo(ui, "view", &mut t.v.mode, &VIEWS, 146.);
                    if old != t.v.mode && t.v.mode != 0 && t.v.stride != 1 {
                        t.v.stride = 1;
                        t.invalidate();
                    }
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .selectable_label(t.panel != Panel::None, "分析区  F6")
                            .clicked()
                        {
                            command = Some(19);
                        }
                        ui.checkbox(&mut t.v.invert, "反相");
                        ui.checkbox(&mut t.v.lsb, "低位在前");
                        let path = t.doc.path.to_string_lossy();
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 26.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(path.as_ref()).color(MUTED))
                                        .truncate(),
                                )
                                .on_hover_text(path.as_ref());
                            },
                        );
                    });
                } else if ui.button("打开示例").clicked() {
                    command = Some(2)
                }
            });
            if let Some(t) = self.tabs.get_mut(self.index) {
                ui.separator();
                if let Err(e) = t.tools(ui, &mut self.focus, &mut pick) {
                    error = Some(e)
                }
            }
            ui.add_space(3.);
        });
        if let Some(id) = command {
            self.command(id, ctx)?
        }
        if let Some(p) = path.take() {
            self.open(&p)?
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(t) = self.tabs.get(self.index) {
                    ui.colored_label(
                        TEAL,
                        format!(
                            "{} 位    ·   第 {} 位    ·   {} 列",
                            t.bits(),
                            t.caret,
                            t.v.width
                        ),
                    );
                    ui.separator();
                }
                if let Some(t) = self.tabs.get(self.index) {
                    if let Some(bit) = t.paint.hover {
                        ui.label(format!(
                            "指针 {}   ·   第 {} 列",
                            t.unit().format(bit, false),
                            bit.saturating_sub(t.origin) % t.pitch() / t.v.stride
                        ));
                        return;
                    }
                }
                ui.add(egui::Label::new(&self.status).truncate())
                    .on_hover_text(&self.status);
            });
        });
        if self.sidebar && !self.tabs.is_empty() {
            let panel = egui::SidePanel::left("files")
                .resizable(true)
                .default_width(self.store.prefs.global.num("sidebar_width", 176, 340) as f32)
                .width_range(112.0..=340.0)
                .frame(egui::Frame::new().fill(PAPER).inner_margin(9))
                .show(ctx, |ui| {
                    ui.colored_label(MUTED, format!("打开文件    {}", self.tabs.len()));
                    ui.add_space(6.);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, t) in self.tabs.iter().enumerate() {
                            if ui
                                .add_sized(
                                    [ui.available_width(), 33.],
                                    egui::Button::new(t.name())
                                        .selected(self.index == i)
                                        .truncate(),
                                )
                                .on_hover_text(t.doc.path.to_string_lossy())
                                .clicked()
                            {
                                self.index = i;
                                self.status = t.doc.path.display().to_string()
                            }
                        }
                    });
                });
            self.store
                .prefs
                .global
                .set("sidebar_width", panel.response.rect.width().round());
        }
        if let Some(t) = self.tabs.get_mut(self.index) {
            if t.panel != Panel::None {
                let panel = egui::TopBottomPanel::bottom("analysis")
                    .resizable(true)
                    .min_height(128.)
                    .max_height((ctx.screen_rect().height() - 220.).max(135.))
                    .default_height(self.store.prefs.global.num("height", 305, 8192) as f32)
                    .show(ctx, |ui| {
                        if self.store.prefs.global.flag("dark", false) {
                            ui.visuals_mut().clone_from(&egui::Visuals::dark());
                            ui.painter()
                                .rect_filled(ui.max_rect(), 0., ui.visuals().panel_fill);
                        }
                        if let Err(e) = t.panel(ui, &mut pick, &mut self.focus) {
                            error = Some(e)
                        }
                    });
                self.store
                    .prefs
                    .global
                    .set("height", panel.response.rect.height().round());
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color::WHITE).inner_margin(6))
                .show(ctx, |ui| {
                    if let Err(e) = t.canvases(ui) {
                        error = Some(e)
                    }
                });
        } else {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(ui.available_height() * 0.28);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("BitRaster").size(35.).strong().color(INK));
                    ui.label("将采集文件拖放到窗口，或从 128 位遥测示例开始。");
                    ui.add_space(16.);
                    if action(ui, "打开遥测示例") {
                        if let Err(e) = self.open(&sample()) {
                            error = Some(e)
                        }
                    }
                    if ui.link("查看使用指南   F1").clicked() {
                        self.help = true
                    }
                    for s in self.store.prefs.recent.iter().take(4) {
                        if ui.link(s).clicked() {
                            path = Some(s.into())
                        }
                    }
                });
            });
            if let Some(p) = path {
                self.open(&p)?
            }
        }
        if let Some(p) = pick {
            self.browse(p)
        }
        if let Some(e) = error {
            self.status = e.to_string()
        }
        self.dialogs(ctx)?;
        if self.last_save.elapsed().as_secs() > 2 {
            self.save_prefs()?;
        }
        if !self.smoke {
            ctx.request_repaint_after(Duration::from_secs(3))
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
