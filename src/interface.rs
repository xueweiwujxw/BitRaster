fn combo(ui: &mut Ui, key: &str, i: &mut usize, items: &[&str], width: f32) -> bool {
    egui::ComboBox::from_id_salt(key)
        .width(width)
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
fn chart(ui: &mut Ui, points: &[f64], label: &str) -> Option<usize> {
    if points.is_empty() {
        return None;
    }
    let (lo, hi) = points
        .iter()
        .filter(|x| x.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    if !lo.is_finite() {
        return None;
    }
    ui.colored_label(
        if ui.visuals().dark_mode {
            Color::LIGHT_GRAY
        } else {
            MUTED
        },
        format!("{label}    ·    最小 {lo:.4}    最大 {hi:.4}"),
    );
    let (r, res) = ui.allocate_exact_size(
        vec2(
            ui.available_width().max(1.),
            ui.available_height().clamp(48., 150.),
        ),
        Sense::click(),
    );
    let p = ui.painter();
    p.rect_filled(r, 4., PAPER);
    for i in 1..4 {
        p.hline(
            r.x_range(),
            r.top() + r.height() * i as f32 / 4.,
            Stroke::new(1., Color::from_gray(220)),
        );
    }
    let n = points.len().saturating_sub(1).max(1) as f32;
    let pts = points
        .iter()
        .enumerate()
        .filter(|(_, x)| x.is_finite())
        .map(|(j, x)| {
            pos2(
                r.left() + r.width() * j as f32 / n,
                r.bottom() - 6. - (r.height() - 12.) * ((x - lo) / (hi - lo).max(1e-15)) as f32,
            )
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.6, BLUE)));
    if let Some(pt) = res.hover_pos() {
        let i = (((pt.x - r.left()) / r.width() * n).round() as usize).min(points.len() - 1);
        p.vline(pt.x, r.y_range(), Stroke::new(1., TEAL));
        if res.clicked() {
            return Some(i);
        }
        res.on_hover_text(format!("{}   ·   {}", i, points[i]));
    }
    None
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
        ui.horizontal_wrapped(|ui| {
            ui.label("起始偏移");
            let test = ui.add(
                egui::TextEdit::singleline(&mut self.offset)
                    .id_salt("address")
                    .desired_width(104.),
            );
            if *focus == Some("offset") {
                test.request_focus();
                *focus = None;
            }
            if combo(ui, "unit", &mut self.v.unit, &OffsetFormat::LABELS, 126.) {
                self.fmt_offset();
            }
            if ui.button("定位").clicked()
                || test.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                result = self
                    .unit()
                    .parse(&self.offset)
                    .ok_or_else(|| err("偏移格式错误"))
                    .and_then(|n| self.jump(n))
            }
            ui.separator();
            ui.label("每行位数");
            let max = view::max_frame_columns(self.v.stride);
            ui.add(egui::DragValue::new(&mut self.v.width).range(1..=max))
                .on_hover_text("单击输入，或左右拖动调整行宽");
            if ui.button("−").clicked() {
                self.v.width = self.v.width.saturating_sub(1).max(1)
            }
            if ui.button("+").clicked() {
                self.v.width = (self.v.width + 1).min(max)
            }
        });
        if self.v.mode == 0 || self.doc.frames.is_some() {
            ui.horizontal_wrapped(|ui| {
                if self.v.mode == 0 {
                    ui.label("位图缩放");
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
                        96.,
                    );
                    ui.checkbox(&mut self.v.grid, "网格");
                    number(
                        ui,
                        "步进",
                        &mut self.v.stride,
                        1,
                        i64::MAX as u64 / self.v.width as u64,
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
                    if ui.button("设为行首").clicked() {
                        self.set_origin(self.caret)
                    }
                    if ui.button("复制位串").clicked() {
                        result = self.copy(ui.ctx())
                    }
                    if ui.button("导出 BMP").clicked() {
                        *pick = Some(Pick::Bitmap)
                    }
                }
                if let Some(index) = &self.doc.frames {
                    ui.label(format!("帧号 / {}", index.frame_count() - 1));
                    ui.add(egui::TextEdit::singleline(&mut self.frame).desired_width(55.));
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
        }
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
        let s = self.sel.unwrap_or(Selection {
            first: self.caret,
            last: self.caret,
            rect: false,
        });
        let bits = self.bits();
        let sc = self.scope();
        let text = grid::selection_text(
            &mut self.doc.raw,
            0,
            bits,
            sc.fmt,
            s,
            sc.pitch,
            self.origin % sc.pitch,
            self.v.stride,
        )?;
        ctx.copy_text(text);
        Ok(())
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        pick: &mut Option<Pick>,
        focus: &mut Option<&'static str>,
    ) -> Res<()> {
        let mut result = Ok(());
        ui.horizontal_wrapped(|ui| {
            for (p, name) in [
                (Panel::Results, "查找与分析"),
                (Panel::Fields, "字段"),
                (Panel::Stats, "列统计"),
                (Panel::Edit, "编辑"),
                (Panel::Transform, "变换"),
                (Panel::Extract, "提取"),
                (Panel::Marks, "书签"),
            ] {
                if ui.selectable_label(self.panel == p, name).clicked() {
                    self.panel = p
                }
            }
            if self.job.is_some() {
                ui.spinner();
                if ui.button("取消任务").clicked() {
                    self.job
                        .as_ref()
                        .unwrap()
                        .stop
                        .store(true, Ordering::Relaxed)
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("关闭").clicked() {
                    self.panel = Panel::None
                }
            });
        });
        ui.separator();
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
                        let w = ui.add(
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
                    ui.label(format!("起点 {} bit", sc.at));
                    if action(ui, "运行") {
                        result = self.start(Work::Analyze)
                    }
                    if ui.button("导出 CSV").clicked() {
                        *pick = Some(Pick::Export)
                    }
                });
                self.results(ui, pick)?;
            }
            Panel::Fields => {
                let mut jump = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("选区定义  F4").clicked() {
                        self.new_field()
                    }
                    if ui.button("导入模板").clicked() {
                        *pick = Some(Pick::Template)
                    }
                    if ui.button("保存模板").clicked() {
                        *pick = Some(Pick::Fields)
                    }
                    if ui.button("导出字段 CSV").clicked() {
                        *pick = Some(Pick::Columns)
                    }
                    if ui.button("检查计数器").clicked() {
                        self.form.action = 7;
                        result = self.start(Work::Analyze)
                    }
                });
                if !self.form.field.is_empty() || self.form.editing {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("名称 | 起点 | 位宽 | 类型 | 位序 | 倍率 | 偏置 | 单位 | 枚举");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.form.field).desired_width(380.),
                        );
                        if action(ui, "确认") {
                            result = Field::parse(&self.form.field, sc.pitch).map(|f| {
                                let s = &mut self.doc.lab;
                                if self.form.editing && s.active < s.fields.len() {
                                    s.fields[s.active] = f
                                } else {
                                    s.fields.push(f);
                                    s.active = s.fields.len() - 1
                                }
                                self.form.editing = false;
                                self.form.field.clear();
                                s.mode = 4;
                                self.generation += 1;
                            })
                        }
                        if ui.button("取消").clicked() {
                            self.form.field.clear();
                            self.form.editing = false
                        }
                    });
                }
                let active = self.doc.lab.active;
                let mut remove = None;
                ui.columns(2, |c| {
                    egui::ScrollArea::vertical()
                        .id_salt("fieldlist")
                        .show(&mut c[0], |ui| {
                            for (i, f) in self.doc.lab.fields.iter().enumerate() {
                                let val = f
                                    .read(&mut self.doc.raw, sc, self.top)
                                    .map(|x| x.1)
                                    .unwrap_or_else(|_| "—".into());
                                ui.horizontal(|ui| {
                                    ui.colored_label(PAIRS[i % 6].1, "■");
                                    if ui
                                        .selectable_label(
                                            i == active,
                                            format!(
                                                "{}   {} / {}   {}",
                                                f.name, f.start, f.width, val
                                            ),
                                        )
                                        .clicked()
                                    {
                                        self.doc.lab.active = i;
                                        self.doc.lab.mode = 4;
                                    }
                                    if ui.small_button("编辑").clicked() {
                                        self.form.editing = true;
                                        self.form.field = f.line();
                                        self.doc.lab.active = i
                                    }
                                    if ui.small_button("移除").clicked() {
                                        remove = Some(i)
                                    }
                                });
                            }
                        });
                    if let Some(f) = self.doc.lab.fields.get(active) {
                        let cnt = (n - self.top) / sc.pitch;
                        let trace = (self.generation, self.top, active, n);
                        if self.paint.trace_key != Some(trace) {
                            self.paint.trace = (0..cnt.min(256))
                                .map(|i| {
                                    f.read(&mut self.doc.raw, sc, self.top + i * sc.pitch)
                                        .map(|a| a.0)
                                        .unwrap_or(f64::NAN)
                                })
                                .collect::<Vec<_>>();
                            self.paint.trace_key = Some(trace);
                        }
                        if let Some(i) = chart(&mut c[1], &self.paint.trace, &f.name) {
                            jump = Some(self.top + sc.pitch * i as u64 + f.start)
                        }
                    } else {
                        c[1].label("拖选位图中的字段，按 F4 定义。");
                    }
                });
                if let Some(i) = remove {
                    let s = &mut self.doc.lab;
                    s.fields.remove(i);
                    s.active = s.active.min(s.fields.len().saturating_sub(1));
                    self.generation += 1
                }
                if let Some(pos) = jump {
                    self.jump(pos)?
                }
            }
            Panel::Stats => {
                ui.horizontal(|ui| {
                    if action(ui, "全部帧列统计") {
                        self.form.action = 8;
                        result = self.start(Work::Analyze)
                    }
                    if ui.button("测量选区").clicked() {
                        self.form.action = 9;
                        result = self.start(Work::Analyze)
                    }
                    ui.label("统计各列的 1 比例、熵与翻转率，点击曲线跳转。");
                });
            }
            Panel::Edit => {
                ui.label(format!(
                    "原始数据第 {cursor} 位   ·   输入 0b 位串或十六进制整字节，另存时写入新文件。"
                ));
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
                        ui.add(egui::TextEdit::singleline(&mut self.form.edit).desired_width(350.));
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
            }
            Panel::Marks => {
                ui.horizontal(|ui| {
                    ui.label(format!("第 {cursor} 位"));
                    ui.text_edit_singleline(&mut self.form.note);
                    if action(ui, "添加书签") {
                        self.doc
                            .lab
                            .marks
                            .push((cursor, std::mem::take(&mut self.form.note)))
                    }
                });
                let mut go = None;
                let mut remove = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, (bit, note)) in self.doc.lab.marks.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.link(format!("{bit}     {note}")).clicked() {
                                go = Some(*bit)
                            }
                            if ui.small_button("移除").clicked() {
                                remove = Some(i)
                            }
                        });
                    }
                });
                if let Some(i) = remove {
                    self.doc.lab.marks.remove(i);
                }
                if let Some(bit) = go {
                    self.jump(bit)?
                }
            }
            Panel::Transform => {
                ui.label(format!(
                    "范围   {} 位起，长度 {} 位。使用 | 串联步骤，预览后再应用。",
                    r.start, r.width
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.menu_button("添加操作", |ui| {
                        for (name, code) in transform::CHOICES {
                            if ui.button(*name).clicked() {
                                if !self.doc.lab.chain.is_empty() {
                                    self.doc.lab.chain.push_str(" | ")
                                }
                                self.doc.lab.chain.push_str(code);
                                ui.close_menu();
                            }
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut self.doc.lab.chain).desired_width(360.));
                    if action(ui, "预览") {
                        result = self.start(Work::Transform)
                    }
                });
                if let Output::Preview(at, old, bits, chain) = self.report.as_ref() {
                    ui.monospace(format!(
                        "{} 位    {}",
                        bits.len(),
                        bits.iter()
                            .take(92)
                            .map(|b| char::from(b'0' + b))
                            .collect::<String>()
                    ));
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
                ui.horizontal_wrapped(|ui| {
                    let f = &mut self.form;
                    number(ui, "起始位", &mut f.start, 0, n);
                    number(ui, "每行提取", &mut f.width, 1, sc.pitch);
                    number(ui, "步进", &mut f.step, 1, sc.pitch);
                    number(ui, "行数（0 全部）", &mut f.count, 0, u64::MAX);
                    if ui.button("使用选区").clicked() {
                        f.start = r.start;
                        f.width = r.width;
                        f.count = r.rows;
                        f.step = r.step;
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
                ui.label("拆分磁盘原件，输出到同目录，依次追加 .0001、.0002。已完成的分片会保留。");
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
        let show = |ui: &mut Ui, n, mut row: Box<dyn FnMut(usize) -> (u64, String) + '_>| {
            let mut target = None;
            egui::ScrollArea::vertical().show_rows(ui, 22., n, |ui, range| {
                for i in range {
                    let (pos, text) = row(i);
                    if ui.selectable_label(false, text).clicked() {
                        target = Some(pos)
                    }
                }
            });
            target
        };
        match self.report.as_ref() {
            Output::Report(r) => {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        TEAL,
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
                    if let Some(period) = r.period {
                        if ui.button("按间距对齐").clicked() {
                            go = Some(r.first_pos);
                            width = Some(period);
                        }
                    }
                });
                go = show(
                    ui,
                    r.rows.len(),
                    Box::new(|i| {
                        let v = &r.rows[i];
                        (
                            v.first.unwrap_or(v.pos),
                            format!(
                                "{}     起点 {}     长度 {}     差错 {}     间距 {}",
                                i + 1,
                                v.pos,
                                v.span,
                                v.errors,
                                r.gap(i).unwrap_or(0)
                            ),
                        )
                    }),
                )
                .or(go);
            }
            Output::Audit(r, k) => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, &r.title);
                    ui.label(&r.note);
                    if *k == 5 && ui.button("导出匹配帧").clicked() {
                        *pick = Some(Pick::Aligned)
                    }
                });
                egui::ScrollArea::vertical().show_rows(ui, 23., r.rows.len(), |ui, range| {
                    for i in range {
                        let v = &r.rows[i];
                        if ui
                            .selectable_label(
                                false,
                                format!(
                                    "起点 {}    长度 {}    {}    {}",
                                    v.pos, v.span, v.data, v.reason
                                ),
                            )
                            .clicked()
                        {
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
                ui.label(format!("{} 帧    ·    {} 列   ·   列熵", r.n, r.cols.len()));
                let step = r.cols.len().div_ceil(1024).max(1);
                let values = r
                    .cols
                    .iter()
                    .step_by(step)
                    .map(|c| c.h())
                    .collect::<Vec<_>>();
                if let Some(i) = chart(ui, &values, "信息熵") {
                    go = Some(self.top + (i * step) as u64)
                }
            }
            Output::Quality(q) => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        TEAL,
                        format!(
                            "{}     BER   {} / {} = {:.5e}    ·    错帧 {} / {}",
                            q.name,
                            q.all.errors,
                            q.all.n,
                            q.all.rate(),
                            q.fer.errors,
                            q.fer.n
                        ),
                    );
                    if let Some(x) = q.all.first {
                        if ui.link(format!("首个错误 {x}")).clicked() {
                            go = Some(x)
                        }
                    }
                });
                let y = q.series.iter().map(|b| b.rate()).collect::<Vec<_>>();
                if let Some(i) = chart(ui, &y, "分段误码率") {
                    go = q.series[i].first
                }
            }
            Output::Period(period) => {
                ui.label(format!(
                    "{} 位，{} 个稳定列",
                    period.pitch_bits,
                    period.stable.len()
                ));
                if action(ui, "应用帧长") {
                    width = Some(period.pitch_bits);
                    go = Some(self.origin)
                }
            }
            Output::Info(s) => {
                ui.label(s);
            }
            _ => {
                ui.label("点击运行开始分析。参考文件须能对齐；同步码误码率仅统计已知码位。");
            }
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
