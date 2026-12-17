//! BER over explicitly selected fields. Statistics use RX coordinates, not
//! offsets in the concatenation of selected fields.
use crate::{
    check_cancel, invalid,
    lab::{require, Res},
    protocol::{self, number, Input, Samples, Template},
    studio::Code,
    Binary,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Read, Seek, Write},
    sync::atomic::AtomicBool,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Pattern,
    Reference,
    Prbs,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clock {
    Reset,
    #[default]
    Selected,
    Frame,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub source: Source,
    pub clock: Clock,
    pub tx: Input,
    pub packed_tx: bool,
    pub pattern: String,
    pub hex: bool,
    pub mask: String,
    pub degree: usize,
    pub polynomial: String,
    pub seed: String,
    pub left: bool,
    pub output: usize,
    pub inverted: bool,
    pub window: u64,
    pub lose_percent: f64,
    pub regain_percent: f64,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            source: Source::Pattern,
            clock: Clock::Selected,
            tx: Input::default(),
            packed_tx: false,
            pattern: "00".into(),
            hex: true,
            mask: String::new(),
            degree: 15,
            polynomial: "0x4001".into(),
            seed: "0x7FFF".into(),
            left: false,
            output: 0,
            inverted: false,
            window: 1024,
            lose_percent: 25.,
            regain_percent: 5.,
        }
    }
}
pub struct Generator {
    reg: u64,
    seed: u64,
    taps: u64,
    width: usize,
    left: bool,
    out: usize,
    invert: bool,
}
impl Generator {
    pub fn new(p: &Plan) -> Res<Self> {
        require(
            (2..=64).contains(&p.degree) && p.output < p.degree,
            "PRBS 阶数应为 2 至 64，输出位必须在寄存器内。",
        )?;
        let taps = number(&p.polynomial)?;
        let seed = number(&p.seed)?;
        let m = protocol::mask(p.degree);
        require(
            taps <= m && taps & 1 == 1 && taps.count_ones() > 1,
            "多项式应省略最高项，包含常数项和至少一个反馈项。",
        )?;
        require(seed > 0 && seed <= m, "种子必须非零且不超过寄存器位宽。")?;
        Ok(Self {
            reg: seed,
            seed,
            taps: if p.left {
                taps.reverse_bits() >> (64 - p.degree)
            } else {
                taps
            },
            width: p.degree,
            left: p.left,
            out: p.output,
            invert: p.inverted,
        })
    }
    pub fn step(&mut self) -> u8 {
        let out = ((self.reg >> self.out) & 1) as u8 ^ self.invert as u8;
        let next = (self.reg & self.taps).count_ones() as u64 & 1;
        self.reg = if self.left {
            ((self.reg << 1) & protocol::mask(self.width)) | next
        } else {
            (self.reg >> 1) | (next << (self.width - 1))
        };
        out
    }
}
impl Plan {
    pub fn preset(&mut self, degree: usize) {
        if let Some(&(_, k)) = crate::signal::TAPS.iter().find(|(n, _)| *n == degree) {
            self.degree = degree;
            self.polynomial = format!("0x{:X}", (1u64 << k) | 1);
            self.seed = format!("0x{:X}", protocol::mask(degree));
            self.output = 0;
            self.left = false;
            self.inverted = false;
        }
    }
    fn sequence(&self) -> Res<Vec<Option<u8>>> {
        require(
            self.pattern.len() <= 65536 && self.mask.len() <= 65536,
            "码型或掩码过长。",
        )?;
        let mut v = Code::parse(&self.pattern, self.hex)?.symbols();
        if !self.mask.trim().is_empty() {
            let mask = Code::parse(&self.mask, self.hex)?.symbols();
            require(
                v.len() == mask.len() && mask.iter().all(Option::is_some),
                "掩码必须与码型等长并使用相同进制。",
            )?;
            for (bit, valid) in v.iter_mut().zip(mask) {
                if valid == Some(0) {
                    *bit = None;
                }
            }
        }
        require(v.iter().any(Option::is_some), "掩码排除了全部位。")?;
        Ok(v)
    }
    pub fn validate(&self, _t: &Template) -> Res<()> {
        require(
            self.window > 0
                && self.regain_percent >= 0.
                && self.lose_percent <= 100.
                && self.regain_percent < self.lose_percent,
            "窗口必须大于零，恢复阈值必须低于失锁阈值，范围为 0 至 100%。",
        )?;
        match self.source {
            Source::Pattern => {
                self.sequence()?;
            }
            Source::Reference => require(self.tx.step > 0, "TX 步进必须大于零。")?,
            Source::Prbs => {
                Generator::new(self)?;
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Counts {
    pub n: u64,
    pub errors: u64,
}
impl Counts {
    fn push(&mut self, bad: bool) {
        self.n += 1;
        self.errors += u64::from(bad);
    }
    pub fn rate(self) -> f64 {
        self.errors as f64 / self.n.max(1) as f64
    }
}
#[derive(Debug, Clone, Default)]
pub struct Segment {
    pub at: u64,
    pub end: u64,
    pub first: Option<u64>,
    pub count: Counts,
}
#[derive(Debug, Default)]
pub struct Report {
    pub all: Counts,
    pub fer: Counts,
    pub samples: u64,
    pub frames: u64,
    pub tail: u64,
    pub excluded: u64,
    pub missing: u64,
    pub sync_errors: u64,
    pub errors: Vec<u64>,
    pub columns: Vec<Counts>,
    pub series: Vec<Segment>,
    pub bursts: BTreeMap<u64, u64>,
    pub transitions: Vec<(u64, bool)>,
    pub transition_count: u64,
    pub locked: Option<bool>,
    pub window: u64,
    pub step: u64,
}
impl Report {
    pub fn csv(&self, w: &mut impl Write, stop: &AtomicBool) -> Res<()> {
        writeln!(
            w,
            "kind,index,errors,compared,rate,start_bit,end_bit,first_error_bit"
        )?;
        let mut row = |tag: &str, i: usize, c: Counts, location: &str| -> Res<()> {
            if i % 4096 == 0 {
                check_cancel(Some(stop))?;
            }
            let rate = if c.n > 0 {
                c.rate().to_string()
            } else {
                String::new()
            };
            writeln!(w, "{tag},{i},{},{},{rate},{location}", c.errors, c.n)
        };
        row(
            "BER",
            0,
            self.all,
            &format!(
                ",,{}",
                self.errors.first().map(u64::to_string).unwrap_or_default()
            ),
        )?;
        row("FER", 0, self.fer, ",,")?;
        for (i, b) in self.series.iter().enumerate() {
            row(
                "segment",
                i,
                b.count,
                &format!(
                    "{},{},{}",
                    b.at,
                    b.end,
                    b.first.map(|x| x.to_string()).unwrap_or_default()
                ),
            )?;
        }
        for (i, &c) in self.columns.iter().enumerate() {
            row("column", i, c, ",,")?;
        }
        for (&length, &count) in &self.bursts {
            writeln!(w, "burst_length,{length},,{count},,,,")?;
        }
        for (i, (at, state)) in self.transitions.iter().enumerate() {
            let kind = if *state { "locked" } else { "unlocked" };
            writeln!(w, "{kind},{i},,,,{at},,")?;
        }
        for (k, v) in [
            ("frames", self.frames),
            ("sampled", self.samples),
            ("excluded", self.excluded),
            ("missing_tx", self.missing),
            ("incomplete_tail", self.tail),
            ("sync_errors", self.sync_errors),
            ("window", self.window),
            ("transitions", self.transition_count),
            ("error_positions", self.errors.len() as u64),
        ] {
            writeln!(w, "{k},0,,{v},,,,")?;
        }
        for (i, at) in self.errors.iter().enumerate() {
            if i % 4096 == 0 {
                check_cancel(Some(stop))?;
            }
            writeln!(w, "error,{i},,,,{at},,")?;
        }
        Ok(())
    }
}
const MAX_LOCATIONS: usize = 1_000_000;
const MAX_EVENTS: usize = 65536;
#[derive(Default)]
struct Stats {
    report: Report,
    run: u64,
    segment: Segment,
    lock: Option<bool>,
    block: Counts,
    block_at: u64,
    segment_size: u64,
}
impl Stats {
    fn end_burst(&mut self) {
        if self.run > 0 {
            *self.report.bursts.entry(self.run).or_default() += 1;
            self.run = 0;
        }
    }
    fn sample(&mut self, at: u64, col: usize, error: bool, p: &Plan) {
        if error {
            self.run += 1;
            if self.report.errors.len() < MAX_LOCATIONS {
                self.report.errors.push(at);
            }
            self.segment.first.get_or_insert(at);
        } else {
            self.end_burst();
        }
        self.report.all.push(error);
        self.report.columns[col].push(error);
        if self.segment.count.n == 0 {
            self.segment.at = at;
        }
        self.segment.end = at;
        self.segment.count.push(error);
        if self.block.n == 0 {
            self.block_at = at;
        }
        self.block.push(error);
        if self.block.n == p.window {
            let rate = self.block.rate() * 100.;
            let state = if rate >= p.lose_percent {
                Some(false)
            } else if rate <= p.regain_percent {
                Some(true)
            } else {
                self.lock
            };
            if state != self.lock {
                if self.report.transitions.len() < MAX_EVENTS {
                    self.report
                        .transitions
                        .push((self.block_at, state.unwrap()));
                }
                self.report.transition_count += 1;
                self.lock = state;
            }
            self.block = Counts::default();
        }
        if self.segment.count.n == self.segment_size {
            self.report.series.push(std::mem::take(&mut self.segment));
            // Downsample the chart, never the lock detector or the error counters.
            if self.report.series.len() == 1024 {
                self.report.series = self
                    .report
                    .series
                    .chunks_exact(2)
                    .map(|p| Segment {
                        at: p[0].at,
                        end: p[1].end,
                        first: p[0].first.or(p[1].first),
                        count: Counts {
                            n: p[0].count.n + p[1].count.n,
                            errors: p[0].count.errors + p[1].count.errors,
                        },
                    })
                    .collect();
                self.segment_size = self.segment_size.saturating_mul(2);
            }
        }
    }
}
impl Template {
    pub fn compare<R: Read + Seek, T: Read + Seek>(
        &self,
        rx: &mut Binary<R>,
        tx: Option<&mut Binary<T>>,
        stop: &AtomicBool,
    ) -> Res<Report> {
        let p = &self.ber;
        p.validate(self)?;
        let mut reference = if p.source == Source::Reference {
            let tx = tx.ok_or_else(|| invalid("请选择已知的 TX 参考文件。"))?;
            Some(Samples::new(tx, &p.tx).map_err(|_| invalid("TX 起点超出参考文件范围。"))?)
        } else {
            None
        };
        let mut generator = if p.source == Source::Prbs {
            Some(Generator::new(p)?)
        } else {
            None
        };
        let pattern = if p.source == Source::Pattern {
            p.sequence()?
        } else {
            vec![]
        };
        let mut pos = 0;
        let filter = self.fields.iter().any(|r| r.ber);
        let mut enabled = Vec::new();
        let mut stats = Stats {
            segment_size: p.window,
            ..Default::default()
        };
        let summary = self.frames(rx, stop, |f| {
            let n = f.data.len();
            enabled.clear();
            enabled.resize(n, !filter);
            if filter {
                for (field, span) in self.fields.iter().zip(f.spans) {
                    if field.ber {
                        if let Some(span) = span {
                            enabled[span.clone()].fill(true);
                        }
                    }
                }
            }
            if p.clock == Clock::Reset {
                pos = 0;
                if let Some(g) = &mut generator {
                    g.reg = g.seed;
                }
            }
            if stats.report.columns.len() < n {
                stats.report.columns.resize(n, Counts::default());
            }
            let mut frame = Counts::default();
            let mut complete = true;
            stats.report.samples += n as u64;
            for (col, &b) in f.data.iter().enumerate() {
                if col % 32768 == 0 {
                    check_cancel(Some(stop))?;
                }
                let take = enabled[col];
                let advance = take
                    || if p.source == Source::Reference {
                        !p.packed_tx
                    } else {
                        p.clock == Clock::Frame
                    };
                let target = if !advance {
                    None
                } else if let Some(samples) = &mut reference {
                    if samples.remaining() > 0 {
                        Some(samples.next()?)
                    } else {
                        None
                    }
                } else if let Some(g) = &mut generator {
                    Some(g.step())
                } else {
                    let v = pattern[pos];
                    pos = (pos + 1) % pattern.len();
                    v
                };
                let Some(expected) = target.filter(|_| take) else {
                    if take && reference.is_some() {
                        stats.report.missing += 1;
                        complete = false;
                    } else {
                        stats.report.excluded += 1;
                    }
                    stats.end_burst();
                    continue;
                };
                let at = f.start + col as u64 * self.rx.step;
                frame.push(b != expected);
                stats.sample(at, col, b != expected, p);
            }
            if complete && frame.n > 0 {
                stats.report.fer.push(frame.errors > 0);
            }
            Ok(())
        })?;
        stats.end_burst();
        if stats.segment.count.n > 0 {
            stats.report.series.push(stats.segment);
        }
        let mut result = stats.report;
        require(
            result.all.n > 0,
            "没有有效比较位。请检查条件、掩码、起点和参考文件。",
        )?;
        result.locked = stats.lock;
        result.frames = summary.frames;
        result.tail = summary.tail;
        result.sync_errors = summary.sync_errors;
        result.window = p.window;
        result.step = self.rx.step;
        Ok(result)
    }
}
