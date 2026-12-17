# BitRaster

[![Desktop builds](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml/badge.svg)](https://github.com/xueweiwujxw/BitRaster/actions/workflows/desktop.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-007366)](LICENSE)

**离线位流查看与帧分析工具**　·　Rust + egui　·　Windows / macOS / Linux

[下载 v0.4.0](https://github.com/xueweiwujxw/BitRaster/releases/tag/v0.4.0)　·　[全部 113 张截图](docs/gallery.md)　·　[快速上手](#快速上手--first-capture)　·　[使用指南](assets/guide.txt)　·　[示例数据](samples)

把一帧排成一行，观察同步字、计数器和载荷，点击字段曲线跳回原始数据。普通文件首次打开显示 HEX + 文本。下图是「帮助 → 打开遥测示例」载入的 128 位帧。

[![遥测示例，七个字段与温度曲线](assets/desktop.png)](docs/gallery.md)

BitRaster is a native Rust desktop viewer for recorded bitstreams. Search across byte boundaries, visualize frame structure, decode fields and measure error rates against known data. The Chinese interface is shared across platforms. All analysis runs locally. Version 0.4.0 adds reusable TOML layouts, field-level BER measurements and navigation from an error to its original bit.

## 安装 / Install

点击下面的系统或版本号直接下载对应的安装程序。安装包内含示例，无需另装浏览器、Python 或 Rust。

| 系统 | v0.4.0 安装包 | 如何安装 |
| --- | --- | --- |
| Windows | [Windows x64](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/BitRaster-0.4.0-windows-x64-setup.exe) · [Windows ARM64](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/BitRaster-0.4.0-windows-arm64-setup.exe) | 双击 EXE 安装，从开始菜单启动 |
| macOS 15 及以上 | [Apple 芯片](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/BitRaster-0.4.0-macos-arm64.dmg) · [Intel](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/BitRaster-0.4.0-macos-x86_64.dmg) | 打开 DMG，把 BitRaster 拖入 Applications，推出镜像后从「应用程序」启动 |
| Ubuntu x86-64 | [22.04](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster_0.4.0-1_ubuntu-22.04_amd64.deb) · [24.04](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster_0.4.0-1_ubuntu-24.04_amd64.deb) · [26.04](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster_0.4.0-1_ubuntu-26.04_amd64.deb) · [26.10](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster_0.4.0-1_ubuntu-26.10_amd64.deb) | 在下载目录运行 `sudo apt install ./文件名.deb` |
| Fedora x86-64 | [44](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster-0.4.0-1.fedora-44.x86_64.rpm) · [45](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster-0.4.0-1.fedora-45.x86_64.rpm) | `sudo dnf install ./文件名.rpm` |
| Rocky Linux x86-64 | [8](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster-0.4.0-1.rocky-8.x86_64.rpm) · [9](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster-0.4.0-1.rocky-9.x86_64.rpm) · [10](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/bitraster-0.4.0-1.rocky-10.x86_64.rpm) | `sudo dnf install ./文件名.rpm` |

[SHA256SUMS](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/SHA256SUMS)　·　[所有版本](https://github.com/xueweiwujxw/BitRaster/releases)

Windows 主程序、安装程序和卸载程序使用临时自签名证书。macOS 应用和 DMG 使用临时签名，未经 Apple 公证。系统可能提示未知发布者或阻止启动。所有安装包都提供 [GitHub Actions 来源签名](https://github.com/xueweiwujxw/BitRaster/releases/download/v0.4.0/BitRaster-provenance.jsonl)，可按[验证说明](docs/signing.md)核对来源和内容。

Linux 需要图形桌面与可用的 OpenGL 驱动。卸载时保留用户配置。

## 0.4.0 协议模板与自定义误码率

从「帮助 → 打开协议与误码示例」开始，点击「运行比较」即可验证 928 位载荷。通过「字段 → 协议模板」定义帧和字段，在「分析 → 自定义误码率」选择参考源及比较范围。自定义模式支持独立的 RX 和 TX 采样、掩码及三种序列推进方式。点击错误位置即可跳回原始位图。

[配置和统计规则](docs/protocol.md)　·　[可复用模板](samples/payload.toml)　·　[16 张操作截图](docs/gallery.md#协议模板与自定义误码率)

| 选择比较范围与推进规则 | 定位连续错误位 |
| --- | --- |
| [![PRBS 参数](docs/screenshots/proto-edit-ber.webp)](docs/screenshots/proto-edit-ber.webp) | [![位图定位](docs/screenshots/proto-zoom.webp)](docs/screenshots/proto-zoom.webp) |

## 选区和分析结果

[查看新版位图选区](docs/gallery.md#新版位图选区)　·　[查看误码率分析](docs/gallery.md#85-同步码误码率)

- 位图选区使用半透明蓝底和蓝白边线。单点用十字定位，中心保留原始颜色。框选时状态栏显示选区大小。二进制按实际字形计算点击和框选位置，跳过字节间空格。
- 查找与分析区会显示运行、取消和失败状态。更改分析条件后需要重新运行。PRBS 未锁定、对齐有多个解或参考数据不足时，结果区会说明原因。
- 原有参考文件分析的分段误码率曲线按 RX 位偏移定位。只对完整帧统计错帧，末尾不满一帧的位仍计入 BER。参考文件提前结束时会列出未比较的 RX 位数。

## 界面预览 / Screenshots

| [1 px/bit 框选](docs/screenshots/selection-tint-1px.webp) | [单点定位](docs/screenshots/selection-point.webp) |
| --- | --- |
| [![低倍率框选](docs/screenshots/selection-tint-1px.webp)](docs/screenshots/selection-tint-1px.webp) | [![单点定位](docs/screenshots/selection-point.webp)](docs/screenshots/selection-point.webp) |

| [HEX + 文本](docs/screenshots/hex.webp) | [并排对照](docs/screenshots/compare.webp) |
| --- | --- |
| [![HEX 和 ASCII](docs/screenshots/hex.webp)](docs/screenshots/hex.webp) | [![双文件联动](docs/screenshots/compare.webp)](docs/screenshots/compare.webp) |
| [PRBS 误码率](docs/screenshots/ber-prbs.webp) | [列统计](docs/screenshots/stats.webp) |
| [![PRBS 结果](docs/screenshots/ber-prbs.webp)](docs/screenshots/ber-prbs.webp) | [![信息熵曲线](docs/screenshots/stats.webp)](docs/screenshots/stats.webp) |

**[打开完整图册](docs/gallery.md)**　·　[右键菜单](docs/gallery.md#右键菜单)　·　[工作区与数据视图](docs/gallery.md#工作区与数据视图)　·　[位图与偏移](docs/gallery.md#位图与偏移)　·　[查找与分析](docs/gallery.md#查找与分析)　·　[字段与数据处理](docs/gallery.md#字段与数据处理)　·　[顶部菜单](docs/gallery.md#顶部菜单)　·　[文件、配置与帮助](docs/gallery.md#文件配置与帮助)

位图平移时只解码并上传新露出的区域。按住 Ctrl（macOS 用 Command）滚轮缩放时，尽量保持指针下的数据位置不变。Shift + 滚轮横向移动，Alt + 拖动框选多行。

## 快速上手 / First capture

1. 「帮助 → 打开遥测示例」载入 128 位帧和 7 个字段。在底部点「温度」，点击曲线可跳转到对应帧。
2. 拖入普通文件，按 Ctrl+1 切换到比特位图。直接输入每行位数，选择 1 至 24 px/bit 的缩放档位。双击某一位设为行首。Ctrl+G 可选择十六进制字节.位、十进制字节.位或十进制位。macOS 用 Command 替代 Ctrl。
3. Ctrl+F 查找，F4 从选区定义字段，F2 编辑，Ctrl+Z 撤销，Ctrl+Shift+S 另存数据。原始文件不会被覆盖。F6 开关分析区，F1 打开[可搜索的指南](assets/guide.txt)。
4. 「设置 → 偏好设置」可以控制启动恢复、最近记录和按文件记忆。Windows 使用 `%LOCALAPPDATA%\BitRaster\settings.v1`。macOS 和 Linux 使用 `$XDG_CONFIG_HOME/bitraster/settings.v1`，默认在 `~/.config/bitraster/`。首次运行会从旧版 view.json 导入显示模式、行宽、位序、反相与最接近的缩放档位。工程文件引用原始数据，请一同保留。

## 右键菜单

右键点选区内会保留选区，点外面则选中指针下的一位或一个字节。点击位置决定复制的偏移和书签位置。按 Esc 收起菜单。[查看 9 张操作截图](docs/gallery.md#右键菜单)

| 右键位置 | 常用操作 |
| --- | --- |
| 位图、二进制、HEX、文本 | 复制位串、HEX 或偏移，设为行首，用选区查找、测量、提取、定义字段或编辑 |
| 左侧偏移栏 | 选中整行，复制行偏移，将点击的行设为差分基准 |
| 已打开的文件 | 并排对照、复制完整路径、另存数据、保存工程、跟踪追加、关闭 |
| 分析结果 | 跳到匹配处或首个差错位，复制整行，添加书签，导出 CSV。帧长候选可直接应用 |
| 字段和书签 | 复制首行读数、查看曲线、编辑字段，跳到书签、修改备注 |
| 文本输入框 | 剪切、复制、粘贴、全选 |

复制 HEX 要求每行包含完整字节。使用 Alt 框选时，每一行单独输出。HEX 与文本并排显示时，两侧同步高亮，向前或向后拖选都会包含末尾字节。

## 保存与恢复

| 需要保留的内容 | 操作 |
| --- | --- |
| 重启后继续上次文件 | 「设置 → 偏好设置」开启记录最近文件和启动恢复 |
| 每个文件独立的定位、字段和书签 | 开启「按文件记忆视图、定位、字段和书签」 |
| 统一的新文件行宽和显示模式 | 「设置 → 固定当前显示参数」，或选择「新文件沿用上次显示」 |
| 跨机器使用 | 导出 `.brview` 预设或 `.brfields` 字段模板。工程 `.brproj` 需要保留相应的数据文件 |
| 已编辑的原始位串 | 使用「数据另存为」写入新文件。工程不会替你保存编辑后的字节 |

## 验证分析结果 / Reproducible examples

使用[合成示例](samples)，从第 0 位开始，每帧 128 位，高位在前，关闭反相。

| 数据 | 操作 | 预期 |
| --- | --- | --- |
| sample-errors.bin | HEX 查找 D3A57C96，允许 1 位错误 | 255 处，最常见间距 128 位 |
| sample-errors.bin | 用 sample-128bit.bin 作参考，不搜索偏移 | 34 / 32,768 位 |
| sample-errors.bin | 只检查帧首同步码 D3A57C96 | 33 / 8,192 位 |
| payload.bin + payload.toml | PRBS15 仅载荷连续 | 65 / 237,568 位，5 / 256 帧 |
| prbs15.bin | PRBS 自动识别 | 99 / 65,536 位，13 / 512 帧 |

Only synchronized, known bits support a meaningful BER. A sync-word measurement covers just those positions. Check for insertions, deletions and phase shifts before comparing entire files. A candidate frame length or PRBS fit needs independent validation.

## Build and test

Use stable Rust (edition 2021). From the repository root run `cargo test --locked --release --tests` and `cargo run --locked --release`. The Windows backend uses wgpu and the other desktops use OpenGL. Window chrome and display scaling follow the OS. The viewer caches the visible data, draws the bitmap as a texture, and runs analysis in worker threads. Display order and inversion do not modify the input.

[Desktop CI](.github/workflows/desktop.yml) builds and installs the packages on disposable runners. It opens the included project, checks both bitmap and hexadecimal rendering, then checks removal and preference retention. Linux tests use the target userspace in a container with Xvfb. Additional Windows and macOS jobs reuse the actual installers. Runner labels are test targets, not a guarantee for every GPU or desktop. The packaging scripts install and remove software and are intended for disposable CI environments.

### Performance checks

Run `cargo test --release --locked --bin bitraster measure_viewport -- --ignored --nocapture` to replay wheel and pointer input at 1920 × 1080 against synthetic data. The benchmark reports CPU frame preparation time (including layout, decoding and tessellation) and bitmap bytes submitted per frame. GPU execution, display latency and vertical sync are excluded.

## 版本规则 / Versioning

修复问题、优化性能和调整交互细节只递增补丁号，例如 0.3.3 → 0.3.4。新增功能时再递增中间的次版本号。可直接安装对应平台的新版本，无需逐个安装历史补丁。

## License

Code is licensed under [MIT](LICENSE). DM Sans Regular and Bold are bundled for Latin text. The bundled BitRasterSC font is a renamed subset of Noto Sans CJK SC under the [SIL Open Font License](assets/OFL.txt). To refresh the UI subset, install fontTools and the Noto Sans CJK Regular collection and run `python3 scripts/subset_font.py` before rebuilding.
