// A draft belongs to the current file. File dialogs never mutate the running analysis.
struct Designer {
    doc: protocol::Template,
    tx_path: PathBuf,
    ber: bool,
    index: usize,
    error: String,
}
fn input_line(ui: &mut Ui, title: &str, s: &mut String, width: f32, hint: &str) {
    if !title.is_empty() {
        ui.label(title);
    }
    text_input(
        ui,
        egui::TextEdit::singleline(s)
            .desired_width(width)
            .hint_text(hint),
    );
}
fn bit_number(ui: &mut Ui, title: &str, value: &mut usize, max: usize) {
    ui.label(title);
    ui.add(egui::DragValue::new(value).range(0..=max));
}
fn choice(ui: &mut Ui, key: &str, value: &mut String, options: &[&str]) {
    egui::ComboBox::from_id_salt(key)
        .width(70.)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for &o in options {
                ui.selectable_value(value, o.to_owned(), o);
            }
        });
}
fn sampling(ui: &mut Ui, name: &str, input: &mut protocol::Input) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(name);
        number(ui, "起点 bit", &mut input.at, 0, i64::MAX as u64);
        number(ui, "步进", &mut input.step, 1, i64::MAX as u64);
        ui.checkbox(&mut input.lsb, "字节内低位优先");
        ui.checkbox(&mut input.invert, "反相");
    });
}
fn field_link(ui: &mut Ui, key: &str, text: &mut String, fields: &[protocol::Rule], empty: &str) {
    egui::ComboBox::from_id_salt(key)
        .width(100.)
        .selected_text(if text.is_empty() {
            empty
        } else {
            text.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(text, String::new(), empty);
            for r in fields.iter().filter(|r| (1..=64).contains(&r.width)) {
                ui.selectable_value(text, r.name.clone(), &r.name);
            }
        });
}
impl Designer {
    fn add(&mut self, start: usize, width: usize) {
        let mut i = self.doc.fields.len() + 1;
        while self
            .doc
            .fields
            .iter()
            .any(|f| f.name == format!("字段 {i}"))
        {
            i += 1;
        }
        self.index = self.doc.fields.len();
        self.doc.fields.push(protocol::Rule {
            name: format!("字段 {i}"),
            start,
            width,
            typ: if width > 64 { "HEX" } else { "U" }.into(),
            ..Default::default()
        });
    }
    fn layout(&mut self, ui: &mut Ui) {
        use protocol::Check;
        ui.horizontal_wrapped(|ui| {
            input_line(ui, "名称", &mut self.doc.name, 152., "未命名协议");
            input_line(ui, "帧首同步字", &mut self.doc.sync_hex, 118., "可选 HEX");
            ui.label("长度字段");
            field_link(
                ui,
                "len",
                &mut self.doc.length_field,
                &self.doc.fields,
                "固定帧",
            );
        });
        if !self.doc.length_field.is_empty() {
            ui.horizontal_wrapped(|ui| {
                number(
                    ui,
                    "帧长 = 原始值 ×",
                    &mut self.doc.length_unit,
                    1,
                    i64::MAX as u64,
                );
                ui.label("+");
                ui.add(egui::DragValue::new(&mut self.doc.length_add));
                ui.label("bit");
                ui.weak("按实测长度拆帧，帧宽为上限");
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("字段   {}", self.doc.fields.len()));
            if ui.button("添加字段").clicked() {
                let n = self.doc.frame_bits;
                let start = self
                    .doc
                    .fields
                    .iter()
                    .filter(|r| !r.from_end)
                    .map(|r| r.start.saturating_add(r.width))
                    .max()
                    .unwrap_or(0);
                let start = if start < n { start } else { 0 };
                self.add(start, (n - start).min(8));
            }
            let i = self.index;
            let n = self.doc.fields.len();
            if ui.add_enabled(i > 0, egui::Button::new("上移")).clicked() {
                self.doc.fields.swap(i, i - 1);
                self.index -= 1;
            }
            if ui
                .add_enabled(i + 1 < n, egui::Button::new("下移"))
                .clicked()
            {
                self.doc.fields.swap(i, i + 1);
                self.index += 1;
            }
            if ui.add_enabled(n > 0, egui::Button::new("移除")).clicked() {
                self.doc.fields.remove(i);
                self.index = i.min(n.saturating_sub(2));
            }
            ui.weak("偏移从 0 开始，单位为 bit");
        });
        if self.doc.fields.is_empty() {
            ui.add_space(18.);
            ui.label("添加字段，或在数据区选中连续位后右键定义协议字段。");
            ui.weak("仅比较整帧时可直接切换到误码率。");
            return;
        }
        ui.spacing_mut().item_spacing.y = 3.;
        data_row(
            ui,
            &[
                ("字段", 0.),
                ("偏移", 0.25),
                ("位宽", 0.39),
                ("类型", 0.53),
                ("校验", 0.70),
                ("比较", 0.88),
            ],
            None,
            false,
            None,
        );
        let scroll = egui::ScrollArea::vertical()
            .id_salt("fields_table")
            .max_height(140.)
            .auto_shrink([false, true]);
        scroll.show_rows(ui, 25., self.doc.fields.len(), |ui, rows| {
            for i in rows {
                let r = &self.doc.fields[i];
                let check = match r.check {
                    Check::None => "—",
                    Check::Fixed => "固定值",
                    Check::Counter => "计数器",
                    Check::Sum => "字节和",
                    Check::Crc => "CRC",
                };
                let at = if r.from_end {
                    format!("尾 − {}", r.start)
                } else {
                    r.start.to_string()
                };
                let len = if r.width > 0 {
                    r.width.to_string()
                } else {
                    "动态".into()
                };
                if data_row(
                    ui,
                    &[
                        (&r.name, 0.),
                        (&at, 0.25),
                        (&len, 0.39),
                        (&format!("{}  {}", r.typ, r.order), 0.53),
                        (check, 0.70),
                        (if r.ber { "是" } else { "—" }, 0.88),
                    ],
                    Some(i),
                    i == self.index,
                    Some(PAIRS[i % PAIRS.len()].1),
                )
                .clicked()
                {
                    self.index = i;
                }
            }
        });
        ui.add_space(8.);
        ui.spacing_mut().item_spacing.y = 7.;
        let (earlier, rest) = self.doc.fields.split_at_mut(self.index);
        let r = &mut rest[0];
        ui.push_id(self.index, |ui| {
            ui.horizontal_wrapped(|ui| {
                input_line(ui, "字段名", &mut r.name, 118., "唯一名称");
                bit_number(ui, "偏移", &mut r.start, 16_777_216);
                bit_number(ui, "位宽", &mut r.width, 16_777_216);
                ui.checkbox(&mut r.from_end, "从帧尾");
                ui.checkbox(&mut r.ber, "参与误码比较");
            });
            ui.horizontal_wrapped(|ui| {
                let scalar = (1..=64).contains(&r.width);
                if !scalar {
                    if !matches!(r.typ.as_str(), "HEX" | "BIN") {
                        r.typ = "HEX".into();
                    }
                    r.order = "BE".into();
                    if r.width == 0 {
                        bit_number(ui, "尾部保留", &mut r.trim_end, 16_777_216);
                    }
                }
                ui.label("类型");
                choice(
                    ui,
                    "typ",
                    &mut r.typ,
                    if scalar {
                        &["U", "I", "F", "HEX", "BIN", "Q8", "Q16"]
                    } else {
                        &["HEX", "BIN"]
                    },
                );
                if scalar {
                    ui.label("位序");
                    choice(ui, "order", &mut r.order, &["BE", "LE", "LSB", "REV8"]);
                }
                ui.checkbox(&mut r.invert, "反相");
                ui.label("校验");
                egui::ComboBox::from_id_salt("check")
                    .width(88.)
                    .selected_text(match r.check {
                        Check::None => "无",
                        Check::Fixed => "固定值",
                        Check::Counter => "计数器",
                        Check::Sum => "字节和",
                        Check::Crc => "CRC",
                    })
                    .show_ui(ui, |ui| {
                        for (k, v) in [
                            (Check::None, "无"),
                            (Check::Fixed, "固定值"),
                            (Check::Counter, "计数器"),
                            (Check::Sum, "字节和"),
                            (Check::Crc, "CRC"),
                        ] {
                            ui.selectable_value(&mut r.check, k, v);
                        }
                    });
            });
            match r.check {
                Check::Fixed | Check::Counter => {
                    ui.horizontal_wrapped(|ui| {
                        input_line(
                            ui,
                            if r.check == Check::Counter {
                                "递增量（按位宽回绕）"
                            } else {
                                "期望值"
                            },
                            &mut r.expected,
                            130.,
                            "整数或 0x",
                        )
                    });
                }
                Check::Sum | Check::Crc => {
                    ui.horizontal_wrapped(|ui| {
                        bit_number(ui, "校验起点", &mut r.coverage, 16_777_216);
                        ui.weak("到本字段之前");
                        if r.check == Check::Crc {
                            ui.checkbox(&mut r.reflect_in, "输入反射");
                            ui.checkbox(&mut r.reflect_out, "输出反射");
                        }
                    });
                    if r.check == Check::Crc {
                        ui.horizontal_wrapped(|ui| {
                            input_line(ui, "多项式", &mut r.polynomial, 112., "省略最高项");
                            input_line(ui, "初值", &mut r.initial, 112., "0xFFFF");
                            input_line(ui, "异或值", &mut r.xor_out, 112., "0x0");
                        });
                    }
                }
                _ => {}
            }
            ui.collapsing("条件、数值换算与枚举", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("生效条件");
                    field_link(ui, "when", &mut r.when, earlier, "始终生效");
                    if !r.when.is_empty() {
                        input_line(ui, "原始值 =", &mut r.equals, 100., "整数或 0x");
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("倍率");
                    ui.add(egui::DragValue::new(&mut r.scale).speed(0.01));
                    ui.label("偏置");
                    ui.add(egui::DragValue::new(&mut r.bias).speed(0.01));
                    input_line(ui, "单位", &mut r.unit, 68., "可选");
                    input_line(ui, "枚举", &mut r.labels, 155., "0=关闭,1=开启");
                });
                ui.weak("位宽 0 表示延伸至帧尾保留区。LSB 反转整段，REV8 逐字节反转。");
            });
        });
    }

    fn compare(&mut self, ui: &mut Ui, pick: &mut Option<Pick>) {
        use ber::{Clock, Source};
        let plan = &mut self.doc.ber;
        ui.horizontal_wrapped(|ui| {
            ui.strong("参考源");
            for (k, label) in [
                (Source::Reference, "TX 文件"),
                (Source::Pattern, "循环码型"),
                (Source::Prbs, "PRBS"),
            ] {
                ui.selectable_value(&mut plan.source, k, label);
            }
        });
        match plan.source {
            Source::Reference => {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("选择 TX 文件…").clicked() {
                        *pick = Some(Pick::CompareTx);
                    }
                    ui.label(
                        self.tx_path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    )
                    .on_hover_text(self.tx_path.to_string_lossy());
                    ui.checkbox(&mut plan.packed_tx, "TX 仅包含勾选字段");
                });
                sampling(ui, "TX", &mut plan.tx);
            }
            Source::Pattern => {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut plan.hex, true, "HEX");
                    ui.selectable_value(&mut plan.hex, false, "位串");
                    input_line(ui, "码型", &mut plan.pattern, 174., "? 通配");
                    input_line(ui, "掩码", &mut plan.mask, 154., "可选，1 参与");
                });
                ui.weak("掩码与码型等长。通配位和掩码 0 消耗序列位置，跳过统计。");
            }
            Source::Prbs => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("预设");
                    for n in [7, 9, 15, 23, 31] {
                        if ui.button(format!("PRBS{n}")).clicked() {
                            plan.preset(n);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("阶数");
                    ui.add(egui::DragValue::new(&mut plan.degree).range(2..=64));
                    input_line(ui, "反馈多项式", &mut plan.polynomial, 120., "省略最高项");
                    input_line(ui, "初始种子", &mut plan.seed, 120., "非零");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("移位");
                    ui.selectable_value(&mut plan.left, false, "右移");
                    ui.selectable_value(&mut plan.left, true, "左移");
                    bit_number(ui, "输出位", &mut plan.output, 63);
                    ui.checkbox(&mut plan.inverted, "输出取反");
                    ui.weak("移位前取值，最低位为 0");
                });
            }
        }
        if plan.source != Source::Reference {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong("序列推进");
                for (k, label) in [
                    (Clock::Reset, "每帧复位"),
                    (Clock::Selected, "仅有效字段连续"),
                    (Clock::Frame, "整帧连续"),
                ] {
                    ui.selectable_value(&mut plan.clock, k, label);
                }
            });
            ui.weak(match plan.clock {
                Clock::Reset => "每帧首个选中位从初值开始，跳过未选字段。",
                Clock::Selected => "跨帧保留状态，未选字段不消耗序列位置。",
                Clock::Frame => "从 RX 起点逐位推进，未选字段也消耗序列位置。",
            });
        }
        ui.separator();
        let selected = self.doc.fields.iter().filter(|f| f.ber).count();
        ui.horizontal_wrapped(|ui| {
            ui.strong("参与比较");
            if selected == 0 {
                ui.colored_label(accent(ui), "整帧");
            } else {
                ui.colored_label(
                    accent(ui),
                    format!("已选 {selected} 个字段，重叠位只比较一次"),
                );
                if ui.button("恢复整帧").clicked() {
                    for r in &mut self.doc.fields {
                        r.ber = false;
                    }
                }
            }
        });
        if !self.doc.fields.is_empty() {
            egui::ScrollArea::vertical()
                .id_salt("select_fields")
                .max_height(95.)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for r in &mut self.doc.fields {
                            ui.checkbox(
                                &mut r.ber,
                                format!(
                                    "{}  ·  {}",
                                    r.name,
                                    if r.width == 0 {
                                        "动态".to_owned()
                                    } else {
                                        format!("{} bit", r.width)
                                    }
                                ),
                            );
                        }
                    });
                });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            number(
                ui,
                "统计窗口（有效位）",
                &mut plan.window,
                1,
                i64::MAX as u64,
            );
            ui.label("失锁 ≥");
            ui.add(
                egui::DragValue::new(&mut plan.lose_percent)
                    .range(0.0..=100.0)
                    .suffix("%")
                    .speed(0.1),
            );
            ui.label("恢复 ≤");
            ui.add(
                egui::DragValue::new(&mut plan.regain_percent)
                    .range(0.0..=100.0)
                    .suffix("%")
                    .speed(0.1),
            );
        });
        ui.weak("按完整、不重叠窗口判定状态。只记录阈值变化，不自动修正相位。");
    }
}
impl Tab {
    fn open_designer(&mut self, ber: bool, selection: bool) {
        let doc = self
            .form
            .protocol
            .as_deref()
            .cloned()
            .unwrap_or_else(|| protocol::Template {
                frame_bits: self.v.width.min(16_777_216),
                rx: protocol::Input {
                    at: self.origin,
                    step: self.v.stride,
                    lsb: self.v.lsb,
                    invert: self.v.invert,
                },
                fields: self
                    .doc
                    .lab
                    .fields
                    .iter()
                    .map(protocol::Rule::from)
                    .collect(),
                ..Default::default()
            });
        let mut d = Designer {
            doc,
            ber,
            tx_path: self.form.tx_path.clone(),
            index: 0,
            error: String::new(),
        };
        if selection {
            let r = self.region();
            if r.start < d.doc.rx.at || d.doc.rx.step != 1 || !d.doc.length_field.is_empty() {
                d.error = "请在定长帧、步进为 1 的模板范围内选取字段。".into();
            } else {
                let offset = (r.start - d.doc.rx.at) % d.doc.frame_bits as u64;
                if offset + r.width <= d.doc.frame_bits as u64 {
                    d.add(offset as usize, r.width as usize);
                } else {
                    d.error = "选区跨越模板帧边界，请调整帧宽或重新选择。".into();
                }
            }
        }
        self.designer = Some(d);
    }
    fn run_protocol(&mut self) -> Res<()> {
        let Some(t) = self.form.protocol.clone() else {
            self.open_designer(self.form.action == 12, false);
            return Ok(());
        };
        if self.job.is_some() {
            return Err(err("请先等待当前任务结束。"));
        }
        if t.rx.at < self.bits() {
            if t.length_field.is_empty() || self.v.width as u64 > i64::MAX as u64 / t.rx.step {
                self.v.width = t.frame_bits;
            }
            self.v.stride = t.rx.step;
            if t.rx.step > 1 {
                self.v.mode = 0;
            }
            self.v.lsb = t.rx.lsb;
            self.v.invert = t.rx.invert;
            self.set_origin(t.rx.at);
        }
        self.report_page = 0;
        self.report_row = 0;
        self.panel = Panel::Results;
        self.start(Work::Analyze)
    }
    fn draw_designer(&mut self, ctx: &Context, pick: &mut Option<Pick>) {
        let Some(mut d) = self.designer.take() else {
            return;
        };
        let (mut close, mut apply, mut run) = (false, false, false);
        let screen = ctx.screen_rect();
        let dialog = egui::Modal::new("protocol_designer".into()).show(ctx, |ui| {
            ui.set_width((screen.width() - 70.).clamp(290., 790.));
            ui.spacing_mut().item_spacing = vec2(9., if screen.height() < 680. { 4. } else { 8. });
            ui.horizontal_wrapped(|ui| {
                ui.heading("协议与比较");
                ui.add_space(8.);
                ui.selectable_value(&mut d.ber, false, "协议模板");
                ui.selectable_value(&mut d.ber, true, "误码率");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("导出 TOML").clicked() {
                        *pick = Some(Pick::SaveLayout);
                    }
                    if ui.button("导入 TOML").clicked() {
                        *pick = Some(Pick::OpenLayout);
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("draft", d.ber))
                .auto_shrink([false, true])
                .max_height(
                    (screen.height() - if d.error.is_empty() { 142. } else { 202. })
                        .clamp(140., 560.),
                )
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(if d.doc.length_field.is_empty() {
                            "帧宽 bit"
                        } else {
                            "最大帧宽 bit"
                        });
                        ui.add(egui::DragValue::new(&mut d.doc.frame_bits).range(1..=16_777_216));
                        number(ui, "帧数", &mut d.doc.frames, 0, i64::MAX as u64);
                        ui.weak("0 到末尾");
                        if ui.button("使用当前视图").clicked() {
                            d.doc.frame_bits = self.v.width.min(16_777_216);
                            d.doc.rx = protocol::Input {
                                at: self.origin,
                                step: self.v.stride,
                                lsb: self.v.lsb,
                                invert: self.v.invert,
                            };
                        }
                    });
                    sampling(ui, "RX", &mut d.doc.rx);
                    ui.separator();
                    if d.ber {
                        d.compare(ui, pick);
                    } else {
                        d.layout(ui);
                    }
                });
            ui.separator();
            if !d.error.is_empty() {
                egui::ScrollArea::vertical()
                    .id_salt("layout_error")
                    .max_height(48.)
                    .show(ui, |ui| {
                        ui.colored_label(ui.visuals().error_fg_color, &d.error);
                    });
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak("运行时同步 RX 视图，应用仅保存配置");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    run = primary(
                        ui,
                        Mark::Play,
                        if d.ber {
                            "运行比较"
                        } else {
                            "协议解码"
                        },
                        106.,
                        30.,
                    );
                    apply = ui.button("应用").clicked();
                    close = ui.button("取消").clicked();
                });
            });
        });
        if apply || run {
            let res = (|| -> Res<()> {
                d.doc.validate()?;
                if run && self.job.is_some() {
                    return Err(err("请先等待当前任务结束。"));
                }
                if run
                    && d.ber
                    && d.doc.ber.source == ber::Source::Reference
                    && !d.tx_path.is_file()
                {
                    return Err(err("请选择有效的 TX 参考文件。"));
                }
                self.form.protocol = Some(Arc::new(d.doc.clone()));
                self.form.tx_path = d.tx_path.clone();
                self.form.action = if d.ber { 12 } else { 11 };
                self.discard_stale_analysis();
                if run {
                    self.run_protocol()?;
                }
                Ok(())
            })();
            match res {
                Ok(()) => return,
                Err(e) => d.error = e.to_string(),
            }
        }
        if !close && !dialog.should_close() {
            self.designer = Some(d);
        }
    }
}

fn decoded_panel(
    ui: &mut Ui,
    t: &protocol::Template,
    r: &protocol::Decode,
    index: &mut usize,
) -> Option<u64> {
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} 帧", r.summary.frames));
        ui.label(format!(
            "异常 {}    同步失配 {}    尾部 {} bit",
            r.failed, r.summary.sync_errors, r.summary.tail
        ));
        if let Some(at) = r.first_issue {
            if ui.button("首个异常").clicked() {
                if let Some(i) = r.rows.iter().position(|v| v.at == at) {
                    *index = i;
                }
                go = Some(at);
            }
        }
        if (r.rows.len() as u64) < r.summary.frames {
            ui.weak(format!("预览前 {} 帧，完整结果请导出 CSV", r.rows.len()));
        }
    });
    if r.rows.is_empty() {
        return go;
    }
    *index = (*index).min(r.rows.len() - 1);
    ui.horizontal_wrapped(|ui| {
        let mut frame = *index + 1;
        if ui.button("上一帧").clicked() {
            frame = frame.saturating_sub(1).max(1);
        }
        ui.add(
            egui::DragValue::new(&mut frame)
                .range(1..=r.rows.len())
                .suffix(" 帧"),
        );
        if ui.button("下一帧").clicked() {
            frame = (frame + 1).min(r.rows.len());
        }
        if frame - 1 != *index {
            *index = frame - 1;
            go = Some(r.rows[*index].at);
        }
        let row = &r.rows[*index];
        if ui
            .button(format!("起点 {}   ·   {} bit", row.at, row.len))
            .clicked()
        {
            go = Some(row.at);
        }
        if row.issues.is_empty() {
            ui.colored_label(accent(ui), "通过");
        } else {
            ui.colored_label(ui.visuals().error_fg_color, row.issues.join("   /   "));
        }
    });
    let rec = &r.rows[*index];
    ui.spacing_mut().item_spacing.y = 1.;
    data_row(
        ui,
        &[("字段", 0.), ("RX 绝对位", 0.21), ("解码值", 0.4)],
        None,
        false,
        None,
    );
    egui::ScrollArea::vertical().id_salt("decoded").show_rows(
        ui,
        25.,
        rec.cells.len(),
        |ui, rows| {
            for i in rows {
                let at = rec.offsets[i];
                let value = if at.is_some() {
                    &rec.cells[i]
                } else {
                    "条件不满足"
                };
                let pos = at.map_or_else(|| "—".into(), |n| n.to_string());
                let resp = data_row(
                    ui,
                    &[(&t.fields[i].name, 0.), (&pos, 0.21), (value, 0.4)],
                    Some(i),
                    false,
                    Some(PAIRS[i % 6].1),
                );
                if resp.clicked() {
                    go = at;
                }
                resp.on_hover_text(value);
            }
        },
    );
    go
}
fn ratio(c: ber::Counts) -> String {
    if c.n == 0 {
        "无有效样本".to_owned()
    } else if c.errors == 0 {
        "0".to_owned()
    } else {
        format!("{:.5e}", c.rate())
    }
}
fn measured_panel(
    ui: &mut Ui,
    r: &ber::Report,
    caret: u64,
    page: &mut usize,
    marks: &mut bool,
) -> Option<u64> {
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        for (name, c) in [("BER", r.all), ("FER", r.fer)] {
            ui.strong(format!("{name}  {}", ratio(c)));
            ui.label(format!("{} / {}", c.errors, c.n));
        }
        ui.weak(format!(
            "{} 帧    排除 {}    尾部 {} bit",
            r.frames, r.excluded, r.tail
        ));
        if r.locked == Some(false) {
            ui.colored_label(
                ui.visuals().error_fg_color,
                "末窗失锁，请核对起点、位序和推进规则",
            );
        } else if r.locked.is_none() {
            ui.weak("锁定状态待定");
        }
        if r.missing > 0 {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("TX 不足，{} 位未比较，未覆盖完整的帧不计 FER", r.missing),
            );
        }
        if r.sync_errors > 0 {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("同步失配 {} 帧，按原边界统计", r.sync_errors),
            );
        }
        if r.errors.len() as u64 != r.all.errors {
            ui.weak(format!("仅保留前 {} 处坐标", r.errors.len()));
        }
    });
    let mut scroll_to = None;
    ui.horizontal_wrapped(|ui| {
        for (i, title) in ["分段", "逐列", "突发", "锁定状态", "错误位置"]
            .iter()
            .enumerate()
        {
            if ui.selectable_value(page, i, *title).clicked() && i == 1 {
                scroll_to = Some(
                    r.columns
                        .iter()
                        .position(|c| c.errors > 0)
                        .or_else(|| r.columns.iter().position(|c| c.n > 0))
                        .unwrap_or(0),
                );
            }
        }
        ui.separator();
        if *page == 1 && ui.button("返回首列").clicked() {
            scroll_to = Some(0);
        }
        if !r.errors.is_empty() {
            if ui.button("上一错误").clicked() {
                let i = r.errors.partition_point(|&v| v < caret);
                go = Some(r.errors[if i == 0 { r.errors.len() - 1 } else { i - 1 }]);
            }
            if ui.button("下一错误").clicked() {
                go = Some(r.errors[r.errors.partition_point(|&v| v <= caret) % r.errors.len()]);
            }
            ui.checkbox(marks, "位图标记");
        } else {
            ui.label("有效位中未检测到错误");
        }
    });
    let mut bursts = vec![];
    let (n, names) = match *page {
        0 => (
            r.series.len(),
            ["RX 范围（bit）", "错误位", "有效位", "BER"],
        ),
        1 => (r.columns.len(), ["帧内列", "错误位", "有效位", "BER"]),
        2 => {
            bursts.extend(r.bursts.iter());
            (bursts.len(), ["连续错误位数", "次数", "", ""])
        }
        3 => {
            if r.transition_count > r.transitions.len() as u64 {
                ui.weak(format!(
                    "共 {} 次判定变化，仅保留前 {} 次",
                    r.transition_count,
                    r.transitions.len()
                ));
            }
            (
                r.transitions.len(),
                ["窗口起点（bit）", "状态", "窗口有效位", ""],
            )
        }
        _ => (
            r.errors.len(),
            ["错误序号", "RX 绝对位", "字节偏移 HEX", "字节内位"],
        ),
    };
    if n == 0 {
        ui.weak(if *page == 3 {
            "尚未判定锁定状态，请检查窗口长度和阈值。"
        } else {
            "没有错误记录。"
        });
        return go;
    }
    ui.spacing_mut().item_spacing.y = 1.;
    let row = |ui: &mut Ui, v: [&str; 4], i: Option<usize>, selected| {
        data_row(
            ui,
            &[(v[0], 0.), (v[1], 0.34), (v[2], 0.53), (v[3], 0.75)],
            i,
            selected,
            None,
        )
    };
    row(ui, names, None, false);
    let mut scroll = egui::ScrollArea::vertical().id_salt(("ber", *page));
    if let Some(i) = scroll_to {
        scroll = scroll.vertical_scroll_offset(i as f32 * (25. + ui.spacing().item_spacing.y));
    }
    scroll.show_rows(ui, 25., n, |ui, rows| {
        for i in rows {
            let mut target = None;
            let cells = match *page {
                0 | 1 => {
                    let (label, c) = if *page == 0 {
                        let s = &r.series[i];
                        target = Some(s.first.unwrap_or(s.at));
                        (format!("{} – {}", s.at, s.end), s.count)
                    } else {
                        (i.to_string(), r.columns[i])
                    };
                    [label, c.errors.to_string(), c.n.to_string(), ratio(c)]
                }
                2 => [
                    bursts[i].0.to_string(),
                    bursts[i].1.to_string(),
                    String::new(),
                    String::new(),
                ],
                3 => {
                    let (at, ok) = r.transitions[i];
                    target = Some(at);
                    [
                        at.to_string(),
                        if ok { "锁定" } else { "失锁" }.into(),
                        r.window.to_string(),
                        String::new(),
                    ]
                }
                _ => {
                    let at = r.errors[i];
                    target = Some(at);
                    [
                        (i + 1).to_string(),
                        at.to_string(),
                        format!("0x{:X}", at / 8),
                        (at % 8).to_string(),
                    ]
                }
            };
            if row(
                ui,
                cells.each_ref().map(String::as_str),
                Some(i),
                target == Some(caret),
            )
            .clicked()
            {
                go = target;
            }
        }
    });
    go
}
