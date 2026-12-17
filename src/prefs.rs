// Local GUI preferences. File state is keyed by the canonical path and the source revision.
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const HEADER: &str = "BitRasterPreferences/1";
const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const DOCS: usize = 24;
pub const ZOOMS: [i32; 9] = [1, 2, 3, 4, 6, 8, 12, 16, 24];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(BTreeMap<String, String>);
impl Values {
    pub fn set(&mut self, k: &str, v: impl ToString) {
        self.0.insert(k.to_owned(), v.to_string());
    }
    pub fn del(&mut self, k: &str) {
        self.0.remove(k);
    }
    pub fn drop_prefix(&mut self, k: &str) {
        self.0.retain(|x, _| !x.starts_with(k));
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    pub fn num(&self, k: &str, default: u64, max: u64) -> u64 {
        self.get(k)
            .and_then(|v| v.parse().ok())
            .filter(|&v| v <= max)
            .unwrap_or(default)
    }
    pub fn flag(&self, k: &str, default: bool) -> bool {
        match self.get(k) {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }
    pub fn encode(&self) -> String {
        let mut s = String::new();
        for (key, value) in &self.0 {
            s.push_str(key);
            s.push('\t');
            s.push_str(
                &value
                    .replace('%', "%25")
                    .replace('\r', "%0D")
                    .replace('\n', "%0A")
                    .replace('\t', "%09"),
            );
            s.push('\n');
        }
        s
    }
    pub fn parse(input: &str) -> Self {
        let mut values = Self::default();
        for line in input.lines().take(8192) {
            if let Some((k, v)) = line.split_once('\t') {
                if !k.is_empty() && k.len() <= 128 && !v.contains('\0') {
                    values.set(
                        k,
                        v.replace("%09", "\t")
                            .replace("%0A", "\n")
                            .replace("%0D", "\r")
                            .replace("%25", "%"),
                    );
                }
            }
        }
        values
    }
    pub fn child(&self, k: &str) -> Self {
        Self::parse(self.get(k).unwrap_or(""))
    }
    pub fn display(&self) -> Display {
        let n = i64::MAX as u64;
        let stride = self.num("step", 1, n).max(1);
        let width = self.num("columns", 128, n).max(1);
        let stride = if width > n / stride { 1 } else { stride };
        Display {
            width: width as usize,
            stride,
            mode: self.num("view", 4, 4) as usize,
            unit: self.num("unit", 0, 2) as usize,
            zoom: self.num("zoom", 3, 8) as usize,
            lsb: self.flag("lsb", false),
            invert: self.flag("invert", false),
            grid: self.flag("grid", true),
        }
    }
    pub fn open_style(&self) -> Display {
        self.child(if self.flag("pinned", false) {
            "preset"
        } else {
            "last"
        })
        .display()
    }
    pub fn valid_location(&self, bits: u64, pitch: u64) -> (u64, u64, Option<u64>) {
        if bits == 0 || pitch == 0 {
            return (0, 0, None);
        }
        let origin = self.num("origin", 0, bits - 1);
        let top = self.num("top", origin, bits - 1).max(origin);
        let top = origin + (top - origin) / pitch * pitch;
        let caret = self.num("cursor", top, bits - 1).max(origin);
        (origin, top, Some(caret))
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub width: usize,
    pub stride: u64,
    pub mode: usize,
    pub unit: usize,
    pub zoom: usize,
    pub grid: bool,
    pub lsb: bool,
    pub invert: bool,
}
impl Display {
    pub fn save(self) -> Values {
        let mut m = Values::default();
        m.set("columns", self.width);
        m.set("step", self.stride);
        m.set("view", self.mode);
        m.set("unit", self.unit);
        m.set("zoom", self.zoom);
        m.set("grid", self.grid);
        m.set("lsb", self.lsb);
        m.set("invert", self.invert);
        m
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Preferences {
    pub global: Values,
    docs: Vec<Values>,
    pub recent: Vec<String>,
}
impl Preferences {
    pub fn touch(&mut self, path: &str) {
        if !self.global.flag("recent", true) {
            return;
        }
        self.recent.retain(|v| v != path);
        self.recent.insert(0, path.into());
        self.recent.truncate(10);
    }
    pub fn remember(&mut self, path: &str, revision: &str, mut v: Values) {
        if !self.global.flag("remember", true) || revision.is_empty() {
            return;
        }
        self.docs.retain(|m| m.get("path") != Some(path));
        v.set("path", path);
        v.set("rev", revision);
        self.docs.insert(0, v);
        self.docs.truncate(DOCS);
    }
    pub fn lookup(&self, path: &str, revision: &str) -> Option<&Values> {
        if revision.is_empty() || !self.global.flag("remember", true) {
            return None;
        }
        self.docs
            .iter()
            .find(|m| m.get("path") == Some(path) && m.get("rev") == Some(revision))
    }
    pub fn forget_documents(&mut self) {
        self.docs.clear();
    }
    pub fn privacy(&mut self) {
        if !self.global.flag("remember", true) {
            self.forget_documents()
        }
        if !self.global.flag("recent", true) {
            self.recent.clear();
            self.global.set("resume", false);
        }
        if !self.global.flag("params", true) {
            self.global.drop_prefix("param.");
            self.global.del("search");
            for m in &mut self.docs {
                m.del("recipe");
                m.del("protocol");
                m.del("compare_tx");
                m.del("mark_errors");
                m.del("chain");
            }
        }
        if !self.global.flag("window", true) {
            self.global.del("size");
            self.global.del("height");
            self.global.del("sidebar_width");
        }
    }
    pub fn encode(&self) -> String {
        let mut text = format!("{HEADER}\n[global]\n{}", self.global.encode());
        let mut paths = Values::default();
        for (i, v) in self.recent.iter().take(10).enumerate() {
            paths.set(&i.to_string(), v);
        }
        text.push_str("[recent]\n");
        text.push_str(&paths.encode());
        for v in &self.docs {
            let val = v.encode();
            if text.len() + val.len() + 8 > MAX_BYTES {
                break;
            }
            text.push_str("[file]\n");
            text.push_str(&val);
        }
        text
    }
    pub fn parse(text: &str) -> io::Result<Self> {
        let Some(body) = text.strip_prefix("BitRasterPreferences/1\n[global]\n") else {
            return Err(io::Error::other("无法识别偏好设置文件。"));
        };
        let Some((main, rest)) = body
            .split_once("\n[recent]\n")
            .or_else(|| body.strip_prefix("[recent]\n").map(|r| ("", r)))
        else {
            return Err(io::Error::other("偏好设置记录不完整。"));
        };
        let mut a = Self {
            global: Values::parse(main),
            ..Self::default()
        };
        let rest = format!("\n{rest}");
        let mut chunks = rest.split("\n[file]\n");
        let paths = Values::parse(chunks.next().unwrap_or_default());
        for i in 0..10 {
            if let Some(v) = paths.get(&i.to_string()).filter(|v| !v.is_empty()) {
                a.recent.push(v.into());
            }
        }
        for s in chunks.take(DOCS) {
            let m = Values::parse(s);
            if m.get("path").is_some() && m.get("rev").is_some() {
                a.docs.push(m)
            }
        }
        a.privacy();
        Ok(a)
    }
}

// v0.1 on Linux and macOS wrote exactly these five scalar settings using
// json.dump. Accept only its flat schema and leave the source file untouched.
fn legacy_display(path: &Path) -> Option<Display> {
    if path.file_name()? != "settings.v1" {
        return None;
    }
    let path = path.with_file_name("view.json");
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 1024 {
        return None;
    }
    let input = fs::read_to_string(path).ok()?;
    let mut pairs = BTreeMap::new();
    let fields = input.trim().strip_prefix('{')?.strip_suffix('}')?;
    for pair in fields.split(',') {
        let (k, v) = pair.split_once(':')?;
        let k = k.trim().strip_prefix('"')?.strip_suffix('"')?;
        if pairs.insert(k, v.trim()).is_some() {
            return None;
        }
    }
    if pairs.len() != 5 {
        return None;
    }
    let flag = |k: &str| match *pairs.get(k)? {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    let mode = match *pairs.get("mode")? {
        r#""Hex + ASCII""# => 4,
        r#""Bitmap""# => 0,
        r#""Bits""# => 1,
        _ => return None,
    };
    let width = pairs.get("width")?.parse::<usize>().ok()?;
    let scale = pairs.get("scale")?.parse::<i32>().ok()?;
    if !(1..=i64::MAX as usize).contains(&width) || !(1..=32).contains(&scale) {
        return None;
    }
    let zoom = ZOOMS
        .iter()
        .enumerate()
        .min_by_key(|(_, z)| z.abs_diff(scale))?
        .0;
    Some(Display {
        mode,
        width,
        zoom,
        lsb: flag("lsb")?,
        invert: flag("invert")?,
        ..Values::default().display()
    })
}

pub struct Store {
    pub prefs: Preferences,
    pub file: PathBuf,
    previous: String,
    pub warning: Option<String>,
}
impl Store {
    pub fn load(path: &Path) -> Self {
        let mut s = Store {
            file: path.into(),
            prefs: Preferences::default(),
            previous: String::new(),
            warning: None,
        };
        match fs::metadata(path) {
            Ok(m) if m.len() <= MAX_BYTES as u64 => {
                match fs::read_to_string(path).and_then(|v| Preferences::parse(&v).map(|p| (p, v)))
                {
                    Ok((prefs, old)) => {
                        s.prefs = prefs;
                        s.previous = old;
                    }
                    Err(_) => {
                        s.warning = Some(
                            "配置无法读取，已用默认值。原配置将备份为 settings.invalid。".into(),
                        );
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if let Some(v) = legacy_display(path) {
                    s.prefs.global.set("last", v.save().encode());
                }
            }
            _ => s.warning = Some("无法加载本地设置，请检查配置目录或文件大小。".into()),
        }
        s
    }
    pub fn flush(&mut self) -> io::Result<bool> {
        self.prefs.privacy();
        let data = self.prefs.encode();
        if data == self.previous {
            return Ok(false);
        }
        if data.len() > MAX_BYTES {
            return Err(io::Error::other("配置超过容量上限。"));
        }
        let parent = self
            .file
            .parent()
            .ok_or_else(|| io::Error::other("无配置目录。"))?;
        fs::create_dir_all(parent)?;
        if self.warning.is_some() && self.file.exists() {
            fs::copy(&self.file, self.file.with_extension("invalid"))?;
        }
        let tmp = self
            .file
            .with_extension(format!("{}.tmp", std::process::id()));
        let write = || -> io::Result<()> {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(data.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.file)
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        self.previous = data;
        self.warning = None;
        Ok(true)
    }
}
