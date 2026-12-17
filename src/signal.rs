// Offline estimators. Keep discovery, re-alignment and raw BER independent.
use super::{lab::*, *};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
#[derive(Clone, Debug, Default)]
pub struct Event {
    pub pos: u64,
    pub span: u64,
    pub data: String,
    pub reason: String,
    pub kind: i32,
}
#[derive(Default, Debug)]
pub struct Audit {
    pub title: String,
    pub note: String,
    pub rows: Vec<Event>,
    pub total: u64,
    pub frames: Vec<u64>,
}
impl Audit {
    pub fn csv(&self, w: &mut impl Write, stop: &AtomicBool) -> Res<()> {
        writeln!(w, "\u{feff}start_bit,span_bits,value,description")?;
        for e in &self.rows {
            check_cancel(Some(stop))?;
            writeln!(
                w,
                "{},{},{},{}",
                e.pos,
                e.span,
                csv_safe(&e.data),
                csv_safe(&e.reason)
            )?;
        }
        Ok(())
    }
}
fn word(b: &[u8]) -> u64 {
    b.iter().fold(0u64, |v, &b| (v << 1) | b as u64)
}
fn diversity(w: u32, k: usize) -> bool {
    let p = w.count_ones() as usize;
    p >= k / 5 && p <= k - k / 5
}
pub fn discover(
    src: &mut Binary<impl Read + Seek>,
    s: Scope,
    min: u64,
    max: u64,
    window: u64,
    stop: &AtomicBool,
) -> Res<Audit> {
    let n = src.bit_len().saturating_sub(s.at).min(window);
    require(
        min >= 8 && max >= min && max <= 16_777_216 && n >= min * 3 && n <= 16_777_216,
        "请设置至少包含 3 帧的扫描范围，最短帧 8 位，扫描上限 16,777,216 位。",
    )?;
    let v = bits(src, s.fmt, s.at, n as usize)?;
    let mut votes: HashMap<usize, (u32, usize, usize)> = HashMap::new();
    for k in [32usize, 16, 8] {
        if (min as usize) < k && k == 32 && max < 32 {
            continue;
        }
        let mut last: HashMap<u32, usize> = HashMap::new();
        let mut code = 0u32;
        let mask = u32::MAX >> (32 - k);
        for (i, &x) in v.iter().enumerate() {
            if i % 65536 == 0 {
                check_cancel(Some(stop))?;
            }
            code = ((code << 1) | x as u32) & mask;
            if i + 1 < k || !diversity(code, k) {
                continue;
            }
            let j = i + 1 - k;
            // A bounded dictionary retains long-distance repeats without unbounded allocations.
            if k == 32 && last.len() >= 524288 && !last.contains_key(&code) {
                continue;
            }
            let Some(prev) = last.insert(code, j) else {
                continue;
            };
            let gap = j - prev;
            if gap < min as usize || gap > max as usize || gap < k || gap * 2 + k > v.len() {
                continue;
            }
            let rec = votes.entry(gap).or_insert((0, prev, k));
            rec.0 += match k {
                32 => 64,
                16 => 8,
                _ => 1,
            };
            if k > rec.2 {
                rec.1 = prev;
                rec.2 = k;
            }
        }
    }
    let mut top = votes.into_iter().collect::<Vec<_>>();
    top.sort_unstable_by_key(|(gap, (score, _, _))| (std::cmp::Reverse(*score), *gap));
    let mut ranked = vec![];
    for (gap, (_, base, k)) in top.into_iter().take(160) {
        check_cancel(Some(stop))?;
        let mut best = (0f64, 0usize, 0usize, 0usize, 0u64);
        // Test adjacent phases and the file boundary. Earlier offsets break score ties.
        for pos in [base % gap, 0]
            .into_iter()
            .flat_map(|p| p.saturating_sub(24)..=(p + 4).min(gap - 1))
        {
            for len in [32, 24, 16, 8] {
                if len > gap || len > k + 16 {
                    continue;
                }
                let count = ((v.len() - pos - len) / gap + 1).min(64);
                if count < 3 {
                    continue;
                }
                let mut common = 0u64;
                for j in 0..len {
                    let sum = (0..count)
                        .map(|r| v[pos + r * gap + j] as usize)
                        .sum::<usize>();
                    common = (common << 1) | u64::from(sum * 2 > count);
                }
                if !diversity(common as u32, len) {
                    continue;
                }
                let hits = (0..count)
                    .filter(|&i| word(&v[pos + i * gap..][..len]) == common)
                    .count();
                if hits < 3 || hits * 2 < count {
                    continue;
                }
                let score = hits as f64 / count as f64 * len as f64 * (count as f64).log2();
                if score > best.0 {
                    best = (score, pos, len, hits, common);
                }
            }
        }
        let (score, pos, len, hits, c) = best;
        if score > 0. {
            let count = ((v.len() - pos - len) / gap + 1).min(64);
            ranked.push((
                score,
                Event {
                    pos: s.at + pos as u64,
                    span: gap as u64,
                    data: format!("{c:0w$X}", w = len / 4),
                    reason: format!(
                        "匹配 {hits}/{count}    {:.1}%",
                        100. * hits as f64 / count as f64
                    ),
                    kind: 1,
                },
            ));
        }
    }
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.span.cmp(&b.1.span)));
    let rows = ranked
        .into_iter()
        .take(24)
        .map(|(_, r)| r)
        .collect::<Vec<_>>();
    Ok(Audit {
        title: format!("{} 组候选    ·    已扫描 {n} 位", rows.len()),
        note: "匹配率取前 64 帧以内的完整码字，含谐波候选。选中后可应用。".into(),
        rows,
        ..Default::default()
    })
}
pub fn survey(src: &mut Binary<impl Read + Seek>, s: Scope, stop: &AtomicBool) -> Res<Audit> {
    let n = s.count(src.bit_len())?.min(512) as usize;
    require(n >= 4, "至少需要 4 个完整帧。")?;
    let width = (s.pitch as usize).min(8192);
    let mut data = vec![];
    let mut cols = vec![Col::default(); width];
    for i in 0..n {
        check_cancel(Some(stop))?;
        let row = bits(src, s.fmt, s.at + i as u64 * s.pitch, width)?;
        for (j, c) in cols.iter_mut().enumerate() {
            c.add(row[j]);
        }
        data.push(row);
    }
    let mut rows = vec![];
    let mut i = 0;
    while i < width {
        if i % 128 == 0 {
            check_cancel(Some(stop))?;
        }
        let mut found = None;
        for size in [64, 48, 32, 24, 16, 12, 8, 4] {
            if i + size > width || i % size.min(8) != 0 {
                continue;
            }
            for le in [false, true] {
                if le && (size % 8 != 0 || size <= 8) {
                    continue;
                }
                // Reject fixed bytes prepended to a shorter counter.
                let hi = if le { i + size - 8 } else { i };
                if size > 8 && cols[hi..hi + 8].iter().all(|c| c.fixed()) {
                    continue;
                }
                let get = |r: usize| {
                    let part = &data[r][i..i + size];
                    if le {
                        part.chunks_exact(8)
                            .rev()
                            .fold(0u64, |q, p| (q << 8) | word(p))
                    } else {
                        word(part)
                    }
                };
                let mask = u64::MAX >> (64 - size);
                if (1..n)
                    .filter(|r| get(*r) == get(*r - 1).wrapping_add(1) & mask)
                    .count()
                    * 100
                    >= (n - 1) * 90
                {
                    found = Some((size, le));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let (size, desc, ord, kind) = if let Some((size, le)) = found {
            (
                size,
                String::from("递增计数候选"),
                if le { "LE" } else { "BE" },
                2,
            )
        } else {
            let class = |j: usize| {
                let c = cols[j];
                if c.fixed() {
                    0
                } else if let Some(p) =
                    (2..=32.min(n / 3)).find(|&p| (p..n).all(|k| data[k][j] == data[k - p][j]))
                {
                    10 + p
                } else if c.flip() >= 0.98 {
                    1
                } else if c.h() > 0.88 {
                    2
                } else {
                    3
                }
            };
            let t = class(i);
            let mut l = 1;
            while l < 64 && i + l < width && class(i + l) == t && (i + l) % 8 != 0 {
                l += 1;
            }
            let text = if t >= 12 {
                format!("周期 {} 帧", t - 10)
            } else {
                ["固定位", "逐帧翻转", "高熵区", "变化区"][t].to_string()
            };
            (l, text, "BE", 3)
        };
        rows.push(Event {
            pos: s.at + i as u64,
            span: size as u64,
            data: ord.into(),
            reason: desc,
            kind,
        });
        i += size;
    }
    Ok(Audit {
        title: format!("结构建议    ·    前 {n} 帧    ·    前 {width} 列"),
        note: "选中后可添加字段。分区与计数器均为推测。".into(),
        rows,
        ..Default::default()
    })
}
pub fn sequence(
    src: &mut Binary<impl Read + Seek>,
    s: Scope,
    f: &Field,
    stop: &AtomicBool,
) -> Res<Audit> {
    let n = s.count(src.bit_len())?;
    require(f.start + f.width as u64 <= s.pitch, "字段超出当前帧。")?;
    let mut rows = vec![];
    let mut last = 0u64;
    let mask = u64::MAX >> (64 - f.width);
    for i in 0..n {
        check_cancel(Some(stop))?;
        let at = s.at + i * s.pitch;
        let v = f.raw(&src.read_bits(at + f.start, f.width, s.fmt)?);
        let delta = v.wrapping_sub(last) & mask;
        if i > 0 && delta != 1 {
            let reason = if delta == 0 {
                "重复计数值".to_owned()
            } else if delta <= mask / 2 + 1 {
                format!("疑似跳过 {} 帧", delta - 1)
            } else {
                "回退或复位".to_owned()
            };
            rows.try_reserve(1).map_err(io::Error::other)?;
            rows.push(Event {
                pos: at + f.start,
                span: f.width as u64,
                data: format!("{last} → {v}"),
                reason,
                kind: 0,
            });
        }
        last = v;
    }
    Ok(Audit {
        title: format!("{}    ·    {n} 帧    ·    {} 处异常", f.name, rows.len()),
        note: "按 +1 模计数器检查，跳号和重复不直接证明丢帧或重传。".into(),
        rows,
        ..Default::default()
    })
}
fn dist(
    src: &mut Binary<impl Read + Seek>,
    fmt: BitFormat,
    pos: u64,
    pat: &[u8],
    limit: u64,
) -> Res<u64> {
    let mut d = 0;
    for (i, &expected) in pat.iter().enumerate() {
        d += u64::from(src.read_bit(pos + i as u64, fmt)? ^ expected);
        if d > limit {
            break;
        }
    }
    Ok(d)
}
pub fn resync(
    src: &mut Binary<impl Read + Seek>,
    s: Scope,
    code: &str,
    window: u64,
    tol: u64,
    stop: &AtomicBool,
) -> Res<Audit> {
    let pat = studio::literal(code, true)?;
    let len = pat.bits as u64;
    let pat = unpack(&pat.bytes, pat.bits);
    require(
        len <= s.pitch && tol < len && window < s.pitch / 2 && window <= 65536,
        "码长、容错或窗口不合法。窗口应小于半帧且不超过 65536 位。",
    )?;
    let end = src.bit_len();
    s.count(end)?;
    let mut at = s.at;
    let mut rep = Audit::default();
    let mut slips = 0;
    let mut bad = 0;
    while at <= end.saturating_sub(len) {
        check_cancel(Some(stop))?;
        let mut actual = at;
        let mut best = dist(src, s.fmt, at, &pat, tol)?;
        if best > tol {
            for k in 1..=window {
                if k % 256 == 0 {
                    check_cancel(Some(stop))?;
                }
                for p in [at.checked_sub(k), at.checked_add(k)].into_iter().flatten() {
                    if p < s.at
                        || p > end - len
                        || p.checked_add(s.pitch).is_none_or(|next| next > end - len)
                    {
                        continue;
                    }
                    let e = dist(src, s.fmt, p, &pat, tol)?;
                    if e <= tol && e < best && dist(src, s.fmt, p + s.pitch, &pat, tol)? <= tol {
                        actual = p;
                        best = e;
                    }
                }
                if best == 0 {
                    break;
                }
            }
        }
        if actual != at || best > tol {
            let reason = if best > tol {
                bad += 1;
                "同步码失配".to_owned()
            } else {
                slips += 1;
                format!("位移 {:+} bit", actual as i128 - at as i128)
            };
            rep.rows.push(Event {
                pos: actual,
                span: len,
                reason,
                data: format!("预计 {at}"),
                kind: 0,
            });
        }
        if best <= tol && s.pitch <= end - actual {
            rep.frames.try_reserve(1).map_err(io::Error::other)?;
            rep.frames.push(actual);
        }
        rep.total += 1;
        let Some(next) = actual.checked_add(s.pitch) else {
            break;
        };
        at = next;
    }
    rep.title = format!(
        "{} 个预期位置    ·    {slips} 次重同步    ·    {bad} 处失配",
        rep.total
    );
    rep.note = format!(
        "位移需相邻两码确认。可导出 {} 个匹配位置起的定长帧，无法修复帧内删插位。",
        rep.frames.len()
    );
    Ok(rep)
}

pub const TAPS: [(usize, usize); 5] = [(7, 6), (9, 5), (15, 14), (23, 18), (31, 28)];
#[derive(Clone, Debug)]
pub struct Prbs {
    pub n: usize,
    pub k: usize,
    pub state: u64,
    pub inv: bool,
}
impl Prbs {
    pub fn step(&mut self) -> u8 {
        let out = self.state & 1;
        let next = out ^ ((self.state >> self.k) & 1);
        self.state = (self.state >> 1) | (next << (self.n - 1));
        out as u8 ^ self.inv as u8
    }
    fn back(&mut self) {
        let bit = ((self.state >> (self.n - 1)) ^ (self.state >> (self.k - 1))) & 1;
        self.state = ((self.state << 1) | bit) & ((1u64 << self.n) - 1);
    }
}
pub fn lock(samples: &[u8], degree: usize) -> Res<Prbs> {
    require(samples.len() >= 256, "PRBS 锁定至少需要 256 位。")?;
    let mut best = usize::MAX;
    let mut result = None;
    for (n, k) in TAPS {
        if degree != 0 && degree != n {
            continue;
        }
        for inv in [false, true] {
            for at in (0..=samples.len() - n).step_by(n) {
                let state = samples[at..at + n]
                    .iter()
                    .enumerate()
                    .fold(0u64, |m, (i, x)| m | ((x ^ inv as u8) as u64) << i);
                if state == 0 {
                    continue;
                }
                let mut p = Prbs { n, k, state, inv };
                for _ in 0..at {
                    p.back();
                }
                let mut check = p.clone();
                let mut err = 0;
                for &b in samples {
                    err += (b ^ check.step()) as usize;
                    if err >= best {
                        break;
                    }
                }
                if err < best {
                    best = err;
                    result = Some(p);
                }
                if best == 0 {
                    return Ok(result.unwrap());
                }
            }
        }
    }
    require(
        best <= samples.len() / 8,
        "PRBS 未锁定，检查起点、位序、码型或误码水平。",
    )?;
    result.ok_or_else(|| invalid("未识别到 PRBS。"))
}
pub fn align(rx: &[u8], tx: &[u8], radius: usize, stop: &AtomicBool) -> Res<(usize, usize)> {
    let n = rx.len().min(tx.len()).saturating_sub(radius).min(2048);
    require(
        n >= 128 && radius <= 65536,
        "自动对齐需要窗口以外至少 128 位。",
    )?;
    let mut best = n + 1;
    let mut next = n + 1;
    let mut off = (0, 0);
    for shift in -(radius as i32)..=radius as i32 {
        if shift % 128 == 0 {
            check_cancel(Some(stop))?;
        }
        let (a, b) = (shift.max(0) as usize, (-shift).max(0) as usize);
        let mut d = 0;
        for i in 0..n {
            d += usize::from(rx[a + i] ^ tx[b + i]);
            if d > next {
                break;
            }
        }
        if d < best {
            next = best;
            best = d;
            off = (a, b);
        } else {
            next = next.min(d);
        }
    }
    require(
        best < n / 4,
        "对齐误差过大。请检查参考文件、位序和两侧起点。",
    )?;
    require(
        next > best,
        "多个偏移同样匹配。请将对齐窗口设为 0，手动指定两侧起点。",
    )?;
    Ok(off)
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Bucket {
    pub n: u64,
    pub errors: u64,
    pub first: Option<u64>,
}
impl Bucket {
    pub fn rate(&self) -> f64 {
        self.errors as f64 / self.n.max(1) as f64
    }
    fn add(&mut self, at: u64, b: bool) {
        self.n += 1;
        if b {
            self.errors += 1;
            self.first.get_or_insert(at);
        }
    }
}
#[derive(Default)]
pub struct Quality {
    pub name: String,
    pub all: Bucket,
    /// Trailing RX bits outside a shorter reference when comparing to EOF.
    pub uncompared: u64,
    pub fer: Bucket,
    pub series: Vec<Bucket>,
    pub columns: Vec<Bucket>,
    pub bursts: BTreeMap<u64, u64>,
    pub gaps: BTreeMap<u64, u64>,
    pub start: u64,
    pub pitch: u64,
}
impl Quality {
    /// First absolute RX bit in a bucket indexed by floor(bit * buckets / n).
    pub fn segment_start(&self, i: usize) -> u64 {
        self.start + (i as u128 * self.all.n as u128).div_ceil(self.series.len() as u128) as u64
    }
    pub fn csv(&self, w: &mut impl Write, stop: &AtomicBool) -> Res<()> {
        writeln!(w, "source,{}", csv_safe(&self.name))?;
        writeln!(w, "start_bit,{}", self.start)?;
        writeln!(w, "frame_bits,{}", self.pitch)?;
        if self.uncompared > 0 {
            writeln!(w, "uncompared_rx_bits,{}", self.uncompared)?;
        }
        writeln!(w, "kind,index,errors,compared,rate,first_bit")?;
        for (tag, items) in [
            ("BER", std::slice::from_ref(&self.all)),
            ("FER", std::slice::from_ref(&self.fer)),
            ("time", self.series.as_slice()),
            ("column", self.columns.as_slice()),
        ] {
            for (i, x) in items.iter().enumerate() {
                if i % 4096 == 0 {
                    check_cancel(Some(stop))?;
                }
                writeln!(
                    w,
                    "{tag},{i},{},{},{},{}",
                    x.errors,
                    x.n,
                    if x.n > 0 {
                        x.rate().to_string()
                    } else {
                        String::new()
                    },
                    x.first.map(|p| p.to_string()).unwrap_or_default()
                )
                .or_else(|_| Err(invalid("写入失败")))?;
            }
        }
        for (k, x) in [
            ("burst_length", &self.bursts),
            ("error_distance", &self.gaps),
        ] {
            for (a, b) in x {
                writeln!(w, "{k},{a},{b},,,")?;
            }
        }
        Ok(())
    }
}
pub enum Expected<'a, R: Read + Seek> {
    Prbs(Prbs),
    Reference(&'a mut Binary<R>, u64),
}
pub fn quality<R: Read + Seek>(
    rx: &mut Binary<impl Read + Seek>,
    s: Scope,
    n: u64,
    mut expected: Expected<'_, R>,
    stop: &AtomicBool,
) -> Res<Quality> {
    require(
        n > 0 && n <= rx.bit_len().saturating_sub(s.at) && s.pitch > 0,
        "比较范围越界。",
    )?;
    let name = match &expected {
        Expected::Prbs(p) => format!(
            "PRBS{}   {}   初态 0x{:X}",
            p.n,
            if p.inv { "反相" } else { "正相" },
            p.state
        ),
        Expected::Reference(_, start) => format!("参考文件   RX {}   TX {start}", s.at),
    };
    let mut r = Quality {
        name,
        start: s.at,
        pitch: s.pitch,
        series: vec![Bucket::default(); n.min(512) as usize],
        columns: vec![Bucket::default(); s.pitch.min(65536) as usize],
        ..Default::default()
    };
    let mut pos = 0;
    let mut run = 0;
    let mut last = None;
    let mut fail = false;
    while pos < n {
        check_cancel(Some(stop))?;
        let take = (n - pos).min(262144) as usize;
        let a = rx.read_bits(s.at + pos, take, s.fmt)?;
        let t = match &mut expected {
            Expected::Reference(tx, start) => {
                tx.read_bits(*start + pos, take, BitFormat::default())?
            }
            _ => vec![],
        };
        for i in 0..take {
            let idx = pos + i as u64;
            let at = s.at + idx;
            let x = value(&a, i)
                ^ match &mut expected {
                    Expected::Prbs(p) => p.step(),
                    _ => value(&t, i),
                };
            let err = x != 0;
            let col = idx % s.pitch;
            r.all.add(at, err);
            fail |= err;
            if col + 1 == s.pitch {
                r.fer.add(at - col, fail);
                fail = false;
            }
            let a = (idx as u128 * r.series.len() as u128 / n as u128) as usize;
            let j = (col as u128 * r.columns.len() as u128 / s.pitch as u128) as usize;
            r.series[a].add(at, err);
            r.columns[j].add(at, err);
            if err {
                if let Some(k) = last {
                    *r.gaps.entry(at - k).or_default() += 1;
                }
                last = Some(at);
                run += 1;
            } else if run > 0 {
                *r.bursts.entry(run).or_default() += 1;
                run = 0;
            }
        }
        pos += take as u64;
    }
    if run > 0 {
        *r.bursts.entry(run).or_default() += 1;
    }
    Ok(r)
}
