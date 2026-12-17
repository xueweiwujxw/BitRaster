#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Panel {
    #[default]
    None,
    Results,
    Fields,
    Marks,
    Edit,
    Transform,
    Stats,
    Extract,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    OpenLayout,
    SaveLayout,
    CompareTx,
    Join,
    Compare,
    Open,
    Save,
    Template,
    Fields,
    Project,
    Export,
    Columns,
    Bitmap,
    Ref,
    Extract,
    Aligned,
    LoadPreset,
    SavePreset,
    Peer,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Batch,
    Close,
    Exit,
    Reset,
}
struct Tab {
    designer: Option<Designer>,
    report_page: usize,
    report_row: usize,
    show_errors: bool,
    doc: Document,
    v: Display,
    origin: u64,
    top: u64,
    col: usize,
    caret: u64,
    sel: Option<Selection>,
    frame: String,
    offset: String,
    panel: Panel,
    paint: Paint,
    form: Form,
    report: Arc<Output>,
    analysis_form: Option<Form>,
    job: Option<Job>,
    follow: bool,
    last_check: Instant,
    reference: Option<Binary<File>>,
    peer: Option<Box<Tab>>,
    palette: usize,
    generation: u64,
}
struct App {
    tabs: Vec<Tab>,
    index: usize,
    store: Store,
    picker: FileDialog,
    pick: Option<Pick>,
    ask: Option<Ask>,
    exit: bool,
    status: String,
    help: bool,
    options: bool,
    filter: String,
    sidebar: bool,
    smoke: bool,
    ticks: u32,
    last_save: Instant,
    last_input: Instant,
    focus: Option<&'static str>,
}
fn textfile(p: &Path) -> Res<String> {
    if !p.is_file() || p.metadata()?.len() > 16 * 1024 * 1024 {
        return Err(err("请选择 16 MiB 以内的普通文本文件"));
    }
    fs::read_to_string(p)
}
fn new_file(p: &Path, s: &str) -> Res<()> {
    studio::create_output(p, |w| w.write_all(s.as_bytes()))
}
impl Tab {
    fn open(file: &Path, store: &Store) -> Res<Self> {
        let project = if file
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("brproj"))
        {
            Some(Project::parse(&textfile(file)?)?)
        } else {
            None
        };
        let file = if let Some(p) = &project {
            if p.file.starts_with("//") || p.file.starts_with(r"\\") {
                return Err(err("工程仅支持本地数据文件"));
            }
            file.parent().unwrap_or(Path::new(".")).join(&p.file)
        } else {
            file.to_owned()
        };
        let path = file.canonicalize()?;
        let mut doc = Document::open(&path)?;
        let bits = doc.raw.bit_len();
        let global = &store.prefs.global;
        let previous = store.prefs.lookup(&path.to_string_lossy(), &doc.revision);
        let mut v = previous
            .map(Values::display)
            .unwrap_or_else(|| global.open_style());
        let (mut origin, mut top, mut caret, mut col) = (0, 0, 0, 0);
        let mut panel = Panel::None;
        if let Some(p) = project {
            if p.len != bits {
                return Err(err("工程与数据长度不符"));
            }
            doc.project = true;
            doc.lab = p.settings;
            v.width = p.scope.pitch as usize;
            v.stride = 1;
            v.mode = 0;
            v.invert = p.scope.fmt.invert;
            v.lsb = p.scope.fmt.order == BitOrder::Lsb;
            v.zoom = ZOOMS.iter().position(|&z| z == p.zoom).unwrap_or(3);
            (origin, top, caret, col) = (p.scope.at, p.offset, p.offset, p.column);
            panel = Panel::Fields;
        } else if let Some(m) = previous {
            let (a, b, c) = m.valid_location(bits, v.width as u64 * v.stride);
            (origin, top, caret, col) = (
                a,
                b,
                c.unwrap_or(0),
                m.num("col", 0, v.width as u64 - 1) as usize,
            );
            doc.lab.fields =
                lab::Settings::fields_from(m.get("fields").unwrap_or(""), i64::MAX as u64)
                    .unwrap_or_default();
            doc.lab.mode = m.num("layer", 0, 4) as usize;
            doc.lab.base = m.num("base", 0, bits.saturating_sub(1));
            doc.lab.active =
                m.num("active", 0, doc.lab.fields.len().saturating_sub(1) as u64) as usize;
            doc.lab.chain = m.get("recipe").unwrap_or("").into();
            doc.lab.marks = m
                .get("marks")
                .unwrap_or("")
                .lines()
                .filter_map(|l| {
                    let (k, n) = l.split_once(' ')?;
                    let k = k.parse().ok()?;
                    (k < bits).then_some((k, n.to_string()))
                })
                .collect();
            panel = match m.get("panel") {
                Some("search") => Panel::Results,
                Some("fields") => Panel::Fields,
                Some("marks") => Panel::Marks,
                Some("stats") => Panel::Stats,
                Some("edit") => Panel::Edit,
                Some("transform") => Panel::Transform,
                Some("extract") => Panel::Extract,
                None if m.flag("lab", false) => match m.num("page", 0, 5) {
                    0 => Panel::Stats,
                    1 => Panel::Fields,
                    4 => Panel::Transform,
                    5 => Panel::Marks,
                    _ => Panel::Results,
                },
                _ => Panel::None,
            };
        }
        let offset = OffsetFormat::ALL[v.unit].format(caret, false);
        let mut form = Form::default();
        let search = global.child("search");
        if let Some(word) = search.get("pattern") {
            form.word = word.to_owned();
            form.kind = search.num("kind", 0, 2) as usize;
            form.aligned = search.flag("aligned", false);
            form.tol = search.num("tolerance", 0, 65536);
            form.rows = search.num("rows", 32, i64::MAX as u64).max(3);
            form.stable = search.num("stable", 2, i64::MAX as u64).max(1);
        }
        if v.mode != 0 {
            v.stride = 1;
        }
        if global.flag("params", true) {
            if let Some(m) = previous {
                form.protocol = m
                    .get("protocol")
                    .and_then(|s| protocol::Template::parse(s).ok())
                    .map(Arc::new);
                if let Some(p) = m.get("compare_tx") {
                    form.tx_path = p.into()
                }
            }
        }
        Ok(Self {
            designer: None,
            report_page: 0,
            report_row: 0,
            show_errors: !global.flag("params", true)
                || previous.is_none_or(|m| m.flag("mark_errors", true)),
            doc,
            v,
            origin,
            top,
            caret,
            col,
            frame: "0".into(),
            offset,
            sel: None,
            panel,
            paint: Default::default(),
            form,
            report: Arc::new(Output::Empty),
            analysis_form: None,
            job: None,
            follow: false,
            last_check: Instant::now(),
            reference: None,
            peer: None,
            palette: global.num("colors", 0, 3) as usize,
            generation: 0,
        })
    }
    fn name(&self) -> String {
        format!(
            "{}{}",
            if self.doc.history.dirty() { "* " } else { "" },
            self.doc
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
    }
    fn pitch(&self) -> u64 {
        self.v.width as u64 * self.v.stride
    }
    fn scope(&self) -> Scope {
        Scope {
            at: self.origin,
            pitch: self.pitch(),
            fmt: view::bit_format(self.v.lsb, self.v.invert),
        }
    }
    fn unit(&self) -> OffsetFormat {
        OffsetFormat::ALL[self.v.unit]
    }
    fn bits(&self) -> u64 {
        self.doc.raw.bit_len()
    }
    fn switch_view(&mut self, mode: usize) {
        self.v.mode = mode;
        if mode != 0 && self.v.stride != 1 {
            self.v.stride = 1;
            self.invalidate();
        }
    }
    fn toggle_panel(&mut self) {
        self.panel = if self.panel == Panel::None {
            Panel::Results
        } else {
            Panel::None
        };
    }
    fn fmt_offset(&mut self) {
        self.offset = self.unit().format(self.caret, false)
    }
    fn set_origin(&mut self, bit: u64) {
        self.origin = bit;
        self.top = bit;
        self.caret = bit;
        self.col = 0;
        self.sel = None;
        self.fmt_offset();
        self.invalidate()
    }
    fn invalidate(&mut self) {
        self.generation += 1;
        self.paint.wheel = Wheel::default();
        self.report = Arc::new(Output::Empty);
        self.analysis_form = None;
        if let Some(j) = self.job.take() {
            j.stop.store(true, Ordering::Relaxed)
        }
    }
    fn jump(&mut self, at: u64) -> Res<()> {
        if at >= self.bits() {
            return Err(err("位偏移超出范围"));
        }
        if at < self.origin {
            self.origin = 0;
            self.invalidate()
        }
        let row = (at - self.origin) / self.pitch();
        self.top = self.origin + row * self.pitch();
        self.caret = at;
        self.sel = None;
        let x = ((at - self.top) / self.v.stride) as usize;
        self.col = if x < self.paint.visible {
            0
        } else {
            x.saturating_sub(self.paint.visible / 3)
        };
        self.fmt_offset();
        Ok(())
    }
    fn refresh(&mut self) {
        self.invalidate();
        if self.origin >= self.bits() {
            self.set_origin(0)
        }
        self.caret = self.caret.min(self.bits().saturating_sub(1));
        self.top = self.top.min(self.caret);
        self.sel = None;
        self.fmt_offset()
    }
    fn edit(&mut self, at: u64, remove: u64, insert: Option<bitraster::Pattern>) -> Res<()> {
        if self.v.lsb || self.v.invert || self.v.stride != 1 {
            return Err(err("编辑前请关闭低位在前和反相，将步进设为 1"));
        }
        let next = self.doc.history.current().edit(at, remove, insert)?;
        self.doc.raw = self.doc.history.commit(next)?;
        self.follow = false;
        self.caret = at;
        self.refresh();
        Ok(())
    }
    fn history(&mut self, forward: bool) -> Res<()> {
        self.doc.raw = self.doc.history.step(forward)?;
        self.refresh();
        Ok(())
    }
    fn remember(&self, store: &mut Store) {
        if self.doc.history.dirty() || self.doc.history.undo() {
            return;
        }
        let mut m = self.v.save();
        m.set("origin", self.origin);
        m.set("top", self.top);
        m.set("col", self.col);
        m.set("cursor", self.caret);
        m.set("fields", self.doc.lab.template());
        m.set("layer", self.doc.lab.mode);
        if store.prefs.global.flag("params", true) {
            m.set("recipe", &self.doc.lab.chain);
            if let Some(t) = &self.form.protocol {
                if let Ok(s) = t.encode() {
                    m.set("protocol", s);
                    m.set("mark_errors", self.show_errors);
                    if t.ber.source == ber::Source::Reference {
                        m.set("compare_tx", self.form.tx_path.to_string_lossy());
                    }
                }
            }
        }
        m.set("base", self.doc.lab.base);
        m.set("active", self.doc.lab.active);
        m.set(
            "panel",
            match self.panel {
                Panel::Fields => "fields",
                Panel::Results => "search",
                Panel::Marks => "marks",
                Panel::Edit => "edit",
                Panel::Stats => "stats",
                Panel::Transform => "transform",
                Panel::Extract => "extract",
                Panel::None => "none",
            },
        );
        m.set(
            "marks",
            self.doc
                .lab
                .marks
                .iter()
                .map(|(k, n)| format!("{k} {n}\n"))
                .collect::<String>(),
        );
        store
            .prefs
            .remember(&self.doc.path.to_string_lossy(), &self.doc.revision, m)
    }
    fn preset(&self) -> String {
        let mut m = self.v.save();
        m.set("fields", self.doc.lab.template());
        format!("BRVIEW1\n{}", m.encode())
    }
    fn project(&self, p: &Path) -> Res<String> {
        if self.doc.history.undo()
            || self.doc.history.dirty()
            || self.v.stride != 1
            || self.bits() == 0
        {
            return Err(err("请先打开已保存的数据，步进设为 1，再保存工程"));
        }
        let path = self
            .doc
            .path
            .strip_prefix(p.parent().unwrap_or(Path::new(".")))
            .unwrap_or(&self.doc.path);
        let mut file = path.to_string_lossy().to_string();
        if cfg!(windows) {
            file = file.trim_start_matches(r"\\?\").to_owned()
        }
        let proj = Project {
            file,
            len: self.bits(),
            scope: self.scope(),
            offset: self.top,
            zoom: ZOOMS[self.v.zoom],
            column: self.col,
            settings: self.doc.lab.clone(),
        };
        let encoded = proj.encode();
        Project::parse(&encoded)?;
        Ok(encoded)
    }
    fn follow(&mut self) -> Res<()> {
        if !self.follow || self.last_check.elapsed() < Duration::from_millis(800) {
            return Ok(());
        }
        self.last_check = Instant::now();
        if self.doc.history.undo() || self.doc.history.dirty() {
            self.follow = false;
            return Err(err("编辑期间已暂停跟踪"));
        }
        let size = self.doc.path.metadata()?.len();
        if size < self.doc.raw.byte_len() {
            self.follow = false;
            return Err(err("文件已截短，请重新打开"));
        }
        if size != self.doc.raw.byte_len() {
            let rev = Revision::open(&self.doc.path)?;
            self.doc.raw = rev.reader()?;
            self.doc.history = History::new(rev);
            self.doc.revision.clear();
            self.refresh();
            self.top = self.origin + (self.bits() - 1 - self.origin) / self.pitch() * self.pitch();
            self.top = self
                .top
                .saturating_sub(
                    self.paint.rows.saturating_sub(1) as u64
                        * self.pitch().min(u64::MAX / self.paint.rows.max(1) as u64),
                )
                .max(self.origin);
        }
        Ok(())
    }
}
impl Drop for Tab {
    fn drop(&mut self) {
        if let Some(j) = &self.job {
            j.stop.store(true, Ordering::Relaxed)
        }
    }
}
impl App {
    fn new() -> Self {
        let arg = env::args_os().nth(1);
        let smoke = arg.as_deref() == Some(std::ffi::OsStr::new("--smoke-test"));
        let store = if smoke {
            Store::load(&env::temp_dir().join(format!("bitraster-smoke-{}", std::process::id())))
        } else {
            Store::load(&settings_path())
        };
        Self::with_store(store, arg, smoke)
    }
    fn with_store(store: Store, arg: Option<std::ffi::OsString>, smoke: bool) -> Self {
        let status = store.warning.clone().unwrap_or_else(|| "就绪".into());
        let sidebar = store.prefs.global.flag("group", true);
        let mut picker = FileDialog::new().allow_file_overwrite(false);
        let c = picker.config_mut();
        c.as_modal = true;
        c.anchor = Some((egui::Align2::CENTER_CENTER, vec2(0., 0.)));
        c.default_size = vec2(775., 515.);

        let l = &mut c.labels;
        l.title_select_file = "打开文件".into();
        l.title_save_file = "保存到新文件".into();
        l.cancel = "取消".into();
        l.reload = "刷新".into();
        l.show_hidden = "显示隐藏文件".into();
        l.heading_devices = "设备".into();
        l.heading_places = "位置".into();
        l.heading_pinned = "固定".into();
        l.home_dir = "主目录".into();
        l.desktop_dir = "桌面".into();
        l.downloads_dir = "下载".into();
        l.documents_dir = "文档".into();
        l.open_button = "打开".into();
        l.save_button = "保存".into();
        l.cancel_button = "取消".into();
        l.file_name = "文件名".into();
        l.file_filter_all_files = "全部文件".into();
        l.selected_file = "选中文件".into();
        let mut a = Self {
            tabs: vec![],
            index: 0,
            store,
            picker,
            pick: None,
            ask: None,
            exit: false,
            status,
            help: false,
            options: false,
            filter: String::new(),
            sidebar,
            smoke,
            ticks: 0,
            last_save: Instant::now(),
            last_input: Instant::now(),
            focus: None,
        };
        let target = if smoke {
            Some(sample())
        } else {
            arg.map(PathBuf::from).or_else(|| {
                if a.store.prefs.global.flag("resume", false) {
                    a.store.prefs.recent.first().map(PathBuf::from)
                } else {
                    None
                }
            })
        };
        if let Some(path) = target {
            if let Err(e) = a.open(&path) {
                if smoke {
                    panic!("{e}")
                }
                a.status = e.to_string()
            }
        }
        a
    }
    fn save_prefs(&mut self) -> Res<()> {
        if self.smoke {
            return Ok(());
        }
        for t in &self.tabs {
            t.remember(&mut self.store)
        }
        if let Some(t) = self.tabs.get(self.index) {
            if !t.doc.project {
                self.store.prefs.global.set("last", t.v.save().encode());
            }
            if self.store.prefs.global.flag("params", true) {
                let mut s = Values::default();
                s.set("pattern", &t.form.word);
                s.set("kind", t.form.kind);
                s.set("aligned", t.form.aligned);
                s.set("tolerance", t.form.tol);
                s.set("rows", t.form.rows);
                s.set("stable", t.form.stable);
                self.store.prefs.global.set("search", s.encode())
            }
        }
        self.store.prefs.global.set("group", self.sidebar);
        self.store.flush()?;
        self.last_save = Instant::now();
        Ok(())
    }
    fn open(&mut self, p: &Path) -> Res<()> {
        if !self.smoke {
            self.save_prefs()?;
        }
        let t = Tab::open(p, &self.store)?;
        self.status = t
            .doc
            .frame_error
            .clone()
            .unwrap_or_else(|| format!("已打开    {}", p.display()));
        self.store.prefs.touch(&p.to_string_lossy());
        if let Some(i) = self.tabs.iter().position(|o| o.doc.path == t.doc.path) {
            if t.doc.project {
                if self.tabs[i].doc.history.dirty() {
                    return Err(err("请先保存当前修改"));
                }
                self.tabs[i] = t;
            }
            self.index = i;
        } else {
            self.tabs.push(t);
            self.index = self.tabs.len() - 1;
        }
        Ok(())
    }
    fn close(&mut self) {
        self.close_at(self.index)
    }
    fn close_at(&mut self, index: usize) {
        let _ = self.save_prefs();
        self.tabs.remove(index);
        if index < self.index {
            self.index -= 1;
        }
        self.index = self.index.min(self.tabs.len().saturating_sub(1));
        self.ask = None;
        self.status = "文件已关闭".into()
    }
    fn browse(&mut self, kind: Pick) {
        let name = match kind {
            Pick::SaveLayout => "protocol.toml",
            Pick::Save => "edited.bin",
            Pick::Join => "joined.bin",
            Pick::Fields => "fields.brfields",
            Pick::Project => "analysis.brproj",
            Pick::Export => "report.csv",
            Pick::Columns => "fields.csv",
            Pick::Bitmap => "view.bmp",
            Pick::Extract => "payload.bin",
            Pick::Aligned => "aligned.bin",
            Pick::SavePreset => "display.brview",
            _ => "",
        };
        let cfg = self.picker.config_mut();
        cfg.default_file_name = name.into();
        if let Some(path) = self.store.prefs.global.get("directory") {
            cfg.initial_directory = PathBuf::from(path)
        }
        self.pick = Some(kind);
        if name.is_empty() {
            self.picker.pick_file()
        } else {
            self.picker.save_file()
        }
    }
    fn selected(&mut self, p: PathBuf) -> Res<()> {
        let kind = self.pick.take().unwrap_or(Pick::Open);
        if let Some(dir) = p.parent() {
            self.store
                .prefs
                .global
                .set("directory", dir.to_string_lossy())
        }
        match kind {
            Pick::Open => return self.open(&p),
            Pick::Compare => {
                let peer = Tab::open(&p, &self.store)?;
                let t = self
                    .tabs
                    .get_mut(self.index)
                    .ok_or_else(|| err("请先打开文件"))?;
                t.peer = Some(Box::new(peer));
                self.status = "右侧为只读对照，滚动和缩放跟随左侧".into();
                return Ok(());
            }
            Pick::Join => {
                let paths = self.tabs.iter().map(|t| t.doc.path.clone()).collect();
                return self.tabs[self.index].start(Work::Join(paths, p));
            }
            _ => {}
        }
        let t = self
            .tabs
            .get_mut(self.index)
            .ok_or_else(|| err("请先打开文件"))?;
        match kind {
            Pick::OpenLayout | Pick::SaveLayout | Pick::CompareTx => {
                let d = t.designer.as_mut().ok_or_else(|| err("请先打开协议模板"))?;
                d.error.clear();
                let res = (|| -> Res<()> {
                    match kind {
                        Pick::OpenLayout => {
                            d.doc = protocol::Template::parse(&textfile(&p)?)?;
                            d.index = 0;
                            d.tx_path.clear();
                        }
                        Pick::SaveLayout => new_file(&p, &d.doc.encode()?)?,
                        _ => d.tx_path = p.clone(),
                    }
                    Ok(())
                })();
                if let Err(e) = res {
                    d.error = e.to_string();
                    return Err(e);
                }
            }
            Pick::Template => {
                t.doc.lab.fields = lab::Settings::fields_from(&textfile(&p)?, t.pitch())?;
                t.doc.lab.active = 0;
                t.doc.lab.mode = 4;
                t.generation += 1;
                t.panel = Panel::Fields;
            }
            Pick::Fields => new_file(&p, &t.doc.lab.template())?,
            Pick::Project => new_file(&p, &t.project(&p)?)?,
            Pick::SavePreset => new_file(&p, &t.preset())?,
            Pick::LoadPreset => {
                let text = textfile(&p)?;
                let m = Values::parse(
                    text.strip_prefix("BRVIEW1\n")
                        .ok_or_else(|| err("配置预设格式错误"))?,
                );
                let v = m.display();
                let fields = lab::Settings::fields_from(
                    m.get("fields").unwrap_or(""),
                    v.width as u64 * v.stride,
                )?;
                t.v = v;
                if !fields.is_empty() {
                    t.doc.lab.fields = fields;
                    t.doc.lab.active = 0;
                    t.panel = Panel::Fields;
                    t.doc.lab.mode = 4;
                    t.generation += 1;
                }
                t.set_origin(0);
            }
            Pick::Ref => {
                t.form.reference = p.clone();
                t.panel = Panel::Results;
            }
            Pick::Peer => {
                if !p.is_file() {
                    return Err(err("请选择普通文件"));
                }
                t.reference = Some(Binary::new(File::open(&p)?)?);
                t.v.mode = 0;
                t.doc.lab.mode = 2;
                t.generation += 1;
            }
            Pick::Bitmap => {
                let paint = &t.paint;
                let pixels = paint
                    .bitmap_pixels()
                    .filter(|_| t.v.mode == 0)
                    .ok_or_else(|| err("请先切换到比特位图"))?;
                studio::create_output(&p, |w| {
                    grid::write_bitmap(w, paint.visible, paint.rows, &pixels, |c| shade(*c))
                })?;
            }
            Pick::Open => unreachable!(),
            _ => return t.start(Work::Export(kind, p)),
        }
        self.status = format!("已完成    {}", p.display());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_legacy_bookmarks_position_and_field_choice() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("samples/telemetry.bin")
            .canonicalize()
            .unwrap();
        let dir = env::temp_dir().join(format!("bitraster-restore-test-{}", std::process::id()));
        let path = dir.join("settings.v1");
        let mut store = Store::load(&path);
        let doc = Document::open(&file).unwrap();
        let mut m = Values::default();
        m.set("view", 0);
        m.set("columns", 128);
        m.set("col", 24);
        m.set("top", 256);
        m.set("cursor", 288);
        m.set("recipe", "rev | xor:55AA");
        m.set("marks", "278 check\n");
        m.set("lab", true);
        m.set("page", 1);
        m.set("fields", include_str!("../samples/telemetry.brfields"));
        m.set("active", 2);
        store
            .prefs
            .remember(&file.to_string_lossy(), &doc.revision, m);
        store.prefs.global.set("size", "1440 900 1");
        store.flush().unwrap();
        for _ in 0..2 {
            let mut store = Store::load(&path);
            assert_eq!(window_size(&store.prefs.global), [1440., 900., 1.]);
            let t = Tab::open(&file, &store).unwrap();
            assert_eq!((t.top, t.caret, t.col), (256, 288, 24));
            assert_eq!(t.doc.lab.chain, "rev | xor:55AA");
            assert_eq!(t.doc.lab.active, 2);
            assert_eq!(t.doc.lab.marks, vec![(278, "check".to_owned())]);
            assert!(t.panel == Panel::Fields);
            t.remember(&mut store);
            store.flush().unwrap();
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;
    fn data(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("samples")
            .join(name)
    }
    #[test]
    fn tall_saved_panel_leaves_room_for_data_at_minimum_size() {
        for size in [vec2(780., 500.), vec2(840., 622.), vec2(1440., 944.)] {
            let store = Store::load(
                &env::temp_dir().join(format!("br-height-test-{}", std::process::id())),
            );
            let mut app = App::with_store(store, None, true);
            app.store.prefs.global.set("height", 1200);
            let ctx = egui::Context::default();
            fonts(&ctx);
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.draw(ctx).unwrap());
            }
            let t = &app.tabs[app.index];
            assert!(t.panel == Panel::Fields);
            assert!(
                t.paint.visible > 0 && t.paint.rows > 0,
                "no bitmap at {size:?}"
            );
        }
    }
    #[test]
    fn render_every_zoom_and_synchronize_an_independent_view() {
        let store =
            Store::load(&env::temp_dir().join(format!("br-display-test-{}", std::process::id())));
        let mut t = Tab::open(&data("sample-errors.bin"), &store).unwrap();
        assert_eq!(t.v.mode, 4);
        t.peer = Some(Box::new(
            Tab::open(&data("sample-128bit.bin"), &store).unwrap(),
        ));
        let ctx = egui::Context::default();
        fonts(&ctx);
        let draw = |t: &mut Tab, width: f32| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    t.tools(ui, &mut None, &mut None).unwrap();
                    t.canvases(ui).unwrap();
                });
            });
        };
        for zoom in 0..ZOOMS.len() {
            t.v.mode = 0;
            t.v.zoom = zoom;
            t.jump(128).unwrap();
            for width in [780., 1360.] {
                draw(&mut t, width);
                let peer = t.peer.as_ref().unwrap();
                assert_eq!(peer.v, t.v);
                assert_eq!(peer.top, t.top);
                assert!(t.paint.visible > 0 && peer.paint.visible > 0);
                assert_eq!(t.paint.visible, peer.paint.visible);
                assert_eq!(t.paint.rows, peer.paint.rows);
                let image = t.paint.image.as_ref().unwrap();
                assert_ne!(
                    image.pixels[0],
                    peer.paint.image.as_ref().unwrap().pixels[0]
                );
                let mut bmp = Vec::new();
                grid::write_bitmap(
                    &mut bmp,
                    t.paint.visible,
                    t.paint.rows,
                    &image.pixels,
                    |c| shade(*c),
                )
                .unwrap();
                assert_eq!(&bmp[..2], b"BM");
                assert_eq!(bmp.len(), 54 + image.pixels.len() * 4);
                assert_eq!(&bmp[54..58], &shade(image.pixels[0]).to_le_bytes());
            }
        }
        for view in 1..=4 {
            t.v.mode = view;
            draw(&mut t, 1360.);
            assert!(!t.paint.lines.is_empty());
            let n = t.paint.loads;
            draw(&mut t, 1360.);
            assert_eq!(n, t.paint.loads);
        }
    }
    #[test]
    fn search_utf8_question_mark_as_literal() {
        let form = Form {
            kind: 2,
            word: "a?测".into(),
            ..Form::default()
        };
        assert_eq!(form.code().unwrap().known, 40);
    }
}
