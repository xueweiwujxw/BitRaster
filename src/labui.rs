use super::*;
use bitraster::{
    lab::{self, require, Col, Field, Profile, Project, Res, Scope},
    signal::{self, Audit, Quality},
    transform,
};
use std::io::Write;
use workbench::{output_path, Form};
pub(super) const LAYERS: &[&str] = &[
    "原始位图",
    "相邻帧 XOR",
    "基准帧 XOR",
    "列熵热图",
    "字段着色",
    "文件 XOR",
    "双文件并排",
];
pub(super) const TABS: [&str; 6] = ["列统计", "字段", "帧同步", "误码", "变换", "书签"];
pub(super) const BUTTONS: [[&str; 5]; 6] = [
    ["全帧统计", "视窗统计", "固定列", "测量选区", "导出 CSV"],
    ["新增", "编辑", "上一项", "下一项", "导出 CSV"],
    ["发现帧", "查位移", "上一项", "下一项", "应用"],
    ["PRBS", "参考对齐", "定位首错", "查看分布", "导出 CSV"],
    ["选变换", "设参数", "应用", "撤销", "重做"],
    ["新增", "删除", "上一项", "下一项", "保存工程"],
];
pub(super) struct Preview {
    pub at: u64,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub chain: String,
}
pub(super) enum ResultData {
    Profile(Profile),
    Measure(String),
    Audit(Audit),
    Quality(Quality),
    Preview(Preview),
    Info(String),
}
#[derive(Default)]
pub(super) struct Workspace {
    pub open: bool,
    pub page: usize,
    pub height: i32,
    pub drag: Option<(i32, i32)>,
    pub dark: bool,
    pub colors: usize,
    pub follow: bool,
    pub local: Vec<Col>,
    pub other: Option<Grid>,
    pub peer: Option<(PathBuf, Binary<File>)>,
    pub full: Option<Arc<Profile>>,
    pub scope: Option<Scope>,
    pub fixed: bool,
    pub fields: Vec<(usize, Vec<(f64, String)>)>,
    pub field_first: u64,
    pub mark: usize,
    pub audit: Option<Arc<Audit>>,
    pub selected: usize,
    pub quality: Option<Arc<Quality>>,
    pub preview: Option<Preview>,
}
impl Workspace {
    pub fn col(&self, first: usize, x: usize) -> Col {
        self.full
            .as_ref()
            .and_then(|v| v.cols.get(first + x))
            .or_else(|| self.local.get(x))
            .copied()
            .unwrap_or_default()
    }
}
const PALETTE: [[u32; 2]; 4] = [
    [0x203a69, 0xd6e8ff],
    [0x086656, 0xb9f3da],
    [0x7240a7, 0xebddff],
    [0xa25114, 0xffe5b5],
];
impl App {
    pub(super) fn raw_available(&self) -> bool {
        self.document.as_ref().is_some_and(|d| d.selected.is_none())
    }
    pub(super) fn layer(&self) -> usize {
        self.document
            .as_ref()
            .filter(|d| d.selected.is_none())
            .map_or(0, |d| d.lab.mode)
    }
    pub(super) fn scope_lab(&self) -> Scope {
        Scope {
            at: self.frame_origin,
            pitch: self.pitch(),
            fmt: self.format,
        }
    }
    pub(super) unsafe fn enable_lab(&self) {
        let raw = self.raw_available();
        let idle = self.job.is_none();
        for cmd in menu::LAB..=menu::FILENAV {
            self.menus.enable(
                cmd,
                idle && (raw || matches!(cmd, menu::DARK | menu::THEME | menu::OPENPROJECT)),
            );
        }
        for i in 0..transform::CHOICES.len() {
            self.menus.enable(menu::RECIPE + i as u16, raw && idle);
        }
        self.menus.check(menu::FOLLOW, self.lab.follow);
        self.menus.check(menu::DARK, self.lab.dark);
        EnableWindow(self.get(C::Lab), i32::from(raw));
        EnableWindow(self.get(C::Layer), i32::from(raw && idle));
    }
    pub(super) unsafe fn reset_lab(&mut self) {
        KillTimer(self.window, 77);
        let l = &self.lab;
        self.lab = Workspace {
            open: l.open,
            page: l.page,
            fixed: l.fixed,
            height: if l.height == 0 { 260 } else { l.height },
            dark: l.dark,
            colors: l.colors,
            ..Default::default()
        };
        if let Some(doc) = self.document.as_mut() {
            if doc.lab.mode > 4 {
                doc.lab.mode = 0;
            }
        }
        combo(self.get(C::Layer), self.layer());
    }
    fn ensure_bitmap(&mut self) {
        let previous = self.view;
        self.view = View::Bitmap;
        unsafe {
            combo(self.get(C::Format), 0);
        }
        if self.stride != 1 && !matches!(previous, View::Bitmap) {
            self.stride = 1;
            self.clear_marks();
            unsafe {
                set_text(self.get(C::Step), "1");
            }
        }
        self.restore_row_phase();
    }
    unsafe fn show_page(&mut self, page: usize) {
        self.ensure_bitmap();
        self.lab.open = true;
        self.lab.page = page;
        self.dock = false;
        self.side_open = false;
        set_text(self.get(C::Tools), "分析面板");
        self.set_enabled();
        self.layout();
    }
    pub(super) unsafe fn rebuild_lab(&mut self) {
        let scope = self.scope_lab();
        let layer = self.layer();
        if self.lab.scope != Some(scope) || self.sample_stride() != 1 {
            self.lab.full = None;
            self.lab.audit = None;
            self.lab.quality = None;
            self.lab.scope = Some(scope);
            self.lab.selected = 0;
        }
        let Some(grid) = &self.chart else { return };
        let spec = grid.spec;
        self.lab.other = None;
        if !self.raw_available() {
            return;
        }
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        let l = &mut self.lab;
        if l.open || layer == 3 || l.fixed {
            l.local.clear();
            l.local.resize(spec.cols, Col::default());
            for row in grid.values.chunks(spec.cols.max(1)) {
                for (col, &bit) in l.local.iter_mut().zip(row) {
                    col.add(bit);
                }
            }
        }
        if matches!(layer, 1 | 2) {
            let mut other = spec;
            other.rows = 1;
            other.top = if layer == 1 {
                spec.top.saturating_sub(scope.pitch)
            } else {
                doc.lab.base
            };
            if layer == 2 || spec.top > scope.at {
                l.other = Grid::load(&mut doc.raw, other, self.format).ok();
            }
        } else if let Some((_, src)) = l.peer.as_mut().filter(|_| layer == 5 || layer == 6) {
            let mut other = spec;
            other.bit_len = src.bit_len();
            l.other = Grid::load(src, other, self.format).ok();
        }
        if layer == 6 {
            let origin = self.chart_origin();
            let zoom = self.zoom;
            let guides = self.guides;
            let offsets = self.offsets;
            canvas::with(self.get(C::Peer), |canvas| {
                canvas.cell = zoom;
                canvas.guides = guides;
                canvas.offsets = offsets;
                canvas.origin = origin;
                canvas.spec = None;
                canvas.caret = None;
                if let Some(g) = &self.lab.other {
                    canvas.spec = Some(g.spec);
                    g.pixels(None, None, &[], &mut canvas.pixels);
                }
            });
        }
        let l = &mut self.lab;
        l.fields.clear();
        if l.open && l.page == 1 {
            let doc = self.document.as_mut().unwrap();
            let f0 = doc.lab.active.saturating_sub(2);
            let n = scope.count(doc.raw.bit_len()).unwrap_or(0);
            let row = (spec.top.saturating_sub(scope.at)) / scope.pitch;
            let size = 256u64.min(n);
            l.field_first = row.saturating_sub(64).min(n - size);
            for (j, f) in doc.lab.fields.iter().enumerate().skip(f0).take(32) {
                if f.start + f.width as u64 > scope.pitch {
                    continue;
                }
                let mut line = vec![];
                for i in l.field_first..l.field_first + size {
                    if let Ok(v) = f.read(&mut doc.raw, scope, scope.at + i * scope.pitch) {
                        line.push(v);
                    } else {
                        break;
                    }
                }
                l.fields.push((j, line));
            }
        }
    }
    pub(super) fn plot_pixels(&self, chart: &Grid, out: &mut Vec<u32>) {
        chart.pixels(self.select, self.hit.clone(), &self.stable, out);
        let layer = self.layer();
        let l = &self.lab;
        let sp = chart.spec;
        if layer == 0 && !l.fixed && l.colors == 0 {
            return;
        }
        let Some(d) = self.document.as_ref() else {
            return;
        };
        let mut shades = vec![None; sp.cols];
        for (j, color) in shades.iter_mut().enumerate() {
            let col = l.col(sp.column, j);
            let x = (sp.column + j) as u64 * sp.stride;
            if l.fixed && col.fixed() {
                *color = Some(PALETTE[1]);
            } else if layer == 3 {
                let h = (col.h() * 255.) as u32;
                *color = Some([
                    ((19 + h * 3 / 4) << 16) | ((123 - h / 4) << 8) | (160 - h / 3),
                    ((180 + h / 4) << 16) | ((245 - h / 3) << 8) | (254 - h / 2),
                ]);
            } else if layer == 4 {
                if let Some((k, _)) = d
                    .lab
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| x >= f.start && x - f.start < f.width as u64)
                {
                    *color = Some(PALETTE[k % 4]);
                }
            }
        }
        for (i, p) in out.iter_mut().enumerate() {
            if *p != grid::ZERO && *p != grid::ONE {
                continue;
            }
            let col = i % sp.cols;
            let bit = chart.values[i] as usize;
            if matches!(layer, 1 | 2 | 5) {
                let other = if layer == 1 && i >= sp.cols {
                    chart.values.get(i - sp.cols)
                } else {
                    l.other
                        .as_ref()
                        .and_then(|g| g.values.get(if layer == 5 { i } else { col }))
                };
                *p = match other {
                    Some(&b) if b < 2 => {
                        if bit == b as usize {
                            if l.dark {
                                0x162236
                            } else {
                                0xeef3fa
                            }
                        } else {
                            0xdd522b
                        }
                    }
                    _ => 0xabbacc,
                };
            } else if let Some(palette) = shades[col] {
                *p = palette[bit];
            } else if l.colors > 0 {
                *p = match l.colors {
                    1 => [0x122237, 0x4be5b0],
                    2 => [0x153254, 0xf6b341],
                    _ => [0xffffff, 0],
                }[bit];
            }
        }
    }
    pub(super) unsafe fn finish_lab(&mut self, result: ResultData) {
        let page = match result {
            ResultData::Measure(v) | ResultData::Info(v) => {
                MessageBoxW(
                    self.window,
                    wide(&v).as_ptr(),
                    wide("码流分析").as_ptr(),
                    0x40,
                );
                self.say("完成");
                return;
            }
            ResultData::Profile(v) => {
                self.lab.full = Some(Arc::new(v));
                0
            }
            ResultData::Audit(v) => {
                self.lab.audit = Some(Arc::new(v));
                self.lab.selected = 0;
                2
            }
            ResultData::Quality(v) => {
                self.lab.quality = Some(Arc::new(v));
                3
            }
            ResultData::Preview(v) => {
                self.lab.preview = Some(v);
                4
            }
        };
        self.lab.scope = Some(self.scope_lab());
        self.show_page(page);
        self.say("已完成   ·   点击图表或记录定位");
    }
    unsafe fn focus_bit(&mut self, pos: u64, span: u64) {
        let Some(len) = self.document.as_ref().map(|d| d.raw.bit_len()) else {
            return;
        };
        if pos >= len {
            return;
        }
        if pos < self.frame_origin {
            self.frame_origin = 0;
        }
        self.select = None;
        self.hit = Some(pos..pos.saturating_add(span).min(len));
        self.reveal(pos);
        self.set_enabled();
        self.refresh();
        self.say(&format!("定位到第 {pos} 位"));
    }
    pub(super) unsafe fn load_project(&mut self, path: &Path) -> Res<()> {
        let p = Project::parse(&read_text(path)?)?;
        let file = PathBuf::from(&p.file);
        if let Some(std::path::Component::Prefix(prefix)) = file.components().next() {
            require(
                matches!(prefix.kind(), std::path::Prefix::Disk(_)),
                "工程请引用普通本地文件或相对路径。",
            )?;
        }
        let file = if file.is_relative() {
            path.parent().unwrap_or_else(|| Path::new(".")).join(file)
        } else {
            file
        };
        require(
            !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("brproj")),
            "工程的目标必须是数据文件。",
        )?;
        let path = file.canonicalize()?;
        require(
            path.metadata()?.len().checked_mul(8) == Some(p.len),
            "数据文件长度与工程记录不符。",
        )?;
        self.open(&path);
        let d = self
            .document
            .as_mut()
            .ok_or_else(|| io::Error::other("无法加载源文件。"))?;
        require(
            d.path == path && d.selected.is_none() && !d.history.dirty() && !d.history.undo(),
            "请使用未经编辑的原始文件。",
        )?;
        d.project = true;
        d.lab = p.settings;
        self.width = p.scope.pitch as usize;
        self.stride = 1;
        self.frame_origin = p.scope.at;
        self.offset = p.offset;
        self.format = p.scope.fmt;
        self.zoom = p.zoom;
        self.clear_marks();
        self.column = p.column;
        self.caret = Some(self.offset);
        self.view = View::Bitmap;
        self.sync_document_controls();
        self.show_page(if self.layer() == 4 { 1 } else { 0 });
        self.say("分析工程已恢复");
        Ok(())
    }
    pub(super) unsafe fn follow_tick(&mut self) {
        if !self.lab.follow || self.job.is_some() {
            return;
        }
        let Some(d) = self.document.as_mut() else {
            return;
        };
        if d.history.dirty() || d.history.undo() || d.frames.is_some() {
            self.lab.follow = false;
            KillTimer(self.window, 77);
            self.enable_lab();
            return;
        }
        let Ok(rev) = studio::Revision::open(&d.path) else {
            return;
        };
        if rev.bits == d.raw.bit_len() {
            return;
        }
        if rev.bits < d.raw.bit_len() {
            self.lab.follow = false;
            KillTimer(self.window, 77);
            self.enable_lab();
            self.say("文件变短，跟踪已停止。请重新打开。");
            return;
        }
        let Ok(b) = rev.reader() else { return };
        d.raw = b;
        d.history = studio::History::new(rev);
        self.report = None;
        self.dock = false;
        self.lab.full = None;
        self.lab.audit = None;
        self.lab.preview = None;
        self.lab.quality = None;
        self.offset = self.last_start();
        self.caret = Some(self.offset);
        self.select = None;
        self.hit = None;
        self.layout();
        self.enable_lab();
        self.say("跟踪追加中   ·   已更新到文件末尾");
    }
}
fn read_text(path: &Path) -> Res<String> {
    require(path.metadata()?.len() <= 4_194_304, "配置文件过大。")?;
    std::fs::read_to_string(path)
}
fn field_form(d: &Document, app: &App, edit: bool) -> Res<Form> {
    let cfg = &d.lab;
    let caret = app.caret.unwrap_or(app.offset);
    let (pos, len) = app.select.map_or((caret, 8), |s| {
        let a = s.first.saturating_sub(app.frame_origin) % app.pitch();
        let b = s.last.saturating_sub(app.frame_origin) % app.pitch();
        (app.frame_origin + a.min(b), a.abs_diff(b) + 1)
    });
    let mut f = Field {
        name: format!("字段 {}", cfg.fields.len() + 1),
        start: pos.saturating_sub(app.frame_origin) % app.pitch(),
        width: len.min(64) as usize,
        typ: "U".into(),
        order: "BE".into(),
        scale: 1.,
        bias: 0.,
        unit: String::new(),
        labels: String::new(),
    };
    if edit {
        f = cfg
            .fields
            .get(cfg.active)
            .ok_or_else(|| io::Error::other("请先添加字段。"))?
            .clone();
    }
    Ok(Form::new(
        "字段定义",
        "从帧首第 0 位开始计数。显示值为原值乘倍率再加偏移。枚举示例为 0=正常,1=告警。",
        "保存字段",
    )
    .field("字段名", f.name)
    .field("帧内起始位", f.start)
    .field("宽度（位）", f.width)
    .field_type(&f.typ, app.pitch())
    .pick(
        "位序",
        f.order,
        &[
            ("BE", "BE    高位在前"),
            ("LE", "LE    低字节在前"),
            ("LSB", "LSB   低位在前"),
        ],
    )
    .field("倍率", f.scale)
    .field("偏移", f.bias)
    .field("单位（可选）", f.unit)
    .field("枚举（可选）", f.labels))
}
pub(super) fn new_field(f: &Form, pitch: u64) -> Res<Field> {
    Field::parse(
        &(0..9).map(|i| f.str_at(i)).collect::<Vec<_>>().join("|"),
        pitch,
    )
}
pub(super) unsafe fn action(w: Hwnd, cmd: u16) {
    if let Err(e) = run(w, cmd) {
        if let Some(app) = app_ptr(w).as_mut() {
            combo(app.get(C::Layer), app.layer());
            app.error(&e);
        }
        show_error(w, &e.to_string());
    }
}
unsafe fn run(w: Hwnd, cmd: u16) -> Res<()> {
    let a = &mut *app_ptr(w);
    if cmd == menu::DARK {
        a.lab.dark = !a.lab.dark;
        a.set_enabled();
        a.paint_chart();
        return Ok(());
    }
    if cmd == menu::THEME {
        let mut f = Form::new(
            "位图配色",
            "选择位图颜色。配色只影响屏幕显示，原始数据保持不变。",
            "应用",
        )
        .pick(
            "位图配色",
            a.lab.colors,
            &[
                ("0", "黑白"),
                ("1", "薄荷绿"),
                ("2", "琥珀"),
                ("3", "白底黑点"),
            ],
        );
        if f.ask(w) {
            let c = f.num(0)?;
            require(c < 4, "请输入 0–3。")?;
            a.lab.colors = c as usize;
            a.paint_chart();
        }
        return Ok(());
    }
    if cmd == menu::LAB && a.lab.open && !a.dock && matches!(a.view, View::Bitmap) {
        a.lab.open = false;
        a.layout();
        return Ok(());
    }
    require(a.job.is_none(), "任务进行中，按 Esc 可取消。")?;
    if cmd == menu::OPENPROJECT {
        if let Some(p) = choose_path(w)? {
            a.load_project(&p)?;
        }
        return Ok(());
    }
    require(
        a.raw_available(),
        "请先打开普通二进制文件或切换到原始数据。",
    )?;
    if cmd == menu::LAB {
        a.show_page(a.lab.page);
        a.say("切换下方标签页查看分析   ·   拖动上边缘调整高度");
        return Ok(());
    }
    if cmd == menu::FILENAV {
        a.show_page(5);
        return Ok(());
    }
    if cmd == menu::PEER || (menu::LAYER..menu::LAYER + 7).contains(&cmd) {
        let layer = if cmd == menu::PEER {
            6
        } else {
            (cmd - menu::LAYER) as usize
        };
        if layer >= 5 && (a.lab.peer.is_none() || cmd == menu::PEER) {
            let Some(path) = choose_path(w)? else {
                combo(a.get(C::Layer), a.layer());
                return Ok(());
            };
            let b = Binary::new(File::open(&path)?)?;
            a.lab.peer = Some((path, b));
        }
        a.document.as_mut().unwrap().lab.mode = layer;
        combo(a.get(C::Layer), layer);
        a.ensure_bitmap();
        if layer == 3 || layer == 4 {
            a.show_page(if layer == 3 { 0 } else { 1 });
        } else {
            a.layout();
            a.set_enabled();
        }
        let label = match layer {
            1 => "橙色为与上一帧不同的位，灰色为无参照。".into(),
            2 => format!(
                "基准帧起点 {} 位，橙色为不同位",
                a.document.as_ref().unwrap().lab.base
            ),
            3 => "蓝色为低熵，暖色为高熵。".into(),
            4 => "字段色块对应下方定义，数据保持不变。".into(),
            5 | 6 => format!(
                "{}  ·  {}",
                LAYERS[layer],
                display_path(&a.lab.peer.as_ref().unwrap().0)
            ),
            _ => "原始位图".into(),
        };
        a.say(&label);
        return Ok(());
    }
    if cmd == menu::BASE {
        let pos = a.caret.unwrap_or(a.offset);
        let k = a.frame_origin + pos.saturating_sub(a.frame_origin) / a.pitch() * a.pitch();
        a.document.as_mut().unwrap().lab.base = k;
        return run(w, menu::LAYER + 2);
    }
    if cmd == menu::FOLLOW {
        if a.lab.follow {
            a.lab.follow = false;
            KillTimer(w, 77);
            a.say("已停止跟踪");
            a.enable_lab();
            return Ok(());
        }
        let d = a.document.as_ref().unwrap();
        require(
            d.frames.is_none() && !d.history.dirty() && !d.history.undo(),
            "跟踪仅支持未经修改的普通文件。",
        )?;
        require(SetTimer(w, 77, 1000, null_mut()) != 0, "无法启用定时器。")?;
        a.lab.follow = true;
        a.offset = a.last_start();
        a.enable_lab();
        a.refresh();
        a.say("每秒检查文件追加，自动滚动到末尾");
        return Ok(());
    }
    if cmd == menu::MEASURE {
        let r = if a.select.is_none() {
            studio::Region {
                start: a.caret.unwrap_or(a.offset),
                pitch: 1,
                width: 1,
                step: 1,
                rows: 1,
            }
        } else {
            a.region()
        };
        let rev = a.document.as_ref().unwrap().history.current();
        let fmt = a.format;
        a.start_job("正在测量…", move |stop| {
            Ok(JobOutput::Lab(ResultData::Measure(lab::measure(
                &mut rev.reader()?,
                fmt,
                r,
                stop,
            )?)))
        });
        return Ok(());
    }
    require(
        a.sample_stride() == 1,
        "分析以连续原始位为单位，请先将步进设为 1。",
    )?;
    let s = a.scope_lab();
    let d = a.document.as_ref().unwrap();
    let rev = d.history.current();
    let active = d.lab.active;
    let fields = d.lab.fields.clone();
    let fmt = s.fmt;
    match cmd {
        menu::FULL => {
            a.start_job("统计完整帧…   Esc 取消", move |stop| {
                Ok(JobOutput::Lab(ResultData::Profile(lab::profile(
                    &mut rev.reader()?,
                    s,
                    stop,
                )?)))
            });
        }
        menu::NEWFIELD | menu::EDITFIELD | menu::DELFIELD | menu::LOADFIELDS => {
            let mut new = fields;
            let mut focus = active;
            if cmd == menu::DELFIELD {
                require(active < new.len(), "没有已选字段。")?;
                new.remove(active);
                focus = active.min(new.len().saturating_sub(1));
            } else if cmd == menu::LOADFIELDS {
                let Some(p) = choose_path(w)? else {
                    return Ok(());
                };
                new = lab::Settings::fields_from(&read_text(&p)?, s.pitch)?;
                focus = 0;
            } else {
                let edit = cmd == menu::EDITFIELD;
                let mut form = field_form(d, a, edit)?;
                if !form.ask(w) {
                    return Ok(());
                }
                let field = new_field(&form, s.pitch)?;
                if edit {
                    new[active] = field;
                } else {
                    focus = new.len();
                    new.push(field);
                }
            }
            let config = &mut a.document.as_mut().unwrap().lab;
            config.fields = new;
            config.active = focus;
            return run(w, menu::LAYER + 4);
        }
        menu::SAVEFIELDS | menu::PROJECT => {
            let save = cmd == menu::PROJECT;
            let content = if save {
                require(
                    !d.history.undo() && !d.history.dirty(),
                    "工程需要原始文件。请将编辑结果另存后重新打开。",
                )?;
                require(rev.bits > 0, "工程需要非空数据。")?;
                let source = display_path(&d.path);
                require(!source.starts_with(r"\\"), "请先将工程数据放到本地磁盘。")?;
                let p = Project {
                    file: source,
                    scope: s,
                    len: rev.bits,
                    offset: a.offset,
                    zoom: a.zoom,
                    column: a.column,
                    settings: d.lab.clone(),
                };
                let text = p.encode();
                Project::parse(&text)?;
                text
            } else {
                require(!fields.is_empty(), "没有字段。")?;
                d.lab.template()
            };
            if let Some(p) = output_path(
                w,
                if save {
                    "analysis.brproj"
                } else {
                    "fields.brfields"
                },
                if save { "brproj" } else { "brfields" },
            )? {
                studio::create_output(&p, |w| w.write_all(content.as_bytes()))?;
                a.say("已保存");
            }
        }
        menu::BOOKMARK => {
            let mut f = Form::new(
                "添加书签",
                "地址为从文件开头算起的十进制位号。注释可随分析工程保存。",
                "添加",
            )
            .field("注释", "")
            .field("绝对位号", a.caret.unwrap_or(a.offset));
            if f.ask(w) {
                let k = f.num(1)?;
                require(k < rev.bits, "书签超出文件范围。")?;
                let marks = &mut a.document.as_mut().unwrap().lab.marks;
                a.lab.mark = marks.len();
                marks.push((k, f.str_at(0).into()));
                a.show_page(5);
            }
        }
        menu::DISCOVER | menu::STRUCTURE | menu::CHECKSEQ | menu::RESYNC => {
            let mut params = [0u64; 3];
            let mut code = String::new();
            if cmd == menu::DISCOVER {
                let available = rev.bits.saturating_sub(s.at);
                let mut f=Form::new("发现同步字与帧长","从当前起点扫描重复位串，按间距投票后检查多个相位。匹配率只表示样本内的一致性。","查找候选")
 .field("最短帧长（位）",32).field("最长帧长（位）", (available/3).clamp(32,4_194_304)).field("扫描位数",available.min(1048576));
                if !f.ask(w) {
                    return Ok(());
                }
                params = [f.num(0)?, f.num(1)?, f.num(2)?];
            } else if cmd == menu::RESYNC {
                let mut f=Form::new("同步码与位滑移","首码位置和帧长采用当前行首与列数。失配时在前后窗口内搜索，相邻两个码字确认后再重新对齐。","开始检查").field("同步码 HEX",text(a.get(C::Pattern))).field("前后各搜索（位）",8u64.min(s.pitch.saturating_sub(1)/3)).field("允许差错位数",0);
                if !f.ask(w) {
                    return Ok(());
                }
                code = f.str_at(0).into();
                params = [f.num(1)?, f.num(2)?, 0];
                set_text(a.get(C::Pattern), &code);
                combo(a.get(C::FindKind), 0);
            } else if cmd == menu::CHECKSEQ {
                require(active < fields.len(), "请先选中一个计数器字段。")?;
            }
            a.start_job("正在分析帧结构…   Esc 取消", move |stop| {
                let mut b = rev.reader()?;
                Ok(JobOutput::Lab(ResultData::Audit(match cmd {
                    menu::DISCOVER => {
                        signal::discover(&mut b, s, params[0], params[1], params[2], stop)?
                    }
                    menu::STRUCTURE => signal::survey(&mut b, s, stop)?,
                    menu::RESYNC => signal::resync(&mut b, s, &code, params[0], params[1], stop)?,
                    _ => signal::sequence(&mut b, s, &fields[active], stop)?,
                })))
            });
        }
        menu::RECOVER => {
            let r = a
                .lab
                .audit
                .clone()
                .filter(|r| !r.frames.is_empty() && a.lab.scope == Some(s))
                .ok_or_else(|| io::Error::other("请先检测位移，得到能够导出的同步帧。"))?;
            if let Some(path) = output_path(w, "aligned.bin", "bin")? {
                a.start_job("正在导出匹配的定长帧…", move |stop| {
                    let mut b = rev.reader()?;
                    let size = studio::create_output(&path, |w| {
                        let mut count = 0u64;
                        let mut tail = 0;
                        for &pos in &r.frames {
                            check_cancel(Some(stop))?;
                            for i in 0..s.pitch {
                                if i % 65536 == 0 {
                                    check_cancel(Some(stop))?;
                                }
                                tail = (tail << 1) | b.read_bit(pos + i, fmt)?;
                                count += 1;
                                if count % 8 == 0 {
                                    w.write_all(&[tail])?;
                                    tail = 0;
                                }
                            }
                        }
                        if count % 8 != 0 {
                            w.write_all(&[tail << (8 - count % 8)])?;
                        }
                        Ok(count)
                    })?;
                    Ok(JobOutput::Written(
                        format!("已导出 {size} 位，帧内位移未修复"),
                        false,
                    ))
                });
            }
        }
        menu::PRBS | menu::QUALITY => {
            let prbs = cmd == menu::PRBS;
            let mut f = if prbs {
                Form::new("PRBS 锁定与误码分布","自动尝试极性和初始状态。按指定帧长计算 FER。锁定后保持相位，不自动跨越插入和删除。","开始统计")
 .pick("PRBS 阶数",0,&[("0","自动识别"),("7","PRBS7"),("9","PRBS9"),("15","PRBS15"),("23","PRBS23"),("31","PRBS31")]).field("起始位",s.at).field("位数（0 全部）",0).field("帧长（位）",s.pitch)
            } else {
                Form::new("参考文件对齐与误码","位移范围填 0 表示精确起点。自动对齐会略去前缀，周期数据可能需要手动指定。FER 采用当前列数。","开始统计")
 .field("参考文件","").field("接收起始位",s.at).field("参考起始位",0).field("搜索半径（位）",64).field("比较位数（0 全部）",0)
            };
            f.file_picker = !prbs;
            if !f.ask(w) {
                return Ok(());
            }
            let at = f.num(1)?;
            let arg = f.num(2)?;
            let val = f.num(3)?;
            let length = if prbs { arg } else { f.num(4)? };
            let degree = if prbs { f.num(0)? as usize } else { 0 };
            let file = f.str_at(0).trim().trim_matches('"').to_owned();
            a.start_job("正在统计误码分布…   Esc 取消", move |stop| {
                let mut b = rev.reader()?;
                let mut cfg = Scope { at, ..s };
                let result = if prbs {
                    cfg.pitch = val;
                    let n = if length == 0 {
                        rev.bits.saturating_sub(at)
                    } else {
                        length
                    };
                    let input = lab::bits(&mut b, fmt, at, n.min(2048) as usize)?;
                    let p = signal::lock(&input, degree)?;
                    signal::quality(&mut b, cfg, n, signal::Expected::<File>::Prbs(p), stop)?
                } else {
                    let mut tx = Binary::new(File::open(&file)?)?;
                    let mut base = arg;
                    require(val <= 65536, "最大搜索半径 65536 位。")?;
                    if val > 0 {
                        let pattern = (2048 + val)
                            .min(rev.bits.saturating_sub(at))
                            .min(tx.bit_len().saturating_sub(base))
                            as usize;
                        let (a, bits) = signal::align(
                            &lab::bits(&mut b, fmt, at, pattern)?,
                            &lab::bits(&mut tx, BitFormat::default(), base, pattern)?,
                            val as usize,
                            stop,
                        )?;
                        cfg.at += a as u64;
                        base += bits as u64;
                    }
                    let n = if length == 0 {
                        rev.bits
                            .saturating_sub(cfg.at)
                            .min(tx.bit_len().saturating_sub(base))
                    } else {
                        length
                    };
                    signal::quality(
                        &mut b,
                        cfg,
                        n,
                        signal::Expected::Reference(&mut tx, base),
                        stop,
                    )?
                };
                Ok(JobOutput::Lab(ResultData::Quality(result)))
            });
        }
        menu::FIELDTABLE | menu::EXPORTLAB => {
            let page = if cmd == menu::FIELDTABLE {
                1
            } else {
                a.lab.page
            };
            let profile = a.lab.full.clone();
            let cols = a.lab.local.clone();
            let start = a.column;
            let audit = a.lab.audit.clone();
            let q = a.lab.quality.clone();
            let marks = d.lab.marks.clone();
            require(
                match page {
                    0 => !cols.is_empty() || profile.is_some(),
                    1 => !fields.is_empty(),
                    2 => audit.is_some(),
                    3 => q.is_some(),
                    5 => !marks.is_empty(),
                    _ => false,
                },
                "当前分析页没有可导出的表格。",
            )?;
            if let Some(path) = output_path(w, "results.csv", "csv")? {
                a.start_job("正在导出分析表…", move |stop| {
                    studio::create_output(&path, |w| {
                        match page {
                            0 => {
                                writeln!(
                                    w,
                                    "column,samples,ones,zeros,p_one,p_flip,entropy,fixed"
                                )?;
                                let (first, data) = if let Some(p) = &profile {
                                    (0, &p.cols)
                                } else {
                                    (start, &cols)
                                };
                                for (i, c) in data.iter().enumerate() {
                                    if i % 4096 == 0 {
                                        if stop.load(Ordering::Relaxed) {
                                            return Err(io::Error::other("已取消"));
                                        }
                                    }
                                    writeln!(
                                        w,
                                        "{},{},{},{},{},{},{},{}",
                                        first + i,
                                        c.n,
                                        c.ones,
                                        c.n - c.ones,
                                        c.p(),
                                        c.flip(),
                                        c.h(),
                                        c.fixed()
                                    )?;
                                }
                            }
                            1 => lab::field_csv(&mut rev.reader()?, s, &fields, w, stop)?,
                            2 => audit.unwrap().csv(w, stop)?,
                            3 => q.unwrap().csv(w, stop)?,
                            _ => {
                                writeln!(w, "\u{feff}position,comment")?;
                                for (pos, note) in marks {
                                    writeln!(w, "{},{}", pos, lab::csv_safe(&note))?;
                                }
                            }
                        }
                        Ok(())
                    })?;
                    Ok(JobOutput::Written("分析表已导出".into(), false))
                });
            }
        }
        _ => transform_action(a, cmd)?,
    }
    Ok(())
}
fn check_cancel(stop: Option<&AtomicBool>) -> Res<()> {
    if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        Err(io::Error::new(io::ErrorKind::Interrupted, "已取消"))
    } else {
        Ok(())
    }
}
unsafe fn transform_action(a: &mut App, cmd: u16) -> Res<()> {
    let w = a.window;
    let d = a.document.as_ref().unwrap();
    let rev = d.history.current();
    let files = (0..a.documents.len())
        .filter_map(|i| a.document_at(i))
        .map(|d| d.path.clone())
        .collect::<Vec<_>>();
    if cmd == menu::MERGE {
        require(files.len() >= 2, "至少打开两个文件。")?;
        if let Some(path) = output_path(w, "joined.bin", "bin")? {
            a.start_job("按列表顺序拼接磁盘原件…", move |stop| {
                let n = studio::create_output(&path, |w| transform::concatenate(&files, w, stop))?;
                Ok(JobOutput::Written(format!("已拼接 {n} 字节"), false))
            });
        }
        return Ok(());
    }
    if cmd == menu::SPLIT {
        let file = d.path.clone();
        let mut f = Form::new(
            "拆分磁盘原件",
            "按字节拆分到源文件目录，分片名从 .0001 开始，已有文件不会被覆盖。",
            "拆分",
        )
        .field("每片字节数", 1048576);
        if f.ask(w) {
            let chunk = f.num(0)?;
            a.start_job("正在拆分…", move |stop| {
                Ok(JobOutput::Written(
                    format!("已写入 {} 个分片", transform::split(&file, chunk, stop)?),
                    false,
                ))
            });
        }
        return Ok(());
    }
    if cmd == menu::BATCH {
        let mut f=Form::new("批量变换","处理列表中的磁盘原件。每个文件最多 16 MiB，结果写入同目录，扩展名追加 .out。已完成的结果会保留。","开始处理").field("变换",if d.lab.chain.is_empty(){"rev"}else{&d.lab.chain});
        if f.ask(w) {
            let chain = f.str_at(0).to_owned();
            a.start_job("批量处理中…   Esc 取消", move |stop| {
                let mut done = 0;
                let mut failed = vec![];
                for part in files.chunks(2) {
                    check_cancel(Some(stop))?;
                    std::thread::scope(|scope| {
                        let jobs = part
                            .iter()
                            .map(|file| {
                                let ops = &chain;
                                scope.spawn(move || -> Res<()> {
                                    let mut b = Binary::new(File::open(file)?)?;
                                    let len = b.bit_len();
                                    let v = transform::read(&mut b, 0, len, ops, stop)?;
                                    let mut dest = file.as_os_str().to_owned();
                                    dest.push(".out");
                                    studio::create_output(Path::new(&dest), |w| {
                                        w.write_all(&lab::pack(&v))
                                    })
                                })
                            })
                            .collect::<Vec<_>>();
                        for (i, j) in jobs.into_iter().enumerate() {
                            match j.join() {
                                Ok(Ok(())) => done += 1,
                                Ok(Err(e)) => {
                                    failed.push(format!("{}   {e}", display_path(&part[i])))
                                }
                                Err(_) => failed.push("任务中断".into()),
                            }
                        }
                    });
                }
                Ok(JobOutput::Lab(ResultData::Info(format!(
                    "成功 {done}，失败 {}\n{}",
                    failed.len(),
                    failed.join("\n")
                ))))
            });
        }
        return Ok(());
    }
    require(
        !a.has_frames() && d.frame_error.is_none() && a.format == BitFormat::default(),
        "变换需使用普通文件、高位在前且不反相。",
    )?;
    if cmd == menu::APPLYCHAIN {
        let preview = a
            .lab
            .preview
            .as_ref()
            .ok_or_else(|| io::Error::other("请先生成变换预览。"))?;
        let at = preview.at;
        let new = rev.edit(
            at,
            preview.before.len() as u64,
            Some(lab::pattern(&preview.after)?),
        )?;
        let doc = a.document.as_mut().unwrap();
        doc.raw = doc.history.commit(new)?;
        doc.lab.chain = preview.chain.clone();
        doc.lab.log.push(format!(
            "位 {at}    {} → {} 位    {}",
            preview.before.len(),
            preview.after.len(),
            preview.chain
        ));
        a.changed(at);
        a.show_page(4);
        a.say("已应用到副本   ·   Ctrl+Z 撤销   ·   Ctrl+Shift+S 另存");
        return Ok(());
    }
    let recipe = if cmd >= menu::RECIPE {
        transform::CHOICES
            .get((cmd - menu::RECIPE) as usize)
            .map_or("rev", |v| v.1)
    } else if d.lab.chain.is_empty() {
        "rev"
    } else {
        &d.lab.chain
    };
    let range = a
        .select
        .filter(|s| !s.rect && matches!(a.view, View::Bitmap))
        .map(|s| s.bounds())
        .unwrap_or(0..rev.bits);
    let mut f=Form::new("变换预览","多个操作用 | 连接，例如 rev | xor:55AA。按输入顺序处理。位数填 0 表示从起点到末尾，最多 16 MiB。","生成预览")
 .field("变换",recipe).field("起始位",range.start).field("位数",range.end-range.start);
    if f.ask(w) {
        let start = f.num(1)?;
        let count = match f.num(2)? {
            0 => rev.bits.saturating_sub(start),
            x => x,
        };
        let chain = f.str_at(0).to_owned();
        require(count <= transform::LIMIT as u64, "单次变换最多 16 MiB。")?;
        a.lab.preview = None;
        a.start_job("正在计算变换预览…", move |stop| {
            let before = lab::bits(
                &mut rev.reader()?,
                BitFormat::default(),
                start,
                count as usize,
            )?;
            let after = transform::apply(&before, &chain, stop)?;
            Ok(JobOutput::Lab(ResultData::Preview(Preview {
                at: start,
                before,
                after,
                chain,
            })))
        });
    }
    Ok(())
}
pub(super) fn row_first(index: usize, rows: usize, n: usize) -> usize {
    index.saturating_sub(rows / 2).min(n.saturating_sub(rows))
}
pub(super) fn rows(h: i32) -> usize {
    ((h - 134) / 25).max(1) as usize
}
pub(super) fn field_rows(h: i32) -> usize {
    ((h - 118) / 25).max(1) as usize
}
pub(super) fn wave_start(w: i32) -> i32 {
    (w * 46 / 100).clamp(238, 520)
}
pub(super) fn tabsize(w: i32) -> i32 {
    ((w - 60) / 6).min(103)
}
pub(super) fn buttonsize(w: i32) -> i32 {
    ((w - 20) / 5).min(102)
}
pub(super) unsafe fn mouse(ptr: *mut App, win: Hwnd, msg: u32, wp: usize, lp: isize) {
    let a = &mut *ptr;
    let mut area = Rect::default();
    GetClientRect(win, &mut area);
    let px = |x: i32| x * 96 / a.dpi;
    let (x, y, w, h) = (
        px(signed_lo(lp)),
        px(signed_hi(lp)),
        px(area.right),
        px(area.bottom),
    );
    if msg == WM_LBUTTONUP {
        if a.lab.drag.take().is_some() {
            ReleaseCapture();
        }
        return;
    }
    if msg == WM_MOUSEMOVE {
        if let Some((sy, sh)) = a.lab.drag {
            if wp & 1 != 0 {
                let mut p = Point {
                    x: 0,
                    y: signed_hi(lp),
                };
                ClientToScreen(win, &mut p);
                a.lab.height = (sh + (sy - p.y) * 96 / a.dpi).clamp(214, 1000);
                a.layout();
            }
        }
        return;
    }
    if msg != WM_LBUTTONDOWN || x < 0 || y < 0 {
        return;
    }
    if y < 7 {
        let mut p = Point {
            x: 0,
            y: signed_hi(lp),
        };
        ClientToScreen(win, &mut p);
        a.lab.drag = Some((p.y, h));
        SetCapture(win);
        return;
    }
    if y < 42 {
        if x > w - 47 {
            a.lab.open = false;
            a.layout();
            return;
        }
        let i = x / tabsize(w);
        if i < 6 {
            a.lab.page = i as usize;
            a.refresh();
        }
        return;
    }
    if a.job.is_some() {
        return;
    }
    if y < 79 {
        let idx = (x - 10) / buttonsize(w);
        if (0..5).contains(&idx) {
            let parent = a.window;
            if let Err(e) = button(a, idx as usize) {
                show_error(parent, &e.to_string());
            }
        }
        return;
    }
    let Some(d) = a.document.as_ref() else { return };
    match a.lab.page {
        0 => {
            if y >= h - 30 {
                if let Some(p) = a.lab.full.as_ref() {
                    let frac = (x - 110).clamp(0, w - 127) as u128;
                    let i = (frac * p.n as u128 / (w - 126) as u128) as u64;
                    a.offset = a.frame_origin + i * a.pitch();
                    a.caret = Some(a.offset);
                    a.refresh();
                }
            } else if x >= a.chart_origin().0 * 96 / a.dpi {
                let col =
                    a.column + ((signed_lo(lp) - a.chart_origin().0).max(0) / a.zoom) as usize;
                if col < a.width {
                    let at = a.offset.saturating_add(col as u64 * a.sample_stride());
                    a.focus_bit(at, 1);
                }
            }
        }
        1 => {
            let wave = wave_start(w);
            if x < wave && y >= 103 {
                let k = (y - 103) as usize / 25;
                if let Some((i, _)) = a.lab.fields.get(k) {
                    let j = *i;
                    let f = &d.lab.fields[j];
                    let at = a.offset.saturating_add(f.start);
                    let len = f.width;
                    a.document.as_mut().unwrap().lab.active = j;
                    a.focus_bit(at, len as u64);
                }
            } else if x >= wave + 15 && x < w - 15 {
                if let Some((_, vals)) = a.lab.fields.iter().find(|(j, _)| *j == d.lab.active) {
                    if !vals.is_empty() {
                        let k = ((x - wave - 15) as usize * vals.len()
                            / ((w - wave - 30).max(1) as usize))
                            .min(vals.len() - 1);
                        let field = &d.lab.fields[d.lab.active];
                        let at = a.frame_origin
                            + (a.lab.field_first + k as u64) * a.pitch()
                            + field.start;
                        let len = field.width;
                        a.focus_bit(at, len as u64);
                    }
                }
            }
        }
        2 | 5 if y >= 129 => {
            let r = rows(h);
            let rel = (y - 129) as usize / 25;
            if a.lab.page == 2 {
                if let Some(v) = &a.lab.audit {
                    let i = row_first(a.lab.selected, r, v.rows.len()) + rel;
                    if let Some(e) = v.rows.get(i) {
                        a.lab.selected = i;
                        a.focus_bit(e.pos, e.span);
                    }
                }
            } else {
                let i = row_first(a.lab.mark, r, d.lab.marks.len()) + rel;
                if let Some(&(pos, _)) = d.lab.marks.get(i) {
                    a.lab.mark = i;
                    a.focus_bit(pos, 1);
                }
            }
        }
        3 => {
            if let Some(q) = &a.lab.quality {
                let bins = if y > h - 44 { &q.columns } else { &q.series };
                let i = ((x - 105).max(0) as usize * bins.len() / (w - 122).max(1) as usize)
                    .min(bins.len() - 1);
                if let Some(bit) = bins[i].first {
                    a.focus_bit(bit, 1);
                } else {
                    a.say("选中区间未检出误码");
                }
            }
        }
        _ => {}
    }
}
unsafe fn button(a: &mut App, i: usize) -> Res<()> {
    let doc = a.document.as_mut().unwrap();
    let win = a.window;
    let step = |k: usize, n: usize| {
        if i == 2 {
            k.saturating_sub(1)
        } else {
            (k + 1).min(n.saturating_sub(1))
        }
    };
    match (a.lab.page, i) {
        (0, 1) => {
            a.lab.full = None;
            a.refresh();
        }
        (0, 2) => {
            a.lab.fixed = !a.lab.fixed;
            a.paint_chart();
        }
        (1, 2 | 3) => {
            doc.lab.active = step(doc.lab.active, doc.lab.fields.len());
            if let Some(f) = doc.lab.fields.get(doc.lab.active) {
                let pos = a.offset.saturating_add(f.start);
                let n = f.width;
                a.focus_bit(pos, n as u64);
            }
        }
        (2, 2 | 3) => {
            if let Some(v) = &a.lab.audit {
                a.lab.selected = step(a.lab.selected, v.rows.len());
                if let Some(e) = v.rows.get(a.lab.selected) {
                    a.focus_bit(e.pos, e.span);
                }
            }
        }
        (2, 4) => {
            let Some(e) = a
                .lab
                .audit
                .as_ref()
                .and_then(|v| v.rows.get(a.lab.selected))
                .cloned()
            else {
                return Ok(());
            };
            match e.kind {
                1 => {
                    a.width = e.span as usize;
                    a.stride = 1;
                    a.frame_origin = e.pos;
                    a.offset = e.pos;
                    a.clear_marks();
                    a.caret = Some(e.pos);
                    set_text(a.get(C::Width), &e.span.to_string());
                    set_text(a.get(C::Pattern), &e.data);
                    combo(a.get(C::FindKind), 0);
                    a.update_offset_input(true);
                    a.refresh();
                    a.say("已采用候选帧长和同步码，可检查位移。");
                }
                2 | 3 => {
                    a.select = Some(Selection {
                        first: e.pos,
                        last: e.pos + e.span - 1,
                        rect: false,
                    });
                    return run(win, menu::NEWFIELD);
                }
                _ => a.focus_bit(e.pos, e.span),
            }
        }
        (3, 2) => {
            if let Some(bit) = a.lab.quality.as_ref().and_then(|r| r.all.first) {
                a.focus_bit(bit, 1);
            } else {
                a.say("未检出误码或尚未分析");
            }
        }
        (3, 3) => {
            if let Some(r) = &a.lab.quality {
                let describe = |m: &std::collections::BTreeMap<u64, u64>| {
                    m.iter()
                        .take(12)
                        .map(|(a, b)| format!("{a} 位 × {b}"))
                        .collect::<Vec<_>>()
                        .join("，")
                };
                MessageBoxW(win,wide(&format!("{}\n起点 {} 位，帧长 {} 位\n\n连续误码长度与次数\n{}\n\n相邻误码距离与次数\n{}\n\n各列前 12 种，完整分布见 CSV。",r.name,r.start,r.pitch,describe(&r.bursts),describe(&r.gaps))).as_ptr(),wide("误码分布").as_ptr(),0x40);
            }
        }
        (4, 0) => {
            let pop = CreatePopupMenu();
            if !pop.is_null() {
                for (k, (name, _)) in transform::CHOICES.iter().enumerate() {
                    AppendMenuW(pop, 0, menu::RECIPE as usize + k, wide(name).as_ptr());
                }
                let mut p = Point {
                    x: scale(12, a.dpi),
                    y: scale(73, a.dpi),
                };
                ClientToScreen(a.get(C::Bench), &mut p);
                let cmd = TrackPopupMenu(pop, 0x0102, p.x, p.y, 0, win, null()) as u16;
                DestroyMenu(pop);
                if cmd != 0 {
                    return run(win, cmd);
                }
            }
        }
        (4, 3 | 4) => {
            workbench::action(win, if i == 3 { menu::UNDO } else { menu::REDO });
        }
        (5, 1) => {
            if a.lab.mark < doc.lab.marks.len() {
                doc.lab.marks.remove(a.lab.mark);
                a.lab.mark = a.lab.mark.min(doc.lab.marks.len().saturating_sub(1));
                a.refresh();
            }
        }
        (5, 2 | 3) => {
            a.lab.mark = step(a.lab.mark, doc.lab.marks.len());
            if let Some((bit, _)) = doc.lab.marks.get(a.lab.mark) {
                let k = *bit;
                a.focus_bit(k, 1);
            }
        }
        (page, idx) => {
            let cmd = match (page, idx) {
                (0, 0) => menu::FULL,
                (0, 3) => menu::MEASURE,
                (1, 0) => menu::NEWFIELD,
                (1, 1) => menu::EDITFIELD,
                (2, 0) => menu::DISCOVER,
                (2, 1) => menu::RESYNC,
                (3, 0) => menu::PRBS,
                (3, 1) => menu::QUALITY,
                (4, 1) => menu::CHAIN,
                (4, 2) => menu::APPLYCHAIN,
                (5, 0) => menu::BOOKMARK,
                (5, 4) => menu::PROJECT,
                _ => menu::EXPORTLAB,
            };
            return run(win, cmd);
        }
    }
    Ok(())
}
