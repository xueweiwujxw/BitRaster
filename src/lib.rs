//! Bitstream access and measurement. All public bit ranges are half-open.
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
pub mod ber;
pub mod lab;
pub mod prefs;
pub mod protocol;
pub mod signal;
pub mod studio;
pub mod transform;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}
fn check_cancel(stop: Option<&AtomicBool>) -> io::Result<()> {
    if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Ok(())
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BitOrder {
    #[default]
    Msb,
    Lsb,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct BitFormat {
    pub order: BitOrder,
    pub invert: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alignment {
    Byte,
    Bit,
}

pub struct Pattern {
    bits: usize,
    bytes: Vec<u8>,
}
impl Pattern {
    pub fn bit_len(&self) -> usize {
        self.bits
    }
    pub fn from_bytes(bytes: Vec<u8>) -> io::Result<Self> {
        let bits = bytes
            .len()
            .checked_mul(8)
            .filter(|v| *v != 0)
            .ok_or_else(|| invalid("请输入非空模式"))?;
        Ok(Self { bits, bytes })
    }
    pub fn from_hex(input: &str) -> io::Result<Self> {
        Self::parse(input, 4)
    }
    pub fn from_binary(input: &str) -> io::Result<Self> {
        Self::parse(input, 1)
    }
    fn parse(input: &str, width: usize) -> io::Result<Self> {
        let mut data = Vec::new();
        for word in input
            .split(|c: char| c.is_whitespace() || c == '_' || c == ':')
            .filter(|s| !s.is_empty())
        {
            let prefix = if width == 4 {
                ["0x", "0X"]
            } else {
                ["0b", "0B"]
            };
            let text = word
                .strip_prefix(prefix[0])
                .or_else(|| word.strip_prefix(prefix[1]))
                .unwrap_or(word);
            if text.is_empty() {
                return Err(invalid("缺少数字"));
            }
            for c in text.chars() {
                let n = c
                    .to_digit(1 << width)
                    .ok_or_else(|| invalid("数字与所选进制不符"))?;
                for shift in (0..width).rev() {
                    data.push(((n >> shift) & 1) as u8);
                }
            }
        }
        lab::pattern(&data)
    }
}
/// Reads only the bytes intersecting a requested window. Edited sources can
/// shorten valid_bits when the last byte contains packing padding.
pub struct Binary<R> {
    source: R,
    valid_bits: u64,
}
impl<R: Read + Seek> Binary<R> {
    pub fn new(mut source: R) -> io::Result<Self> {
        let valid_bits = source
            .seek(SeekFrom::End(0))?
            .checked_mul(8)
            .ok_or_else(|| invalid("文件长度超出位地址范围"))?;
        Ok(Self { source, valid_bits })
    }
    pub fn byte_len(&self) -> u64 {
        self.valid_bits.div_ceil(8)
    }
    pub fn bit_len(&self) -> u64 {
        self.valid_bits
    }
    pub fn read_bit(&mut self, offset: u64, format: BitFormat) -> io::Result<u8> {
        Ok(self.read_bits(offset, 1, format)?[0] >> 7)
    }
    pub fn read_bits(
        &mut self,
        start: u64,
        count: usize,
        format: BitFormat,
    ) -> io::Result<Vec<u8>> {
        if start > self.valid_bits || count as u64 > self.valid_bits - start {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if count == 0 {
            return Ok(Vec::new());
        }
        let skip = start as usize % 8;
        let size = count
            .checked_add(skip)
            .ok_or_else(|| invalid("请求范围过大"))?
            .div_ceil(8);
        let mut buf = Vec::new();
        buf.try_reserve_exact(size).map_err(io::Error::other)?;
        buf.resize(size, 0u8);
        self.source.seek(SeekFrom::Start(start / 8))?;
        self.source.read_exact(&mut buf)?;
        if format.order == BitOrder::Lsb {
            for b in &mut buf {
                *b = b.reverse_bits();
            }
            // Reverse only real bits in a partial byte after an edit.
            let tail = self.valid_bits % 8;
            if tail != 0 && start / 8 + size as u64 == self.byte_len() {
                buf[size - 1] <<= 8 - tail;
            }
        }
        if format.invert {
            for b in &mut buf {
                *b = !*b;
            }
        }
        let out = count.div_ceil(8);
        if skip != 0 {
            for i in 0..out {
                let lane = u16::from_be_bytes([buf[i], buf.get(i + 1).copied().unwrap_or(0)]);
                buf[i] = (lane >> (8 - skip)) as u8;
            }
        }
        buf.truncate(out);
        buf[out - 1] &= u8::MAX << ((8 - count % 8) % 8);
        Ok(buf)
    }
    /// Streaming KMP keeps the matched prefix across I/O boundaries and
    /// reports overlapping matches, including ones that start mid-byte.
    pub fn find_cancellable(
        &mut self,
        p: &Pattern,
        range: std::ops::Range<u64>,
        fmt: BitFormat,
        align: Alignment,
        stop: Option<&AtomicBool>,
        mut emit: impl FnMut(u64) -> io::Result<bool>,
    ) -> io::Result<()> {
        if range.start > range.end || range.end > self.valid_bits {
            return Err(invalid("查找范围无效"));
        }
        check_cancel(stop)?;
        if range.end - range.start < p.bits as u64 {
            return Ok(());
        }
        let key = lab::unpack(&p.bytes, p.bits);
        let mut links = vec![0; key.len()];
        for i in 1..key.len() {
            let mut j = links[i - 1];
            while j > 0 && key[i] != key[j] {
                j = links[j - 1];
            }
            links[i] = j + usize::from(key[i] == key[j]);
        }
        let mut hit = 0;
        let mut at = range.start;
        while at < range.end {
            check_cancel(stop)?;
            let n = (range.end - at).min(256 * 1024) as usize;
            let chunk = self.read_bits(at, n, fmt)?;
            for i in 0..n {
                let b = lab::value(&chunk, i);
                while hit > 0 && key[hit] != b {
                    hit = links[hit - 1];
                }
                if key[hit] == b {
                    hit += 1;
                }
                if hit == p.bits {
                    let pos = at + i as u64 + 1 - hit as u64;
                    if (align == Alignment::Bit || pos % 8 == 0) && !emit(pos)? {
                        return Ok(());
                    }
                    hit = links[hit - 1];
                }
            }
            at += n as u64;
        }
        Ok(())
    }
    /// Rank repeated synchronization words first, then verify their sampled
    /// columns across the requested number of rows. This is a bounded estimate.
    #[allow(clippy::too_many_arguments)]
    pub fn detect_period_cancellable(
        &mut self,
        start: u64,
        candidates: std::ops::RangeInclusive<u64>,
        rows: u64,
        min_stable: u64,
        stride: u64,
        format: BitFormat,
        cancel: Option<&AtomicBool>,
    ) -> io::Result<Option<Period>> {
        if stride == 0
            || rows < 3
            || min_stable == 0
            || start > self.bit_len()
            || candidates.is_empty()
        {
            return Err(invalid("帧长参数无效"));
        }
        let idle = AtomicBool::new(false);
        let stop = cancel.unwrap_or(&idle);
        check_cancel(Some(stop))?;
        let available = self.bit_len() - start;
        let low = candidates.start().saturating_mul(stride).max(8);
        let high = candidates
            .end()
            .saturating_mul(stride)
            .min(available / rows)
            .min(1 << 22);
        if high < low {
            return Ok(None);
        }
        let scope = lab::Scope {
            at: start,
            pitch: high,
            fmt: format,
        };
        let report = signal::discover(
            self,
            scope,
            low,
            high,
            available.min((high * 3).clamp(1 << 17, 1 << 24)),
            stop,
        )?;
        for e in report.rows {
            check_cancel(Some(stop))?;
            if e.span % stride != 0 {
                continue;
            }
            let columns = e.span / stride;
            let mut stable = Vec::new();
            for row in 0..rows {
                check_cancel(Some(stop))?;
                let buf = self.read_bits(start + row * e.span, e.span as usize, format)?;
                let bit = |i: u64| lab::value(&buf, (i * stride) as usize);
                if row == 0 {
                    stable.extend((0..columns).map(|index| StableColumn {
                        index,
                        value: bit(index),
                    }));
                } else {
                    stable.retain(|pos| bit(pos.index) == pos.value);
                }
                if (stable.len() as u64) < min_stable {
                    break;
                }
            }
            if stable.len() as u64 >= min_stable {
                return Ok(Some(Period {
                    columns,
                    pitch_bits: e.span,
                    stable,
                }));
            }
        }
        Ok(None)
    }
}
#[derive(Debug)]
pub struct StableColumn {
    pub index: u64,
    pub value: u8,
}
#[derive(Debug)]
pub struct Period {
    pub columns: u64,
    pub pitch_bits: u64,
    pub stable: Vec<StableColumn>,
}

/// Optional .lp32 file: a sequence of little-endian u32 byte lengths and payloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameEntry {
    offset: u64,
    pub bit_len: u64,
}
impl FrameEntry {
    pub fn payload_offset(self) -> u64 {
        self.offset
    }
}
pub struct FrameFile {
    entries: Vec<FrameEntry>,
}
impl FrameFile {
    pub fn new(mut data: impl Read + Seek) -> io::Result<Self> {
        let size = data.seek(SeekFrom::End(0))?;
        let mut entries = Vec::new();
        let mut at = 0;
        let mut word = [0; 4];
        while at < size {
            data.seek(SeekFrom::Start(at))?;
            data.read_exact(&mut word)?;
            let bytes = u64::from(u32::from_le_bytes(word));
            let offset = at + 4;
            if bytes == 0 || bytes > size - offset || entries.len() >= 4_000_000 {
                return Err(invalid("LP32 无效帧或帧数超过上限"));
            }
            entries.try_reserve(1).map_err(io::Error::other)?;
            entries.push(FrameEntry {
                offset,
                bit_len: bytes * 8,
            });
            at = offset + bytes;
        }
        if entries.is_empty() {
            return Err(invalid("LP32 文件为空"));
        }
        Ok(Self { entries })
    }
    pub fn frame_count(&self) -> u32 {
        self.entries.len() as u32
    }
    pub fn frame(&self, index: u32) -> io::Result<FrameEntry> {
        self.entries
            .get(index as usize)
            .copied()
            .ok_or_else(|| invalid("帧号越界"))
    }
}
