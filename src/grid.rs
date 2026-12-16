use bitraster::{Binary, BitFormat};
use std::io::{self, Read, Seek};
use std::ops::Range;

pub const ZERO: u32 = 0x0000_0000;
pub const ONE: u32 = 0x00ff_ffff;
pub const OUTSIDE: u32 = 0x00e1_e8f0;
const STABLE: [u32; 2] = [0x00b7_e7df, 0x000a_837b];
const SELECTED: [u32; 2] = [0x009b_c8fb, 0x0029_65b5];
const MATCH: [u32; 2] = [0x00ff_d687, 0x0099_4a0a];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridSpec {
    pub base: u64,
    pub bit_len: u64,
    pub top: u64,
    pub width: usize,
    pub stride: u64,
    pub column: usize,
    pub cols: usize,
    pub rows: usize,
}

impl GridSpec {
    pub fn pitch(self) -> u64 {
        self.width as u64 * self.stride
    }

    pub fn row_start(self, row: usize) -> u64 {
        self.top
            .saturating_add((row as u64).saturating_mul(self.pitch()))
    }

    pub fn position(self, x: usize, y: usize) -> Option<u64> {
        if x >= self.cols || y >= self.rows || self.column + x >= self.width {
            return None;
        }
        let relative = self
            .row_start(y)
            .saturating_add((self.column + x) as u64 * self.stride);
        (relative < self.bit_len).then_some(relative)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    pub first: u64,
    pub last: u64,
    pub rect: bool,
}

impl Selection {
    pub fn bounds(self) -> Range<u64> {
        self.first.min(self.last)..self.first.max(self.last) + 1
    }

    fn coordinates(self, width: u64, phase: u64) -> (u64, u64, u64, u64) {
        let (a, b) = (
            self.first.saturating_sub(phase),
            self.last.saturating_sub(phase),
        );
        let (r0, r1, c0, c1) = (a / width, b / width, a % width, b % width);
        (r0.min(r1), r0.max(r1), c0.min(c1), c0.max(c1))
    }

    pub fn contains(self, bit: u64, width: u64, phase: u64) -> bool {
        if self.rect {
            let (r0, r1, c0, c1) = self.coordinates(width, phase);
            let Some(bit) = bit.checked_sub(phase) else {
                return false;
            };
            (r0..=r1).contains(&(bit / width)) && (c0..=c1).contains(&(bit % width))
        } else {
            self.bounds().contains(&bit)
        }
    }
}

pub struct Grid {
    pub spec: GridSpec,
    pub values: Vec<u8>,
}

impl Grid {
    pub fn load(
        source: &mut Binary<impl Read + Seek>,
        spec: GridSpec,
        format: BitFormat,
    ) -> io::Result<Self> {
        let mut values = Vec::new();
        let cells = spec
            .cols
            .checked_mul(spec.rows)
            .ok_or_else(|| io::Error::other("The viewport is too large."))?;
        values.try_reserve_exact(cells).map_err(io::Error::other)?;
        if cells == 0 {
            return Ok(Self { spec, values });
        }
        if spec.stride != 1 {
            // Batch strided samples into bounded byte windows instead of seeking for every bit.
            for row in 0..spec.rows {
                let mut col = 0;
                while col < spec.cols {
                    let Some(first) = spec.position(col, row) else {
                        break;
                    };
                    let step = spec.stride;
                    let n = (spec.cols - col)
                        .min(spec.width - spec.column - col)
                        .min(1 + (262143 / step) as usize)
                        .min(1 + ((spec.bit_len - 1 - first) / step) as usize);
                    let chunk = source.read_bits(
                        spec.base + first,
                        1 + ((n - 1) as u64 * step) as usize,
                        format,
                    )?;
                    for j in 0..n {
                        values.push(bitraster::lab::value(&chunk, (j as u64 * step) as usize));
                    }
                    col += n;
                }
                values.resize((row + 1) * spec.cols, 2);
            }
        } else if spec.column == 0 && spec.cols == spec.width {
            let count = (spec.bit_len.saturating_sub(spec.top)).min(cells as u64) as usize;
            if count != 0 {
                let bytes = source.read_bits(spec.base + spec.top, count, format)?;
                extend_bits(&mut values, &bytes, count);
            }
        } else if spec.width <= 8192 && spec.cols <= spec.width.saturating_sub(spec.column) {
            // Horizontal panning often uncovers only a few bits per row. Batch
            // nearby rows into bounded reads, retaining the sparse path below
            // for wide frames where the gaps would dominate the I/O.
            let batch = (256 * 1024) / spec.width;
            for row in (0..spec.rows).step_by(batch) {
                let Some(first) = spec.position(0, row) else {
                    break;
                };
                let rows = (spec.rows - row).min(batch);
                let span = (rows - 1) * spec.width + spec.cols;
                let count = (spec.bit_len - first).min(span as u64) as usize;
                let bytes = source.read_bits(spec.base + first, count, format)?;
                for i in 0..rows {
                    let start = i * spec.width;
                    if start >= count {
                        break;
                    }
                    let end = (start + spec.cols).min(count);
                    values.extend((start..end).map(|k| (bytes[k / 8] >> (7 - k % 8)) & 1));
                }
                if count < span {
                    break;
                }
            }
        } else {
            for row in 0..spec.rows {
                let start = spec.row_start(row).saturating_add(spec.column as u64);
                let count = spec.bit_len.saturating_sub(start).min(spec.cols as u64) as usize;
                if count == 0 {
                    break;
                }
                let bytes = source.read_bits(spec.base + start, count, format)?;
                extend_bits(&mut values, &bytes, count);
            }
        }
        values.resize(cells, 2);
        Ok(Self { spec, values })
    }

    pub fn value(&self, x: usize, y: usize) -> Option<(u64, u8)> {
        let offset = self.spec.position(x, y)?;
        self.values
            .get(y * self.spec.cols + x)
            .copied()
            .filter(|v| *v < 2)
            .map(|v| (offset, v))
    }

    pub fn pixels(
        &self,
        selection: Option<Selection>,
        hit: Option<Range<u64>>,
        stable: &[usize],
        output: &mut Vec<u32>,
    ) {
        output.clear();
        let spec = self.spec;
        let width = spec.pitch();
        let phase = spec.top % width;
        let rectangle = selection
            .filter(|sel| sel.rect)
            .map(|sel| sel.coordinates(width, phase));
        let linear = selection.filter(|sel| !sel.rect).map(Selection::bounds);
        let first_row = (spec.top - phase) / width;
        for (row, values) in self.values.chunks(spec.cols.max(1)).enumerate() {
            let first = spec
                .row_start(row)
                .saturating_add(spec.column as u64 * spec.stride);
            let row_number = first_row + row as u64;
            let selected_cols = rectangle
                .and_then(|(r0, r1, c0, c1)| (r0..=r1).contains(&row_number).then_some(c0..=c1));
            for (col, &value) in values.iter().enumerate() {
                if value == 2 {
                    output.push(OUTSIDE);
                    continue;
                }
                let bit = first + col as u64 * spec.stride;
                let column = (spec.column + col) as u64;
                let palette = if selected_cols
                    .as_ref()
                    .is_some_and(|range| range.contains(&(column * spec.stride)))
                    || linear.as_ref().is_some_and(|range| range.contains(&bit))
                {
                    SELECTED
                } else if hit.as_ref().is_some_and(|h| h.contains(&bit)) {
                    MATCH
                } else if stable.binary_search(&(column as usize)).is_ok() {
                    STABLE
                } else {
                    [ZERO, ONE]
                };
                output.push(palette[value as usize]);
            }
        }
    }
}

fn extend_bits(output: &mut Vec<u8>, bytes: &[u8], count: usize) {
    output.extend((0..count).map(|index| (bytes[index / 8] >> (7 - index % 8)) & 1));
}

pub fn selection_text(
    source: &mut Binary<impl Read + Seek>,
    base: u64,
    bit_len: u64,
    format: BitFormat,
    selection: Selection,
    width: u64,
    phase: u64,
    stride: u64,
) -> io::Result<String> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut result = String::new();
    if selection.rect {
        let (r0, r1, c0, c1) = selection.coordinates(width, phase);
        let cols = (c1 - c0) / stride + 1;
        if (r1 - r0 + 1).saturating_mul(cols + 2) > LIMIT {
            return Err(io::Error::other("剪贴板单次最多复制 4 Mi 个位。"));
        }
        for row in r0..=r1 {
            let start = phase + row * width + c0;
            let count = bit_len.saturating_sub(start).div_ceil(stride).min(cols);
            if count == 0 {
                break;
            }
            if !result.is_empty() {
                result.push_str("\r\n");
            }
            if stride == 1 {
                append_bit_text(&mut result, source, base + start, count as usize, format)?;
            } else {
                for col in 0..count {
                    let bit = source.read_bit(base + start + col * stride, format)?;
                    result.push(char::from(b'0' + bit));
                }
            }
        }
    } else {
        let range = selection.bounds();
        let count = range.end.min(bit_len).saturating_sub(range.start);
        if count > LIMIT {
            return Err(io::Error::other("剪贴板单次最多复制 4 Mi 个位。"));
        }
        append_bit_text(
            &mut result,
            source,
            base + range.start,
            count as usize,
            format,
        )?;
    }
    Ok(result)
}

fn append_bit_text(
    output: &mut String,
    source: &mut Binary<impl Read + Seek>,
    start: u64,
    count: usize,
    format: BitFormat,
) -> io::Result<()> {
    let bytes = source.read_bits(start, count, format)?;
    output.extend((0..count).map(|bit| {
        if bytes[bit / 8] & (0x80 >> (bit % 8)) == 0 {
            '0'
        } else {
            '1'
        }
    }));
    Ok(())
}

pub fn write_bitmap<T>(
    mut output: impl io::Write,
    cols: usize,
    rows: usize,
    pixels: &[T],
    color: impl Fn(&T) -> u32,
) -> io::Result<()> {
    let width = i32::try_from(cols).map_err(io::Error::other)?;
    let height = i32::try_from(rows).map_err(io::Error::other)?;
    let data = cols
        .checked_mul(rows)
        .filter(|n| *n == pixels.len())
        .and_then(|n| u32::try_from(n.checked_mul(4)?).ok())
        .filter(|size| *size <= u32::MAX - 54 && *size > 0)
        .ok_or_else(|| io::Error::other("无有效位图可导出。"))?;
    let mut header = [0u8; 54];
    header[..2].copy_from_slice(b"BM");
    for (start, value) in [
        (2, data + 54),
        (10, 54),
        (14, 40),
        (18, width as u32),
        (22, (-height) as u32),
        (34, data),
    ] {
        header[start..start + 4].copy_from_slice(&value.to_le_bytes());
    }
    header[26] = 1;
    header[28] = 32;
    output.write_all(&header)?;
    let mut row = Vec::with_capacity(cols * 4);
    for values in pixels.chunks_exact(cols) {
        row.clear();
        for value in values {
            row.extend_from_slice(&color(value).to_le_bytes());
        }
        output.write_all(&row)?;
    }
    Ok(())
}
