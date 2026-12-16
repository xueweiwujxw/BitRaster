//! The Unix toolkit runs on the GUI thread. The Rust child keeps the file
//! handle and edit history, and returns only the visible window to Tk.
//! One request per line over two anonymous pipes. Paths are hex-encoded bytes.
use bitraster::{
    lab, signal,
    studio::{self, Code, History, Region, Revision},
    Binary, BitFormat, BitOrder, Pattern,
};
use std::{
    env,
    fs::File,
    io::{self, BufRead, Write},
    os::unix::{ffi::OsStringExt, process::CommandExt},
    path::PathBuf,
    process::Command,
    sync::atomic::AtomicBool,
};

fn bad() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Invalid parameters or no open document",
    )
}
fn path(s: &str) -> io::Result<PathBuf> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return Err(bad());
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| bad()))
        .collect::<io::Result<Vec<_>>>()?;
    Ok(std::ffi::OsString::from_vec(bytes).into())
}
fn handle(state: &mut Option<History>, line: &str) -> io::Result<String> {
    let p = line.split('\t').collect::<Vec<_>>();
    let arg = |i: usize| p.get(i).copied().ok_or_else(bad);
    let number = |i| arg(i)?.parse::<u64>().map_err(|_| bad());
    let op = arg(0)?;
    if op == "open" {
        let file = path(arg(1)?)?;
        if !file.is_file() {
            return Err(bad());
        }
        let rev = Revision::open(&file)?;
        let bits = rev.bits;
        *state = Some(History::new(rev));
        return Ok(bits.to_string());
    }
    let history = state.as_mut().ok_or_else(bad)?;
    let rev = history.current();
    let mut data = rev.reader()?;
    let stop = &AtomicBool::new(false);
    let at = number(1)?;
    let fmt = BitFormat {
        order: if number(2)? == 1 {
            BitOrder::Lsb
        } else {
            BitOrder::Msb
        },
        invert: number(3)? == 1,
    };
    let pitch = number(4)?;
    if pitch == 0 || at > rev.bits {
        return Err(bad());
    }
    let scope = lab::Scope { at, pitch, fmt };
    let n = rev.bits - at;
    match op {
        "read" => {
            let width = number(5)?;
            let rows = number(6)?;
            if width == 0
                || rows == 0
                || width > pitch
                || width > 16384
                || rows > 8192
                || width * rows > 16_777_216
            {
                return Err(bad());
            }
            let mut out = String::new();
            let mut row = at;
            for _ in 0..rows {
                if row >= rev.bits {
                    break;
                }
                let count = width.min(rev.bits - row);
                let bytes = data.read_bits(row, count as usize, fmt)?;
                if !out.is_empty() {
                    out.push(' ')
                }
                for b in bytes {
                    use std::fmt::Write;
                    write!(out, "{b:02x}").unwrap();
                }
                row = row.saturating_add(pitch);
            }
            Ok(out)
        }
        "find" => {
            let c = Code::parse(arg(5)?, number(6)? == 1)?;
            let r = studio::search(&mut data, fmt, &c, at, number(7)?, false, stop)?;
            Ok(format!(
                "{} {} {}",
                r.total,
                r.period.unwrap_or(0),
                r.rows
                    .iter()
                    .take(2000)
                    .map(|row| row.pos.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            ))
        }
        "discover" => {
            let r = signal::discover(&mut data, scope, 8, 4_194_304, 1_048_576, stop)?;
            Ok(r.rows
                .iter()
                .map(|e| format!("{} {} {}", e.span, e.pos, e.data))
                .collect::<Vec<_>>()
                .join("|"))
        }
        "prbs" | "compare" => {
            let mut reference;
            let expected = if op == "prbs" {
                let sample = lab::bits(&mut data, fmt, at, n.min(2048) as usize)?;
                signal::Expected::Prbs(signal::lock(&sample, 0)?)
            } else {
                let file = path(arg(5)?)?;
                if !file.is_file() {
                    return Err(bad());
                }
                reference = Binary::new(File::open(file)?)?;
                if reference.bit_len() != n {
                    return Err(io::Error::other(
                        "Reference length must equal the selected stream length",
                    ));
                }
                signal::Expected::Reference(&mut reference, 0)
            };
            let q = signal::quality(&mut data, scope, n, expected, stop)?;
            Ok(format!(
                "{} {} {} {} {} {}",
                q.all.errors,
                q.all.n,
                q.fer.errors,
                q.fer.n,
                q.all.first.map_or("-".into(), |v| v.to_string()),
                q.name
            ))
        }
        "replace" => {
            if fmt != BitFormat::default() {
                return Err(io::Error::other(
                    "Switch to MSB and turn off inversion before editing",
                ));
            }
            let word = Pattern::from_binary(arg(5)?)?;
            let next = rev.edit(at, word.bit_len() as u64, Some(word))?;
            history.commit(next)?;
            Ok("1".into())
        }
        "undo" | "redo" => {
            history.step(op == "redo")?;
            Ok(u8::from(history.dirty()).to_string())
        }
        "save" => {
            let region = Region {
                start: 0,
                pitch: rev.bits,
                width: rev.bits,
                step: 1,
                rows: 1,
            };
            studio::create_output(&path(arg(5)?)?, |dest| {
                region.write(&mut data, BitFormat::default(), dest, stop)
            })?;
            history.saved();
            Ok("0".into())
        }
        _ => Err(bad()),
    }
}
pub fn run() -> io::Result<()> {
    if env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--worker")) {
        let python = env::var_os("BITRASTER_PYTHON").unwrap_or_else(|| "python3".into());
        let err = Command::new(python)
            .args(["-I", "-c", include_str!("desktop.py")])
            .arg(env::current_exe()?)
            .args(env::args_os().skip(1))
            .exec();
        return Err(io::Error::other(format!(
            "BitRaster needs Python 3 with Tk. {err}"
        )));
    }
    let mut state = None;
    let mut out = io::stdout().lock();
    for request in io::stdin().lock().lines() {
        match handle(&mut state, &request?) {
            Ok(text) => writeln!(out, "={text}")?,
            Err(e) => writeln!(out, "!{}", e.to_string().replace(['\r', '\n'], " "))?,
        }
        out.flush()?;
    }
    Ok(())
}
