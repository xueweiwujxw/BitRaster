// Optional analyses and non-destructive edits for the raw bit stream.
use super::*;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
type Res<T> = io::Result<T>;
fn guard(ok: bool, msg: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid(msg))
    }
}
fn cancelled(stop: &AtomicBool) -> Res<()> {
    check_cancel(Some(stop))
}

#[derive(Clone)]
struct Piece {
    data: Option<Arc<[u8]>>,
    start: u64,
    len: u64,
}
#[derive(Clone)]
pub struct Revision {
    path: PathBuf,
    parts: Vec<Piece>,
    pub bits: u64,
    original_bytes: u64,
}
impl Revision {
    pub fn open(path: &Path) -> Res<Self> {
        let bytes = path.metadata()?.len();
        let bits = bytes.checked_mul(8).ok_or_else(|| invalid("文件过大"))?;
        Ok(Self {
            path: path.to_owned(),
            bits,
            original_bytes: bytes,
            parts: vec![Piece {
                data: None,
                start: 0,
                len: bits,
            }],
        })
    }
    pub fn reader(&self) -> Res<Binary<Source>> {
        let file = File::open(&self.path)?;
        guard(
            file.metadata()?.len() == self.original_bytes,
            "原始文件大小已改变，请重新打开。",
        )?;
        let mut b = Binary::new(Source {
            revision: self.clone(),
            file,
            pos: 0,
        })?;
        b.valid_bits = self.bits;
        Ok(b)
    }
    fn slice(&self, range: Range<u64>, dest: &mut Vec<Piece>) {
        let mut base = 0;
        for piece in &self.parts {
            let a = base.max(range.start);
            let b = (base + piece.len).min(range.end);
            if a < b {
                dest.push(Piece {
                    start: piece.start + (a - base),
                    len: b - a,
                    data: piece.data.clone(),
                });
            }
            base += piece.len;
            if base >= range.end {
                break;
            }
        }
    }
    pub fn edit(&self, at: u64, remove: u64, insert: Option<Pattern>) -> Res<Self> {
        guard(
            at <= self.bits && remove <= self.bits - at,
            "编辑范围超出文件。",
        )?;
        let n = insert.as_ref().map_or(0, |p| p.bits as u64);
        guard(remove != 0 || n != 0, "请输入新数据或删除长度。")?;
        let bits = (self.bits - remove)
            .checked_add(n)
            .filter(|v| *v <= u64::MAX - 7)
            .ok_or_else(|| invalid("编辑结果过大"))?;
        let mut parts = Vec::new();
        self.slice(0..at, &mut parts);
        if let Some(p) = insert {
            parts.push(Piece {
                data: Some(Arc::from(p.bytes)),
                start: 0,
                len: n,
            });
        }
        self.slice(at + remove..self.bits, &mut parts);
        Ok(Self {
            parts,
            bits,
            path: self.path.clone(),
            original_bytes: self.original_bytes,
        })
    }
}
pub struct Source {
    revision: Revision,
    file: File,
    pos: u64,
}
impl Seek for Source {
    fn seek(&mut self, from: SeekFrom) -> Res<u64> {
        let at = match from {
            SeekFrom::Start(s) => s as i128,
            SeekFrom::Current(i) => self.pos as i128 + i as i128,
            SeekFrom::End(i) => self.revision.bits.div_ceil(8) as i128 + i as i128,
        };
        self.pos = at.try_into().map_err(|_| invalid("无效文件偏移"))?;
        Ok(self.pos)
    }
}
impl Read for Source {
    fn read(&mut self, dst: &mut [u8]) -> Res<usize> {
        let rev = &self.revision;
        let n = (rev.bits.div_ceil(8).saturating_sub(self.pos)).min(dst.len() as u64) as usize;
        if n == 0 {
            return Ok(0);
        }
        let dst = &mut dst[..n];
        let start = self.pos * 8;
        let end = start + n as u64 * 8;
        if rev.parts.len() == 1
            && rev.parts[0].data.is_none()
            && rev.parts[0].start == 0
            && rev.bits % 8 == 0
        {
            self.file.seek(SeekFrom::Start(self.pos))?;
            self.file.read_exact(dst)?;
            self.pos += n as u64;
            return Ok(n);
        }
        dst.fill(0);
        let mut base = 0;
        for piece in &rev.parts {
            let a = start.max(base);
            let b = end.min(base + piece.len);
            if a < b {
                let src = piece.start + (a - base);
                let count = (b - a) as usize;
                let off = (a - start) as usize;
                let bytes = (count + (src % 8) as usize).div_ceil(8);
                let mut temp;
                let s = if let Some(data) = &piece.data {
                    &data[src as usize / 8..][..bytes]
                } else {
                    self.file.seek(SeekFrom::Start(src / 8))?;
                    temp = vec![0; bytes];
                    self.file.read_exact(&mut temp)?;
                    &temp
                };
                let mut k = 0;
                while k < count {
                    let p = off + k;
                    let take = (8 - p % 8).min(count - k);
                    let j = (src % 8) as usize + k;
                    let pair = (u16::from(s[j / 8]) << 8)
                        | u16::from(s.get(j / 8 + 1).copied().unwrap_or(0));
                    let value = (pair >> (16 - j % 8 - take)) as u8 & (0xff >> (8 - take));
                    dst[p / 8] |= value << (8 - p % 8 - take);
                    k += take;
                }
            }
            base += piece.len;
            if base >= end {
                break;
            }
        }
        self.pos += n as u64;
        Ok(n)
    }
}
pub struct History {
    stack: Vec<Revision>,
    cursor: usize,
    saved: Option<usize>,
}
impl History {
    pub fn new(rev: Revision) -> Self {
        Self {
            stack: vec![rev],
            cursor: 0,
            saved: Some(0),
        }
    }
    pub fn current(&self) -> Revision {
        self.stack[self.cursor].clone()
    }
    pub fn dirty(&self) -> bool {
        self.saved != Some(self.cursor)
    }
    pub fn saved(&mut self) {
        self.saved = Some(self.cursor)
    }
    pub fn undo(&self) -> bool {
        self.cursor > 0
    }
    pub fn redo(&self) -> bool {
        self.cursor + 1 < self.stack.len()
    }
    pub fn step(&mut self, forward: bool) -> Res<Binary<Source>> {
        guard(
            if forward { self.redo() } else { self.undo() },
            "没有可执行的历史操作。",
        )?;
        let index = if forward {
            self.cursor + 1
        } else {
            self.cursor - 1
        };
        let b = self.stack[index].reader()?;
        self.cursor = index;
        Ok(b)
    }
    pub fn commit(&mut self, rev: Revision) -> Res<Binary<Source>> {
        let b = rev.reader()?;
        if self.saved.is_some_and(|i| i > self.cursor) {
            self.saved = None;
        }
        self.stack.truncate(self.cursor + 1);
        self.stack.push(rev);
        self.cursor += 1;
        Ok(b)
    }
}
pub fn literal(s: &str, hex: bool) -> Res<Pattern> {
    if !hex {
        return Pattern::from_binary(s);
    }
    let pattern = Pattern::from_hex(s)?;
    guard(
        pattern.bits % 8 == 0,
        "HEX 需要完整字节。非整字节请改用位串。",
    )?;
    Ok(pattern)
}
// Wildcards mask one logical bit or one hex digit.
pub struct Code {
    word: Pattern,
    mask: Vec<u8>,
    pub known: u64,
}
impl Code {
    pub fn symbols(&self) -> Vec<Option<u8>> {
        (0..self.word.bits)
            .map(|i| {
                (crate::lab::value(&self.mask, i) != 0)
                    .then(|| crate::lab::value(&self.word.bytes, i))
            })
            .collect()
    }
    pub fn parse(input: &str, hex: bool) -> Res<Self> {
        let mut data = String::new();
        let mut mask = String::new();
        for t in input.split(|c: char| c.is_ascii_whitespace() || c == '_' || c == ':') {
            let t = if hex {
                t.strip_prefix("0x")
                    .or_else(|| t.strip_prefix("0X"))
                    .unwrap_or(t)
            } else {
                t
            };
            for c in t.chars() {
                if c == '?' {
                    data.push('0');
                    mask.push('0')
                } else {
                    data.push(c);
                    mask.push(if hex { 'F' } else { '1' })
                }
            }
        }
        let word = literal(&data, hex)?;
        let mask = literal(&mask, hex)?.bytes;
        let known = mask.iter().map(|b| b.count_ones() as u64).sum();
        guard(known != 0, "至少需要一个已知位。")?;
        Ok(Self { word, mask, known })
    }
    pub fn bits(&self) -> u64 {
        self.word.bits as u64
    }
    fn distance(&self, buf: &[u8], shift: usize, max: u64) -> u64 {
        let mut err = 0;
        for (i, (&target, &mask)) in self.word.bytes.iter().zip(&self.mask).enumerate() {
            let mut got = buf[i] << shift;
            if shift > 0 {
                got |= buf.get(i + 1).copied().unwrap_or(0) >> (8 - shift);
            }
            err += ((got ^ target) & mask).count_ones() as u64;
            if err > max {
                break;
            }
        }
        err
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Search,
    Sync,
    Reference,
}
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub pos: u64,
    pub span: u64,
    pub errors: u64,
    pub compared: u64,
    pub first: Option<u64>,
}
pub struct Report {
    pub kind: Kind,
    pub rows: Vec<Row>,
    pub errors: u64,
    pub compared: u64,
    pub period: Option<u64>,
    pub frequency: u64,
    pub anomalous: u64,
    pub total: u64,
    pub note: String,
    pub gaps: BTreeMap<u64, u64>,
    pub first_pos: u64,
    pub tx_start: Option<u64>,
}
impl Report {
    fn new(kind: Kind, start: u64) -> Self {
        Self {
            kind,
            rows: Vec::new(),
            errors: 0,
            compared: 0,
            period: None,
            frequency: 0,
            anomalous: 0,
            total: 0,
            note: String::new(),
            gaps: BTreeMap::new(),
            first_pos: start,
            tx_start: None,
        }
    }
    fn push(&mut self, row: Row) -> Res<()> {
        self.rows.try_reserve(1).map_err(io::Error::other)?;
        self.rows.push(row);
        Ok(())
    }
    fn hit(&mut self, pos: u64, errors: u64, c: &Code) -> Res<()> {
        if let Some(last) = self.rows.last() {
            *self.gaps.entry(pos - last.pos).or_default() += 1;
        } else {
            self.first_pos = pos;
        }
        self.total += 1;
        self.push(Row {
            pos,
            errors,
            compared: c.known,
            span: c.bits(),
            first: None,
        })
    }
    pub fn gap(&self, i: usize) -> Option<u64> {
        i.checked_sub(1)
            .map(|j| self.rows[i].pos - self.rows[j].pos)
    }
    pub fn rate(&self) -> Option<f64> {
        (self.kind != Kind::Search && self.compared > 0)
            .then(|| self.errors as f64 / self.compared as f64)
    }
    pub fn ordinal(&self, i: usize) -> u64 {
        if self.kind == Kind::Search {
            i as u64 + 1
        } else {
            1 + (self.rows[i].pos - self.first_pos) / self.period.unwrap_or(65536)
        }
    }
    pub fn csv(&self, w: &mut impl Write) -> Res<()> {
        self.csv_cancel(w, &AtomicBool::new(false))
    }
    pub fn csv_cancel(&self, w: &mut impl Write, stop: &AtomicBool) -> Res<()> {
        cancelled(stop)?;
        writeln!(
            w,
            "kind,index,start_bit,span_bits,gap_bits,errors,compared_bits,first_error_bit,ber,total_units,period_bits,tx_start_bit"
        )?;
        writeln!(
            w,
            "{:?}_summary,0,{},,,{},{},,{},{},{},{}",
            self.kind,
            self.first_pos,
            self.errors,
            self.compared,
            self.rate().map(|x| format!("{x:.12e}")).unwrap_or_default(),
            self.total,
            self.period.map(|v| v.to_string()).unwrap_or_default(),
            self.tx_start.map(|v| v.to_string()).unwrap_or_default()
        )?;
        for (i, r) in self.rows.iter().enumerate() {
            if i % 1024 == 0 {
                cancelled(stop)?;
            }
            let show = |v: Option<u64>| v.map(|val| val.to_string()).unwrap_or_default();
            writeln!(
                w,
                "{:?},{},{},{},{},{},{},{},{},,,{}",
                self.kind,
                self.ordinal(i),
                r.pos,
                r.span,
                show(if self.kind == Kind::Search {
                    self.gap(i)
                } else {
                    None
                }),
                r.errors,
                r.compared,
                show(r.first),
                if self.kind != Kind::Search {
                    format!("{:.12e}", r.errors as f64 / r.compared as f64)
                } else {
                    String::new()
                },
                show(self.tx_start.map(|start| start + (r.pos - self.first_pos)))
            )?;
        }
        for (gap, n) in &self.gaps {
            cancelled(stop)?;
            writeln!(w, "gap_count,{n},,,{gap},,,,,,,")?;
        }
        Ok(())
    }
}
pub fn search<R: Read + Seek>(
    b: &mut Binary<R>,
    fmt: BitFormat,
    code: &Code,
    start: u64,
    tol: u64,
    aligned: bool,
    stop: &AtomicBool,
) -> Res<Report> {
    guard(start <= b.bit_len(), "起点越界。")?;
    guard(tol < code.known, "容错位数须小于已知位数。")?;
    let mut rep = Report::new(Kind::Search, start);
    let end = b.bit_len();
    if code.known == code.bits() && tol == 0 {
        b.find_cancellable(
            &code.word,
            start..end,
            fmt,
            if aligned {
                Alignment::Byte
            } else {
                Alignment::Bit
            },
            Some(stop),
            |pos| {
                rep.hit(pos, 0, code)?;
                Ok(true)
            },
        )?;
    } else if end - start >= code.bits() {
        let mut at = start;
        let limit = end - code.bits() + 1;
        while at < limit {
            cancelled(stop)?;
            let n = (limit - at).min(256 * 1024) as usize;
            let buf = b.read_bits(at, n + code.word.bits - 1, fmt)?;
            for j in (if aligned {
                ((8 - at % 8) % 8) as usize
            } else {
                0
            }..n)
                .step_by(if aligned { 8 } else { 1 })
            {
                if j % 8192 < 8 {
                    cancelled(stop)?;
                }
                let errors = code.distance(&buf[j / 8..], j % 8, tol);
                if errors <= tol {
                    rep.hit(at + j as u64, errors, code)?;
                }
            }
            at += n as u64;
        }
    }
    let mut best = 0;
    let mut tied = false;
    for (&gap, &count) in &rep.gaps {
        if count > best {
            best = count;
            rep.period = Some(gap);
            tied = false;
        } else if count == best {
            tied = true;
        }
    }
    if tied || best < 2 {
        rep.period = None;
    }
    rep.frequency = best;
    if rep.period.is_some() {
        rep.anomalous = rep.total - 1 - best;
    }
    rep.note = format!(
        "起点 {start} · 已知 {} 位 · 容错 {tol} 位 · {} 种间距",
        code.known,
        rep.gaps.len()
    );
    Ok(rep)
}
fn diff(a: &[u8], b: &[u8], mask: Option<&[u8]>) -> (u64, Option<u64>) {
    let mut sum = 0;
    let mut first = None;
    for (i, (&x, &y)) in a.iter().zip(b).enumerate() {
        let bits = (x ^ y) & mask.map_or(255, |m| m[i]);
        if bits != 0 && first.is_none() {
            first = Some(i as u64 * 8 + bits.leading_zeros() as u64);
        }
        sum += bits.count_ones() as u64;
    }
    (sum, first)
}
// Count every expected location, even a completely destroyed sync word.
// Retaining only bad windows keeps long error-free captures compact.
pub fn sync_ber<R: Read + Seek>(
    b: &mut Binary<R>,
    fmt: BitFormat,
    code: &Code,
    start: u64,
    pitch: u64,
    count: u64,
    stop: &AtomicBool,
) -> Res<Report> {
    guard(pitch >= code.bits(), "帧长须不小于同步码的位数。")?;
    let remaining = b.bit_len().saturating_sub(start);
    let max = if remaining < code.bits() {
        0
    } else {
        1 + (remaining - code.bits()) / pitch
    };
    guard(
        max > 0 && count <= max,
        "没有足够的完整码字，请检查起点或帧数。",
    )?;
    let n = if count == 0 { max } else { count };
    let mut rep = Report::new(Kind::Sync, start);
    rep.period = Some(pitch);
    rep.total = n;
    for k in 0..n {
        if k % 1024 == 0 {
            cancelled(stop)?;
        }
        let pos = start + k * pitch;
        let buf = b.read_bits(pos, code.word.bits, fmt)?;
        let (e, first) = diff(&buf, &code.word.bytes, Some(&code.mask));
        rep.errors += e;
        rep.compared += code.known;
        if e != 0 {
            rep.push(Row {
                pos,
                errors: e,
                span: code.bits(),
                compared: code.known,
                first: first.map(|f| pos + f),
            })?;
        }
    }
    rep.note = format!(
        "起点 {start} · 帧长 {pitch} 位 · 每码比较 {} 位 · 异常码字 {}/{}",
        code.known,
        rep.rows.len(),
        rep.total
    );
    Ok(rep)
}
pub fn reference_ber<R: Read + Seek, T: Read + Seek>(
    b: &mut Binary<R>,
    tx: &mut Binary<T>,
    fmt: BitFormat,
    rx_start: u64,
    tx_start: u64,
    length: u64,
    stop: &AtomicBool,
) -> Res<Report> {
    guard(
        rx_start < b.bit_len() && tx_start < tx.bit_len(),
        "比较起点越界。",
    )?;
    let a = b.bit_len() - rx_start;
    let t = tx.bit_len() - tx_start;
    let n = if length == 0 { a.min(t) } else { length };
    guard(n <= a.min(t), "比较范围超出接收或参考文件。")?;
    let mut rep = Report::new(Kind::Reference, rx_start);
    rep.tx_start = Some(tx_start);
    while rep.compared < n {
        cancelled(stop)?;
        let i = rep.compared;
        let take = (n - i).min(65536) as usize;
        let pos = rx_start + i;
        let rx = b.read_bits(pos, take, fmt)?;
        let reference = tx.read_bits(tx_start + i, take, BitFormat::default())?;
        let (e, first) = diff(&rx, &reference, None);
        rep.total += 1;
        rep.errors += e;
        rep.compared += take as u64;
        if e != 0 {
            rep.push(Row {
                pos,
                span: take as u64,
                errors: e,
                compared: take as u64,
                first: first.map(|f| pos + f),
            })?;
        }
    }
    rep.note = format!(
        "RX 起点 {rx_start} · TX 起点 {tx_start} · 未比较尾部 RX {} / TX {} 位 · 异常块 {}/{}",
        a - n,
        t - n,
        rep.rows.len(),
        rep.total
    );
    Ok(rep)
}
// Rows are bit-packed without padding between rows. A partial final byte
// has its low bits cleared. Never overwrite the source or another file.
#[derive(Clone, Copy)]
pub struct Region {
    pub start: u64,
    pub pitch: u64,
    pub width: u64,
    pub step: u64,
    pub rows: u64,
}
impl Region {
    pub fn dimensions(self, len: u64) -> Res<(u64, u64)> {
        guard(
            self.step > 0 && self.pitch > 0 && self.width > 0,
            "行距、提取位数和步进必须大于 0。",
        )?;
        let span = (self.width - 1)
            .checked_mul(self.step)
            .and_then(|n| n.checked_add(1))
            .ok_or_else(|| invalid("提取范围过大"))?;
        guard(
            span <= self.pitch && self.start <= len && span <= len - self.start,
            "选区越界或提取宽度超过行距。",
        )?;
        let max = 1 + (len - self.start - span) / self.pitch;
        guard(self.rows <= max, "所选行超出文件。")?;
        let rows = if self.rows == 0 { max } else { self.rows };
        Ok((rows, rows * self.width))
    }
    pub fn write<R: Read + Seek>(
        self,
        b: &mut Binary<R>,
        fmt: BitFormat,
        w: &mut impl Write,
        stop: &AtomicBool,
    ) -> Res<u64> {
        let (n, bits) = self.dimensions(b.bit_len())?;
        let mut pending = 0u8;
        let mut used = 0;
        for row in 0..n {
            let start = self.start + row * self.pitch;
            let mut k = 0;
            while k < self.width {
                cancelled(stop)?;
                let count = (self.width - k).min(1 << 19) as usize;
                if self.step == 1 && used == 0 {
                    let bytes = b.read_bits(start + k, count, fmt)?;
                    w.write_all(&bytes[..count / 8])?;
                    used = count % 8;
                    if used != 0 {
                        pending = bytes[count / 8];
                    }
                } else {
                    for j in k..k + count as u64 {
                        pending |= b.read_bit(start + j * self.step, fmt)? << (7 - used);
                        used += 1;
                        if used == 8 {
                            w.write_all(&[pending])?;
                            pending = 0;
                            used = 0;
                        }
                    }
                }
                k += count as u64;
            }
        }
        if used > 0 {
            w.write_all(&[pending])?;
        }
        Ok(bits)
    }
}
pub fn create_output<T>(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> Res<T>) -> Res<T> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                invalid("目标文件已存在，请另选新文件名。")
            } else {
                e
            }
        })?;
    let mut writer = BufWriter::new(file);
    let result = write(&mut writer).and_then(|value| {
        writer.flush()?;
        writer.get_ref().sync_all()?;
        Ok(value)
    });
    drop(writer);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}
