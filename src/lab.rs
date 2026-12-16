// Coordinates are absolute bits in the logical stream, unless explicitly frame-relative.
use super::*;
use std::io::Write;
pub type Res<T> = io::Result<T>;
pub fn require(ok: bool, msg: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid(msg))
    }
}
pub fn num(s: &str) -> Res<u64> {
    s.trim()
        .parse()
        .map_err(|_| invalid("请输入十进制非负整数。"))
}
pub fn value(b: &[u8], i: usize) -> u8 {
    (b[i / 8] >> (7 - i % 8)) & 1
}
pub fn unpack(b: &[u8], n: usize) -> Vec<u8> {
    (0..n).map(|i| value(b, i)).collect()
}
pub fn pack(b: &[u8]) -> Vec<u8> {
    b.chunks(8)
        .map(|v| v.iter().enumerate().fold(0, |r, (i, x)| r | (x << (7 - i))))
        .collect()
}
pub fn bits(src: &mut Binary<impl Read + Seek>, fmt: BitFormat, at: u64, n: usize) -> Res<Vec<u8>> {
    Ok(unpack(&src.read_bits(at, n, fmt)?, n))
}
pub fn pattern(b: &[u8]) -> Res<Pattern> {
    require(!b.is_empty(), "变换结果为空。")?;
    Ok(Pattern {
        bytes: pack(b),
        bits: b.len(),
    })
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Col {
    pub n: u64,
    pub ones: u64,
    pub flips: u64,
    last: u8,
}
impl Col {
    pub fn add(&mut self, b: u8) {
        if b > 1 {
            return;
        }
        if self.n > 0 && self.last != b {
            self.flips += 1;
        }
        self.last = b;
        self.ones += b as u64;
        self.n += 1;
    }
    pub fn p(self) -> f64 {
        self.ones as f64 / self.n.max(1) as f64
    }
    pub fn flip(self) -> f64 {
        self.flips as f64 / self.n.saturating_sub(1).max(1) as f64
    }
    pub fn h(self) -> f64 {
        let p = self.p();
        if p == 0. || p == 1. {
            0.
        } else {
            -p * p.log2() - (1. - p) * (1. - p).log2()
        }
    }
    pub fn fixed(self) -> bool {
        self.n >= 2 && (self.ones == 0 || self.ones == self.n)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scope {
    pub at: u64,
    pub pitch: u64,
    pub fmt: BitFormat,
}
impl Scope {
    pub fn count(self, len: u64) -> Res<u64> {
        require(
            self.pitch > 0 && self.pitch <= len.saturating_sub(self.at),
            "没有完整帧，请检查起点和列数。",
        )?;
        Ok((len - self.at) / self.pitch)
    }
}
#[derive(Default)]
pub struct Profile {
    pub cols: Vec<Col>,
    pub overview: Vec<f64>,
    pub n: u64,
}
pub fn profile(source: &mut Binary<impl Read + Seek>, s: Scope, stop: &AtomicBool) -> Res<Profile> {
    let n = s.count(source.bit_len())?;
    require(
        s.pitch <= 8_388_608,
        "单次全列统计支持 8,388,608 列。可使用视窗统计分析更宽的帧。",
    )?;
    let mut cols = vec![Col::default(); s.pitch as usize];
    let m = n.min(512) as usize;
    let mut sums = vec![(0u64, 0u64); m];
    for row in 0..n {
        check_cancel(Some(stop))?;
        let bytes = source.read_bits(s.at + row * s.pitch, s.pitch as usize, s.fmt)?;
        let k = (row as u128 * m as u128 / n as u128) as usize;
        sums[k].0 += bytes.iter().map(|v| v.count_ones() as u64).sum::<u64>();
        sums[k].1 += s.pitch;
        for (i, c) in cols.iter_mut().enumerate() {
            c.add(value(&bytes, i));
        }
    }
    Ok(Profile {
        cols,
        overview: sums
            .into_iter()
            .map(|(a, b)| a as f64 / b.max(1) as f64)
            .collect(),
        n,
    })
}
pub fn measure(
    src: &mut Binary<impl Read + Seek>,
    fmt: BitFormat,
    r: studio::Region,
    stop: &AtomicBool,
) -> Res<String> {
    let (n, count) = r.dimensions(src.bit_len())?;
    let mut c = Col::default();
    for i in 0..n {
        check_cancel(Some(stop))?;
        for j in 0..r.width {
            if j % 65536 == 0 {
                check_cancel(Some(stop))?;
            }
            c.add(src.read_bit(r.start + i * r.pitch + j * r.step, fmt)?);
        }
    }
    Ok(format!("起始位 {}    ·    {} 列 × {n} 行\n\n{count} 位    ·    {} 整字节 + {} 位\n0    {} 位\n1    {} 位    ({:.4}%)\n相邻翻转    {} 次\n二元熵    {:.5} bit",r.start,r.width,count/8,count%8,c.n-c.ones,c.ones,c.p()*100.,c.flips,c.h()))
}
pub fn csv_safe(s: &str) -> String {
    let prefix = if s.trim_start().starts_with(['=', '@', '+', '-']) && s.parse::<f64>().is_err() {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", s.replace('"', "\"\""))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub start: u64,
    pub width: usize,
    pub typ: String,
    pub order: String,
    pub scale: f64,
    pub bias: f64,
    pub unit: String,
    pub labels: String,
}
impl Field {
    pub fn parse(line: &str, pitch: u64) -> Res<Self> {
        let f: Vec<_> = line.split('|').map(str::trim).collect();
        require(
            f.len() == 9 && !f[0].is_empty() && !line.contains(['\n', '\r', '\t']),
            "字段格式为 名称|起点|位宽|类型|位序|倍率|偏移|单位|枚举。",
        )?;
        let field = Self {
            name: f[0].into(),
            start: num(f[1])?,
            width: num(f[2])? as usize,
            typ: f[3].to_uppercase(),
            order: f[4].to_uppercase(),
            scale: f[5].parse().map_err(|_| invalid("倍率应为数字。"))?,
            bias: f[6].parse().map_err(|_| invalid("偏移应为数字。"))?,
            unit: f[7].into(),
            labels: f[8].into(),
        };
        require(
            field.width > 0
                && field.width <= 64
                && field.start <= pitch.saturating_sub(field.width as u64)
                && field.width as u64 <= pitch,
            "字段应为帧内连续的 1–64 位。",
        )?;
        let kind = field.typ.as_str();
        require(
            matches!(kind, "U" | "I" | "F" | "HEX" | "BIN" | "CRC16")
                || kind
                    .strip_prefix('Q')
                    .is_some_and(|v| v.parse::<usize>().is_ok_and(|n| n <= 63)),
            "类型应为 U、I、F、HEX、BIN、Qn 或 CRC16。",
        )?;
        require(
            kind != "F" || matches!(field.width, 32 | 64),
            "浮点字段仅支持 32 或 64 位。",
        )?;
        require(
            kind != "CRC16" || field.width == 16 && field.start % 8 == 0,
            "CRC16 字段宽度 16，须字节对齐。",
        )?;
        require(
            matches!(field.order.as_str(), "BE" | "LSB")
                || field.order == "LE" && field.width % 8 == 0,
            "BE 高位优先，LSB 反转字段位序，LE 要求整字节。",
        )?;
        require(
            field.scale.is_finite() && field.bias.is_finite(),
            "倍率和偏移应为有限值。",
        )?;
        for entry in field.labels.split(',').filter(|s| !s.is_empty()) {
            require(
                entry.split_once('=').is_some_and(|(k, _)| num(k).is_ok()),
                "枚举格式如 0=正常,1=异常。",
            )?;
        }
        Ok(field)
    }
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.name,
            self.start,
            self.width,
            self.typ,
            self.order,
            self.scale,
            self.bias,
            self.unit,
            self.labels
        )
    }
    pub fn raw(&self, b: &[u8]) -> u64 {
        let mut v = 0;
        for i in 0..self.width {
            let j = match self.order.as_str() {
                "LE" => self.width - 8 - (i / 8) * 8 + i % 8,
                "LSB" => self.width - 1 - i,
                _ => i,
            };
            v = (v << 1) | value(b, j) as u64;
        }
        v
    }
    pub fn decode(&self, v: u64) -> (f64, String) {
        let signed = ((v << (64 - self.width)) as i64) >> (64 - self.width);
        let x = match self.typ.as_str() {
            "I" => signed as f64,
            "F" => {
                if self.width == 32 {
                    f32::from_bits(v as u32) as f64
                } else {
                    f64::from_bits(v)
                }
            }
            t if t.starts_with('Q') => {
                signed as f64 * 2f64.powi(-t[1..].parse::<i32>().unwrap_or(0))
            }
            _ => v as f64,
        };
        let y = x * self.scale + self.bias;
        let mut text = match self.typ.as_str() {
            "HEX" | "CRC16" => format!("0x{v:0w$X}", w = self.width.div_ceil(4)),
            "BIN" => format!("{v:0w$b}", w = self.width),
            "U" if self.scale == 1. && self.bias == 0. => v.to_string(),
            "I" if self.scale == 1. && self.bias == 0. => signed.to_string(),
            _ => {
                if y != 0. && !(1e-6..1e10).contains(&y.abs()) {
                    format!("{y:.6e}")
                } else {
                    format!("{y:.8}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned()
                }
            }
        };
        if !self.unit.is_empty() {
            text.push(' ');
            text.push_str(&self.unit);
        }
        for (k, name) in self.labels.split(',').filter_map(|v| v.split_once('=')) {
            if num(k).ok() == Some(v) {
                text = format!("{name} ({text})");
                break;
            }
        }
        (y, text)
    }
    pub fn read(&self, b: &mut Binary<impl Read + Seek>, s: Scope, at: u64) -> Res<(f64, String)> {
        require(
            self.start + self.width as u64 <= s.pitch,
            "字段超出当前帧。",
        )?;
        let raw = self.raw(&b.read_bits(at + self.start, self.width, s.fmt)?);
        let (mut n, mut text) = self.decode(raw);
        if self.typ == "CRC16" {
            let mut crc = 0xffff;
            let mut off = 0;
            while off < self.start {
                let count = (self.start - off).min(65536);
                crc = crc16(crc, &b.read_bits(at + off, count as usize, s.fmt)?);
                off += count;
            }
            let good = crc as u64 == raw;
            text.push_str(if good { " 通过" } else { " 错误" });
            n = if good { 1. } else { 0. };
        }
        Ok((n, text))
    }
}
pub fn crc16(mut crc: u16, bytes: &[u8]) -> u16 {
    for &b in bytes {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
pub fn field_csv(
    b: &mut Binary<impl Read + Seek>,
    s: Scope,
    fields: &[Field],
    w: &mut impl Write,
    stop: &AtomicBool,
) -> Res<()> {
    let n = s.count(b.bit_len())?;
    write!(w, "\u{feff}frame,start_bit")?;
    for f in fields {
        write!(w, ",{}", csv_safe(&f.name))?;
    }
    writeln!(w)?;
    for i in 0..n {
        check_cancel(Some(stop))?;
        let at = s.at + i * s.pitch;
        write!(w, "{},{}", i + 1, at)?;
        for f in fields {
            write!(w, ",{}", csv_safe(&f.read(b, s, at)?.1))?;
        }
        writeln!(w)?;
    }
    Ok(())
}
#[derive(Clone, Default)]
pub struct Settings {
    pub fields: Vec<Field>,
    pub marks: Vec<(u64, String)>,
    pub chain: String,
    pub base: u64,
    pub mode: usize,
    pub active: usize,
    pub log: Vec<String>,
}
impl Settings {
    pub fn template(&self) -> String {
        self.fields
            .iter()
            .map(|f| format!("{}\n", f.line()))
            .collect()
    }
    pub fn fields_from(text: &str, pitch: u64) -> Res<Vec<Field>> {
        let list: Vec<Field> = text
            .lines()
            .filter(|s| !s.trim().is_empty())
            .map(|s| Field::parse(s, pitch))
            .collect::<Res<_>>()?;
        require(list.len() <= 1024, "单个模板最多 1024 个字段。")?;
        Ok(list)
    }
}
#[derive(Clone)]
pub struct Project {
    pub file: String,
    pub len: u64,
    pub scope: Scope,
    pub offset: u64,
    pub zoom: i32,
    pub column: usize,
    pub settings: Settings,
}
impl Project {
    pub fn encode(&self) -> String {
        let s = &self.settings;
        let mut t = format!(
            "BRPROJECT1\n{}\n{} {} {} {} {} {} {} {} {} {} {}\n",
            self.file,
            self.len,
            self.scope.at,
            self.scope.pitch,
            self.offset,
            self.zoom,
            self.column,
            self.scope.fmt.invert as u8,
            (self.scope.fmt.order == BitOrder::Lsb) as u8,
            s.mode,
            s.base,
            s.active
        );
        for f in &s.fields {
            t.push_str(&format!("F {}\n", f.line()));
        }
        for (bit, name) in &s.marks {
            t.push_str(&format!("B {bit} {name}\n"));
        }
        t.push_str(&format!("T {}\n", s.chain));
        t
    }
    pub fn parse(text: &str) -> Res<Self> {
        let mut lines = text.lines();
        require(lines.next() == Some("BRPROJECT1"), "无法识别工程。")?;
        let file = lines.next().unwrap_or("").to_owned();
        let a = lines
            .next()
            .unwrap_or("")
            .split_whitespace()
            .map(num)
            .collect::<Res<Vec<_>>>()?;
        require(
            !file.is_empty()
                && a.len() == 11
                && a[2] > 0
                && a[2] <= i64::MAX as u64
                && a[1] <= a[3]
                && a[3] < a[0]
                && (a[3] - a[1]) % a[2] == 0
                && a[5] < a[2]
                && [1, 2, 3, 4, 6, 8, 12, 16, 24].contains(&a[4]),
            "工程参数无效。",
        )?;
        let scope = Scope {
            at: a[1],
            pitch: a[2],
            fmt: BitFormat {
                invert: a[6] != 0,
                order: if a[7] != 0 {
                    BitOrder::Lsb
                } else {
                    BitOrder::Msb
                },
            },
        };
        let mut settings = Settings {
            base: a[9],
            active: a[10] as usize,
            mode: if a[8] <= 4 { a[8] as usize } else { 0 },
            ..Default::default()
        };
        for line in lines {
            if let Some(f) = line.strip_prefix("F ") {
                settings.fields.push(Field::parse(f, scope.pitch)?);
            } else if let Some(b) = line.strip_prefix("B ") {
                let (x, y) = b.split_once(' ').ok_or_else(|| invalid("无效书签"))?;
                let k = num(x)?;
                require(k < a[0], "书签超出文件。")?;
                settings.marks.push((k, y.into()));
            } else if let Some(t) = line.strip_prefix("T ") {
                settings.chain = t.into();
            }
        }
        settings.active = settings.active.min(settings.fields.len().saturating_sub(1));
        require(
            settings.fields.len() <= 1024 && settings.base < a[0],
            "工程包含无效基准位或过多字段。",
        )?;
        Ok(Self {
            file,
            len: a[0],
            scope,
            offset: a[3],
            zoom: a[4] as i32,
            column: a[5] as usize,
            settings,
        })
    }
}
