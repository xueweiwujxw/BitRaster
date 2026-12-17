fn combo(ui: &mut Ui, key: &str, i: &mut usize, items: &[&str], width: f32) -> bool {
    egui::ComboBox::from_id_salt(key)
        .width(width)
        .height((ui.ctx().screen_rect().height() * 0.60).min(425.))
        .show_index(ui, i, items.len(), |j| items[j])
        .changed()
}
fn action(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color::WHITE))
            .fill(BLUE)
            .min_size(vec2(60., 26.)),
    )
    .clicked()
}
fn number(ui: &mut Ui, title: &str, n: &mut u64, min: u64, max: u64) {
    ui.label(title);
    ui.add(egui::DragValue::new(n).range(min..=max));
}
fn chart(ui: &mut Ui, points: &[f64], label: &str, step: usize) -> Option<usize> {
    plot_series(ui, points, label, step, None)
}
fn plot_series(
    ui: &mut Ui,
    points: &[f64],
    label: &str,
    step: usize,
    quality: Option<&signal::Quality>,
) -> Option<usize> {
    let (lo, hi) = points
        .iter()
        .filter(|x| x.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    if !lo.is_finite() {
        ui.weak("没有可绘制的数值");
        return None;
    }
    let w = ui.available_width().max(1.);
    let (r, res) = ui.allocate_exact_size(
        vec2(w, ui.available_height().clamp(92., 229.)),
        Sense::click(),
    );
    if w < 100. {
        return None;
    }
    let p = ui.painter_at(r);
    let blue = accent(ui);
    let gray = secondary(ui);
    p.text(
        r.min + vec2(4., 2.),
        egui::Align2::LEFT_TOP,
        label,
        bold(15.),
        ui.visuals().text_color(),
    );
    if w > 330. {
        p.text(
            r.right_top() - vec2(6., -2.),
            egui::Align2::RIGHT_TOP,
            if quality.is_some() {
                format!("最小  {lo:.3e}      最大  {hi:.3e}")
            } else {
                format!("最小  {lo:.4}      最大  {hi:.4}")
            },
            FontId::proportional(13.),
            gray,
        );
    }
    let plot = Rect::from_min_max(r.min + vec2(12., 33.), r.max - vec2(15., 22.));
    let n = points.len().saturating_sub(1).max(1) as f32;
    let x = |i: usize| plot.left() + plot.width() * i as f32 / n;
    let y = |v: f64| {
        if hi == lo {
            plot.center().y
        } else {
            plot.bottom() - plot.height() * ((v - lo) / (hi - lo)) as f32
        }
    };
    for i in 0..=4 {
        p.hline(
            plot.x_range(),
            plot.top() + plot.height() * i as f32 / 4.,
            Stroke::new(1., edge(ui)),
        );
    }
    let position = |idx: usize| quality.map_or((idx * step) as u64, |q| q.segment_start(idx));
    let ticks = (plot.width() / 84.).clamp(1., 6.) as usize;
    for i in 0..=ticks.min(points.len() - 1) {
        let idx = i * (points.len() - 1) / ticks.min(points.len() - 1).max(1);
        p.text(
            pos2(x(idx), plot.bottom() + 5.),
            egui::Align2::CENTER_TOP,
            position(idx).to_string(),
            FontId::monospace(11.),
            gray,
        );
    }
    let mut mesh = egui::Mesh::default();
    let mut lines = Vec::new();
    let mut prev = None;
    for (i, &v) in points.iter().enumerate() {
        if !v.is_finite() {
            prev = None;
            continue;
        }
        let pt = pos2(x(i), y(v));
        let id = mesh.vertices.len() as u32;
        mesh.colored_vertex(pt, blue.gamma_multiply(0.19));
        mesh.colored_vertex(pos2(pt.x, plot.bottom()), blue.gamma_multiply(0.015));
        if let Some(a) = prev {
            mesh.add_triangle(id - 2, id - 1, id);
            mesh.add_triangle(id, id - 1, id + 1);
            lines.push(egui::Shape::line_segment([a, pt], Stroke::new(1.8, blue)));
        } else {
            p.circle_filled(pt, 2.5, blue);
        }
        prev = Some(pt);
    }
    p.add(mesh);
    p.extend(lines);
    if let Some(pt) = res.hover_pos().filter(|v| plot.contains(*v)) {
        let i = (((pt.x - plot.left()) / plot.width() * n).round() as usize).min(points.len() - 1);
        p.vline(x(i), plot.y_range(), Stroke::new(1., blue));
        if points[i].is_finite() {
            p.circle_filled(pos2(x(i), y(points[i])), 4., blue);
        }
        if res.clicked() {
            return Some(i);
        }
        res.on_hover_text(if let Some(q) = quality {
            let b = &q.series[i];
            format!(
                "位 {} 至 {}    ·    {} / {}    ·    {:.5e}",
                position(i),
                position(i) + b.n - 1,
                b.errors,
                b.n,
                b.rate()
            )
        } else {
            format!("{}   ·   {}", position(i), points[i])
        });
    }
    None
}
fn data_row(
    ui: &mut Ui,
    cells: &[(&str, f32)],
    index: Option<usize>,
    selected: bool,
    swatch: Option<Color>,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(
        vec2(ui.available_width().max(1.), 25.),
        if index.is_none() {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    let p = ui.painter_at(r);
    let fg = if selected {
        accent(ui)
    } else if index.is_none() {
        secondary(ui)
    } else {
        ui.visuals().text_color()
    };
    if selected || resp.hovered() && index.is_some() {
        p.rect_filled(
            r,
            4.,
            accent(ui).gamma_multiply(if selected { 0.12 } else { 0.055 }),
        );
    } else if index.is_none() || index.is_some_and(|i| i % 2 == 1) {
        p.rect_filled(
            r,
            3.,
            secondary(ui).gamma_multiply(if index.is_none() { 0.10 } else { 0.045 }),
        );
    }
    if let Some(col) = swatch {
        p.rect_filled(
            Rect::from_center_size(pos2(r.left() + 11., r.center().y), vec2(8., 12.)),
            2.,
            col,
        );
    }
    for (k, &(s, pos)) in cells.iter().enumerate() {
        let left = r.left() + r.width() * pos + if k == 0 && swatch.is_some() { 23. } else { 8. };
        let end = r.left() + cells.get(k + 1).map_or(1., |c| c.1) * r.width() - 3.;
        if end > left {
            let cell = p.with_clip_rect(Rect::from_x_y_ranges(left..=end, r.y_range()));
            cell.text(
                pos2(left, r.center().y),
                egui::Align2::LEFT_CENTER,
                s,
                FontId::proportional(13.),
                fg,
            );
        }
    }
    if index.is_some() {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(cells.iter().map(|s| s.0).collect::<Vec<_>>().join("    "))
    } else {
        resp
    }
}
impl Tab {
    fn tools(
        &mut self,
        ui: &mut Ui,
        focus: &mut Option<&'static str>,
        pick: &mut Option<Pick>,
    ) -> Res<()> {
        let before = self.v;
        let mut result = Ok(());
        let wide = ui.available_width() >= 1060.;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 7.;
            ui.label(RichText::new("偏移").color(MUTED));
            let test = text_input(
                ui,
                egui::TextEdit::singleline(&mut self.offset)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(if wide { 86. } else { 68. })
                    .margin(egui::Margin::symmetric(8, 6)),
            );
            if *focus == Some("offset") {
                test.request_focus();
                *focus = None;
            }
            if combo(
                ui,
                "unit",
                &mut self.v.unit,
                &["HEX 字节.位", "DEC 字节.位", "DEC 位"],
                116.,
            ) {
                self.fmt_offset();
            }
            if glyph_button(ui, Mark::Arrow, "定位   Ctrl+G", BLUE)
                || test.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                result = self
                    .unit()
                    .parse(&self.offset)
                    .ok_or_else(|| err("偏移格式错误"))
                    .and_then(|n| self.jump(n));
            }
            ui.separator();
            ui.label(RichText::new("行宽").color(MUTED));
            let max = view::max_frame_columns(self.v.stride);
            if ui.button("−").clicked() {
                self.v.width = self.v.width.saturating_sub(1).max(1);
            }
            ui.add(
                egui::DragValue::new(&mut self.v.width)
                    .range(1..=max)
                    .suffix(" 位"),
            )
            .on_hover_text("单击输入，或左右拖动调整行宽");
            if ui.button("+").clicked() {
                self.v.width = (self.v.width + 1).min(max);
            }
            if self.v.mode == 0 {
                if wide {
                    ui.separator();
                } else {
                    ui.end_row();
                }
                combo(
                    ui,
                    "zoom",
                    &mut self.v.zoom,
                    &[
                        "1 px/bit",
                        "2 px/bit",
                        "3 px/bit",
                        "4 px/bit",
                        "6 px/bit",
                        "8 px/bit",
                        "12 px/bit",
                        "16 px/bit",
                        "24 px/bit",
                    ],
                    103.,
                );
                if combo(
                    ui,
                    "layer",
                    &mut self.doc.lab.mode,
                    &["原始位图", "前帧差分", "参考差分", "基准帧差分", "字段着色"],
                    116.,
                ) && self.doc.lab.mode == 2
                    && self.reference.is_none()
                {
                    *pick = Some(Pick::Peer);
                    self.doc.lab.mode = 0;
                }
                ui.checkbox(&mut self.v.grid, "网格");
                number(
                    ui,
                    "步进",
                    &mut self.v.stride,
                    1,
                    i64::MAX as u64 / self.v.width as u64,
                );
                if glyph_button(ui, Mark::Download, "导出可见位图为 BMP", MUTED) {
                    *pick = Some(Pick::Bitmap);
                }
                ui.menu_button("•••", |ui| {
                    if ui.button("设为行首   Ctrl+B").clicked() {
                        self.set_origin(self.caret);
                        ui.close_menu();
                    }
                    if ui.button("复制位串   Ctrl+C").clicked() {
                        result = self.copy(ui.ctx());
                        ui.close_menu();
                    }
                });
            }
            if let Some(index) = &self.doc.frames {
                ui.label(format!("帧号 / {}", index.frame_count().saturating_sub(1)));
                text_input(
                    ui,
                    egui::TextEdit::singleline(&mut self.frame).desired_width(55.),
                );
                if ui.button("转到帧").clicked() {
                    result = self
                        .frame
                        .parse::<u32>()
                        .map_err(err)
                        .and_then(|i| self.doc.select_frame(i))
                        .map(|f| {
                            self.v.width = f.bit_len as usize;
                            self.v.stride = 1;
                            self.v.mode = 0;
                            self.set_origin(f.payload_offset() * 8);
                        });
                }
            }
        });
        if before.width != self.v.width
            || before.stride != self.v.stride
            || before.lsb != self.v.lsb
            || before.invert != self.v.invert
        {
            self.top =
                self.origin + (self.top.saturating_sub(self.origin) / self.pitch()) * self.pitch();
            self.col = 0;
            self.sel = None;
            self.invalidate();
        }
        result
    }
    fn copy(&mut self, ctx: &Context) -> Res<()> {
        ctx.copy_text(self.selection_text()?);
        Ok(())
    }
    fn selection_text(&mut self) -> Res<String> {
        let s = self.sel.unwrap_or(Selection {
            first: self.caret,
            last: self.caret,
            rect: false,
        });
        let bits = self.bits();
        let sc = self.scope();
        grid::selection_text(
            &mut self.doc.raw,
            0,
            bits,
            sc.fmt,
            s,
            sc.pitch,
            self.origin % sc.pitch,
            self.v.stride,
        )
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        pick: &mut Option<Pick>,
        focus: &mut Option<&'static str>,
    ) -> Res<()> {
        let mut result = Ok(());
        let wide = ui.available_width() > 880.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if wide { 4. } else { 1. };
            for (p, name, icon) in [
                (Panel::Results, "查找与分析", Mark::Find),
                (Panel::Fields, "字段", Mark::Fields),
                (Panel::Stats, "列统计", Mark::Bars),
                (Panel::Edit, "编辑", Mark::Pencil),
                (Panel::Transform, "变换", Mark::Wave),
                (Panel::Extract, "提取", Mark::Download),
                (Panel::Marks, "书签", Mark::Tag),
            ] {
                if nav_tab(ui, name, icon, self.panel == p, wide, 43.) {
                    self.panel = p;
                    if p == Panel::Stats
                        && self.job.is_none()
                        && !matches!(self.report.as_ref(), Output::Profile(_))
                    {
                        self.form.action = 8;
                        result = self.start(Work::Analyze);
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if glyph_button(ui, Mark::Close, "收起分析区   F6", secondary(ui)) {
                    self.panel = Panel::None;
                }
                if let Some(job) = &self.job {
                    if ui.button("取消任务").clicked() {
                        job.stop.store(true, Ordering::Relaxed);
                    }
                    ui.spinner();
                }
            });
        });
        ui.add_space(-7.);
        rule(ui);
        ui.add_space(2.);
        let sc = self.scope();
        let cursor = self.caret;
        let n = self.bits();
        let r = self.region();
        match self.panel {
            Panel::None => {}
            Panel::Results => {
                ui.horizontal_wrapped(|ui| {
                    let f = &mut self.form;
                    combo(ui, "analysis", &mut f.action, &ACTIONS, 128.);
                    if matches!(f.action, 0 | 2 | 5) {
                        if f.action != 5 {
                            combo(ui, "encoding", &mut f.kind, &["HEX", "位串", "UTF-8"], 82.);
                        }
                        let w = text_input(
                            ui,
                            egui::TextEdit::singleline(&mut f.word)
                                .desired_width(148.)
                                .hint_text("同步字，? 通配"),
                        );
                        if *focus == Some("find") {
                            w.request_focus();
                            *focus = None
                        }
                        if f.action != 2 {
                            number(ui, "容错", &mut f.tol, 0, 65536)
                        }
                        if f.action == 0 {
                            ui.checkbox(&mut f.aligned, "按字节");
                        }
                    }
                    if f.action == 3 {
                        if ui.button("选择参考…").clicked() {
                            *pick = Some(Pick::Ref)
                        }
                        ui.label(
                            f.reference
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy(),
                        );
                        number(ui, "TX 位", &mut f.tx, 0, u64::MAX);
                    }
                    if matches!(f.action, 3 | 5) {
                        number(ui, "对齐窗口", &mut f.radius, 0, 65536)
                    }
                    if f.action == 4 {
                        egui::ComboBox::from_id_salt("prbs")
                            .selected_text(if f.degree == 0 {
                                "自动识别".into()
                            } else {
                                format!("PRBS{}", f.degree)
                            })
                            .show_ui(ui, |ui| {
                                for d in [0, 7, 9, 15, 23, 31] {
                                    ui.selectable_value(
                                        &mut f.degree,
                                        d,
                                        if d == 0 {
                                            "自动识别".into()
                                        } else {
                                            format!("PRBS{d}")
                                        },
                                    );
                                }
                            });
                    }
                    if matches!(f.action, 3 | 4) {
                        number(ui, "位数（0 到末尾）", &mut f.limit, 0, u64::MAX)
                    }
                    if matches!(f.action, 1 | 10) {
                        number(ui, "最短", &mut f.low, 8, 16_777_216);
                        number(ui, "最长", &mut f.high, 8, 16_777_216);
                    }
                    if f.action == 10 {
                        number(ui, "行数", &mut f.rows, 3, u64::MAX);
                        number(ui, "同步列", &mut f.stable, 1, u64::MAX)
                    }
                    let advanced = matches!(f.action, 2..=4 | 11 | 12)
                        && ui
                            .button(if f.action == 11 {
                                "协议模板…"
                            } else {
                                "自定义比较…"
                            })
                            .clicked();
                    let start = if f.action >= 11 {
                        f.protocol.as_ref().map_or(sc.at, |t| t.rx.at)
                    } else {
                        sc.at
                    };
                    ui.colored_label(secondary(ui), format!("起点 {} bit", start));
                    if advanced {
                        self.open_designer(self.form.action != 11, false);
                    }
                    self.discard_stale_analysis();
                    if primary(ui, Mark::Play, "运行", 79., 28.) {
                        if self.form.action >= 11 {
                            result = self.run_protocol()
                        } else {
                            result = self.start(Work::Analyze)
                        }
                    }
                    if ui
                        .add_enabled(
                            matches!(
                                self.report.as_ref(),
                                Output::Report(_)
                                    | Output::Audit(..)
                                    | Output::Quality(_)
                                    | Output::Profile(_)
                                    | Output::Decoded(_)
                                    | Output::Measured(_)
                            ),
                            egui::Button::new("导出 CSV"),
                        )
                        .clicked()
                    {
                        *pick = Some(Pick::Export);
                    }
                });
                self.results(ui, pick)?;
            }
            Panel::Fields => {
                let active = self.doc.lab.active;
                let mut jump = None;
                let mut remove = None;
                if !self.form.field.is_empty() || self.form.editing {
                    let mut parts: Vec<_> = self.form.field.split('|').map(String::from).collect();
                    parts.resize(9, String::new());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(if self.form.editing {
                            "编辑字段"
                        } else {
                            "新建字段"
                        });
                        ui.weak(format!(
                            "每帧 {} 位     支持 U、I、HEX、BIN、F、Qn 和 CRC16",
                            sc.pitch
                        ));
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (i, label) in [
                            "名称",
                            "起始位",
                            "位宽",
                            "类型",
                            "位序",
                            "倍率",
                            "偏置",
                            "单位",
                            "枚举",
                        ]
                        .iter()
                        .enumerate()
                        {
                            let w = [112., 70., 57., 70., 60., 70., 67., 68., 160.][i];
                            ui.allocate_ui_with_layout(
                                vec2(w + 12., 60.),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.colored_label(secondary(ui), *label);
                                    text_input(
                                        ui,
                                        egui::TextEdit::singleline(&mut parts[i])
                                            .desired_width(w)
                                            .hint_text(if i == 8 {
                                                "0=正常,1=异常"
                                            } else {
                                                ""
                                            }),
                                    );
                                },
                            );
                        }
                    });
                    self.form.field = parts.join("|");
                    ui.horizontal(|ui| {
                        if action(ui, "保存字段") {
                            result = Field::parse(&self.form.field, sc.pitch).map(|f| {
                                let s = &mut self.doc.lab;
                                if self.form.editing && s.active < s.fields.len() {
                                    s.fields[s.active] = f;
                                } else {
                                    s.fields.push(f);
                                    s.active = s.fields.len() - 1;
                                }
                                self.form.editing = false;
                                self.form.field.clear();
                                s.mode = 4;
                                self.generation += 1;
                            });
                        }
                        if ui.button("取消").clicked() {
                            self.form.field.clear();
                            self.form.editing = false;
                        }
                    });
                    return result;
                }
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, Mark::Plus, "定义字段", 110., 28.) {
                        self.new_field();
                    }
                    let sel = self.doc.lab.fields.get(active);
                    if ui
                        .add_enabled(sel.is_some(), egui::Button::new("编辑"))
                        .clicked()
                    {
                        self.form.editing = true;
                        self.form.field = sel.unwrap().line();
                    }
                    if ui
                        .add_enabled(sel.is_some(), egui::Button::new("移除"))
                        .clicked()
                    {
                        remove = Some(active);
                    }
                    if ui.button("协议模板…").clicked() {
                        self.open_designer(false, false);
                    }
                    if ui.button("导入模板").clicked() {
                        *pick = Some(Pick::Template)
                    }
                    if ui.button("保存模板").clicked() {
                        *pick = Some(Pick::Fields)
                    }
                    if ui.button("导出 CSV").clicked() {
                        *pick = Some(Pick::Columns)
                    }
                    if ui.button("检查计数器").clicked() {
                        self.form.action = 7;
                        result = self.start(Work::Analyze)
                    }
                });
                if self.doc.lab.fields.is_empty() {
                    ui.add_space(10.);
                    ui.strong("在位图中框选一个字段，按 F4 定义");
                    ui.weak("已有 .brfields 模板也可以直接导入。");
                    return result;
                }
                ui.columns(2, |c| {
                    c[0].spacing_mut().item_spacing.y = 1.;
                    data_row(
                        &mut c[0],
                        &[
                            ("字段", 0.),
                            ("起点", 0.26),
                            ("位宽", 0.41),
                            ("类型", 0.55),
                            ("首行读数", 0.69),
                        ],
                        None,
                        false,
                        None,
                    );
                    let field_key = (self.generation, self.top);
                    if self.paint.field_key != Some(field_key) {
                        self.paint.field_key = Some(field_key);
                        self.paint.field_values.clear();
                    }
                    egui::ScrollArea::vertical().id_salt("fieldlist").show_rows(
                        &mut c[0],
                        25.,
                        self.doc.lab.fields.len(),
                        |ui, range| {
                            for i in range {
                                let f = &self.doc.lab.fields[i];
                                let val = self.paint.field_values.entry(i).or_insert_with(|| {
                                    f.read(&mut self.doc.raw, sc, self.top)
                                        .map(|x| x.1)
                                        .unwrap_or_else(|_| "—".into())
                                });
                                let res = data_row(
                                    ui,
                                    &[
                                        (&f.name, 0.),
                                        (&f.start.to_string(), 0.26),
                                        (&f.width.to_string(), 0.41),
                                        (&f.typ, 0.55),
                                        (val.as_str(), 0.69),
                                    ],
                                    Some(i),
                                    active == i,
                                    Some(PAIRS[i % 6].1),
                                );
                                let mut view = res.clicked();
                                let mut edit = res.double_clicked();
                                context_actions(&res, |ui| {
                                    if item(ui, "查看字段曲线", "", true) {
                                        view = true;
                                    }
                                    if item(ui, "复制首行读数", "", val != "—") {
                                        ui.ctx().copy_text(val.clone());
                                    }
                                    if item(ui, "复制字段定义", "", true) {
                                        ui.ctx().copy_text(f.line());
                                    }
                                    ui.separator();
                                    if item(ui, "编辑字段…", "", true) {
                                        edit = true;
                                    }
                                    if item(ui, "移除字段", "", true) {
                                        remove = Some(i);
                                    }
                                });
                                if view || edit {
                                    self.doc.lab.active = i;
                                    self.doc.lab.mode = 4;
                                }
                                if edit {
                                    self.form.editing = true;
                                    self.form.field = f.line();
                                }
                            }
                        },
                    );
                    if let Some(f) = self.doc.lab.fields.get(active) {
                        let cnt = n.saturating_sub(self.top) / sc.pitch;
                        let trace = (self.generation, self.top, active, n);
                        if self.paint.trace_key != Some(trace) {
                            let old = self.paint.trace_key.and_then(|(g, at, i, len)| {
                                (g == self.generation
                                    && i == active
                                    && len == n
                                    && at % sc.pitch == self.top % sc.pitch)
                                    .then_some(at)
                            });
                            let cached = &self.paint.trace;
                            self.paint.trace = (0..cnt.min(256))
                                .map(|i| {
                                    let at = self.top + i * sc.pitch;
                                    if let Some(value) = old
                                        .and_then(|base| at.checked_sub(base))
                                        .and_then(|d| cached.get((d / sc.pitch) as usize))
                                    {
                                        return *value;
                                    }
                                    f.read(&mut self.doc.raw, sc, at)
                                        .map(|v| v.0)
                                        .unwrap_or(f64::NAN)
                                })
                                .collect();
                            self.paint.trace_key = Some(trace);
                        }
                        if let Some(i) = chart(
                            &mut c[1],
                            &self.paint.trace,
                            &format!("{}    /    {} 帧", f.name, self.paint.trace.len()),
                            1,
                        ) {
                            jump = Some(self.top + sc.pitch * i as u64 + f.start)
                        }
                    }
                });
                if let Some(i) = remove {
                    let s = &mut self.doc.lab;
                    s.fields.remove(i);
                    if i < s.active {
                        s.active -= 1;
                    }
                    s.active = s.active.min(s.fields.len().saturating_sub(1));
                    self.generation += 1;
                }
                if let Some(pos) = jump {
                    self.jump(pos)?
                }
            }
            Panel::Stats => {
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, Mark::Bars, "重新统计", 112., 28.) {
                        self.form.action = 8;
                        result = self.start(Work::Analyze)
                    }
                    if ui.button("测量选区").clicked() {
                        self.form.action = 9;
                        result = self.start(Work::Analyze)
                    }
                    ui.weak("点击曲线定位到对应列。");
                });
                if matches!(self.report.as_ref(), Output::Profile(_)) {
                    self.results(ui, pick)?;
                }
            }
            Panel::Edit => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("编辑数据");
                    ui.weak(format!("起始位 {}     选区长度 {} 位", r.start, r.width));
                });
                ui.horizontal_wrapped(|ui| {
                    combo(
                        ui,
                        "operation",
                        &mut self.form.op,
                        &["覆盖", "插入", "删除"],
                        80.,
                    );
                    if self.form.op == 2 {
                        number(ui, "删除位数", &mut self.form.remove, 1, n.max(1))
                    } else {
                        text_input(
                            ui,
                            egui::TextEdit::singleline(&mut self.form.edit)
                                .hint_text("十六进制整字节或 0b 位串")
                                .font(egui::TextStyle::Monospace)
                                .desired_width(302.),
                        );
                    }
                    if action(ui, "应用") {
                        result = (|| {
                            let word = self.form.edit.trim();
                            let insert = if self.form.op == 2 {
                                None
                            } else {
                                Some(studio::literal(word, !word.starts_with("0b"))?)
                            };
                            let remove = match self.form.op {
                                0 => insert.as_ref().unwrap().bit_len() as u64,
                                1 => 0,
                                _ => self.form.remove,
                            };
                            self.edit(r.start, remove, insert)
                        })();
                    }
                    if ui.button("撤销").clicked() {
                        result = self.history(false)
                    }
                    if ui.button("重做").clicked() {
                        result = self.history(true)
                    }
                    if ui.button("另存为").clicked() {
                        *pick = Some(Pick::Save)
                    }
                });
                ui.add_space(6.);
                rule(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.strong("当前位置");
                    ui.weak("高位在前，最多显示 16 字节");
                });
                let size = n.saturating_sub(r.start).min(128) as usize;
                if size > 0 {
                    let raw =
                        self.doc
                            .raw
                            .read_bits(r.start, size, view::bit_format(false, false))?;
                    ui.horizontal_wrapped(|ui| {
                        for (i, b) in raw.iter().enumerate() {
                            let active = i * 8 < r.width as usize;
                            let text = if (i + 1) * 8 <= size {
                                format!("{b:02X}")
                            } else {
                                format!("{:08b}", b)[..size % 8].to_owned()
                            };
                            egui::Frame::new()
                                .fill(if active {
                                    accent(ui).gamma_multiply(0.14)
                                } else {
                                    secondary(ui).gamma_multiply(0.07)
                                })
                                .inner_margin(7.)
                                .corner_radius(4.)
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        if active {
                                            accent(ui)
                                        } else {
                                            ui.visuals().text_color()
                                        },
                                        RichText::new(text).monospace(),
                                    );
                                });
                        }
                    });
                }
                ui.weak("应用后可以撤销。使用另存为写入新文件。");
            }
            Panel::Marks => {
                ui.horizontal_wrapped(|ui| {
                    let target = self.form.editing_mark.as_ref().map(|(i, _)| *i);
                    let at = target.map_or(cursor, |i| self.doc.lab.marks[i].0);
                    ui.strong(format!("第 {at} 位"));
                    let note = self
                        .form
                        .editing_mark
                        .as_mut()
                        .map_or(&mut self.form.note, |(_, text)| text);
                    let input = text_input(
                        ui,
                        egui::TextEdit::singleline(note)
                            .hint_text("输入书签备注")
                            .desired_width(300.),
                    );
                    let submit =
                        input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if let Some(i) = target {
                        if primary(ui, Mark::Tag, "保存备注", 112., 28.) || submit {
                            self.doc.lab.marks[i].1 = std::mem::take(note);
                            self.form.editing_mark = None;
                        }
                        if ui.button("取消").clicked() {
                            self.form.editing_mark = None;
                        }
                    } else if primary(ui, Mark::Tag, "添加书签", 112., 28.) || submit {
                        self.doc.lab.marks.push((cursor, std::mem::take(note)));
                    }
                });
                let mut go = None;
                let mut remove = None;
                if self.doc.lab.marks.is_empty() {
                    ui.weak("在数据区选择一个位置，再添加书签。");
                }
                ui.spacing_mut().item_spacing.y = 2.;
                data_row(
                    ui,
                    &[("位偏移", 0.), ("行号", 0.2), ("备注", 0.4)],
                    None,
                    false,
                    None,
                );
                egui::ScrollArea::vertical().show_rows(
                    ui,
                    25.,
                    self.doc.lab.marks.len(),
                    |ui, range| {
                        for i in range {
                            let (bit, note) = &self.doc.lab.marks[i];
                            ui.horizontal(|ui| {
                                let w = ui.available_width();
                                ui.allocate_ui_with_layout(
                                    vec2((w - 63.).max(1.), 25.),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        let row = bit.checked_sub(self.origin).map_or_else(
                                            || "—".into(),
                                            |b| (b / sc.pitch).to_string(),
                                        );
                                        let res = data_row(
                                            ui,
                                            &[(&bit.to_string(), 0.), (&row, 0.2), (note, 0.4)],
                                            Some(i),
                                            *bit == cursor,
                                            None,
                                        );
                                        context_actions(&res, |ui| {
                                            if item(ui, "跳到书签", "", true) {
                                                go = Some(*bit);
                                            }
                                            if item(ui, "编辑备注…", "", true) {
                                                self.form.editing_mark = Some((i, note.clone()));
                                            }
                                            if item(ui, "复制位偏移", "", true) {
                                                ui.ctx().copy_text(bit.to_string());
                                            }
                                            if item(ui, "复制备注", "", !note.is_empty()) {
                                                ui.ctx().copy_text(note.clone());
                                            }
                                            ui.separator();
                                            if item(ui, "移除书签", "", true) {
                                                remove = Some(i);
                                            }
                                        });
                                        if res.clicked() {
                                            go = Some(*bit);
                                        }
                                    },
                                );
                                if ui.small_button("移除").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                    },
                );
                if let Some(i) = remove {
                    self.doc.lab.marks.remove(i);
                    if let Some((index, _)) = &mut self.form.editing_mark {
                        if i == *index {
                            self.form.editing_mark = None;
                        } else if i < *index {
                            *index -= 1;
                        }
                    }
                }
                if let Some(bit) = go {
                    self.jump(bit)?
                }
            }
            Panel::Transform => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("变换序列");
                    ui.weak(format!(
                        "起始位 {}     长度 {} 位     使用 | 串联操作",
                        r.start, r.width
                    ));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.menu_button("添加操作", |ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.spacing_mut().interact_size.y = 24.;
                        egui::Grid::new("transform-options")
                            .num_columns(2)
                            .spacing([8., 2.])
                            .show(ui, |ui| {
                                for (i, (name, code)) in transform::CHOICES.iter().enumerate() {
                                    if ui.button(*name).clicked() {
                                        if !self.doc.lab.chain.is_empty() {
                                            self.doc.lab.chain.push_str(" | ")
                                        }
                                        self.doc.lab.chain.push_str(code);
                                        ui.close_menu();
                                    }
                                    if i % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                    text_input(
                        ui,
                        egui::TextEdit::singleline(&mut self.doc.lab.chain).desired_width(360.),
                    );
                    if action(ui, "预览") {
                        result = self.start(Work::Transform)
                    }
                });
                if let Output::Preview(at, old, bits, chain) = self.report.as_ref() {
                    ui.add_space(3.);
                    rule(ui);
                    ui.horizontal_wrapped(|ui| {
                        ui.strong("输出预览");
                        ui.weak(format!("共 {} 位，最多显示前 128 位", bits.len()));
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (i, group) in bits.chunks(8).take(16).enumerate() {
                            let text = group
                                .iter()
                                .map(|b| char::from(b'0' + b))
                                .collect::<String>();
                            ui.colored_label(
                                if i % 2 == 0 {
                                    accent(ui)
                                } else {
                                    ui.visuals().text_color()
                                },
                                RichText::new(text).monospace(),
                            );
                        }
                    });
                    if ui
                        .add_enabled(
                            *at == r.start && r.width == *old && *chain == self.doc.lab.chain,
                            egui::Button::new("应用预览"),
                        )
                        .clicked()
                    {
                        result = self.edit(*at, *old, Some(lab::pattern(bits)?))
                    }
                }
            }
            Panel::Extract => {
                ui.strong("按行提取");
                ui.horizontal_wrapped(|ui| {
                    let f = &mut self.form;
                    number(ui, "起始位", &mut f.start, 0, n);
                    number(ui, "每行提取", &mut f.width, 1, sc.pitch);
                    number(ui, "步进", &mut f.step, 1, sc.pitch);
                    number(ui, "行数（0 全部）", &mut f.count, 0, u64::MAX);
                    if ui.button("使用选区").clicked() {
                        self.use_region();
                    }
                    if action(ui, "提取到新文件") {
                        *pick = Some(Pick::Extract)
                    }
                });
                ui.label(format!(
                    "当前行距 {} 位。按位紧密打包，末字节不足时补零。",
                    sc.pitch
                ));
                ui.separator();
                ui.strong("拆分原始文件");
                ui.weak("分片保存在原目录，文件名依次追加 .0001、.0002。已完成的分片会保留。");
                ui.horizontal_wrapped(|ui| {
                    number(ui, "每片字节数", &mut self.form.chunk, 1, i64::MAX as u64);
                    if ui.button("开始拆分").clicked() {
                        result = self.start(Work::Split(self.doc.path.clone()));
                    }
                });
            }
        }
        result
    }
    fn new_field(&mut self) {
        let r = self.region();
        self.panel = Panel::Fields;
        self.form.editing = false;
        self.form.field = format!(
            "字段 {}|{}|{}|U|BE|1|0||",
            self.doc.lab.fields.len() + 1,
            r.start.saturating_sub(self.origin) % self.pitch(),
            r.width.min(64)
        )
    }
    fn results(&mut self, ui: &mut Ui, pick: &mut Option<Pick>) -> Res<()> {
        let mut go = None;
        let mut width = None;
        let mut mark = None;
        match self.report.as_ref() {
            Output::Analyzing => {
                ui.colored_label(
                    accent(ui),
                    format!("正在分析    {}", ACTIONS[self.form.action]),
                );
            }
            Output::Cancelled => {
                ui.label("已取消分析，可以重新运行。");
            }
            Output::Failed(reason) => {
                ui.add_space(4.);
                let warning = if ui.visuals().dark_mode {
                    Color::from_rgb(255, 164, 157)
                } else {
                    Color::from_rgb(166, 35, 46)
                };
                egui::Frame::new()
                    .fill(warning.gamma_multiply(0.07))
                    .inner_margin(12.)
                    .corner_radius(6.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.colored_label(
                            warning,
                            RichText::new(format!("{}未完成", ACTIONS[self.form.action])).strong(),
                        );
                        ui.label(reason);
                    });
            }
            Output::Decoded(r) => {
                if let Some(t) = &self.form.protocol {
                    go = decoded_panel(ui, t, r, &mut self.report_row)
                }
            }
            Output::Measured(r) => {
                go = measured_panel(
                    ui,
                    r,
                    self.caret,
                    &mut self.report_page,
                    &mut self.show_errors,
                )
            }
            Output::Report(r) => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        if r.rate().is_some() && r.errors > 0 {
                            warning_color(ui)
                        } else {
                            accent(ui)
                        },
                        if let Some(rate) = r.rate() {
                            format!("误码率  {:.6e}     {} / {} 位", rate, r.errors, r.compared)
                        } else {
                            format!(
                                "命中 {} 次    ·    常见间距 {} 位    ·    异常间距 {}",
                                r.total,
                                r.period.unwrap_or(0),
                                r.anomalous
                            )
                        },
                    );
                    if r.kind == studio::Kind::Sync {
                        ui.label(&r.note);
                        if let Some(at) = r.rows.first().and_then(|row| row.first) {
                            if ui.link(format!("首个错误 {at}")).clicked() {
                                go = Some(at);
                            }
                        } else {
                            ui.label("已比较的同步码未发现误码。");
                        }
                    } else if let Some(period) = r.period {
                        if ui.button("按间距对齐").clicked() {
                            go = Some(r.first_pos);
                            width = Some(period);
                        }
                    }
                });
                if r.kind == studio::Kind::Sync && r.rows.is_empty() {
                    return Ok(());
                }
                ui.spacing_mut().item_spacing.y = 1.;
                data_row(
                    ui,
                    &[
                        ("序号", 0.),
                        ("起始位", 0.13),
                        ("长度", 0.35),
                        ("差错位数", 0.56),
                        ("相邻间距", 0.78),
                    ],
                    None,
                    false,
                    None,
                );
                egui::ScrollArea::vertical().show_rows(ui, 25., r.rows.len(), |ui, range| {
                    for i in range {
                        let v = &r.rows[i];
                        if result_row(
                            ui,
                            &[
                                (&(i + 1).to_string(), 0.),
                                (&v.pos.to_string(), 0.13),
                                (&v.span.to_string(), 0.35),
                                (&v.errors.to_string(), 0.56),
                                (
                                    &r.gap(i).map_or_else(|| "—".into(), |g| g.to_string()),
                                    0.78,
                                ),
                            ],
                            i,
                            v.pos == self.caret,
                            v.pos,
                            if v.first.is_some() {
                                "跳到首个差错位"
                            } else {
                                "跳到匹配位置"
                            },
                            &mut mark,
                            Some(pick),
                        ) {
                            go = Some(v.first.unwrap_or(v.pos));
                        }
                    }
                });
            }
            Output::Audit(r, k) => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, &r.title);
                    ui.label(&r.note);
                    if *k == 5 && ui.button("导出匹配帧").clicked() {
                        *pick = Some(Pick::Aligned)
                    }
                });
                ui.spacing_mut().item_spacing.y = 1.;
                data_row(
                    ui,
                    &[
                        ("起始位", 0.),
                        ("长度", 0.13),
                        ("读数", 0.25),
                        ("说明", 0.55),
                    ],
                    None,
                    false,
                    None,
                );
                egui::ScrollArea::vertical().show_rows(ui, 25., r.rows.len(), |ui, range| {
                    for i in range {
                        let v = &r.rows[i];
                        if result_row(
                            ui,
                            &[
                                (&v.pos.to_string(), 0.),
                                (&v.span.to_string(), 0.13),
                                (&v.data, 0.25),
                                (&v.reason, 0.55),
                            ],
                            i,
                            v.pos == self.caret,
                            v.pos,
                            if *k == 1 {
                                "应用候选帧长"
                            } else {
                                "跳到起始位"
                            },
                            &mut mark,
                            Some(pick),
                        ) {
                            go = Some(v.pos);
                            if *k == 1 {
                                width = Some(v.span);
                                self.form.word = v.data.clone();
                                self.form.kind = 0
                            }
                        }
                    }
                });
            }
            Output::Profile(r) => {
                let metrics = ["信息熵", "1 的比例", "翻转率"];
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{} 帧    ·    {} 列", r.n, r.cols.len()));
                    ui.separator();
                    for (i, name) in metrics.iter().enumerate() {
                        ui.selectable_value(&mut self.form.metric, i, *name);
                    }
                    if self.panel == Panel::Stats && ui.button("导出 CSV").clicked() {
                        *pick = Some(Pick::Export);
                    }
                });
                let step = r.cols.len().div_ceil(1024).max(1);
                let values = r
                    .cols
                    .iter()
                    .step_by(step)
                    .map(|c| match self.form.metric {
                        1 => c.p(),
                        2 => c.flip(),
                        _ => c.h(),
                    })
                    .collect::<Vec<_>>();
                if let Some(i) = chart(ui, &values, metrics[self.form.metric], step) {
                    go = Some(
                        self.top
                            .saturating_add((i * step) as u64)
                            .min(self.bits().saturating_sub(1)),
                    )
                }
            }
            Output::Quality(q) => {
                let warn = warning_color(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&q.name);
                    ui.colored_label(
                        if q.all.errors == 0 { accent(ui) } else { warn },
                        format!(
                            "BER   {} / {} = {:.5e}",
                            q.all.errors,
                            q.all.n,
                            q.all.rate()
                        ),
                    );
                    if q.fer.n > 0 {
                        ui.label(format!("错帧 {} / {}", q.fer.errors, q.fer.n));
                    }
                    if let Some(x) = q.all.first {
                        if ui.link(format!("首个错误 {x}")).clicked() {
                            go = Some(x)
                        }
                    } else {
                        ui.label("已比较的位未发现误码。");
                    }
                });
                if q.uncompared > 0 {
                    ui.colored_label(
                        warn,
                        format!("参考文件已结束，接收数据末尾 {} 位未比较。", q.uncompared),
                    );
                }
                let tail = q.all.n % q.pitch;
                if tail > 0 {
                    ui.label(format!("末尾 {tail} 位不足一帧，只计入 BER。"));
                }
                if q.all.errors > 0 {
                    let y = q.series.iter().map(|b| b.rate()).collect::<Vec<_>>();
                    if let Some(i) = plot_series(ui, &y, "分段误码率    /    RX 位", 1, Some(q))
                    {
                        go = Some(q.series[i].first.unwrap_or_else(|| q.segment_start(i)));
                    }
                }
            }
            Output::Period(period) => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "帧长 {} 位     稳定列 {}",
                        period.pitch_bits,
                        period.stable.len()
                    ));
                    if action(ui, "应用帧长") {
                        width = Some(period.pitch_bits);
                        go = Some(self.origin);
                    }
                });
                ui.spacing_mut().item_spacing.y = 1.;
                data_row(
                    ui,
                    &[("稳定列", 0.), ("固定位值", 0.35), ("起始位", 0.65)],
                    None,
                    false,
                    None,
                );
                egui::ScrollArea::vertical().show_rows(
                    ui,
                    25.,
                    period.stable.len(),
                    |ui, range| {
                        for i in range {
                            let col = &period.stable[i];
                            let at = self.origin.saturating_add(col.index);
                            if result_row(
                                ui,
                                &[
                                    (&col.index.to_string(), 0.),
                                    (&col.value.to_string(), 0.35),
                                    (&at.to_string(), 0.65),
                                ],
                                i,
                                at == self.caret,
                                at,
                                "跳到稳定列",
                                &mut mark,
                                None,
                            ) {
                                go = Some(at);
                            }
                        }
                    },
                );
            }
            Output::Info(s) => {
                for (i, line) in s.lines().filter(|line| !line.trim().is_empty()).enumerate() {
                    if i == 0 {
                        ui.strong(line);
                    } else {
                        let res = data_row(ui, &[(line, 0.)], Some(i), false, None);
                        context_actions(&res, |ui| {
                            if item(ui, "复制此行", "", true) {
                                ui.ctx().copy_text(line.to_owned());
                            }
                            if item(ui, "复制全部结果", "", true) {
                                ui.ctx().copy_text(s.clone());
                            }
                        });
                    }
                }
            }
            _ => {
                ui.add_space(12.);
                ui.strong(ACTIONS[self.form.action]);
                ui.weak(
                    [
                        "输入 HEX、位串或文本，运行后点击匹配行定位。HEX 和位串支持 ? 通配。",
                        "在指定帧长范围内寻找重复同步字。点击候选行调整行宽。",
                        "只统计每帧已知同步码中的有效位，不能代表未知载荷。",
                        "选择已知的发送数据，确认起点和偏移搜索范围后运行。",
                        "先确认伪随机序列的位序和多项式。普通随机数据不能用于测量误码率。",
                        "在预计同步字附近寻找偏移，检查丢位和插位。",
                        "扫描固定字段、可能的计数器和高熵区。",
                        "先在字段页选择需要检查的计数器。",
                        "按当前行距统计各列的 1 比例、信息熵与翻转率。",
                        "在数据区拖动选中一段，按住 Alt 可框选多行。",
                        "指定候选范围、检测行数和最少稳定列数。",
                        "打开协议模板，定义字段与校验规则。点击解码结果定位原始数据。",
                        "自定义参考源、有效字段和序列推进规则。运行前请确认 RX 起点。",
                    ][self.form.action],
                );
            }
        }
        if let Some(at) = mark {
            self.doc
                .lab
                .marks
                .push((at, ACTIONS[self.form.action].to_string()));
        }
        if let Some(p) = go {
            if let Some(w) = width {
                self.v.width = w as usize;
                self.v.mode = 0;
                self.v.stride = 1;
                self.set_origin(p)
            } else {
                self.jump(p)?
            }
        }
        Ok(())
    }
}
