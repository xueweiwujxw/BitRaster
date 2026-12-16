use std::{env, fs, path::PathBuf, process::Command};
// Embedded bit tile application icon. The AND mask accompanies the alpha channel.
fn icon() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let offset = (6 + 16 * sizes.len() + data.len()) as u32;
        let mask = n.div_ceil(32) * 4 * n;
        let bytes = 40 + 4 * n * n + mask;
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend(bytes.to_le_bytes());
        header.extend(offset.to_le_bytes());
        for v in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes());
        }
        for row in (0..n).rev() {
            for col in 0..n {
                let mut alpha = 0;
                let mut mark = 0;
                for i in 0..4 {
                    for j in 0..4 {
                        let x = (col * 4 + i) as f32 / n as f32 * 8. + 4. / n as f32;
                        let y = (row * 4 + j) as f32 / n as f32 * 8. + 4. / n as f32;
                        let dx = (x - 16.).abs();
                        let dy = (y - 16.).abs();
                        if (dx - 9.).max(0.).powi(2) + (dy - 9.).max(0.).powi(2) <= 49. {
                            alpha += 1;
                            let cell = |t: f32| {
                                (t >= 5. && t < 28. && (t - 5.) % 6. < 4.)
                                    .then_some(((t - 5.) / 6.) as u8)
                            };
                            if let (Some(a), Some(b)) = (cell(x), cell(y)) {
                                if [0b0101, 0b1001, 0b0111, 0b1100][b as usize] & (1 << a) != 0 {
                                    mark += 1;
                                }
                            }
                        }
                    }
                }
                for c in [139, 109, 15] {
                    data.push((c + (255 - c) * mark / 16) as u8);
                }
                data.push((alpha * 255 / 16) as u8);
            }
        }
        data.resize(data.len() + mask as usize, 0);
    }
    header.extend(data);
    header
}
fn main() {
    println!("cargo:rerun-if-changed=assets/viewer.manifest");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("viewer.ico"), icon()).unwrap();
    fs::copy("assets/viewer.manifest", dir.join("viewer.manifest")).unwrap();
    fs::write(
        dir.join("viewer.rc"),
        "101 ICON \"viewer.ico\"\n1 24 \"viewer.manifest\"\n",
    )
    .unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let mut cmd = if msvc {
        Command::new("rc.exe")
    } else {
        Command::new(env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        }))
    };
    let name = if msvc { "viewer.res" } else { "viewer.o" };
    if msvc {
        cmd.args(["/nologo", "/fo", name, "viewer.rc"]);
    } else {
        cmd.args(["-i", "viewer.rc", "-O", "coff", "-o", name]);
    }
    match cmd.current_dir(&dir).status() {
        Ok(s) if s.success() => println!(
            "cargo:rustc-link-arg-bin=bitraster={}",
            dir.join(name).display()
        ),
        _ => println!(
            "cargo:warning=Resource compiler unavailable, building without icon and visual styles."
        ),
    }
}
