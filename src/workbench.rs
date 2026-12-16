use super::*;
const PAGE: usize = 256;
const FIELD: u16 = 100;
const CHOICE: u16 = 110;
const BROWSE: u16 = 120;
pub(super) struct Form {
    title: &'static str,
    hint: String,
    fields: Vec<(&'static str, String)>,
    choices: Vec<&'static str>,
    pub(super) selection: usize,
    button: &'static str,
    pub(super) file_picker: bool,
    pub(super) align: Option<bool>,
    accepted: bool,
    picks: Vec<(usize, Vec<(String, String)>)>,
    defaults: Vec<String>,
    pitch: Option<u64>,
}
impl Form {
    pub(super) fn new(title: &'static str, hint: &str, button: &'static str) -> Self {
        Self {
            title,
            hint: hint.into(),
            fields: vec![],
            choices: vec![],
            selection: 0,
            button,
            file_picker: false,
            align: None,
            accepted: false,
            picks: vec![],
            defaults: vec![],
            pitch: None,
        }
    }
    pub(super) fn field(mut self, label: &'static str, value: impl ToString) -> Self {
        self.fields.push((label, value.to_string()));
        self
    }
    pub(super) fn options(mut self, items: &[&'static str], selection: usize) -> Self {
        self.choices = items.to_vec();
        self.selection = selection;
        self
    }
    pub(super) fn str_at(&self, i: usize) -> &str {
        &self.fields[i].1
    }
    pub(super) fn num(&self, i: usize) -> io::Result<u64> {
        self.str_at(i)
            .trim()
            .parse()
            .map_err(|_| io::Error::other(format!("{} 请输入十进制非负整数。", self.fields[i].0)))
    }
    pub(super) fn pick(
        mut self,
        label: &'static str,
        value: impl ToString,
        items: &[(&str, &str)],
    ) -> Self {
        self.picks.push((
            self.fields.len(),
            items
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        ));
        self.field(label, value)
    }
    pub(super) fn field_type(mut self, t: &str, pitch: u64) -> Self {
        self.pitch = Some(pitch);
        self = self.pick(
            "数据类型",
            t,
            &[
                ("U", "U    无符号整数"),
                ("I", "I    有符号整数"),
                ("F", "F    浮点数 32 / 64 位"),
                ("HEX", "HEX  十六进制"),
                ("BIN", "BIN  二进制"),
                ("CRC16", "CRC16  CCITT-FALSE"),
            ],
        );
        let (_, items) = self.picks.last_mut().unwrap();
        for i in 0..64 {
            items.push((format!("Q{i}"), format!("Q{i}    有符号定点，{i} 位小数")));
        }
        self
    }
    fn items(&self, i: usize) -> Option<&Vec<(String, String)>> {
        self.picks.iter().find(|(j, _)| *j == i).map(|(_, v)| v)
    }
    fn memory(&self) -> &'static [usize] {
        match self.title {
            "查找全部与帧同步" => &[2],
            "同步码误码率" => &[2, 3],
            "同步码与位滑移" => &[1, 2],
            "PRBS 锁定与误码分布" => &[0, 3],
            "参考文件对齐与误码" => &[3],
            "发现同步字与帧长" => &[0, 1, 2],
            "拆分磁盘原件" => &[0],
            _ => &[],
        }
    }
    unsafe fn fill(&self, w: Hwnd, i: usize, value: &str, first: bool) {
        let h = GetDlgItem(w, FIELD as i32 + i as i32);
        if let Some(items) = self.items(i) {
            if first {
                for (_, caption) in items {
                    SendMessageW(h, CB_ADDSTRING, 0, wide(caption).as_ptr() as isize);
                }
            }
            combo(h, items.iter().position(|(k, _)| k == value).unwrap_or(0));
        } else {
            if first {
                edit_shortcuts(h, true);
                SendMessageW(h, EM_SETLIMITTEXT, 32767, 0);
            }
            set_text(h, value);
        }
    }
    pub(super) unsafe fn ask(&mut self, parent: Hwnd) -> bool {
        use dialog::{Control, BUTTON, EDIT, INPUT, LABEL, RADIO};
        self.defaults = self.fields.iter().map(|(_, s)| s.clone()).collect();
        let title = self.title;
        let key = |i: usize| format!("param.{}.{i}", title);
        let prefs = &(*app_ptr(parent)).store.prefs.global;
        if prefs.flag("params", true) {
            for &i in self.memory() {
                if let Some(val) = prefs.get(&key(i)).filter(|x| x.parse::<u64>().is_ok()) {
                    self.fields[i].1 = val.to_owned();
                }
            }
        }
        let mut controls = vec![Control::new(LABEL, 119, 0, "", [12, 10, 321, 28])];
        let mut y = 43;
        for (i, (caption, _)) in self.fields.iter().enumerate() {
            let has_file = i == 0 && self.file_picker;
            controls.push(Control::new(LABEL, 0xffff, 0, caption, [12, y + 2, 99, 14]));
            let pick = self.items(i).is_some();
            controls.push(Control::new(
                if pick { 0x85 } else { EDIT },
                FIELD + i as u16,
                if pick { COMBO | 0x200000 } else { INPUT },
                "",
                [
                    114,
                    y,
                    if has_file { 168 } else { 216 },
                    if pick { 130 } else { 16 },
                ],
            ));
            if has_file {
                controls.push(Control::new(
                    BUTTON,
                    BROWSE,
                    WS_TABSTOP,
                    "浏览…",
                    [286, y, 44, 16],
                ));
            }
            y += if self.fields.len() > 7 { 21 } else { 23 };
        }
        for (i, &s) in self.choices.iter().enumerate() {
            controls.push(Control::new(
                BUTTON,
                CHOICE + i as u16,
                RADIO | if i == 0 { 0x20000 } else { 0 },
                s,
                [114 + i as u16 * 73, y, 72, 16],
            ));
        }
        if self.align.is_some() {
            controls.push(Control::new(
                BUTTON,
                115,
                WS_TABSTOP | 0x20003,
                "字节对齐",
                [258, y, 74, 16],
            ));
        }
        if !self.choices.is_empty() {
            y += 22;
        }
        controls.push(Control::new(
            BUTTON,
            dialog::OK,
            WS_TABSTOP | 0x20001,
            self.button,
            [179, y + 4, 80, 19],
        ));
        controls.push(Control::new(
            BUTTON,
            dialog::CLOSE,
            WS_TABSTOP,
            "取消",
            [266, y + 4, 64, 19],
        ));
        if !self.memory().is_empty() {
            controls.push(Control::new(
                BUTTON,
                121,
                WS_TABSTOP,
                "恢复建议值",
                [12, y + 4, 86, 19],
            ));
        }
        let ptr = self as *mut Form as isize;
        dialog::show(parent, self.title, [342, y + 34], &controls, form_proc, ptr);
        if self.accepted {
            let prefs = &mut (*app_ptr(parent)).store.prefs.global;
            if prefs.flag("params", true) {
                for &i in self.memory() {
                    prefs.set(&key(i), self.str_at(i));
                }
            }
        }
        self.accepted
    }
}
unsafe extern "system" fn form_proc(w: Hwnd, m: u32, wp: usize, lp: isize) -> isize {
    if m == WM_INITDIALOG {
        SetWindowLongPtrW(w, GWLP_USERDATA, lp);
        let f = &*(lp as *const Form);
        set_text(GetDlgItem(w, 119), &f.hint);
        for (i, (_, value)) in f.fields.iter().enumerate() {
            f.fill(w, i, value, true);
        }
        if let Some(v) = f.align {
            SendMessageW(GetDlgItem(w, 115), BM_SETCHECK, usize::from(v), 0);
        }
        if !f.choices.is_empty() {
            SendMessageW(
                GetDlgItem(w, CHOICE as i32 + f.selection as i32),
                BM_SETCHECK,
                1,
                0,
            );
        }
        let h = GetDlgItem(w, FIELD.into());
        SetFocus(h);
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    if m == WM_COMMAND {
        match wp as u16 {
            dialog::CLOSE => {
                EndDialog(w, 0);
                return 1;
            }
            121 => {
                if let Some(f) = (GetWindowLongPtrW(w, GWLP_USERDATA) as *const Form).as_ref() {
                    for &i in f.memory() {
                        f.fill(w, i, &f.defaults[i], false);
                    }
                }
                return 1;
            }
            BROWSE => {
                if let Ok(Some(p)) = choose_path(w) {
                    set_text(GetDlgItem(w, FIELD as i32), &display_path(&p));
                }
                return 1;
            }
            dialog::OK => {
                let Some(f) = (GetWindowLongPtrW(w, GWLP_USERDATA) as *mut Form).as_mut() else {
                    return 0;
                };
                for i in 0..f.fields.len() {
                    let h = GetDlgItem(w, FIELD as i32 + i as i32);
                    f.fields[i].1 = if let Some(items) = f.items(i) {
                        items[selection(h).max(0) as usize].0.clone()
                    } else {
                        text(h)
                    };
                    if f.memory().contains(&i) && f.num(i).is_err() {
                        show_error(w, &format!("{} 需要输入十进制非负整数。", f.fields[i].0));
                        SetFocus(h);
                        SendMessageW(h, EM_SETSEL, 0, -1);
                        return 1;
                    }
                }
                if let Some(pitch) = f.pitch {
                    if let Err(e) = labui::new_field(f, pitch) {
                        show_error(w, &e.to_string());
                        return 1;
                    }
                }
                f.selection = (0..f.choices.len())
                    .find(|&i| checked(GetDlgItem(w, CHOICE as i32 + i as i32)))
                    .unwrap_or(0);
                if f.align.is_some() {
                    f.align = Some(checked(GetDlgItem(w, 115)));
                }
                f.accepted = true;
                EndDialog(w, 1);
                return 1;
            }
            _ => {}
        }
    }
    0
}
pub(super) unsafe fn output_path(w: Hwnd, name: &str, ext: &str) -> io::Result<Option<PathBuf>> {
    let mut buf = vec![0u16; 32768];
    let name = wide(name);
    buf[..name.len()].copy_from_slice(&name);
    let title = wide("另存为新文件");
    let ext = wide(ext);
    let filter = wide("所有文件\0*.*\0");
    let mut d: OpenFileName = zeroed();
    d.size = size_of::<OpenFileName>() as u32;
    d.owner = w;
    d.filter = filter.as_ptr();
    d.file = buf.as_mut_ptr();
    d.max_file = buf.len() as u32;
    d.title = title.as_ptr();
    d.default_extension = ext.as_ptr();
    d.flags = 0x80000 | 0x800 | 8;
    if GetSaveFileNameW(&mut d) == 0 {
        if CommDlgExtendedError() == 0 {
            return Ok(None);
        }
        return Err(io::Error::other("无法选择保存路径。"));
    }
    let path = PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|&i| i == 0).unwrap_or(buf.len())],
    ));
    if path.exists() {
        return Err(io::Error::other("请指定新文件名，已有文件不会被覆盖。"));
    }
    Ok(Some(path))
}
pub unsafe fn can_close(w: Hwnd, all: bool) -> bool {
    let app = &*app_ptr(w);
    let dirty = if all {
        (0..app.documents.len()).any(|i| app.document_at(i).is_some_and(|d| d.history.dirty()))
    } else {
        app.document.as_ref().is_some_and(|d| d.history.dirty())
    };
    !dirty
        || MessageBoxW(
            w,
            wide("有尚未另存的数据修改。确定放弃修改并关闭？").as_ptr(),
            wide("BitRaster").as_ptr(),
            0x134,
        ) == 6
}
pub unsafe fn button(w: Hwnd, id: i32) {
    let is = |c: C| id == c as i32;
    if is(C::ScanAll) {
        action(w, menu::SCAN);
    } else if is(C::Ber) {
        let pop = CreatePopupMenu();
        if pop.is_null() {
            return;
        }
        for (id, s) in [
            (menu::SYNC, "同步码误码率…"),
            (menu::COMPARE, "参考文件误码率…"),
        ] {
            AppendMenuW(pop, 0, id as usize, wide(s).as_ptr());
        }
        let mut p = Point {
            x: 0,
            y: scale(31, (*app_ptr(w)).dpi),
        };
        ClientToScreen((*app_ptr(w)).get(C::Ber), &mut p);
        let id = TrackPopupMenu(pop, 0x0102, p.x, p.y, 0, w, null()) as u16;
        DestroyMenu(pop);
        if id != 0 {
            action(w, id);
        }
    } else if is(C::Csv) {
        action(w, menu::EXPORT_CSV);
    } else {
        let a = &mut *app_ptr(w);
        if is(C::ApplyPeriod) {
            if a.report.as_ref().is_some_and(|r| r.kind != Kind::Search) {
                if a.page != 0 {
                    a.page = 0;
                    a.populate();
                }
                SendMessageW(a.get(C::Results), LB_SETCURSEL, 0, 0);
                a.visit_result();
            } else {
                a.apply_period();
            }
        }
        if is(C::PrevPage) || is(C::NextPage) {
            a.page = a
                .page
                .saturating_add_signed(if is(C::NextPage) { 1 } else { -1 });
            a.populate();
        }
        if is(C::HideResults) {
            a.dock = false;
            a.layout();
            SetFocus(a.active_view());
        }
    }
}

impl App {
    pub(super) unsafe fn enable_workbench(&self) {
        let idle = self.job.is_none();
        let raw = self.document.as_ref().is_some_and(|d| d.selected.is_none()) && idle;
        let editable = raw
            && !self.has_frames()
            && self
                .document
                .as_ref()
                .is_some_and(|d| d.frames.is_none() && d.frame_error.is_none());
        EnableWindow(self.get(C::Csv), i32::from(idle && self.report.is_some()));
        for c in [C::ScanAll, C::Ber] {
            EnableWindow(self.get(c), raw.into());
        }
        for (cmd, ok) in [
            (menu::SCAN, raw),
            (menu::SYNC, raw),
            (menu::COMPARE, raw),
            (menu::EXTRACT, raw),
            (menu::SAVE, editable),
            (menu::CHANGE, editable),
            (
                menu::UNDO,
                editable && self.document.as_ref().is_some_and(|d| d.history.undo()),
            ),
            (
                menu::REDO,
                editable && self.document.as_ref().is_some_and(|d| d.history.redo()),
            ),
            (menu::EXPORT_CSV, idle && self.report.is_some()),
            (menu::REOPEN, self.report.is_some()),
        ] {
            self.menus.enable(cmd, ok);
        }
    }
    pub(super) unsafe fn show_report(&mut self, report: Report) {
        self.report = Some(Arc::new(report));
        self.page = 0;
        self.dock = true;
        self.side_open = false;
        set_text(self.get(C::Tools), "分析面板");
        self.set_enabled();
        self.layout();
        self.populate();
        self.say(if self.report.as_ref().is_some_and(|r| r.rows.is_empty()) {
            "分析完成"
        } else {
            "分析完成   ·   双击结果定位"
        });
    }
    unsafe fn populate(&mut self) {
        let Some(r) = self.report.as_ref() else {
            return;
        };
        let pages = r.rows.len().div_ceil(PAGE).max(1);
        self.page = self.page.min(pages - 1);
        let summary = match r.kind {
            Kind::Search => {
                let best = r.period.map_or_else(
                    || "相邻间距不足或并列，未推断帧长".into(),
                    |p| {
                        format!(
                            "最常见间距 {p} 位    ·    出现 {} 次    ·    异常间距 {}",
                            r.frequency, r.anomalous
                        )
                    },
                );
                format!("同步字   {} 处    ·    {best}", r.total)
            }
            _ => {
                let name = if r.kind == Kind::Sync {
                    "同步码 BER"
                } else {
                    "参考文件 BER"
                };
                let rate = r.rate().unwrap_or(0.0);
                format!(
                    "{name}    {} / {} 位    =    {rate:.7e}    ({:.6}%)",
                    r.errors,
                    r.compared,
                    rate * 100.
                )
            }
        };
        set_text(self.get(C::Summary), &summary);
        set_text(self.get(C::Scope), &r.note);
        set_text(
            self.get(C::PageNum),
            &format!("{} / {pages}", self.page + 1),
        );
        let search = r.kind == Kind::Search;
        set_text(
            self.get(C::ApplyPeriod),
            if search {
                "按间距对齐"
            } else {
                "定位首错"
            },
        );
        EnableWindow(
            self.get(C::ApplyPeriod),
            i32::from(if search {
                r.period.is_some_and(|p| p <= i64::MAX as u64)
            } else {
                !r.rows.is_empty()
            }),
        );
        EnableWindow(self.get(C::PrevPage), i32::from(self.page > 0));
        EnableWindow(self.get(C::NextPage), i32::from(self.page + 1 < pages));
        let list = self.get(C::Results);
        SendMessageW(list, 0x000b, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        for i in self.page * PAGE..((self.page + 1) * PAGE).min(r.rows.len()) {
            SendMessageW(
                list,
                LB_ADDSTRING,
                0,
                wide(&r.rows[i].pos.to_string()).as_ptr() as isize,
            );
        }
        if r.rows.is_empty() {
            SendMessageW(list, LB_ADDSTRING, 0, wide("无结果").as_ptr() as isize);
        }
        SendMessageW(list, 0x000b, 1, 0);
        InvalidateRect(list, null(), 1);
        InvalidateRect(self.get(C::ColHead), null(), 1);
    }
    unsafe fn apply_period(&mut self) {
        let Some(rep) = &self.report else { return };
        let Some(p) = rep
            .period
            .filter(|p| rep.kind == Kind::Search && *p <= i64::MAX as u64)
        else {
            return;
        };
        self.width = p as usize;
        self.frame_origin = rep.first_pos;
        self.offset = rep.first_pos;
        self.stride = 1;
        self.clear_marks();
        self.caret = Some(self.frame_origin);
        set_text(self.get(C::Width), &p.to_string());
        set_text(self.get(C::Step), "1");
        self.update_offset_input(true);
        self.set_enabled();
        self.refresh();
        self.say("已按首个命中和最常见间距对齐，可检查其余异常行。");
    }
    pub(super) unsafe fn visit_result(&mut self) {
        let Ok(index) = usize::try_from(SendMessageW(self.get(C::Results), LB_GETCURSEL, 0, 0))
        else {
            return;
        };
        let Some(row) = self
            .report
            .as_ref()
            .and_then(|r| r.rows.get(self.page * PAGE + index))
            .copied()
        else {
            return;
        };
        let bit = row.first.unwrap_or(row.pos);
        if let Some(report) = self.report.as_ref().filter(|r| r.kind == Kind::Sync) {
            if let Some(pitch) = report.period.filter(|&p| p <= i64::MAX as u64) {
                self.width = pitch as usize;
                self.frame_origin = report.first_pos;
                set_text(self.get(C::Width), &pitch.to_string());
            }
        }
        self.view = View::Bitmap;
        combo(self.get(C::Format), 0);
        self.stride = 1;
        set_text(self.get(C::Step), "1");
        if bit < self.frame_origin {
            self.frame_origin = 0;
        }
        self.offset = self.frame_origin + (bit - self.frame_origin) / self.pitch() * self.pitch();
        self.column = 0;
        self.select = None;
        self.hit = Some(bit..bit + if row.first.is_some() { 1 } else { row.span });
        self.update_offset_input(true);
        self.layout();
        self.reveal(bit);
        self.set_enabled();
        self.refresh();
        SetFocus(self.active_view());
        self.say(&format!("已定位到第 {bit} 位"));
    }
    pub(super) unsafe fn changed(&mut self, at: u64) {
        let len = self.document.as_ref().unwrap().raw.bit_len();
        let at = at.min(len.saturating_sub(1));
        self.clear_marks();
        self.frame_origin = self.frame_origin.min(at);
        self.offset = self.frame_origin + (at - self.frame_origin) / self.pitch() * self.pitch();
        if len != 0 {
            self.reveal(at);
        }
        self.sync_document_controls();
        self.say(&format!("当前数据 {len} 位   ·   Ctrl+Shift+S 另存为"));
    }
    pub(super) fn region(&self) -> Region {
        let pitch = self.pitch();
        let step = self.sample_stride();
        if matches!(self.view, View::Bitmap) {
            if let Some(sel) = self.select {
                if sel.rect {
                    let phase = self.frame_origin % pitch;
                    let (a, b) = (
                        sel.first.saturating_sub(phase),
                        sel.last.saturating_sub(phase),
                    );
                    let col = (a % pitch).min(b % pitch);
                    return Region {
                        start: phase + a.min(b) / pitch * pitch + col,
                        pitch,
                        width: (a % pitch).abs_diff(b % pitch) / step + 1,
                        step,
                        rows: (a / pitch).abs_diff(b / pitch) + 1,
                    };
                }
                let range = sel.bounds();
                let span = range.end - range.start;
                return Region {
                    start: range.start,
                    pitch: span,
                    width: span,
                    step: 1,
                    rows: 1,
                };
            }
        }
        Region {
            start: self.frame_origin,
            pitch,
            width: self.width as u64,
            step,
            rows: 0,
        }
    }
}
pub unsafe fn action(w: Hwnd, cmd: u16) {
    if let Err(e) = run(w, cmd) {
        show_error(w, &e.to_string());
    }
}
unsafe fn run(w: Hwnd, cmd: u16) -> io::Result<()> {
    let app = &mut *app_ptr(w);
    if cmd == menu::REOPEN {
        if app.report.is_some() {
            app.dock = true;
            app.layout();
            app.populate();
        }
        return Ok(());
    }
    if app.job.is_some() {
        app.say("请先等待当前任务完成，或按 Esc 取消。");
        return Ok(());
    }
    if cmd == menu::EXPORT_CSV {
        let Some(r) = app.report.clone() else {
            return Ok(());
        };
        if let Some(path) = output_path(w, "analysis.csv", "csv")? {
            (&mut *app_ptr(w)).start_job("正在导出结果…   Esc 取消", move |stop| {
                studio::create_output(&path, |out| r.csv_cancel(out, stop))?;
                Ok(JobOutput::Written(
                    format!("已导出 CSV   ·   {}", display_path(&path)),
                    false,
                ))
            });
        }
        return Ok(());
    }
    let Some(doc) = &app.document else {
        return Ok(());
    };
    if doc.selected.is_some() {
        return Err(io::Error::other("请先切换到原始数据模式。"));
    }
    let rev = doc.history.current();
    let fmt = app.format;
    let start = app.frame_origin;
    let pitch = app.pitch();
    let input = text(app.get(C::Pattern));
    let radix = usize::from(selection(app.get(C::FindKind)) == 1);
    let scan_start = if checked(app.get(C::Whole)) { 0 } else { start };
    let received = match (fmt.order, fmt.invert) {
        (bitraster::BitOrder::Msb, false) => "高位在前",
        (bitraster::BitOrder::Msb, true) => "高位在前、反相",
        (bitraster::BitOrder::Lsb, false) => "低位在前",
        (bitraster::BitOrder::Lsb, true) => "低位在前、反相",
    };
    if matches!(cmd, menu::CHANGE | menu::UNDO | menu::REDO | menu::SAVE)
        && (doc.frames.is_some() || doc.frame_error.is_some())
    {
        return Err(io::Error::other("带帧索引的容器请先提取为普通二进制文件。"));
    }
    match cmd {
        menu::SCAN | menu::SYNC => {
            let scan = cmd == menu::SCAN;
            let align = checked(app.get(C::Aligned));
            let mut f = if scan {
                Form::new(
                    "查找全部与帧同步",
                    "? 可忽略一个十六进制数位或一个二进制位。允许错误仅统计已知位。",
                    "查找全部",
                )
                .field("同步字", &input)
                .field("起始位（十进制）", scan_start)
                .field("允许错误位数", 0)
                .options(&["十六进制", "二进制"], radix)
            } else {
                Form::new(
                    "同步码误码率",
                    "按固定位置比较每个完整码字，? 位不计。包含未命中的码字。此结果只代表已知位。",
                    "开始统计",
                )
                .field("已知码", &input)
                .field("首个码起始位", start)
                .field("帧长（位）", pitch)
                .field("码字数（0 全部）", 0)
                .options(&["十六进制", "二进制"], radix)
            };
            if scan {
                f.align = Some(align);
            }
            f.hint.push_str(&format!("  接收端{received}。"));
            if !f.ask(w) {
                return Ok(());
            }
            let code = Code::parse(f.str_at(0), f.selection != 1)?;
            let at = f.num(1)?;
            let arg = f.num(2)?;
            let n = if scan { 0 } else { f.num(3)? };
            let app = &mut *app_ptr(w);
            set_text(app.get(C::Pattern), f.str_at(0));
            combo(app.get(C::FindKind), usize::from(f.selection == 1));
            if scan {
                SendMessageW(
                    app.get(C::Aligned),
                    BM_SETCHECK,
                    usize::from(f.align == Some(true)),
                    0,
                );
            }
            app.report = None;
            app.dock = false;
            app.layout();
            app.start_job("正在逐位分析…   Esc 取消", move |stop| {
                let mut b = rev.reader()?;
                let report = if scan {
                    studio::search(&mut b, fmt, &code, at, arg, f.align == Some(true), stop)?
                } else {
                    studio::sync_ber(&mut b, fmt, &code, at, arg, n, stop)?
                };
                Ok(JobOutput::Analysis(report))
            });
        }
        menu::COMPARE => {
            let mut f=Form::new("参考文件误码率",&format!("先对齐两端。接收端{received}，参考文件按高位在前读取。长度 0 取共同可用范围，不自动补位或重同步。"),"逐位比较")
        .field("参考文件","").field("接收起始位",start).field("参考起始位",0).field("比较长度（位）",0);
            f.file_picker = true;
            if !f.ask(w) {
                return Ok(());
            }
            let path = PathBuf::from(f.str_at(0).trim().trim_matches('"'));
            let (rx, tx, count) = (f.num(1)?, f.num(2)?, f.num(3)?);
            let reference = Binary::new(File::open(&path)?)?;
            let app = &mut *app_ptr(w);
            app.report = None;
            app.dock = false;
            app.layout();
            app.start_job("正在比较参考文件…   Esc 取消", move |stop| {
                let mut reference = reference;
                Ok(JobOutput::Analysis(studio::reference_ber(
                    &mut rev.reader()?,
                    &mut reference,
                    fmt,
                    rx,
                    tx,
                    count,
                    stop,
                )?))
            });
        }
        menu::CHANGE => {
            if fmt != BitFormat::default() || app.sample_stride() != 1 {
                return Err(io::Error::other(
                    "请关闭低位在前和反相，并将步进设为 1 再编辑。",
                ));
            }
            let range = app
                .select
                .filter(|s| !s.rect && matches!(app.view, View::Bitmap))
                .map(|s| s.bounds());
            let at = range
                .as_ref()
                .map_or(app.caret.unwrap_or(app.offset), |r| r.start);
            let mut f=Form::new("编辑数据副本","替换时指定原位数，填 0 按输入长度覆盖。插入不删除原位。删除时填写位数。仅影响当前文档，原文件保持不变。","应用修改")
            .field("新数据","").field("起始位（十进制）",at).field("原位数 / 删除位数",range.map_or(0,|r|r.end-r.start)).options(&["覆盖","插入","删除"],0);
            f.hint.push_str("  默认 HEX，位串加 0b。");
            if !f.ask(w) {
                return Ok(());
            }
            let val = f.str_at(0).trim();
            let pos = f.num(1)?;
            let new = if f.selection == 2 {
                None
            } else if let Some(s) = val.strip_prefix("0b") {
                Some(studio::literal(s, false)?)
            } else {
                Some(studio::literal(val, true)?)
            };
            let mut remove = f.num(2)?;
            if f.selection == 1 {
                remove = 0;
            } else if f.selection == 0 && remove == 0 {
                remove = new.as_ref().unwrap().bit_len() as u64;
            }
            let revision = rev.edit(pos, remove, new)?;
            let app = &mut *app_ptr(w);
            let doc = app.document.as_mut().unwrap();
            doc.raw = doc.history.commit(revision)?;
            app.changed(pos);
        }
        menu::UNDO | menu::REDO => {
            let at = app.caret.unwrap_or(0);
            let doc = app.document.as_mut().unwrap();
            if (cmd == menu::UNDO && !doc.history.undo())
                || (cmd == menu::REDO && !doc.history.redo())
            {
                return Ok(());
            }
            doc.raw = doc.history.step(cmd == menu::REDO)?;
            app.changed(at);
        }
        menu::EXTRACT | menu::SAVE => {
            let save = cmd == menu::SAVE;
            let region = if save {
                Region {
                    start: 0,
                    width: rev.bits,
                    pitch: rev.bits,
                    step: 1,
                    rows: 1,
                }
            } else {
                let reg = app.region();
                let mut f=Form::new("提取数据",&format!("按当前位序逐行拼接，不足整字节时仅在末尾补 0。接收端{received}。起点加帧头长度、缩小每行提取位数可去除帧头尾。"),"选择文件…")
                .field("起始位（十进制）",reg.start).field("行距（位）",reg.pitch).field("每行提取位数",reg.width).field("取位步进",reg.step).field("行数（0 全部）",reg.rows);
                if !f.ask(w) {
                    return Ok(());
                }
                let r = Region {
                    start: f.num(0)?,
                    pitch: f.num(1)?,
                    width: f.num(2)?,
                    step: f.num(3)?,
                    rows: f.num(4)?,
                };
                r.dimensions(rev.bits)?;
                r
            };
            if let Some(path) =
                output_path(w, if save { "edited.bin" } else { "payload.bin" }, "bin")?
            {
                (&mut *app_ptr(w)).start_job("正在写入新文件…   Esc 取消", move |stop| {
                    let bits = studio::create_output(&path, |out| {
                        if save && rev.bits == 0 {
                            return Ok(0);
                        }
                        region.write(
                            &mut rev.reader()?,
                            if save { BitFormat::default() } else { fmt },
                            out,
                            stop,
                        )
                    })?;
                    Ok(JobOutput::Written(
                        format!(
                            "已写入 {bits} 位，尾部补 {} 位  ·  {}",
                            (8 - bits % 8) % 8,
                            display_path(&path)
                        ),
                        save,
                    ))
                });
            }
        }
        _ => {}
    }
    Ok(())
}
