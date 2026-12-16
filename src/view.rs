use crate::grid::GridSpec;
use bitraster::{Binary, BitFormat, BitOrder, FrameEntry, FrameFile};
use std::fmt::Write;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub enum View {
    Bitmap,
    HexAscii,
    Hex,
    Binary,
    Text,
}

impl View {
    pub fn heading(self, bits: usize, offset: OffsetFormat, column: usize) -> String {
        let address = format!("{:<width$}", offset.heading(), width = offset.field_width());
        let label = match self {
            Self::HexAscii | Self::Hex => {
                // A two-digit ruler is unambiguous for the first 256 byte columns.
                let n = bits.div_ceil(8);
                let start = column / 8;
                let mut ruler = String::new();
                if start + n <= 256 {
                    for i in start..start + n {
                        let _ = write!(ruler, "{i:02X} ");
                    }
                } else {
                    let _ = write!(ruler, "{:<width$}", "HEX", width = n * 3);
                }
                if matches!(self, Self::HexAscii) {
                    ruler.push_str("   ASCII");
                }
                ruler
            }
            Self::Bitmap => return String::new(),
            Self::Binary => "BITS".to_owned(),
            Self::Text => "TEXT".to_owned(),
        };
        address + &label
    }

    pub fn column_quantum(self) -> usize {
        if matches!(self, Self::Bitmap) {
            1
        } else {
            8
        }
    }

    pub fn text_columns(self, characters: usize, offset: OffsetFormat) -> usize {
        let available = characters.saturating_sub(offset.field_width() + 4);
        let chars_per_byte = match self {
            Self::HexAscii => 4,
            Self::Hex => 3,
            Self::Binary => 9,
            Self::Text => 1,
            Self::Bitmap => unreachable!(),
        };
        (available / chars_per_byte).max(1) * 8
    }
}

pub fn max_frame_columns(stride: u64) -> usize {
    usize::try_from(i64::MAX as u64 / stride).unwrap_or(usize::MAX)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum OffsetFormat {
    #[default]
    HexBytes,
    DecimalBytes,
    DecimalBits,
}

impl OffsetFormat {
    pub const ALL: [Self; 3] = [Self::HexBytes, Self::DecimalBytes, Self::DecimalBits];
    pub const LABELS: [&'static str; 3] = ["十六进制 字节.位", "十进制 字节.位", "十进制 位"];

    pub fn parse(self, input: &str) -> Option<u64> {
        let input = input.trim();
        if matches!(self, Self::DecimalBits) {
            return input.parse().ok();
        }
        let (byte, bit) = input.split_once('.').unwrap_or((input, "0"));
        let offset = match self {
            Self::HexBytes => {
                let byte = byte
                    .strip_prefix("0x")
                    .or_else(|| byte.strip_prefix("0X"))
                    .unwrap_or(byte);
                u64::from_str_radix(byte, 16).ok()?
            }
            Self::DecimalBytes => byte.parse().ok()?,
            Self::DecimalBits => unreachable!(),
        };
        let bit: u64 = bit.parse().ok()?;
        if bit >= 8 {
            return None;
        }
        offset.checked_mul(8)?.checked_add(bit)
    }

    pub fn format(self, bit: u64, padded: bool) -> String {
        let (byte, place) = (bit / 8, bit % 8);
        match self {
            Self::HexBytes if padded => format!("{byte:016X}.{place}"),
            Self::HexBytes => format!("{byte:X}.{place}"),
            Self::DecimalBytes => format!("{byte}.{place}"),
            Self::DecimalBits => bit.to_string(),
        }
    }

    pub fn field_width(self) -> usize {
        match self {
            Self::HexBytes => 22,
            Self::DecimalBytes => 25,
            Self::DecimalBits => 24,
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::HexBytes => "HEX BYTE.BIT",
            Self::DecimalBytes => "DEC BYTE.BIT",
            Self::DecimalBits => "DEC BIT OFFSET",
        }
    }

    pub fn ruler_label(self) -> &'static str {
        match self {
            Self::HexBytes => "HEX 偏移",
            Self::DecimalBytes => "DEC 偏移",
            Self::DecimalBits => "位编号",
        }
    }
}

#[derive(Clone, Copy)]
pub struct HorizontalScroll {
    last: usize,
    quantum: usize,
    pub max: i32,
    pub page: u32,
}

impl HorizontalScroll {
    pub fn new(columns: usize, visible: usize, quantum: usize) -> Self {
        let total = columns.div_ceil(quantum);
        let visible = visible.div_ceil(quantum).min(total).max(1);
        let span = total.min(i32::MAX as usize).max(1);
        let page = ((visible as u128 * span as u128) / total.max(1) as u128).max(1) as u32;
        Self {
            last: total.saturating_sub(visible) * quantum,
            quantum,
            max: span as i32 - 1,
            page,
        }
    }

    pub fn last(self) -> usize {
        self.last
    }

    pub fn position(self, column: usize) -> i32 {
        let range = (self.max as u32 + 1).saturating_sub(self.page);
        if self.last == 0 {
            return 0;
        }
        ((column.min(self.last) as u128 * u128::from(range)) / self.last as u128) as i32
    }

    pub fn column(self, position: i32) -> usize {
        let range = (self.max as u32 + 1).saturating_sub(self.page);
        if range == 0 {
            return 0;
        }
        let units = self.last / self.quantum;
        let position = position.clamp(0, range as i32) as u128;
        ((position * units as u128 / u128::from(range)) as usize) * self.quantum
    }
}

pub struct Document {
    pub revision: String,
    pub project: bool,
    pub path: PathBuf,
    pub raw: Binary<bitraster::studio::Source>,
    pub history: bitraster::studio::History,
    pub lab: bitraster::lab::Settings,
    pub frames: Option<FrameFile>,
    pub frame_error: Option<String>,
    pub selected: Option<FrameEntry>,
    pub frame_number: u32,
}

impl Document {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Select a regular file.",
            ));
        }
        let meta = file.metadata()?;
        let identity = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|t| format!("{}-{}", meta.len(), t.as_nanos()))
            .unwrap_or_default();
        let has_frames = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lp32"));
        let (frames, frame_error) = if has_frames {
            match FrameFile::new(file) {
                Ok(frames) => (Some(frames), None),
                Err(error) => (None, Some(error.to_string())),
            }
        } else {
            (None, None)
        };
        let revision = bitraster::studio::Revision::open(path)?;
        let raw = revision.reader()?;
        Ok(Self {
            revision: identity,
            project: false,
            path: path.to_owned(),
            raw,
            history: bitraster::studio::History::new(revision),
            lab: Default::default(),
            frames,
            frame_error,
            selected: None,
            frame_number: 0,
        })
    }

    pub fn select_frame(&mut self, index: u32) -> io::Result<FrameEntry> {
        let frames = self.frames.as_mut().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "请选择 .lp32 文件，每帧以四字节小端载荷长度开头。",
            )
        })?;
        let entry = frames.frame(index)?;
        self.frame_number = index;
        self.selected = Some(entry);
        Ok(entry)
    }

    pub fn bit_range(&self) -> (u64, u64) {
        match self.selected {
            Some(entry) => (entry.payload_offset() * 8, entry.bit_len),
            None => (0, self.raw.bit_len()),
        }
    }
}

pub fn render(
    source: &mut Binary<impl Read + Seek>,
    page: GridSpec,
    view: View,
    format: BitFormat,
    offsets: OffsetFormat,
) -> io::Result<String> {
    let mut output = String::new();
    for row in 0..page.rows {
        let Some(offset) = page.position(0, row) else {
            break;
        };
        let size = (page.bit_len - offset).min(page.cols as u64) as usize;
        let address = page.base + offset;
        let data = source.read_bits(address, size, format)?;
        let address = offsets.format(address, true);
        let _ = write!(output, "{address:<width$}", width = offsets.field_width());
        match view {
            View::Binary => {
                for bit in 0..size {
                    if bit != 0 && bit % 8 == 0 {
                        output.push(' ');
                    }
                    output.push(if data[bit / 8] & (0x80 >> (bit % 8)) == 0 {
                        '0'
                    } else {
                        '1'
                    });
                }
            }
            View::Hex | View::HexAscii => {
                for byte in &data {
                    let _ = write!(output, "{byte:02X} ");
                }
                if matches!(view, View::HexAscii) {
                    for _ in data.len()..page.cols.div_ceil(8) {
                        output.push_str("   ");
                    }
                    output.push_str("  |");
                    push_ascii(&mut output, &data[..size / 8]);
                    output.push('|');
                }
            }
            View::Bitmap => unreachable!("bitmap uses Grid"),
            View::Text => push_ascii(&mut output, &data[..size / 8]),
        }
        if size % 8 != 0 && !matches!(view, View::Binary) {
            let _ = write!(output, "  [{} bits]", size);
        }
        output.push_str("\r\n");
    }
    Ok(output)
}

fn push_ascii(output: &mut String, bytes: &[u8]) {
    output.extend(bytes.iter().map(|byte| {
        if (32..=126).contains(byte) {
            *byte as char
        } else {
            '.'
        }
    }));
}

pub fn bit_format(lsb: bool, invert: bool) -> BitFormat {
    BitFormat {
        order: if lsb { BitOrder::Lsb } else { BitOrder::Msb },
        invert,
    }
}

pub const SLIDER_MAX: u64 = 1_000_000;

pub fn slider_position(offset: u64, last: u64) -> i32 {
    if last == 0 {
        return 0;
    }
    (u128::from(offset.min(last)) * u128::from(SLIDER_MAX) / u128::from(last)) as i32
}

pub fn slider_offset(position: i32, last: u64, width: u64) -> u64 {
    let position = (position.max(0) as u64).min(SLIDER_MAX);
    if position == SLIDER_MAX {
        return last;
    }
    let offset = (u128::from(last) * u128::from(position) / u128::from(SLIDER_MAX)) as u64;
    offset / width * width
}
