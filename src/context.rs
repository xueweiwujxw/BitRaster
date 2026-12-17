// Only build the popup for its owner. A virtualized row that leaves the
// viewport must not resurrect its menu when it scrolls back into view.
fn context_actions(res: &egui::Response, draw: impl FnOnce(&mut Ui)) {
    let opening = res.secondary_clicked();
    if !opening && !res.context_menu_opened() {
        return;
    }
    let pass = res.ctx.cumulative_pass_nr();
    let key = res.id.with("menu-pass");
    res.context_menu(|ui| {
        let last = ui.ctx().data_mut(|d| d.get_temp::<u64>(key));
        if !opening
            && (last != pass.checked_sub(1)
                || ui.input(|i| {
                    i.events.iter().any(|e| {
                        matches!(e, egui::Event::Key { pressed: true, .. })
                            || matches!(e, egui::Event::MouseWheel { .. })
                    })
                }))
        {
            ui.close_menu();
            return;
        }
        ui.ctx().data_mut(|d| d.insert_temp(key, pass));
        ui.spacing_mut().interact_size.y = 25.;
        ui.spacing_mut().item_spacing.y = 2.;
        ui.spacing_mut().button_padding.x = 9.;
        let visuals = &mut ui.visuals_mut().widgets;
        visuals.inactive.weak_bg_fill = Color::TRANSPARENT;
        visuals.inactive.bg_stroke = Stroke::NONE;
        visuals.hovered.weak_bg_fill = TINT;
        visuals.hovered.bg_stroke = Stroke::NONE;
        ui.set_min_width(216.);
        draw(ui);
    });
}

fn item(ui: &mut Ui, text: &str, keys: &str, enabled: bool) -> bool {
    item_hint(ui, text, keys, enabled, "")
}

fn item_hint(ui: &mut Ui, text: &str, keys: &str, enabled: bool, reason: &str) -> bool {
    let keys = if cfg!(target_os = "macos") {
        keys.replace("Ctrl+", "Cmd+")
    } else {
        keys.to_owned()
    };
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(text).frame(true).shortcut_text(keys),
    );
    let hit = response.clicked();
    if !enabled && !reason.is_empty() {
        response.on_disabled_hover_text(reason);
    }
    if hit {
        ui.close_menu();
    }
    hit
}

fn as_hex(bits: &str) -> Res<String> {
    let mut out = String::with_capacity(bits.len() / 2);
    for line in bits.lines() {
        if line.len() % 8 != 0 {
            return Err(err("复制 HEX 需要每行包含完整字节"));
        }
        if !out.is_empty() {
            out.push_str("\r\n");
        }
        for (i, byte) in line.as_bytes().chunks_exact(8).enumerate() {
            if i != 0 {
                out.push(' ');
            }
            let n = byte.iter().fold(0u8, |n, b| (n << 1) | (b - b'0'));
            use std::fmt::Write;
            write!(out, "{n:02X}").unwrap();
        }
    }
    Ok(out)
}

impl Tab {
    fn row_at(&self, bit: u64) -> u64 {
        bit - bit.saturating_sub(self.origin) % self.pitch()
    }

    fn cell_end(&self, bit: u64) -> u64 {
        if self.v.mode < 2 {
            return bit;
        }
        bit.saturating_add(7)
            .min(self.row_at(bit).saturating_add(self.pitch() - 1))
            .min(self.bits() - 1)
    }

    // Byte views include the entire last cell, including reverse drags.
    fn cell_range(&self, first: u64, last: u64, rect: bool) -> Selection {
        let backwards = if rect {
            first - self.row_at(first) > last - self.row_at(last)
        } else {
            first > last
        };
        let (first, last) = if backwards {
            (self.cell_end(first), last)
        } else {
            (first, self.cell_end(last))
        };
        Selection { first, last, rect }
    }

    fn select_row(&mut self, row: u64) {
        let stride = self.v.stride;
        let count = (self.bits() - row)
            .div_ceil(stride)
            .min(self.v.width as u64);
        self.sel = Some(Selection {
            first: row,
            last: row + (count - 1) * stride,
            rect: stride != 1,
        });
    }

    fn select_target(&mut self, bit: u64, gutter: bool) {
        if gutter {
            self.select_row(bit);
        } else if !self.sel.is_some_and(|s| {
            (bit..=self.cell_end(bit))
                .any(|b| s.contains(b, self.pitch(), self.origin % self.pitch()))
        }) {
            self.sel = Some(self.cell_range(bit, bit, false));
        }
        self.caret = bit;
        self.fmt_offset();
    }

    fn use_region(&mut self) {
        let r = self.region();
        self.form.start = r.start;
        self.form.width = r.width;
        self.form.count = r.rows;
        self.form.step = r.step;
    }

    fn data_actions(&mut self, ui: &mut Ui) -> Res<()> {
        let bit = self.caret;
        let row = self.row_at(bit);
        let r = self.region();
        let complete = r.dimensions(self.bits()).is_ok();
        let contiguous = r.rows == 1 && r.step == 1;
        let offset = self.unit().format(bit, false);
        let size = if r.rows == 1 {
            format!("{} 位", r.width)
        } else {
            format!("{} 位 × {} 行", r.width, r.rows)
        };
        ui.weak(format!("  {offset}    ·    {size}"));
        ui.separator();
        if item(ui, "复制位串", "Ctrl+C", true) {
            self.paint.command = Some(13);
        }
        if item_hint(
            ui,
            "复制 HEX",
            "",
            complete && r.width % 8 == 0,
            "每行必须包含完整字节",
        ) {
            ui.ctx().copy_text(as_hex(&self.selection_text()?)?);
        }
        if item(ui, "复制偏移", "", true) {
            ui.ctx().copy_text(offset);
        }
        ui.separator();
        if item(ui, "选中整行", "", true) {
            self.select_row(row);
        }
        if item(ui, "设为行首", "Ctrl+B", true) {
            self.paint.command = Some(15);
        }
        if item(ui, "用此行作差分基准", "", true) {
            self.set_baseline(row);
        }
        if item(ui, "添加书签", "", true) {
            let index = self.doc.lab.marks.len();
            self.doc.lab.marks.push((bit, String::new()));
            self.form.editing_mark = Some((index, String::new()));
            self.panel = Panel::Marks;
        }
        ui.separator();
        if item_hint(ui, "用选区查找…", "", contiguous, "请选择连续的位段") {
            let bits = self.selection_text()?;
            if r.width % 8 == 0 {
                self.form.word = as_hex(&bits)?;
                self.form.kind = 0;
            } else {
                self.form.word = bits;
                self.form.kind = 1;
            }
            self.form.tol = 0;
            self.form.aligned = false;
            self.paint.command = Some(30);
        }
        if item(ui, "测量选区", "Ctrl+M", complete && self.job.is_none()) {
            self.paint.command = Some(39);
        }
        let fits_field = r.step == 1
            && r.width <= 64
            && r.start.saturating_sub(self.origin) % self.pitch() + r.width <= self.pitch();
        if item_hint(
            ui,
            "从选区定义字段…",
            "F4",
            fits_field,
            "每个字段限于同一行内的 1 至 64 个连续位",
        ) {
            self.paint.command = Some(42);
        }
        if item_hint(
            ui,
            "从选区定义协议字段…",
            "",
            self.v.stride == 1
                && r.step == 1
                && r.start.saturating_sub(self.origin) % self.pitch() + r.width <= self.pitch(),
            "需要同一行内连续位，支持长载荷",
        ) {
            self.paint.command = Some(82);
        }
        if item_hint(
            ui,
            "提取选区…",
            "",
            complete && r.width <= self.pitch(),
            "跨行提取请按住 Alt 框选完整的多行数据",
        ) {
            self.use_region();
            self.panel = Panel::Extract;
        }
        if item_hint(
            ui,
            "编辑位串 / HEX…",
            "F2",
            contiguous && !self.v.invert && !self.v.lsb && self.v.stride == 1,
            "选择连续位段，关闭反相和低位在前，将步进设为 1",
        ) {
            self.paint.command = Some(10);
        }
        Ok(())
    }

    fn set_baseline(&mut self, row: u64) {
        self.doc.lab.base = row;
        self.doc.lab.mode = 3;
        self.v.mode = 0;
        self.generation += 1;
    }
}

#[derive(Clone, Copy)]
enum FileAction {
    Activate,
    Compare,
    Command(u8),
}

fn file_actions(res: &egui::Response, t: &Tab, active: bool) -> Option<FileAction> {
    let mut action = None;
    context_actions(res, |ui| {
        let disk = !t.doc.history.dirty() && !t.doc.history.undo();
        if active {
            if item(ui, "并排对照文件…", "", true) {
                action = Some(FileAction::Command(64));
            }
            if t.peer.is_some() && item(ui, "关闭对照", "", true) {
                action = Some(FileAction::Command(65));
            }
        } else {
            if item(ui, "切换到此文件", "", true) {
                action = Some(FileAction::Activate);
            }
            if item_hint(
                ui,
                "与当前文件并排对照",
                "",
                disk,
                "对照读取磁盘文件。编辑后请先另存并重新打开",
            ) {
                action = Some(FileAction::Compare);
            }
        }
        if item(ui, "复制完整路径", "", true) {
            let path = t.doc.path.to_string_lossy();
            #[cfg(windows)]
            let path = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
                format!(r"\\{unc}")
            } else {
                path.trim_start_matches(r"\\?\").to_owned()
            };
            ui.ctx().copy_text(path.to_string());
        }
        ui.separator();
        for (id, label, keys) in [
            (4, "数据另存为…", "Ctrl+Shift+S"),
            (6, "保存分析工程…", ""),
            (
                7,
                if t.follow {
                    "停止跟踪"
                } else {
                    "跟踪追加数据"
                },
                "",
            ),
        ] {
            if item_hint(
                ui,
                label,
                keys,
                id != 7 || disk || t.follow,
                "编辑期间无法跟踪磁盘文件",
            ) {
                action = Some(FileAction::Command(id));
            }
        }
        ui.separator();
        if item(ui, "关闭文件", "Ctrl+W", true) {
            action = Some(FileAction::Command(8));
        }
    });
    action
}

fn result_row(
    ui: &mut Ui,
    cells: &[(&str, f32)],
    index: usize,
    selected: bool,
    at: u64,
    action: &str,
    mark: &mut Option<u64>,
    export: Option<&mut Option<Pick>>,
) -> bool {
    let res = data_row(ui, cells, Some(index), selected, None);
    let mut go = res.clicked();
    context_actions(&res, |ui| {
        if item(ui, action, "", true) {
            go = true;
        }
        if item(ui, "添加书签", "", true) {
            *mark = Some(at);
        }
        ui.separator();
        if item(ui, "复制起始位", "", true) {
            ui.ctx().copy_text(at.to_string());
        }
        if item(ui, "复制此行", "", true) {
            ui.ctx()
                .copy_text(cells.iter().map(|c| c.0).collect::<Vec<_>>().join("\t"));
        }
        if let Some(pick) = export {
            if item(ui, "导出全部结果 CSV…", "", true) {
                *pick = Some(Pick::Export);
            }
        }
    });
    go
}

// Route clipboard commands back to the focused TextEdit so the platform
// clipboard and the editor's own undo/redo stack handle the operation.
fn text_input(ui: &mut Ui, edit: egui::TextEdit<'_>) -> egui::Response {
    use egui::{text::CursorRange, ViewportCommand};
    // TextEdit moves its caret on *any* pointer press, before the
    // secondary click arrives. Keep a selection when pressed inside it.
    let id = ui.next_auto_id();
    let old = ui
        .input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary))
        .then(|| egui::TextEdit::load_state(ui.ctx(), id))
        .flatten();
    let mut out = edit.id(id).show(ui);
    let res = out.response;
    if let Some(prev) = old.filter(|_| res.hovered()) {
        if let (Some(before), Some(after)) = (
            prev.cursor.range(&out.galley),
            out.state.cursor.range(&out.galley),
        ) {
            if !before.is_empty() && before.contains(&after) {
                out.state.cursor.set_range(Some(before));
                out.state.clone().store(ui.ctx(), id);
                ui.ctx().request_repaint();
            }
        }
    }
    context_actions(&res, |ui| {
        let mut range = out.state.cursor.range(&out.galley);
        let selected = range.is_some_and(|r| !r.is_empty());
        for (name, key, command, enabled) in [
            ("剪切", "Ctrl+X", ViewportCommand::RequestCut, selected),
            ("复制", "Ctrl+C", ViewportCommand::RequestCopy, selected),
            ("粘贴", "Ctrl+V", ViewportCommand::RequestPaste, true),
        ] {
            if item(ui, name, key, enabled) {
                ui.ctx().send_viewport_cmd(command);
            }
        }
        ui.separator();
        if item(ui, "全选", "Ctrl+A", !out.galley.text().is_empty()) {
            range = Some(CursorRange::select_all(&out.galley));
        }
        res.request_focus();
        out.state.cursor.set_range(range);
        out.state.store(ui.ctx(), res.id);
    });
    res
}
