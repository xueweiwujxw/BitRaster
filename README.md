# BitRaster

[![Desktop builds](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml/badge.svg)](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-007366)](LICENSE)

BitRaster is an offline Rust desktop tool for exploring bitstreams. Inspect a capture one frame per row, find synchronization words across byte boundaries, plot decoded fields and measure errors against known bits. All platforms use the same Chinese-language egui interface.

BitRaster 用于离线查看和分析采集数据。可以把每帧排成一行，观察同步字、计数器、固定字段和载荷，点击曲线回到原始位偏移。普通文件首次打开使用十六进制和文本视图。

![BitRaster showing a 128-bit telemetry frame and its temperature trace](assets/desktop.png)

## 安装 / Install

在 [GitHub Releases](https://github.com/xueweiwujxw/BitRaster/releases/latest) 的 **Assets** 中选择系统和处理器对应的安装包。校验文件为 `SHA256SUMS`。安装包内含示例，无需另外安装 Python、浏览器或 Rust。

| 平台 | 选择安装包 | 安装方式 |
| --- | --- | --- |
| Windows x64 / ARM64 | `windows-x64-setup.exe` 或 `windows-arm64-setup.exe` | 双击安装，开始菜单打开 BitRaster |
| macOS 15 及以上 | Apple 芯片用 `macos-arm64.pkg`，Intel 用 `macos-x86_64.pkg` | 双击安装，在「应用程序」打开 |
| Ubuntu x86-64 | 22.04、24.04、26.04 LTS 或 26.10 对应的 `.deb` | 在下载目录运行 `sudo apt install ./文件名.deb` |
| Fedora x86-64 | 44 或 45 对应的 `.rpm` | `sudo dnf install ./文件名.rpm` |
| Rocky Linux x86-64 | 8、9 或 10 对应的 `.rpm` | `sudo dnf install ./文件名.rpm` |

Choose the installer for your architecture and distribution. Windows installers are unsigned. The macOS app is ad hoc signed. Its installer has no Developer ID signature or notarization. Local policies may block these packages. Verify the checksum before installation. Linux packages require a graphical session and a working OpenGL driver.

卸载可使用 Windows「已安装的应用」、将 macOS 应用移到废纸篓，或在 Linux 使用 `sudo apt remove bitraster`、`sudo dnf remove bitraster`。用户配置单独保存。

## 快速上手 / First capture

1. 「帮助 → 打开遥测示例」载入 128 位帧和 7 个字段。在底部点「温度」，点击曲线可跳转到对应帧。
2. 拖入普通文件，按 Ctrl+1 切换到比特位图。直接输入每行位数，选择 1 至 24 px/bit 的缩放档位。双击某一位设为行首。Ctrl+G 可选择十六进制字节.位、十进制字节.位或十进制位。macOS 用 Command 替代 Ctrl。
3. Ctrl+F 查找，F4 从选区定义字段，F2 编辑，Ctrl+Z 撤销，Ctrl+Shift+S 另存数据。原始文件不会被覆盖。F6 开关分析区，F1 打开[可搜索的指南](assets/guide.txt)。
4. 「设置 → 偏好设置」可以控制启动恢复、最近记录和按文件记忆。Windows 使用 `%LOCALAPPDATA%\BitRaster\settings.v1`。macOS 和 Linux 使用 `$XDG_CONFIG_HOME/bitraster/settings.v1`，默认在 `~/.config/bitraster/`。首次运行会从旧版 view.json 导入显示模式、行宽、位序、反相与最接近的缩放档位。工程文件引用原始数据，请一同保留。

## 验证分析结果 / Reproducible examples

使用[合成示例](samples)，从第 0 位开始，每帧 128 位，高位在前，关闭反相。

| 数据 | 操作 | 预期 |
| --- | --- | --- |
| sample-errors.bin | HEX 查找 D3A57C96，允许 1 位错误 | 255 处，最常见间距 128 位 |
| sample-errors.bin | 用 sample-128bit.bin 作参考，不搜索偏移 | 34 / 32,768 位 |
| sample-errors.bin | 只检查帧首同步码 D3A57C96 | 33 / 8,192 位 |
| prbs15.bin | PRBS 自动识别 | 99 / 65,536 位，13 / 512 帧 |

Only synchronized, known bits support a meaningful BER. A sync-word measurement covers just those positions. Check for insertions, deletions and phase shifts before comparing entire files. A candidate frame length or PRBS fit needs independent validation.

## Build and test

Use stable Rust (edition 2021). From the repository root run `cargo test --locked --release --tests` and `cargo run --locked --release`. The Windows backend uses wgpu and the other desktops use OpenGL. Window chrome and display scaling follow the OS. The viewer caches the visible data, draws the bitmap as a texture, and runs analysis in worker threads. Display order and inversion do not modify the input.

[Desktop CI](.github/workflows/desktop.yml) builds and installs the packages on disposable runners. It opens the included project, checks both bitmap and hexadecimal rendering, then checks removal and preference retention. Linux tests use the target userspace in a container with Xvfb. Additional Windows and macOS jobs reuse the actual installers. Runner labels are test targets, not a guarantee for every GPU or desktop. The packaging scripts install and remove software and are intended for disposable CI environments.

## License

Code is licensed under [MIT](LICENSE). The bundled BitRasterSC font is a renamed subset of Noto Sans CJK SC under the [SIL Open Font License](assets/OFL.txt). To refresh the UI subset, install fontTools and the Noto Sans CJK Regular collection and run `python3 scripts/subset_font.py` before rebuilding.
