const ACTIONS: [&str; 11] = [
    "查找全部",
    "帧长候选",
    "同步码误码率",
    "参考误码率",
    "PRBS 误码率",
    "位滑移检测",
    "推测帧结构",
    "检查计数器",
    "全帧列统计",
    "测量选区",
    "精确帧长",
];
#[derive(Clone)]
struct Form {
    action: usize,
    metric: usize,
    word: String,
    kind: usize,
    chunk: u64,
    tol: u64,
    aligned: bool,
    reference: PathBuf,
    radius: u64,
    tx: u64,
    degree: usize,
    limit: u64,
    low: u64,
    high: u64,
    rows: u64,
    stable: u64,
    edit: String,
    remove: u64,
    op: usize,
    field: String,
    editing: bool,
    note: String,
    editing_mark: Option<(usize, String)>,
    start: u64,
    width: u64,
    count: u64,
    step: u64,
}
impl Default for Form {
    fn default() -> Self {
        Self {
            action: 0,
            metric: 0,
            word: "D3A57C96".into(),
            kind: 0,
            chunk: 1048576,
            tol: 0,
            aligned: false,
            reference: PathBuf::new(),
            radius: 0,
            tx: 0,
            degree: 0,
            limit: 0,
            low: 32,
            high: 4096,
            rows: 32,
            stable: 2,
            edit: String::new(),
            remove: 1,
            op: 0,
            field: String::new(),
            editing: false,
            note: String::new(),
            editing_mark: None,
            start: 0,
            width: 8,
            count: 0,
            step: 1,
        }
    }
}
impl Form {
    fn code(&self) -> Res<Code> {
        if self.kind == 2 {
            let mut hex = String::new();
            for c in self.word.bytes() {
                use std::fmt::Write;
                write!(&mut hex, "{c:02X}").unwrap();
            }
            Code::parse(&hex, true)
        } else {
            Code::parse(&self.word, self.kind == 0)
        }
    }
}
enum Work {
    Split(PathBuf),
    Join(Vec<PathBuf>, PathBuf),
    Batch(Vec<PathBuf>),
    Analyze,
    Transform,
    Export(Pick, PathBuf),
}
enum Output {
    Empty,
    Report(studio::Report),
    Audit(signal::Audit, usize),
    Quality(signal::Quality),
    Profile(lab::Profile),
    Info(String),
    Preview(u64, u64, Vec<u8>, String),
    Done(bool),
    Period(bitraster::Period),
}
struct Job {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Res<Output>>,
    started: Instant,
}
impl Tab {
    fn region(&self) -> Region {
        let s = self.sel.unwrap_or(Selection {
            first: self.caret,
            last: self.caret,
            rect: false,
        });
        let bounds = s.bounds();
        if !s.rect {
            return Region {
                start: bounds.start,
                pitch: bounds.end - bounds.start,
                width: bounds.end - bounds.start,
                rows: 1,
                step: 1,
            };
        }
        let pitch = self.pitch();
        let pos = |x: u64| x.saturating_sub(self.origin);
        let (a, b) = (pos(bounds.start), pos(bounds.end - 1));
        let (x, y) = (a % pitch, b % pitch);
        Region {
            start: self.origin + a / pitch * pitch + x.min(y),
            pitch,
            width: x.abs_diff(y) / self.v.stride + 1,
            rows: b / pitch - a / pitch + 1,
            step: self.v.stride,
        }
    }
    fn start(&mut self, work: Work) -> Res<()> {
        if self.job.is_some() {
            return Err(err("请等待当前任务完成，或点击取消"));
        }
        let rev = self.doc.history.current();
        let scope = self.scope();
        let form = self.form.clone();
        let settings = self.doc.lab.clone();
        let reg = self.region();
        let report = self.report.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("analysis".into())
            .spawn(move || {
                let result = run_work(work, rev, scope, form, settings, reg, &report, &flag);
                let _ = tx.send(result);
            })?;
        self.job = Some(Job {
            stop,
            rx,
            started: Instant::now(),
        });
        Ok(())
    }
    fn poll(&mut self, ctx: &Context) -> Res<Option<String>> {
        let Some(j) = &self.job else { return Ok(None) };
        ctx.request_repaint_after(Duration::from_millis(40));
        let res = match j.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return Ok(None),
            Err(_) => Err(err("工作线程已结束")),
        };
        let elapsed = j.started.elapsed().as_secs_f32();
        self.job = None;
        let output = res?;
        match output {
            Output::Done(saved) => {
                if saved {
                    self.doc.history.saved()
                }
                return Ok(Some("文件已保存".into()));
            }
            Output::Preview(..) => self.panel = Panel::Transform,
            Output::Profile(_) if self.panel == Panel::Stats => (),
            Output::Report(ref r) => {
                if let Some(row) = r.rows.first() {
                    self.jump(row.pos)?;
                }
                self.panel = Panel::Results;
            }
            _ => self.panel = Panel::Results,
        }
        self.report = Arc::new(output);
        Ok(Some(format!("分析完成   ·   {elapsed:.3} 秒")))
    }
}
#[allow(clippy::too_many_arguments)]
fn run_work(
    work: Work,
    rev: Revision,
    mut scope: Scope,
    f: Form,
    lab: lab::Settings,
    reg: Region,
    report: &Output,
    stop: &AtomicBool,
) -> Res<Output> {
    let mut b = rev.reader()?;
    let (at, fmt, pitch) = (scope.at, scope.fmt, scope.pitch);
    let left = rev.bits.saturating_sub(at);
    let take = |max: u64| -> Res<u64> {
        if f.limit > max {
            Err(err("比较范围越界"))
        } else {
            Ok(if f.limit == 0 { max } else { f.limit })
        }
    };
    match work {
        Work::Split(file) => {
            let parts = transform::split(&file, f.chunk, stop)?;
            Ok(Output::Info(format!("已在源目录生成 {parts} 个分片")))
        }
        Work::Join(files, path) => {
            studio::create_output(&path, |w| {
                transform::concatenate(&files, w, stop).map(|_| ())
            })?;
            Ok(Output::Done(false))
        }
        Work::Batch(files) => {
            if lab.chain.trim().is_empty() {
                return Err(err("请先设置变换步骤"));
            }
            let mut done = 0;
            let mut failed = Vec::new();
            for path in files {
                if stop.load(Ordering::Relaxed) {
                    return Err(err("任务已取消，已完成的文件会保留"));
                }
                let process = || -> Res<()> {
                    let mut input = Binary::new(File::open(&path)?)?;
                    let size = input.bit_len();
                    let bits = transform::read(&mut input, 0, size, &lab.chain, stop)?;
                    let mut out = path.as_os_str().to_owned();
                    out.push(".out");
                    studio::create_output(Path::new(&out), |w| w.write_all(&lab::pack(&bits)))
                };
                match process() {
                    Ok(()) => done += 1,
                    Err(e) => failed.push(format!("{}  {e}", path.display())),
                }
            }
            Ok(Output::Info(format!(
                "已处理 {done} 个文件，失败 {} 个\n{}",
                failed.len(),
                failed.join("\n")
            )))
        }
        Work::Transform => {
            if fmt != Default::default() {
                return Err(err("变换使用原始位序，请关闭反相和低位在前"));
            }
            if reg.rows > 1 {
                return Err(err("变换前请选取连续的位段"));
            }
            let data = transform::read(&mut b, reg.start, reg.width, &lab.chain, stop)?;
            Ok(Output::Preview(reg.start, reg.width, data, lab.chain))
        }
        Work::Analyze => Ok(match f.action {
            0 => Output::Report(studio::search(
                &mut b,
                fmt,
                &f.code()?,
                at,
                f.tol,
                f.aligned,
                stop,
            )?),
            1 => Output::Audit(
                signal::discover(&mut b, scope, f.low, f.high, 16_777_216, stop)?,
                1,
            ),
            2 => Output::Report(studio::sync_ber(
                &mut b,
                fmt,
                &f.code()?,
                at,
                pitch,
                0,
                stop,
            )?),
            3 => {
                if !f.reference.is_file() {
                    return Err(err("请先选择已知发送数据"));
                }
                let mut tx = Binary::new(File::open(&f.reference)?)?;
                if f.tx >= tx.bit_len() {
                    return Err(err("参考偏移越界"));
                }
                let mut start = f.tx;
                if f.radius > 0 {
                    let n = left.min(tx.bit_len() - start).min(2048 + f.radius) as usize;
                    let shift = signal::align(
                        &lab::bits(&mut b, fmt, at, n)?,
                        &lab::bits(&mut tx, Default::default(), start, n)?,
                        f.radius as usize,
                        stop,
                    )?;
                    scope.at += shift.0 as u64;
                    start += shift.1 as u64;
                }
                let n = take((rev.bits - scope.at).min(tx.bit_len() - start))?;
                Output::Quality(signal::quality(
                    &mut b,
                    scope,
                    n,
                    signal::Expected::Reference(&mut tx, start),
                    stop,
                )?)
            }
            4 => {
                let seq = signal::lock(
                    &lab::bits(&mut b, fmt, at, left.min(2048) as usize)?,
                    f.degree,
                )?;
                Output::Quality(signal::quality(
                    &mut b,
                    scope,
                    take(left)?,
                    signal::Expected::<File>::Prbs(seq),
                    stop,
                )?)
            }
            5 => Output::Audit(
                signal::resync(&mut b, scope, &f.word, f.radius, f.tol, stop)?,
                5,
            ),
            6 => Output::Audit(signal::survey(&mut b, scope, stop)?, 6),
            7 => Output::Audit(
                signal::sequence(
                    &mut b,
                    scope,
                    lab.fields
                        .get(lab.active)
                        .ok_or_else(|| err("请先选择计数字段"))?,
                    stop,
                )?,
                7,
            ),
            8 => Output::Profile(lab::profile(&mut b, scope, stop)?),
            9 => Output::Info(lab::measure(&mut b, fmt, reg, stop)?),
            _ => Output::Period(
                b.detect_period_cancellable(
                    at,
                    f.low..=f.high,
                    f.rows,
                    f.stable,
                    1,
                    fmt,
                    Some(stop),
                )?
                .ok_or_else(|| err("没有满足条件的帧长"))?,
            ),
        }),
        Work::Export(kind, p) => {
            studio::create_output(&p, |w| {
                match kind {
                    Pick::Export => match report {
                        Output::Report(r) => r.csv_cancel(w, stop)?,
                        Output::Audit(r, _) => r.csv(w, stop)?,
                        Output::Quality(q) => q.csv(w, stop)?,
                        Output::Profile(r) => {
                            writeln!(w, "column,ones,total,entropy,flip_rate")?;
                            for (i, c) in r.cols.iter().enumerate() {
                                if stop.load(Ordering::Relaxed) {
                                    return Err(err("已取消"));
                                }
                                writeln!(w, "{i},{},{},{},{}", c.ones, c.n, c.h(), c.flip())?
                            }
                        }
                        _ => return Err(err("请先运行一项可导出的分析")),
                    },
                    Pick::Columns => lab::field_csv(&mut b, scope, &lab.fields, w, stop)?,
                    Pick::Save => {
                        if rev.bits > 0 {
                            Region {
                                start: 0,
                                pitch: rev.bits,
                                width: rev.bits,
                                step: 1,
                                rows: 1,
                            }
                            .write(
                                &mut b,
                                Default::default(),
                                w,
                                stop,
                            )?;
                        }
                    }
                    Pick::Aligned => {
                        let Output::Audit(a, 5) = report else {
                            return Err(err("请先检测位滑移"));
                        };
                        if pitch % 8 != 0 || a.frames.is_empty() {
                            return Err(err("需要字节对齐且已识别的帧"));
                        }
                        for &start in &a.frames {
                            Region {
                                start,
                                pitch,
                                width: pitch,
                                step: 1,
                                rows: 1,
                            }
                            .write(&mut b, fmt, w, stop)?;
                        }
                    }
                    Pick::Extract => {
                        Region {
                            start: f.start,
                            width: f.width,
                            step: f.step,
                            rows: f.count,
                            pitch,
                        }
                        .write(&mut b, fmt, w, stop)?;
                    }
                    _ => return Err(err("不支持的导出格式")),
                }
                Ok(())
            })?;
            Ok(Output::Done(kind == Pick::Save))
        }
    }
}
