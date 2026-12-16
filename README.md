# BitRaster

[![Desktop builds](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml/badge.svg)](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-007366)](LICENSE)

BitRaster is a desktop bitstream viewer with a Rust analysis engine. Line up raw captures one frame per row, search across byte boundaries, and compare received bits against a known reference or a PRBS sequence.

BitRaster 是一款离线比特流分析工具。打开原始采集文件后，可以把每帧排成一行，在位图上观察同步字、计数器、固定字段和载荷，再回到具体偏移核对原始数据。

![Windows desktop showing seven fields and a temperature trace in a synthetic capture](assets/windows.png)

## Try a capture / 快速上手

Download a build from [Desktop actions](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml) and unpack the archive. Keep the samples folder beside the program. [Tagged releases](https://github.com/xueweiwujxw/BitRaster/releases) include SHA-256 checksums when available.

1. Windows 双击 `bitraster.exe`，选择「打开示例」。macOS 和 Linux 点 **Sample**，选择 **Bitmap**，将 **Bits / row** 设为 128。普通文件首次打开使用十六进制和文本视图。
2. 打开 `samples/sample-errors.bin`，查找 HEX 同步字 `D3A57C96`，允许 1 位错误。Windows 使用 Ctrl+Shift+F，其他平台用 **Find**。应找到 255 个匹配，最常见间距为 128 位。
3. 保持 MSB 在前、关闭反相，从第 0 位与 `samples/sample-128bit.bin` 对比。全流应有 34 / 32,768 位不同。只比同步字会得到 33 / 8,192，两个分母代表不同范围。
4. 打开 `samples/prbs15.bin`，按 128 位分帧，选择 PRBS 自动识别。预期有 99 / 65,536 个错误位、13 / 512 个错误帧。

A repeating word is a framing hypothesis. Check multiple rows for drift. BER is meaningful only with a synchronized reference, a verified PRBS convention, or known bits at defined positions. Insertions and deletions require realignment. Save edited data to a new filename. Display order and inversion do not rewrite the input.

## Desktops

| Feature | Windows x64 / ARM64 | macOS and Linux |
| --- | --- | --- |
| Interface | Native Win32, Chinese | Python 3 and Tk, English |
| Hex + ASCII, bit rows, zoomable bitmap, LSB/MSB, inversion | Yes | Yes |
| Sync search, wildcards, error tolerance, frame candidates | Yes | Yes |
| Reference BER and PRBS | Alignment and distributions | Whole capture, equal-length aligned reference |
| Edits | Insert, delete, replace, undo and redo | Overwrite bits, undo and redo |
| Preferences | Global, per-document state and presets | Last mode, width, zoom, bit order and inversion |
| Fields, plots, bookmarks, projects, data transforms, CSV and BMP export | Yes | Windows only |

Windows 用户可按 F1 查看[详细指南](assets/guide.txt)。配置写入当前用户的 `%LOCALAPPDATA%\BitRaster`。macOS 和 Linux 使用 `$XDG_CONFIG_HOME/bitraster/view.json`，缺省路径是 `~/.config/bitraster/view.json`。两个界面共用 Rust 核心，便携界面只通过本地管道请求当前视口和分析结果。

![Linux desktop showing a hexadecimal capture with bit addresses](assets/linux.png)

## Install and build

Use Rust 1.85 or later, edition 2021. The Rust crate has no third-party dependencies. For desktop use, install the appropriate runtime first.

| System | Runtime and build requirements |
| --- | --- |
| Windows | The packaged executable uses system fonts. For Chinese labels install a Simplified Chinese font such as Microsoft YaHei or Noto Sans CJK SC. Building needs Visual Studio C++ Build Tools and Windows SDK. |
| macOS | Install Python 3 with Tk from [python.org](https://www.python.org/downloads/macos/) and Xcode Command Line Tools for compilation. Packaged apps are unsigned. |
| Ubuntu | `sudo apt install build-essential python3 python3-tk` |
| Fedora and Rocky | `sudo dnf install gcc python3 python3-tkinter` |

```sh
cargo test --locked --tests
cargo build --release --locked
cargo run --release --locked -- samples/telemetry.bin
```

On Unix, set `BITRASTER_PYTHON` to the absolute Python interpreter path if needed. Run `target/release/bitraster --smoke-test` in a graphical session to exercise both rendering modes, search, editing and measurements. On macOS, run `bash scripts/macos.sh local` after building to package the app.

## Data and limits

- Bit addresses start at 0. In portable **Go**, enter a decimal bit offset or a hexadecimal bit offset prefixed with `0x`. Windows also accepts byte and bit pairs, for example `17.3` in decimal byte mode means bit 139.
- The raw view reads visible byte windows. Manual row widths can exceed a million bits. Automatic frame discovery samples a bounded window and can return harmonics. The portable results list shows the first 2,000 matches and reports the full count.
- In Windows, optional `.lp32` streams repeat an unsigned 32-bit little-endian payload length in bytes followed by that many bytes. The index allows up to four million nonempty frames. Other raw files need no header.
- Windows project files (`.brproj`) reference local data files. Inspect paths before sharing. Templates (`.brfields`) describe fields and presets (`.brview`) store display settings.
- All examples are synthetic. Regenerate them with `python3 scripts/generate.py`. The telemetry generator emits a sync word, counter, temperature, status, amplitude, generated payload and CRC-16.

## Continuous integration

[Desktop](.github/workflows/desktop.yml) builds and tests on pushes to main, pull requests, manual dispatch and version tags. Each target uploads its own package. A pushed `v*` tag publishes a release only after all platform jobs succeed. Maintainers can also run [Publish](.github/workflows/publish.yml) from main to release a successful build of the current commit without rebuilding it. The version comes from Cargo.toml.

| Platform | Targets |
| --- | --- |
| Windows x64 / ARM64 | Server 2022 and windows-latest on x64, Windows 11 on ARM64 |
| macOS | 15, macos-latest and 27 (xcode-27) on Apple silicon, 15 and 26 on Intel |
| Ubuntu x64 | 22.04, 24.04, 26.04 LTS and 26.10 |
| Fedora x64 | 44 and 45 |
| Rocky Linux x64 | 8, 9 and 10 |

Linux builds run in the corresponding distribution containers with an Xvfb display. Tests use the host's Rust toolchain and the container's linker, C library, Python and Tk. Windows starts the native window with the sample project. macOS tests the bundled launcher. Runner labels track GitHub-hosted images and do not certify every retail desktop OS version.

## License

[MIT](LICENSE)
