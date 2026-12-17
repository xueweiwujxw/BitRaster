//! Declarative bit layouts shared by the decoder and the BER comparator.
//! Addresses are absolute stream bit numbers. Field offsets count sampled bits.
use crate::{
    ber::Plan,
    check_cancel, invalid,
    lab::{self, require, Field, Res},
    studio::Code,
    Binary, BitFormat, BitOrder,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Seek, Write},
    ops::Range,
    sync::atomic::AtomicBool,
};

pub const MAX_BITS: usize = 16_777_216;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub at: u64,
    pub step: u64,
    pub lsb: bool,
    pub invert: bool,
}
impl Default for Input {
    fn default() -> Self {
        Self {
            at: 0,
            step: 1,
            lsb: false,
            invert: false,
        }
    }
}
impl Input {
    pub fn format(&self) -> BitFormat {
        BitFormat {
            order: if self.lsb {
                BitOrder::Lsb
            } else {
                BitOrder::Msb
            },
            invert: self.invert,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    #[default]
    None,
    Fixed,
    Counter,
    Sum,
    Crc,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub start: usize,
    pub width: usize,
    pub typ: String,
    pub order: String,
    pub scale: f64,
    pub bias: f64,
    pub unit: String,
    pub labels: String,
    pub from_end: bool,
    pub trim_end: usize,
    pub invert: bool,
    pub when: String,
    pub equals: String,
    pub ber: bool,
    pub check: Check,
    pub expected: String,
    pub coverage: usize,
    pub polynomial: String,
    pub initial: String,
    pub xor_out: String,
    pub reflect_in: bool,
    pub reflect_out: bool,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            name: "".into(),
            start: 0,
            width: 8,
            typ: "U".into(),
            order: "BE".into(),
            scale: 1.,
            bias: 0.,
            unit: String::new(),
            labels: String::new(),
            from_end: false,
            trim_end: 0,
            invert: false,
            when: String::new(),
            equals: "0".into(),
            ber: false,
            check: Check::None,
            expected: "1".into(),
            coverage: 0,
            polynomial: "0x1021".into(),
            initial: "0xFFFF".into(),
            xor_out: "0".into(),
            reflect_in: false,
            reflect_out: false,
        }
    }
}
impl From<&Field> for Rule {
    fn from(f: &Field) -> Self {
        Self {
            name: f.name.clone(),
            start: f.start as usize,
            width: f.width,
            typ: if f.typ == "CRC16" {
                "HEX".into()
            } else {
                f.typ.clone()
            },
            order: f.order.clone(),
            scale: f.scale,
            bias: f.bias,
            unit: f.unit.clone(),
            labels: f.labels.clone(),
            check: if f.typ == "CRC16" {
                Check::Crc
            } else {
                Check::None
            },
            ..Default::default()
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Template {
    pub version: u8,
    pub name: String,
    pub frame_bits: usize,
    pub sync_hex: String,
    pub length_field: String,
    pub length_unit: u64,
    pub length_add: i64,
    pub frames: u64,
    pub rx: Input,
    pub fields: Vec<Rule>,
    pub ber: Plan,
}
impl Default for Template {
    fn default() -> Self {
        Self {
            version: 1,
            name: "".into(),
            frame_bits: 128,
            sync_hex: String::new(),
            length_field: String::new(),
            length_unit: 8,
            length_add: 0,
            frames: 0,
            rx: Input::default(),
            fields: vec![],
            ber: Plan::default(),
        }
    }
}

pub fn number(text: &str) -> Res<u64> {
    let n = text.trim().replace('_', "");
    let (s, base) = if let Some(v) = n.strip_prefix("0x").or_else(|| n.strip_prefix("0X")) {
        (v, 16)
    } else if let Some(v) = n.strip_prefix("0b") {
        (v, 2)
    } else {
        (n.as_str(), 10)
    };
    u64::from_str_radix(s, base).map_err(|_| invalid("请输入整数，十六进制数使用 0x 前缀。"))
}
pub(crate) fn mask(width: usize) -> u64 {
    u64::MAX >> (64 - width)
}
fn in_range(s: &str, w: usize) -> Res<u64> {
    let n = number(s)?;
    require(n <= mask(w), "数值超过字段位宽。")?;
    Ok(n)
}
impl Rule {
    fn span(&self, n: usize) -> Res<Range<usize>> {
        let end = if self.from_end {
            n.checked_sub(self.start)
        } else if self.width == 0 {
            n.checked_sub(self.trim_end)
        } else {
            self.start.checked_add(self.width)
        }
        .filter(|&e| e <= n)
        .ok_or_else(|| invalid("字段超过帧长度。"))?;
        let start = if self.from_end {
            end.checked_sub(self.width)
                .ok_or_else(|| invalid("尾字段超过帧长度。"))?
        } else {
            self.start
        };
        require(end > start, "字段长度为零或越界。")?;
        Ok(start..end)
    }
    fn raw(&self, data: &[u8]) -> u64 {
        let mut v = 0;
        for i in 0..data.len() {
            let j = match self.order.as_str() {
                "LSB" => data.len() - 1 - i,
                "LE" => data.len() - 8 - i / 8 * 8 + i % 8,
                "REV8" => i ^ 7,
                _ => i,
            };
            v = (v << 1) | u64::from(data[j] ^ self.invert as u8);
        }
        v
    }
}
struct Compiled {
    scalar: Option<Field>,
    when: Option<(usize, u64)>,
    expected: u64,
    poly: u64,
    initial: u64,
    xor: u64,
}
struct Layout {
    fields: Vec<Compiled>,
    length: Option<usize>,
    sync: Vec<Option<u8>>,
    header: usize,
}
impl Template {
    pub fn parse(text: &str) -> Res<Self> {
        require(
            text.lines()
                .any(|s| !s.trim().is_empty() && !s.trim_start().starts_with('#')),
            "模板为空。",
        )?;
        require(text.len() <= 2 * 1024 * 1024, "模板超过 2 MiB。")?;
        let doc: Self =
            toml::from_str(text).map_err(|e| invalid(&format!("TOML 解析失败  {e}")))?;
        doc.validate()?;
        Ok(doc)
    }
    pub fn encode(&self) -> Res<String> {
        self.validate()?;
        let text = toml::to_string_pretty(self).map_err(|e| invalid(&e.to_string()))?;
        require(text.len() <= 2 * 1024 * 1024, "模板超过 2 MiB。")?;
        Ok(text)
    }
    pub fn validate(&self) -> Res<()> {
        self.compile()?;
        self.ber.validate(self)
    }
    fn compile(&self) -> Res<Layout> {
        require(self.version == 1, "不支持的模板版本。")?;
        require(
            (1..=MAX_BITS).contains(&self.frame_bits) && self.fields.len() <= 1024,
            "帧宽需在 1 至 16777216 位之间，字段最多 1024 个。",
        )?;
        require(
            self.rx.step > 0 && self.rx.step <= i64::MAX as u64 / self.frame_bits as u64,
            "RX 步进必须为正数且帧跨度不能超过 63 位整数。",
        )?;
        let mut layout = Layout {
            fields: Vec::new(),
            length: None,
            sync: vec![],
            header: 0,
        };
        if !self.sync_hex.trim().is_empty() {
            layout.sync = Code::parse(&self.sync_hex, true)?.symbols();
            require(layout.sync.len() <= self.frame_bits, "同步字超过帧宽。")?;
        }
        for (i, r) in self.fields.iter().enumerate() {
            let build = || -> Res<Compiled> {
                let earlier = &self.fields[..i];
                require(
                    !r.name.trim().is_empty() && !earlier.iter().any(|f| f.name == r.name),
                    "字段名为空或重复。",
                )?;
                require(
                    [&r.name, &r.unit, &r.labels, &r.typ, &r.order]
                        .iter()
                        .all(|s| !s.contains(['|', '\n', '\r', '\t'])),
                    "字段文本含有分隔符。",
                )?;
                require(!(r.width == 0 && r.from_end), "动态字段需要从帧首定位。")?;
                require(
                    r.scale.is_finite() && r.bias.is_finite(),
                    "倍率和偏置必须为有限值。",
                )?;
                let span = r.span(self.frame_bits)?;
                let scalar = if (1..=64).contains(&r.width) {
                    let order = if r.order == "REV8" {
                        require(r.width % 8 == 0, "逐字节反转需要完整字节。")?;
                        "BE"
                    } else {
                        &r.order
                    };
                    require(r.typ != "CRC16", "请在校验规则中选择 CRC。")?;
                    let line = format!(
                        "{}|0|{}|{}|{}|{}|{}|{}|{}",
                        r.name, r.width, r.typ, order, r.scale, r.bias, r.unit, r.labels
                    );
                    let scalar = Field::parse(&line, self.frame_bits as u64)?;
                    require(
                        r.order == r.order.to_uppercase()
                            && r.order.trim() == r.order
                            && r.typ == scalar.typ,
                        "字段类型和位序必须大写。",
                    )?;
                    Some(scalar)
                } else {
                    require(
                        matches!(r.typ.as_str(), "HEX" | "BIN")
                            && r.order == "BE"
                            && r.check == Check::None,
                        "动态或超过 64 位的字段使用 HEX 或 BIN、高位在前，校验请单独定义。",
                    )?;
                    None
                };
                let when = if !r.when.is_empty() {
                    let k = earlier
                        .iter()
                        .position(|f| f.name == r.when)
                        .ok_or_else(|| invalid("条件必须引用前面的字段。"))?;
                    require(
                        (1..=64).contains(&earlier[k].width),
                        "条件字段应为 1 至 64 位。",
                    )?;
                    Some((k, in_range(&r.equals, earlier[k].width)?))
                } else {
                    None
                };
                let mut c = Compiled {
                    scalar,
                    when,
                    expected: 0,
                    poly: 0,
                    initial: 0,
                    xor: 0,
                };
                match r.check {
                    Check::Counter | Check::Fixed => c.expected = in_range(&r.expected, r.width)?,
                    Check::Crc | Check::Sum => {
                        require(r.coverage < span.start, "校验范围为空。")?;
                        if r.check == Check::Crc {
                            c.poly = in_range(&r.polynomial, r.width)?;
                            require(c.poly != 0, "CRC 多项式不能为零。")?;
                            c.initial = in_range(&r.initial, r.width)?;
                            c.xor = in_range(&r.xor_out, r.width)?;
                        }
                    }
                    _ => (),
                }
                Ok(c)
            };
            layout
                .fields
                .push(build().map_err(|e| invalid(&format!("字段 {}「{}」  {e}", i + 1, r.name)))?);
        }
        if !self.length_field.is_empty() {
            let k = self
                .fields
                .iter()
                .position(|f| f.name == self.length_field)
                .ok_or_else(|| invalid("找不到长度字段。"))?;
            let f = &self.fields[k];
            require(
                !f.from_end
                    && (1..=64).contains(&f.width)
                    && matches!(f.typ.as_str(), "U" | "HEX" | "BIN")
                    && f.when.is_empty()
                    && self.length_unit > 0,
                "长度需要无条件、相对帧首的整数字段和正数单位。",
            )?;
            layout.length = Some(k);
            layout.header = f.start + f.width;
        }
        Ok(layout)
    }
}

// Cache contiguous reads. A large stride never requires a buffer proportional to it.
pub(crate) struct Samples<'a, R: Read + Seek> {
    source: &'a mut Binary<R>,
    step: u64,
    fmt: BitFormat,
    base: u64,
    buf: Vec<u8>,
    pub at: u64,
}
impl<'a, R: Read + Seek> Samples<'a, R> {
    pub fn new(source: &'a mut Binary<R>, input: &Input) -> Res<Self> {
        require(
            input.step > 0 && input.at < source.bit_len(),
            "采样起点越界或步进为零。",
        )?;
        Ok(Self {
            source,
            step: input.step,
            fmt: input.format(),
            base: 0,
            buf: vec![],
            at: input.at,
        })
    }
    pub fn remaining(&self) -> u64 {
        if self.at >= self.source.bit_len() {
            0
        } else {
            1 + (self.source.bit_len() - 1 - self.at) / self.step
        }
    }
    pub fn next(&mut self) -> Res<u8> {
        if self.at >= self.source.bit_len() {
            return Err(invalid("数据已结束。"));
        }
        if self.at - self.base >= self.buf.len() as u64 * 8 {
            self.base = self.at;
            let n =
                (self.source.bit_len() - self.at).min(if self.step >= 65536 { 1 } else { 262144 })
                    as usize;
            self.buf = self.source.read_bits(self.at, n, self.fmt)?;
        }
        let v = lab::value(&self.buf, (self.at - self.base) as usize);
        self.at = self.at.saturating_add(self.step);
        Ok(v)
    }
}
#[derive(Default, Debug)]
pub struct Summary {
    pub frames: u64,
    pub tail: u64,
    pub sync_errors: u64,
}
pub(crate) struct Frame<'a> {
    pub start: u64,
    pub index: u64,
    pub data: &'a [u8],
    pub spans: &'a [Option<Range<usize>>],
    values: &'a [Option<u64>],
    pub synced: bool,
}
impl Template {
    fn walk<R: Read + Seek>(
        &self,
        rx: &mut Binary<R>,
        layout: &Layout,
        stop: &AtomicBool,
        mut visit: impl FnMut(Frame<'_>) -> Res<()>,
    ) -> Res<Summary> {
        let mut input = Samples::new(rx, &self.rx)?;
        let mut summary = Summary::default();
        let mut data = Vec::new();
        let mut spans = vec![None; self.fields.len()];
        let mut values = vec![None; self.fields.len()];
        while input.remaining() > 0 && (self.frames == 0 || summary.frames < self.frames) {
            check_cancel(Some(stop))?;
            let start = input.at;
            let count = input.remaining();
            if count < layout.header as u64 {
                summary.tail = count;
                break;
            }
            data.clear();
            let read = |buf: &mut Vec<u8>, stream: &mut Samples<'_, R>, end: usize| -> Res<()> {
                for i in buf.len()..end {
                    if i % 32768 == 0 {
                        check_cancel(Some(stop))?;
                    }
                    buf.push(stream.next()?);
                }
                Ok(())
            };
            read(&mut data, &mut input, layout.header)?;
            let width = if let Some(k) = layout.length {
                let r = &self.fields[k];
                let v = r.raw(&data[r.start..layout.header]);
                let n = v
                    .checked_mul(self.length_unit)
                    .and_then(|n| n.checked_add_signed(self.length_add))
                    .filter(|&n| {
                        n >= layout.header as u64
                            && n <= self.frame_bits as u64
                            && n >= layout.sync.len() as u64
                    })
                    .ok_or_else(|| {
                        invalid(&format!(
                            "第 {} 帧长度无效，位偏移 {start}，原始值 {v}。",
                            summary.frames + 1
                        ))
                    })?;
                n as usize
            } else {
                self.frame_bits
            };
            if count < width as u64 {
                summary.tail = count;
                break;
            }
            read(&mut data, &mut input, width)?;
            let synced = layout
                .sync
                .iter()
                .zip(&data)
                .all(|(a, b)| a.is_none_or(|x| x == *b));
            if !synced {
                summary.sync_errors += 1;
            }
            for (i, (field, c)) in self.fields.iter().zip(&layout.fields).enumerate() {
                values[i] = None;
                spans[i] = None;
                if c.when.is_some_and(|(j, val)| values[j] != Some(val)) {
                    continue;
                }
                let span = field.span(width).map_err(|e| {
                    invalid(&format!("位偏移 {start}，字段「{}」  {e}", field.name))
                })?;
                if c.scalar.is_some() {
                    values[i] = Some(field.raw(&data[span.clone()]));
                }
                spans[i] = Some(span);
            }
            visit(Frame {
                start,
                index: summary.frames,
                data: &data,
                spans: &spans,
                values: &values,
                synced,
            })?;
            summary.frames += 1;
        }
        require(
            summary.frames > 0,
            "没有完整帧，请检查帧宽、长度字段和起点。",
        )?;
        Ok(summary)
    }
    pub(crate) fn frames<R: Read + Seek>(
        &self,
        rx: &mut Binary<R>,
        stop: &AtomicBool,
        visit: impl FnMut(Frame<'_>) -> Res<()>,
    ) -> Res<Summary> {
        let layout = self.compile()?;
        self.walk(rx, &layout, stop, visit)
    }
}

#[derive(Debug)]
pub struct Record {
    pub at: u64,
    pub len: usize,
    pub cells: Vec<String>,
    pub issues: Vec<String>,
    pub offsets: Vec<Option<u64>>,
}
#[derive(Debug, Default)]
pub struct Decode {
    pub summary: Summary,
    pub rows: Vec<Record>,
    pub failed: u64,
    pub first_issue: Option<u64>,
}

impl Compiled {
    fn checksum(&self, r: &Rule, data: &[u8]) -> Res<u64> {
        let width = r.width;
        let m = mask(width);
        if r.check == Check::Sum || r.reflect_in {
            require(
                data.len() % 8 == 0,
                "逐字节求和和输入反射都要求校验范围为整字节。",
            )?;
        }
        if r.check == Check::Sum {
            return Ok(data.chunks_exact(8).fold(0u64, |acc, b| {
                acc.wrapping_add(b.iter().fold(0u64, |v, x| v * 2 + *x as u64))
            }) & m);
        }
        let mut reg = self.initial;
        for i in 0..data.len() {
            let bit = data[if r.reflect_in { i ^ 7 } else { i }];
            let feed = (reg >> (width - 1)) ^ u64::from(bit);
            reg = (reg << 1) & m;
            if feed != 0 {
                reg ^= self.poly;
            }
        }
        if r.reflect_out {
            reg = reg.reverse_bits() >> (64 - width);
        }
        Ok(reg ^ self.xor)
    }
}
fn raw_text(s: &[u8], r: &Rule, preview: bool) -> String {
    let n = if preview { s.len().min(64) } else { s.len() };
    let mut value = String::new();
    let step = if r.typ == "HEX" {
        value.push_str("0x");
        4
    } else {
        1
    };
    // Keep the least significant nibbles aligned even for odd bit lengths.
    let mut left = &s[..n];
    while !left.is_empty() {
        let take = match left.len() % step {
            0 => step,
            k => k,
        };
        let (group, rest) = left.split_at(take);
        left = rest;
        let x = group.iter().fold(0u8, |v, b| v * 2 + (*b ^ r.invert as u8));
        value.push(b"0123456789ABCDEF"[x as usize] as char);
    }
    if n < s.len() {
        value.push_str(&format!("…  ({} bit)", s.len()));
    }
    value
}
impl Template {
    /// The on-screen preview is bounded. CSV streams every frame from the same revision.
    pub fn decode<R: Read + Seek>(
        &self,
        rx: &mut Binary<R>,
        stop: &AtomicBool,
        mut csv: Option<&mut dyn Write>,
    ) -> Res<Decode> {
        let layout = self.compile()?;
        let mut last = vec![None; self.fields.len()];
        let mut result = Decode::default();
        if let Some(w) = &mut csv {
            write!(w, "frame,start_bit,length_bits,issues")?;
            for f in &self.fields {
                write!(w, ",{}", lab::csv_safe(&f.name))?;
            }
            writeln!(w)?;
        }
        let max_rows = (32768 / self.fields.len().max(1)).min(4096);
        let mut preview_bytes = 0usize;
        result.summary = self.walk(rx, &layout, stop, |f| {
            let retain =
                csv.is_none() && result.rows.len() < max_rows && preview_bytes < 8 * 1024 * 1024;
            let mut issues = vec![];
            if !f.synced {
                issues.push("同步字失配".to_owned());
            }
            let mut cells = Vec::new();
            let mut deferred = Vec::new();
            for (i, r) in self.fields.iter().enumerate() {
                let Some(span) = f.spans[i].as_ref() else {
                    if retain || csv.is_some() {
                        cells.push(String::new());
                    }
                    continue;
                };
                let c = &layout.fields[i];
                if let Some(raw) = f.values[i] {
                    let expected = match r.check {
                        Check::None => None,
                        Check::Fixed => Some(c.expected),
                        Check::Counter => {
                            let old = last[i].replace(raw);
                            old.map(|x| x.wrapping_add(c.expected) & mask(r.width))
                        }
                        Check::Crc | Check::Sum => {
                            require(r.coverage < span.start, "校验起点超过当前帧的校验字段。")?;
                            Some(c.checksum(r, &f.data[r.coverage..span.start])?)
                        }
                    };
                    if let Some(v) = expected.filter(|v| *v != raw) {
                        issues.push(format!("{}  应为 0x{v:X}，实际 0x{raw:X}", r.name));
                    }
                    if retain || csv.is_some() {
                        cells.push(c.scalar.as_ref().unwrap().decode(raw).1);
                    }
                } else if retain || csv.is_some() {
                    if retain {
                        cells.push(raw_text(&f.data[span.clone()], r, true));
                    } else {
                        deferred.push((i, span.clone()));
                        cells.push(String::new());
                    }
                }
            }
            if !issues.is_empty() {
                result.failed += 1;
                result.first_issue.get_or_insert(f.start);
            }
            if let Some(w) = &mut csv {
                write!(
                    w,
                    "{},{},{},{}",
                    f.index + 1,
                    f.start,
                    f.data.len(),
                    lab::csv_safe(&issues.join(" / "))
                )?;
                let mut spans = deferred.into_iter().peekable();
                for (i, v) in cells.into_iter().enumerate() {
                    if spans.peek().is_some_and(|(k, _)| *k == i) {
                        check_cancel(Some(stop))?;
                        let (_, range) = spans.next().unwrap();
                        // Raw fields contain only digits, a possible 0x prefix and A-F.
                        write!(
                            w,
                            ",\"{}\"",
                            raw_text(&f.data[range], &self.fields[i], false)
                        )?;
                    } else {
                        write!(w, ",{}", lab::csv_safe(&v))?;
                    }
                }
                writeln!(w)?;
            } else if retain {
                preview_bytes += cells.iter().chain(&issues).map(String::len).sum::<usize>();
                result.rows.push(Record {
                    at: f.start,
                    len: f.data.len(),
                    cells,
                    issues,
                    offsets: f
                        .spans
                        .iter()
                        .map(|s| {
                            s.as_ref()
                                .map(|span| f.start + span.start as u64 * self.rx.step)
                        })
                        .collect(),
                });
            }
            Ok(())
        })?;
        Ok(result)
    }
}
