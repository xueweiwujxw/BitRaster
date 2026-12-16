use super::*;
use bitraster::prefs::{Display, Store, Values, ZOOMS};
use dialog::{Control, BUTTON, EDIT, INPUT, LABEL};
const PICK: u16 = 0x85;
pub(crate) const SAVE_TICK: usize = 84;
pub(crate) const PREF: u16 = 2400;
pub(crate) const HELP: u16 = 2401;
pub(crate) const SAMPLE: u16 = 2402;
pub(crate) const CONTINUE: u16 = 2403;
pub(crate) const PIN: u16 = 2404;
pub(crate) const FOLLOW: u16 = 2405;
pub(crate) const CLEAR: u16 = 2406;
pub(crate) const EXPORT: u16 = 2407;
pub(crate) const IMPORT: u16 = 2408;
pub(crate) const RESET: u16 = 2409;

#[repr(C)]
#[derive(Default)]
struct Placement {
    length: u32,
    flags: u32,
    show: u32,
    min: Point,
    max: Point,
    normal: Rect,
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowPlacement(hwnd: Hwnd, placement: *mut Placement) -> i32;
}
pub(super) fn load() -> Store {
    let folder = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("BitRaster");
    Store::load(&folder.join("settings.v1"))
}
unsafe fn check(h: Hwnd, b: bool) {
    SendMessageW(h, BM_SETCHECK, b as usize, 0);
}
pub(super) unsafe fn choices(h: Hwnd, labels: &[&str], cur: usize) {
    for label in labels {
        SendMessageW(h, CB_ADDSTRING, 0, wide(label).as_ptr() as isize);
    }
    combo(h, cur.min(labels.len().saturating_sub(1)));
}
fn view_mode(mode: usize) -> View {
    match mode {
        0 => View::Bitmap,
        1 => View::Binary,
        2 => View::Hex,
        3 => View::Text,
        _ => DEFAULT_VIEW,
    }
}
impl App {
    fn display_style(&self) -> Display {
        Display {
            width: self.width,
            stride: self.stride,
            mode: self.view_index(),
            unit: self.offsets as usize,
            zoom: self.zoom_index().max(0) as usize,
            grid: self.guides,
            lsb: self.format.order == bitraster::BitOrder::Lsb,
            invert: self.format.invert,
        }
    }
    unsafe fn style(&mut self, p: Display) {
        self.width = p.width;
        self.stride = p.stride;
        self.view = view_mode(p.mode);
        self.offsets = OffsetFormat::ALL[p.unit];
        combo(self.get(C::OffsetUnit), p.unit);
        self.zoom = ZOOMS[p.zoom];
        self.guides = p.grid;
        self.format = view::bit_format(p.lsb, p.invert);
        self.shown_origin = None;
    }
    unsafe fn read_search(&mut self, v: &Values) {
        for (c, k, max) in [(C::FindKind, "kind", 2), (C::PeriodFrom, "from", 2)] {
            combo(self.get(c), v.num(k, 0, max) as usize)
        }
        for (c, k) in [(C::Aligned, "aligned"), (C::Whole, "whole")] {
            check(self.get(c), v.flag(k, false))
        }
        set_text(self.get(C::Pattern), v.get("pattern").unwrap_or(""));
        for (c, k, d) in [(C::Rows, "rows", 30), (C::Stable, "stable", 2)] {
            set_text(
                self.get(c),
                &v.num(k, d, i64::MAX as u64).max(1).to_string(),
            );
        }
    }
    unsafe fn write_search(&self) -> Values {
        let mut v = Values::default();
        for (c, k) in [(C::FindKind, "kind"), (C::PeriodFrom, "from")] {
            v.set(k, selection(self.get(c)));
        }
        for (c, k) in [(C::Aligned, "aligned"), (C::Whole, "whole")] {
            v.set(k, checked(self.get(c)))
        }
        v.set("pattern", text(self.get(C::Pattern)));
        for (c, k) in [(C::Rows, "rows"), (C::Stable, "stable")] {
            v.set(k, text(self.get(c)));
        }
        v
    }
    pub(super) unsafe fn init_settings(&mut self) {
        let v = self.store.prefs.global.clone();
        self.style(v.open_style());
        self.group_open = v.flag("group", true);
        self.lab.dark = v.flag("dark", false);
        self.lab.colors = v.num("colors", 0, 3) as usize;
        self.lab.height = v.num("height", 260, 8192).max(214) as i32;
        self.read_search(&v.child("search"));
        self.recent = self.store.prefs.recent.iter().map(PathBuf::from).collect();
        self.update_recent();
        self.sync_document_controls();
        if let Some(warn) = &self.store.warning {
            self.say(warn);
        }
        SetTimer(self.window, SAVE_TICK, 2500, null_mut());
    }
    pub(super) unsafe fn update_recent(&mut self) {
        self.menus
            .recent(self.recent.iter().map(|p| display_path(p)));
        self.menus.enable(CONTINUE, !self.recent.is_empty());
    }
    pub(super) unsafe fn restore_size(&self, work: &Rect) -> Option<bool> {
        let a = &self.store.prefs.global;
        if !a.flag("window", true) {
            return None;
        }
        let v = a
            .get("size")?
            .split(' ')
            .map(str::parse::<i32>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if v.len() != 3 || !(1000..=32768).contains(&v[0]) || !(670..=32768).contains(&v[1]) {
            return None;
        }
        let (aw, ah) = (work.right - work.left, work.bottom - work.top);
        let (w, h) = (scale(v[0], self.dpi).min(aw), scale(v[1], self.dpi).min(ah));
        MoveWindow(
            self.window,
            work.left + (aw - w) / 2,
            work.top + (ah - h) / 2,
            w,
            h,
            0,
        );
        Some(v[2] != 0)
    }
    unsafe fn capture(&mut self) {
        let mut geometry = Placement {
            length: size_of::<Placement>() as u32,
            ..Default::default()
        };
        let dims = if GetWindowPlacement(self.window, &mut geometry) != 0 {
            let r = geometry.normal;
            let w = ((r.right - r.left) * 96 + self.dpi / 2) / self.dpi;
            let h = ((r.bottom - r.top) * 96 + self.dpi / 2) / self.dpi;
            (w >= 1000 && h >= 670).then(|| {
                format!(
                    "{w} {h} {}",
                    u8::from(geometry.show == 3 || geometry.flags & 2 != 0)
                )
            })
        } else {
            None
        };
        let s = self.display_style().save();
        let search = self.write_search();
        let global = &mut self.store.prefs.global;
        if let Some(size) = dims {
            if global.flag("window", true) {
                global.set("size", size);
            }
        }
        global.set("group", self.group_open);
        global.set("dark", self.lab.dark);
        global.set("colors", self.lab.colors);
        global.set("height", self.lab.height);
        if global.flag("params", true) {
            global.set("search", search.encode());
        }
        let Some(doc) = &self.document else { return };
        if !doc.project {
            global.set("last", s.encode());
            global.set("last_side", self.side_open);
        }
        if !global.flag("remember", true) || doc.history.undo() || doc.history.dirty() {
            return;
        }
        let mut v = s;
        v.set("origin", self.frame_origin);
        v.set("top", self.offset);
        v.set("col", self.column);
        if let Some(pos) = self.caret {
            v.set("cursor", pos)
        }
        v.set("frame", doc.frame_number);
        v.set("framed", doc.selected.is_some());
        v.set("side", self.side_open);
        v.set("lab", self.lab.open);
        v.set("page", self.lab.page);
        v.set("fixed", self.lab.fixed);
        let lab = &doc.lab;
        v.set("layer", if lab.mode < 5 { lab.mode } else { 0 });
        v.set("base", lab.base);
        v.set("fields", lab.template());
        v.set("active", lab.active);
        if global.flag("params", true) {
            v.set("recipe", &lab.chain);
        }
        let mut marks = String::new();
        for (p, m) in &lab.marks {
            use std::fmt::Write;
            let _ = writeln!(marks, "{p} {m}");
        }
        v.set("marks", marks);
        self.store
            .prefs
            .remember(&display_path(&doc.path), &doc.revision, v);
    }
    pub(super) unsafe fn persist(&mut self) {
        self.capture();
        if let Err(e) = self.store.flush() {
            if !self.save_failed {
                self.say(&format!("设置未保存  ·  {e}"));
                self.save_failed = true;
            }
        } else {
            self.save_failed = false;
        }
    }
    pub(super) unsafe fn resume_view(&mut self) {
        let Some(d) = self.document.as_ref() else {
            return;
        };
        let state = self
            .store
            .prefs
            .lookup(&display_path(&d.path), &d.revision)
            .cloned();
        let g = &self.store.prefs.global;
        let style = state
            .as_ref()
            .map(Values::display)
            .unwrap_or_else(|| g.open_style());
        self.side_open = g.flag("last_side", false);
        self.lab.open = false;
        self.lab.page = 0;
        self.lab.fixed = false;
        self.style(style);
        if let Some(v) = state {
            let doc = self.document.as_mut().unwrap();
            if doc.frames.is_some() {
                if v.flag("framed", true) {
                    let _ = doc.select_frame(v.num("frame", 0, u32::MAX as u64) as u32);
                } else {
                    doc.selected = None;
                }
            }
            let bits = doc.bit_range().1;
            let pitch = self.width as u64 * if style.mode == 0 { self.stride } else { 1 };
            (self.frame_origin, self.offset, self.caret) = v.valid_location(bits, pitch);
            self.column = v.num("col", 0, (self.width - 1) as u64) as usize;
            self.side_open = v.flag("side", false);
            self.lab.open = v.flag("lab", false) && doc.selected.is_none();
            self.lab.page = v.num("page", 0, 5) as usize;
            self.lab.fixed = v.flag("fixed", false);
            let lab = &mut doc.lab;
            lab.mode = v.num("layer", 0, 4) as usize;
            lab.base = v.num("base", 0, doc.raw.bit_len().saturating_sub(1));
            lab.fields = bitraster::lab::Settings::fields_from(
                v.get("fields").unwrap_or(""),
                i64::MAX as u64,
            )
            .unwrap_or_default();
            lab.active = v.num("active", 0, lab.fields.len().saturating_sub(1) as u64) as usize;
            lab.chain = v.get("recipe").unwrap_or_default().to_owned();
            lab.marks = v
                .get("marks")
                .unwrap_or_default()
                .lines()
                .filter_map(|l| {
                    let (pos, m) = l.split_once(' ')?;
                    let p = pos.parse::<u64>().ok()?;
                    (p < doc.raw.bit_len()).then(|| (p, m.to_owned()))
                })
                .collect();
        }
    }
    pub(super) unsafe fn touch(&mut self) {
        let Some(d) = &self.document else { return };
        self.store.prefs.touch(&display_path(&d.path));
        self.recent = self.store.prefs.recent.iter().map(PathBuf::from).collect();
        self.update_recent();
    }
    unsafe fn restore_defaults(&mut self, style: Display) {
        self.style(style);
        self.clear_marks();
        self.restore_row_phase();
        self.caret = Some(self.offset);
        self.sync_document_controls();
    }
    pub(super) unsafe fn resume_last(&mut self, automatic: bool) {
        if automatic && !self.store.prefs.global.flag("resume", false) {
            return;
        }
        if let Some(path) = self.recent.first().cloned() {
            if automatic
                && !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
            {
                return;
            }
            if path.is_file() {
                self.open(&path);
            } else {
                self.say("上次文件已移动或不可访问。请重新打开。");
            }
        }
    }
}

const FLAGS: [(i32, &str, bool); 5] = [
    (414, "remember", true),
    (415, "params", true),
    (416, "recent", true),
    (417, "resume", false),
    (418, "window", true),
];
struct Options {
    v: Values,
    style: Display,
    current: Display,
    apply: bool,
    ok: bool,
    busy: bool,
}
unsafe fn load_style(w: Hwnd, s: Display) {
    let h = |i| GetDlgItem(w, i);
    combo(h(401), s.mode);
    combo(h(402), s.unit);
    combo(h(403), s.zoom);
    set_text(h(404), &s.width.to_string());
    set_text(h(405), &s.stride.to_string());
    for (i, x) in [(406, s.grid), (407, s.lsb), (408, s.invert)] {
        check(h(i), x)
    }
}
unsafe extern "system" fn options_proc(w: Hwnd, m: u32, wp: usize, lp: isize) -> isize {
    let h = |i| GetDlgItem(w, i);
    if m == WM_INITDIALOG {
        SetWindowLongPtrW(w, GWLP_USERDATA, lp);
        let d = &mut *(lp as *mut Options);
        choices(
            h(400),
            &["沿用上次显示", "固定下方参数"],
            usize::from(d.v.flag("pinned", false)),
        );
        choices(h(401), &menu::VIEW_LABELS, d.style.mode);
        choices(h(402), &OffsetFormat::LABELS, d.style.unit);
        choices(
            h(403),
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
            d.style.zoom,
        );
        for i in [404, 405] {
            edit_shortcuts(h(i), true);
            SendMessageW(h(i), EM_SETLIMITTEXT, 20, 0);
        }
        load_style(w, d.style);
        for (i, k, b) in FLAGS {
            check(h(i), d.v.flag(k, b))
        }
        EnableWindow(h(417), checked(h(416)) as i32);
        d.busy = false;
        return 1;
    }
    if m != WM_COMMAND {
        return 0;
    }
    let Some(d) = (GetWindowLongPtrW(w, GWLP_USERDATA) as *mut Options).as_mut() else {
        return 0;
    };
    if d.busy {
        return 0;
    }
    let id = wp as u16;
    let event = wp >> 16;
    match id {
        2 => {
            EndDialog(w, 0);
        }
        400 if event == 1 => {
            d.busy = true;
            load_style(
                w,
                if selection(h(400)) == 0 {
                    d.current
                } else {
                    d.style
                },
            );
            d.busy = false;
        }
        401..=403 if event == 1 => combo(h(400), 1),
        404 | 405 if event == 0x300 => combo(h(400), 1),
        406..=408 if event == 0 => combo(h(400), 1),
        409 => {
            d.busy = true;
            load_style(w, d.current);
            combo(h(400), 1);
            d.busy = false;
        }
        410 => {
            d.busy = true;
            load_style(w, Values::default().display());
            combo(h(400), 1);
            d.busy = false;
        }
        416 => {
            let b = checked(h(416));
            if !b {
                check(h(417), false);
            }
            EnableWindow(h(417), b as i32);
        }
        1 => {
            let stride = text(h(405)).trim().parse::<u64>().unwrap_or(0);
            let width = text(h(404)).trim().parse::<usize>().unwrap_or(0);
            if stride == 0 || width == 0 || width > view::max_frame_columns(stride) {
                set_text(h(420), "列数和步进须为正整数，乘积不能超出 63 位范围。");
                SetFocus(h(if stride == 0 { 405 } else { 404 }));
                return 1;
            }
            d.style = Display {
                mode: selection(h(401)).max(0) as usize,
                unit: selection(h(402)).max(0) as usize,
                zoom: selection(h(403)).max(0) as usize,
                width,
                stride,
                grid: checked(h(406)),
                lsb: checked(h(407)),
                invert: checked(h(408)),
            };
            let pinned = selection(h(400)) == 1;
            d.v.set("pinned", pinned);
            if pinned {
                d.v.set("preset", d.style.save().encode());
            }
            for (i, k, _) in FLAGS {
                d.v.set(k, checked(h(i)));
            }
            d.apply = checked(h(411));
            d.ok = true;
            EndDialog(w, 1);
        }
        _ => return 0,
    }
    1
}
unsafe fn options(a: &mut App) {
    let mut data = Options {
        v: a.store.prefs.global.clone(),
        current: a.display_style(),
        style: a.store.prefs.global.open_style(),
        ok: false,
        apply: false,
        busy: true,
    };
    if !data.v.flag("pinned", false) {
        data.style = data.current;
    }
    let c = Control::new;
    let list=[
        c(LABEL,0xffff,0,"新文件的显示方式",[14,11,147,14]),
        c(PICK,400,COMBO,"",[155,8,119,75]),
        c(BUTTON,409,WS_TABSTOP,"用当前值",[288,8,65,16]),
        c(BUTTON,410,WS_TABSTOP,"用初始值",[359,8,65,16]),
        c(LABEL,0xffff,0,"视图",[14,39,39,14]),c(PICK,401,COMBO,"",[56,36,149,104]),
        c(LABEL,0xffff,0,"偏移单位",[220,39,64,14]),c(PICK,402,COMBO,"",[285,36,139,95]),
        c(LABEL,0xffff,0,"列数",[14,64,39,14]),c(EDIT,404,INPUT,"",[56,61,80,16]),
        c(LABEL,0xffff,0,"步进",[147,64,35,14]),c(EDIT,405,INPUT,"",[182,61,62,16]),
        c(LABEL,0xffff,0,"缩放",[254,64,31,14]),c(PICK,403,COMBO,"",[285,61,139,132]),
        c(BUTTON,406,CHECK,"显示网格",[14,86,83,15]),
        c(BUTTON,407,CHECK,"低位在前",[108,86,76,15]),c(BUTTON,408,CHECK,"反相",[195,86,66,15]),
        c(BUTTON,411,CHECK,"同时应用到当前文件",[268,86,156,15]),
        c(LABEL,420,0,"更改参数会切换到固定模式。再次打开同一文件时，优先恢复它的进度。",[14,109,414,23]),
        c(BUTTON,414,CHECK,"按文件记住视图、偏移、字段、书签和分析区（最近 24 份）",[14,135,410,15]),
        c(BUTTON,415,CHECK,"记住查找内容和分析参数",[14,157,211,15]),
        c(BUTTON,418,CHECK,"记住窗口大小和最大化状态",[235,157,192,15]),
        c(BUTTON,416,CHECK,"显示最近文件和继续上次入口",[14,179,211,15]),
        c(BUTTON,417,CHECK,"启动时打开上次的本地文件",[235,179,193,15]),
        c(LABEL,0xffff,0,"设置自动保存在 %LOCALAPPDATA%\\BitRaster。关闭记忆项并保存会清空对应记录。编辑的数据请单独另存。",[14,204,412,27]),
        c(BUTTON,1,WS_TABSTOP|1,"保存设置",[274,236,78,19]),
        c(BUTTON,2,WS_TABSTOP,"取消",[360,236,64,19]),
    ];
    dialog::show(
        a.window,
        "偏好设置",
        [438, 267],
        &list,
        options_proc,
        &mut data as *mut _ as isize,
    );
    if data.ok {
        a.store.prefs.global = data.v;
        a.store.prefs.privacy();
        if !a.store.prefs.global.flag("recent", true) {
            a.recent.clear();
            a.update_recent();
        }
        if data.apply || a.document.is_none() {
            a.restore_defaults(data.style);
        } else {
            a.layout();
        }
        a.persist();
        if !a.save_failed {
            a.say("偏好设置已保存");
        }
    }
}
unsafe fn preset(a: &mut App, write: bool) -> io::Result<()> {
    if write {
        let mut v = a.display_style().save();
        v.set("colors", a.lab.colors);
        v.set("dark", a.lab.dark);
        if let Some(d) = &a.document {
            v.set("fields", d.lab.template());
        }
        if let Some(path) = workbench::output_path(a.window, "view.brview", "brview")? {
            let text = format!("BRVIEW1\n{}", v.encode());
            use std::io::Write;
            studio::create_output(&path, |f| f.write_all(text.as_bytes()))?;
            a.say("显示参数与字段模板已导出，不含文件路径和书签");
        }
    } else if let Some(p) = choose_path(a.window)? {
        if p.metadata()?.len() > 4194304 {
            return Err(io::Error::other("预设文件过大。"));
        }
        let src = std::fs::read_to_string(p)?;
        let v = Values::parse(
            src.strip_prefix("BRVIEW1\n")
                .ok_or_else(|| io::Error::other("请选择 .brview 显示预设。"))?,
        );
        let style = v.display();
        let fields = bitraster::lab::Settings::fields_from(
            v.get("fields").unwrap_or_default(),
            i64::MAX as u64,
        )?;
        if !fields.is_empty() {
            let Some(d) = a.document.as_mut() else {
                return Err(io::Error::other("该预设含字段，请先打开目标数据文件。"));
            };
            if !d.lab.fields.is_empty()
                && !confirm(a.window, "预设中的字段会替换当前字段定义。继续应用吗？")
            {
                return Ok(());
            }
            d.lab.fields = fields;
            d.lab.active = 0;
            if style.mode == 0 {
                d.lab.mode = 4;
                a.lab.open = true;
                a.lab.page = 1;
            }
        }
        a.lab.colors = v.num("colors", 0, 3) as usize;
        a.lab.dark = v.flag("dark", false);
        a.store.prefs.global.set("preset", style.save().encode());
        a.store.prefs.global.set("pinned", true);
        a.restore_defaults(style);
        a.persist();
        if !a.save_failed {
            a.say("已应用预设并固定新文件显示参数");
        }
    }
    Ok(())
}
unsafe fn confirm(w: Hwnd, s: &str) -> bool {
    MessageBoxW(w, wide(s).as_ptr(), wide("BitRaster").as_ptr(), 0x124) == 6
}
pub(super) unsafe fn command(w: Hwnd, id: u16) {
    let a = &mut *app_ptr(w);
    if id == HELP {
        guide::show(w);
        return;
    }
    if a.job.is_some() {
        a.say("请等待当前任务完成，或按 Esc 取消");
        return;
    }
    match id {
        PREF => options(a),
        SAMPLE => {
            if let Ok(exe) = std::env::current_exe() {
                let mut p = exe.with_file_name("samples/telemetry.brproj");
                if !p.is_file() {
                    p = std::path::PathBuf::from("samples/telemetry.brproj");
                }
                if p.is_file() {
                    a.open(&p);
                } else {
                    show_error(w,"请完整解压安装包，确保 telemetry.brproj 和 telemetry.bin 在 samples 目录中。");
                }
            }
        }
        CONTINUE => a.resume_last(false),
        PIN | FOLLOW => {
            let style = a.display_style().save();
            let global = &mut a.store.prefs.global;
            global.set("pinned", id == PIN);
            global.set(if id == PIN { "preset" } else { "last" }, style.encode());
            a.persist();
            if !a.save_failed {
                a.say(if id == PIN {
                    "已固定新文件显示参数"
                } else {
                    "新文件将沿用上次显示"
                });
            }
        }
        CLEAR | RESET => {
            if !confirm(
                w,
                if id == CLEAR {
                    "将清除最近文件、浏览进度、查找内容与分析参数。当前打开的数据保留，后续操作会重新记录。继续吗？"
                } else {
                    "恢复初始显示与偏好并清除本地历史。当前文件中的字段、书签和编辑仍保留。继续吗？"
                },
            ) {
                return;
            }
            if id == RESET {
                a.store.prefs = Default::default();
                a.group_open = true;
                a.lab.open = false;
                a.lab.height = 260;
                a.lab.colors = 0;
                a.lab.dark = false;
                a.lab.fixed = false;
                a.side_open = false;
                if let Some(d) = a.document.as_mut() {
                    d.lab.mode = 0;
                }
                a.restore_defaults(Values::default().display());
            }
            a.store.prefs.global.drop_prefix("param.");
            a.store.prefs.global.del("search");
            a.read_search(&Values::default());
            a.store.prefs.forget_documents();
            a.store.prefs.recent.clear();
            a.recent.clear();
            a.update_recent();
            a.layout();
            if let Err(e) = a.store.flush() {
                a.error(e);
            } else {
                a.say(if id == RESET {
                    "已恢复初始设置"
                } else {
                    "历史记录已清除"
                });
            }
        }
        IMPORT | EXPORT => {
            if let Err(e) = preset(a, id == EXPORT) {
                a.error(e);
            }
        }
        _ => {}
    }
}
