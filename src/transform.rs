// Reversible and lossy bit transformations, never run commands from a project.
use super::{lab::*, *};
use std::{fs::File, io::Write, path::Path};
pub const LIMIT: usize = 128 * 1024 * 1024;
pub const CHOICES: &[(&str, &str)] = &[
    ("反相", "invert"),
    ("字节内位反转", "rev"),
    ("16 位字节交换", "swap16"),
    ("32 位字节交换", "swap32"),
    ("64 位字节交换", "swap64"),
    ("异或掩码", "xor:FF00"),
    ("与掩码", "and:F0"),
    ("或掩码", "or:0F"),
    ("循环左移", "rol:1"),
    ("循环右移", "ror:1"),
    ("逻辑左移", "shl:1"),
    ("逻辑右移", "shr:1"),
    ("取位步进", "stride:2:0"),
    ("去帧头尾", "strip:128:32:0"),
    ("按位交织", "mux:2"),
    ("按位解交织", "demux:2"),
    ("NRZI 编码", "nrzi:0"),
    ("NRZI 解码", "un_nrzi:0"),
    ("曼彻斯特编码", "man"),
    ("曼彻斯特解码", "un_man"),
    ("LFSR 加扰 / 解扰", "lfsr:7:6:127"),
    ("NRZ 直通", "nrz"),
];
pub fn apply(input: &[u8], recipe: &str, stop: &AtomicBool) -> Res<Vec<u8>> {
    require(
        !input.is_empty() && input.len() <= LIMIT,
        "单次变换应为 1 位至 16 MiB，可先提取选区。",
    )?;
    require(
        !recipe.trim().is_empty() && recipe.split('|').count() <= 64,
        "请输入 1–64 步变换。",
    )?;
    let mut v = input.to_vec();
    for stage in recipe.split('|') {
        check_cancel(Some(stop))?;
        let stage = stage.trim().to_ascii_lowercase();
        let a: Vec<_> = stage.split(':').map(str::trim).collect();
        let arg = |i: usize| -> Res<usize> {
            Ok(num(a.get(i).ok_or_else(|| invalid("变换参数不完整。"))?)? as usize)
        };
        let len = v.len();
        let op = a[0];
        let expected = match op {
            "lfsr" | "strip" => 4,
            "stride" => 3,
            "nrz" | "invert" | "rev" | "swap16" | "swap32" | "swap64" | "man" | "un_man" => 1,
            _ => 2,
        };
        require(a.len() == expected, "参数数量不正确，请参照变换示例。")?;
        match op {
            "nrz" => {}
            "invert" => v.iter_mut().for_each(|x| *x ^= 1),
            "rev" => v.chunks_mut(8).for_each(|x| x.reverse()),
            "swap16" | "swap32" | "swap64" => {
                let width = num(&op[4..])? as usize;
                require(len % width == 0, "字节交换需要完整的数据字。")?;
                for block in v.chunks_mut(width) {
                    block.reverse();
                    for byte in block.chunks_mut(8) {
                        byte.reverse();
                    }
                }
            }
            "rol" => v.rotate_left(arg(1)? % len),
            "ror" => v.rotate_right(arg(1)? % len),
            "shl" => {
                let m = arg(1)?.min(len);
                v.rotate_left(m);
                v[len - m..].fill(0);
            }
            "shr" => {
                let m = arg(1)?.min(len);
                v.rotate_right(m);
                v[..m].fill(0);
            }
            "and" | "or" | "xor" => {
                let p = studio::literal(a[1], true)?;
                for (i, x) in v.iter_mut().enumerate() {
                    let m = value(&p.bytes, i % p.bits);
                    *x = match op {
                        "and" => *x & m,
                        "or" => *x | m,
                        _ => *x ^ m,
                    };
                }
            }
            "stride" => {
                let step = arg(1)?;
                let start = arg(2)?;
                require(step > 0 && start < len, "检查步长及起点。")?;
                v = v.into_iter().skip(start).step_by(step).collect();
            }
            "strip" => {
                let (w, h, t) = (arg(1)?, arg(2)?, arg(3)?);
                require(
                    h < w && t < w - h && len % w == 0,
                    "需要完整帧，且帧头尾之和必须小于帧长。",
                )?;
                v = v
                    .chunks(w)
                    .flat_map(|part| part[h..w - t].iter().copied())
                    .collect();
            }
            "mux" | "demux" => {
                let channels = arg(1)?;
                require(
                    channels >= 2 && len % channels == 0,
                    "位数必须能被通道数整除。",
                )?;
                let n = len / channels;
                v = (0..len)
                    .map(|i| {
                        if op == "mux" {
                            v[(i % channels) * n + i / channels]
                        } else {
                            v[(i % n) * channels + i / n]
                        }
                    })
                    .collect();
            }
            "nrzi" | "un_nrzi" => {
                let seed = arg(1)?;
                require(seed < 2, "初始电平应为 0 或 1。")?;
                let mut prev = seed as u8;
                for x in &mut v {
                    let old = *x;
                    *x ^= prev;
                    prev = if op == "nrzi" { *x } else { old };
                }
            }
            "man" => {
                require(len <= LIMIT / 2, "曼彻斯特编码后超过 16 MiB。")?;
                v = v.into_iter().flat_map(|x| [x, 1 ^ x]).collect();
            }
            "un_man" => {
                require(len % 2 == 0, "需要偶数个输入位。")?;
                let mut out = Vec::with_capacity(len / 2);
                for (i, pair) in v.chunks(2).enumerate() {
                    if pair[0] == pair[1] {
                        return Err(io::Error::other(format!(
                            "曼彻斯特码对无效，位号 {}",
                            i * 2
                        )));
                    }
                    out.push(pair[0]);
                }
                v = out;
            }
            "lfsr" => {
                let (n, k, state) = (arg(1)?, arg(2)?, arg(3)? as u64);
                require(
                    (2..=63).contains(&n) && k > 0 && k < n && state > 0 && state < (1 << n),
                    "LFSR 参数应为阶数、抽头和非零十进制初态。",
                )?;
                let mut p = signal::Prbs {
                    n,
                    k,
                    state,
                    inv: false,
                };
                for x in &mut v {
                    *x ^= p.step();
                }
            }
            _ => return Err(io::Error::other(format!("未知变换 {op}"))),
        }
    }
    check_cancel(Some(stop))?;
    Ok(v)
}
pub fn read(
    src: &mut Binary<impl Read + Seek>,
    start: u64,
    count: u64,
    ops: &str,
    stop: &AtomicBool,
) -> Res<Vec<u8>> {
    require(
        count <= LIMIT as u64,
        "单次变换最多 16 MiB，可先选中需要处理的位段。",
    )?;
    let data = bits(src, BitFormat::default(), start, count as usize)?;
    apply(&data, ops, stop)
}
pub fn split(path: &Path, chunk: u64, stop: &AtomicBool) -> Res<usize> {
    let mut src = File::open(path)?;
    let n = src.metadata()?.len();
    require(
        chunk > 0 && n > 0 && n.div_ceil(chunk) <= 10000,
        "请指定合适的分片字节数，最多 10000 个分片。",
    )?;
    let parts = n.div_ceil(chunk) as usize;
    for i in 0..parts {
        check_cancel(Some(stop))?;
        let out = path.with_file_name(format!(
            "{}.{:04}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            i + 1
        ));
        let count = (n - i as u64 * chunk).min(chunk);
        studio::create_output(&out, |w| {
            let got = io::copy(&mut (&mut src).take(count), w)?;
            require(got == count, "源文件读取不完整。")
        })?;
    }
    Ok(parts)
}
pub fn concatenate(
    files: &[std::path::PathBuf],
    w: &mut impl Write,
    stop: &AtomicBool,
) -> Res<u64> {
    let mut n = 0;
    let mut buf = vec![0; 262144];
    for path in files {
        let mut f = File::open(path)?;
        loop {
            check_cancel(Some(stop))?;
            let take = f.read(&mut buf)?;
            if take == 0 {
                break;
            }
            w.write_all(&buf[..take])?;
            n += take as u64;
        }
    }
    Ok(n)
}
