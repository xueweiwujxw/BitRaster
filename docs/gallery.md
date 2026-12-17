# BitRaster 0.4.0 界面图册

[返回首页](../README.md)　·　[安装包](https://github.com/xueweiwujxw/BitRaster/releases/tag/v0.4.0)　·　[示例数据](../samples)　·　[使用指南](../assets/guide.txt)

[协议模板与自定义误码率](#协议模板与自定义误码率)　·　[新版位图选区](#新版位图选区)　·　[选区与误码率反馈](#选区与误码率反馈)　·　[右键菜单](#右键菜单)　·　[工作区与数据视图](#工作区与数据视图)　·　[位图与偏移](#位图与偏移)　·　[查找与分析](#查找与分析)　·　[字段与数据处理](#字段与数据处理)　·　[顶部菜单](#顶部菜单)　·　[文件、配置与帮助](#文件配置与帮助)

共 113 张。第 1 至 71 张采自 0.3.0，第 72 至 80 张展示 0.3.2 的右键菜单，第 81 至 91 张采自 0.3.3，第 92 至 97 张采自 0.3.4，第 98 至 113 张采自 0.4.0。点击图片查看原尺寸。使用合成数据，在 Linux 下通过应用的 egui 绘制代码和 OpenGL 离屏渲染截取。常规窗口为 1440 × 944，小窗口为 840 × 622。截图不含系统标题栏。Windows 使用 wgpu，字体栅格化、文件位置和系统缩放可能有差异。macOS 的常用快捷键使用 Command。

## 工作区与数据视图

### 01 字段与曲线

打开遥测工程后选择「温度」。右侧曲线显示从可见首帧开始的 256 帧，点击曲线可定位。

[![字段与曲线](../assets/desktop.png)](../assets/desktop.png)

### 02 首次启动

拖入数据，或点击「打开遥测示例」试用。

[![首次启动](screenshots/home.webp)](screenshots/home.webp)

### 03 最近打开

在欢迎页重新打开最近使用的文件。

[![最近打开](screenshots/recent.webp)](screenshots/recent.webp)

### 04 HEX + 文本

普通数据文件的初始视图。左侧是偏移，中间按四字节分色，右侧显示 ASCII。

[![HEX + 文本](screenshots/hex.webp)](screenshots/hex.webp)

### 05 十六进制

每行显示 32 字节，列标按十六进制编号。

[![十六进制](screenshots/hexonly.webp)](screenshots/hexonly.webp)

### 06 二进制

按字节分组显示 0 和 1，本例每行 96 位。

[![二进制](screenshots/bits.webp)](screenshots/bits.webp)

### 07 文本

检查可打印字符，不可打印字节用点代替。

[![文本](screenshots/text.webp)](screenshots/text.webp)

### 08 比特位图

每行 128 位，每位 8 像素，网格按字节分隔。

[![比特位图](screenshots/bitmap.webp)](screenshots/bitmap.webp)

### 09 LP32 帧定位

打开带小端 32 位长度前缀的示例，输入帧号可跳到对应载荷。

[![LP32 帧定位](screenshots/lp32.webp)](screenshots/lp32.webp)

### 10 并排对照

右侧只读窗口跟随左侧滚动和缩放。

[![并排对照](screenshots/compare.webp)](screenshots/compare.webp)

### 11 收起文件列表

在「窗口」菜单隐藏文件列表，为长帧留出更多宽度。

[![收起文件列表](screenshots/nolist.webp)](screenshots/nolist.webp)

### 12 跟踪追加数据

在「文件」菜单打开跟踪，底部显示跟踪状态。

[![跟踪追加数据](screenshots/follow.webp)](screenshots/follow.webp)

### 13 小窗口

840 × 622 下折叠视图标签，参数分行排列。拖动分隔线可调整分析区高度。

[![小窗口](screenshots/fields-small.webp)](screenshots/fields-small.webp)

[返回目录](#bitraster-030-界面图册)

## 位图与偏移

### 14 十进制位定位

使用从 0 开始的绝对位偏移。

[![十进制位定位](screenshots/offset.webp)](screenshots/offset.webp)

### 15 偏移单位

可选十六进制字节.位、十进制字节.位或十进制位。

[![偏移单位](screenshots/unit.webp)](screenshots/unit.webp)

### 16 位图缩放

展开 px/bit 列表，选择 1 到 24 的九个缩放档位。

[![位图缩放](screenshots/zoom.webp)](screenshots/zoom.webp)

### 17 位图图层

切换原始位图、三种差分和字段着色。

[![位图图层](screenshots/layers.webp)](screenshots/layers.webp)

### 18 位图操作

将光标设为行首，或复制已选位串。

[![位图操作](screenshots/more.webp)](screenshots/more.webp)

### 19 前帧差分

突出相邻两帧之间发生变化的位置。

[![前帧差分](screenshots/previous.webp)](screenshots/previous.webp)

### 20 参考差分

与已知发送文件逐位比较，查看差错的位置。

[![参考差分](screenshots/reference.webp)](screenshots/reference.webp)

### 21 基准帧差分

把所选基准帧与后续帧比较。

[![基准帧差分](screenshots/baseline.webp)](screenshots/baseline.webp)

### 22 薄荷绿

在偏好设置中更改原始位图配色。

[![薄荷绿](screenshots/mint.webp)](screenshots/mint.webp)

### 23 琥珀

使用深色底和琥珀色数据点。

[![琥珀](screenshots/amber.webp)](screenshots/amber.webp)

### 24 白底黑点

在浅色背景上识别置位位置。

[![白底黑点](screenshots/paper.webp)](screenshots/paper.webp)

### 25 深色分析区

单独切换底部分析区的配色，位图配色保持不变。

[![深色分析区](screenshots/dark.webp)](screenshots/dark.webp)

[返回目录](#bitraster-030-界面图册)

## 查找与分析

### 26 查找面板

按 Ctrl+F 打开。HEX 和位串支持问号通配。

[![查找面板](screenshots/find.webp)](screenshots/find.webp)

### 27 分析模式列表

展开选择器可以看到 11 种模式。

[![分析模式列表](screenshots/analysis-menu.webp)](screenshots/analysis-menu.webp)

### 28 查找全部

对 sample-errors.bin 搜索 D3A57C96，允许一位错误，命中 255 次。

[![查找全部](screenshots/analysis-0.webp)](screenshots/analysis-0.webp)

### 29 帧长候选

在 32 至 512 位范围内搜索重复结构，结合间距与同步字判断候选。

[![帧长候选](screenshots/analysis-1.webp)](screenshots/analysis-1.webp)

### 30 同步码误码率

示例同步码范围内有 33 个错误位，共检查 8,192 位。未知载荷不计入分母。

[![同步码误码率](screenshots/analysis-2.webp)](screenshots/analysis-2.webp)

### 31 参考文件误码率

以 sample-128bit.bin 为参考，从 0 开始比较，32,768 位中有 34 个错误位。

[![参考文件误码率](screenshots/analysis-3.webp)](screenshots/analysis-3.webp)

### 32 PRBS 误码率

自动识别 PRBS15，65,536 位中有 99 个错误位。图中显示分段误码率。

[![PRBS 误码率](screenshots/analysis-4.webp)](screenshots/analysis-4.webp)

### 33 位滑移与重同步

在 telemetry-slip.bin 中查找同步位置前后移动的帧。

[![位滑移与重同步](screenshots/analysis-5.webp)](screenshots/analysis-5.webp)

### 34 推测帧结构

对照样本检查推测的固定字段、计数器和高熵区域。

[![推测帧结构](screenshots/analysis-6.webp)](screenshots/analysis-6.webp)

### 35 检查计数器

选择帧计数字段，定位跳变和重复值。

[![检查计数器](screenshots/analysis-7.webp)](screenshots/analysis-7.webp)

### 36 全帧列统计

按列汇总 512 帧，查看固定区域和高熵载荷的分界。

[![全帧列统计](screenshots/analysis-8.webp)](screenshots/analysis-8.webp)

### 37 测量选区

统计选区内 0 和 1 的数量、相邻位翻转次数和二元熵。

[![测量选区](screenshots/analysis-9.webp)](screenshots/analysis-9.webp)

### 38 精确帧长

检查候选帧长与稳定列，确认后点击「应用帧长」。

[![精确帧长](screenshots/analysis-10.webp)](screenshots/analysis-10.webp)

[返回目录](#bitraster-030-界面图册)

## 字段与数据处理

### 39 从选区定义字段

选择一段位串后按 F4，起点和位宽自动填入。

[![从选区定义字段](screenshots/new-field.webp)](screenshots/new-field.webp)

### 40 编辑字段

双击温度字段，检查类型、位序、倍率和单位。

[![编辑字段](screenshots/editor.webp)](screenshots/editor.webp)

### 41 列统计 · 信息熵

在列统计页切换三项指标，点击曲线定位到对应列。

[![列统计 · 信息熵](screenshots/stats.webp)](screenshots/stats.webp)

### 42 列统计 · 1 的比例

对比不同列中 1 出现的频率。

[![列统计 · 1 的比例](screenshots/ones.webp)](screenshots/ones.webp)

### 43 列统计 · 翻转率

观察同一列在相邻帧之间的变化频率。

[![列统计 · 翻转率](screenshots/flip.webp)](screenshots/flip.webp)

### 44 覆盖

从选区起点覆盖指定数据，下面显示当前字节。

[![覆盖](screenshots/edit.webp)](screenshots/edit.webp)

### 45 插入

在起点插入 HEX 字节或以 0b 开头的位串。

[![插入](screenshots/insert.webp)](screenshots/insert.webp)

### 46 删除

指定要移除的位数。编辑可撤销，另存时写入新文件。

[![删除](screenshots/delete.webp)](screenshots/delete.webp)

### 47 变换与预览

将字节内位反转与异或掩码串联，检查预览再应用。

[![变换与预览](screenshots/transform.webp)](screenshots/transform.webp)

### 48 变换操作列表

选择字节交换、移位、交织、编解码或加扰等操作。

[![变换操作列表](screenshots/transform-menu.webp)](screenshots/transform-menu.webp)

### 49 按行提取与文件拆分

按起点、位宽、步进和行数打包输出。下方可按字节拆分磁盘文件。

[![按行提取与文件拆分](screenshots/extract.webp)](screenshots/extract.webp)

### 50 书签与注释

点击书签回到已记录的位偏移。

[![书签与注释](screenshots/marks.webp)](screenshots/marks.webp)

[返回目录](#bitraster-030-界面图册)

## 顶部菜单

### 51 文件

打开、继续上次文件、另存、提取、保存工程和跟踪。

[![文件](screenshots/menu-0.webp)](screenshots/menu-0.webp)

### 52 编辑

编辑、撤销、重做、复制和查找。

[![编辑](screenshots/menu-1.webp)](screenshots/menu-1.webp)

### 53 查看

定位、基准帧、参考文件、位图导出和显示选项。

[![查看](screenshots/menu-2.webp)](screenshots/menu-2.webp)

### 54 分析

通过菜单直接进入各项分析。

[![分析](screenshots/menu-3.webp)](screenshots/menu-3.webp)

### 55 字段

查看曲线、定义字段、管理模板、导出 CSV 和打开书签。

[![字段](screenshots/menu-4.webp)](screenshots/menu-4.webp)

### 56 变换

设置变换、批量处理、拼接与拆分。

[![变换](screenshots/menu-5.webp)](screenshots/menu-5.webp)

### 57 窗口

管理文件列表与并排对照。

[![窗口](screenshots/menu-6.webp)](screenshots/menu-6.webp)

### 58 设置

打开偏好设置、固定显示参数、导入导出预设和管理历史。

[![设置](screenshots/menu-7.webp)](screenshots/menu-7.webp)

### 59 帮助

打开使用指南或遥测示例。

[![帮助](screenshots/menu-8.webp)](screenshots/menu-8.webp)

[返回目录](#bitraster-030-界面图册)

## 文件、配置与帮助

### 60 打开文件

从文件选择器进入示例目录。

[![打开文件](screenshots/open.webp)](screenshots/open.webp)

### 61 另存数据

为编辑后的数据选择新文件名。

[![另存数据](screenshots/save.webp)](screenshots/save.webp)

### 62 保存工程

保存 .brproj 工程，原始数据文件需要一并保留。

[![保存工程](screenshots/project.webp)](screenshots/project.webp)

### 63 导出显示预设

用 .brview 在不同文件间复用显示参数。

[![导出显示预设](screenshots/preset.webp)](screenshots/preset.webp)

### 64 拼接文件

按左侧文件顺序合并原始数据，并选择输出位置。

[![拼接文件](screenshots/join.webp)](screenshots/join.webp)

### 65 导出字段 CSV

导出每一帧的字段读数。

[![导出字段 CSV](screenshots/export.webp)](screenshots/export.webp)

### 66 偏好设置

管理最近文件、启动恢复、按文件记忆、分析参数、窗口尺寸与配色。

[![偏好设置](screenshots/prefs.webp)](screenshots/prefs.webp)

### 67 使用指南

按 F1 查看应用内说明。

[![使用指南](screenshots/help.webp)](screenshots/help.webp)

### 68 搜索指南

搜索「误码率」，快速找到对齐要求和示例数值。

[![搜索指南](screenshots/help-search.webp)](screenshots/help-search.webp)

### 69 批量变换确认

确认待处理文件数、变换序列和输出规则。

[![批量变换确认](screenshots/batch.webp)](screenshots/batch.webp)

### 70 丢弃修改确认

关闭有未保存修改的文件时先确认。

[![丢弃修改确认](screenshots/discard.webp)](screenshots/discard.webp)

### 71 恢复设置确认

恢复初始配置前可以取消。

[![恢复设置确认](screenshots/reset.webp)](screenshots/reset.webp)

[返回目录](#bitraster-030-界面图册)

## 右键菜单

### 72 位图选区

在橙色框内右键，原来的 16 位 × 10 行选区会保留。可以复制、测量、提取或定义字段。按 Esc 收起菜单。

[![位图选区](screenshots/context-bitmap.webp)](screenshots/context-bitmap.webp)

### 73 HEX 与文本

右键选中一个字节时，两侧同步高亮。复制 HEX 按当前位序读取，每个字节输出两位十六进制数。

[![HEX 与文本](screenshots/context-hex.webp)](screenshots/context-hex.webp)

### 74 左侧偏移栏

右键点左侧偏移栏可选整行。用此行作差分基准时，取点击的行。

[![左侧偏移栏](screenshots/context-gutter.webp)](screenshots/context-gutter.webp)

### 75 文件列表

右键点另一个已打开的文件，选择与当前文件并排对照。复制路径或关闭未修改的后台文件会保留当前视图。

[![文件列表](screenshots/context-files.webp)](screenshots/context-files.webp)

### 76 查找与分析结果

右键一条匹配记录就能复制以制表符分隔的整行，也能跳到匹配位置或保存起点书签。

[![查找与分析结果](screenshots/context-result.webp)](screenshots/context-result.webp)

### 77 字段与曲线

直接操作右键点到的字段。可复制首行读数、复制定义、查看曲线或编辑字段。

[![字段与曲线](screenshots/context-field.webp)](screenshots/context-field.webp)

### 78 书签与备注

右键点书签可修改备注、复制位偏移或移除。修改备注时位置保持不变。

[![书签与备注](screenshots/context-mark.webp)](screenshots/context-mark.webp)

### 79 文本输入框

偏移、查找、字段和备注等输入框支持剪切、复制、粘贴和全选。右键点在所选文字内会保留选择。

[![文本输入框](screenshots/context-text.webp)](screenshots/context-text.webp)

### 80 小窗口

在靠近右下角的位置打开菜单。窗口宽度为 840 像素，菜单仍在窗口内。

[![小窗口](screenshots/context-small.webp)](screenshots/context-small.webp)

## 选区与误码率反馈

### 81 位图框选，1 px/bit

蓝线只画在选区外侧。上方和左侧标尺同步标出范围。

[![位图框选，1 px/bit](screenshots/selection-1px.webp)](screenshots/selection-1px.webp)

### 82 位图框选，2 px/bit

多行选区保留位图原色，行与行之间没有选区边框。

[![位图框选，2 px/bit](screenshots/selection-2px.webp)](screenshots/selection-2px.webp)

### 83 位图框选，3 px/bit

放大后同一组选中位仍然清晰可见。

[![位图框选，3 px/bit](screenshots/selection-3px.webp)](screenshots/selection-3px.webp)

### 84 二进制框选

选中第 64 至 87 位（从 0 开始计数）。每组八位之间的空格不计入选区。

[![二进制框选](screenshots/binary-selection.webp)](screenshots/binary-selection.webp)

### 85 同步码误码率

以 128 位为一帧，只比较每帧开头的 D3A57C96。结果为 33 / 8192，表格只列出两个异常码字。

[![同步码误码率](screenshots/ber-sync.webp)](screenshots/ber-sync.webp)

### 86 参考文件误码率

参考数据已对齐，34 / 32768 位不同。点击分段图的峰值可定位到段内首个误码。

[![参考文件误码率](screenshots/ber-reference.webp)](screenshots/ber-reference.webp)

### 87 PRBS 锁定

样本锁定为 PRBS15，比较 65536 位，发现 99 个误码，分布在 13 个帧中。

[![PRBS 锁定](screenshots/ber-prbs.webp)](screenshots/ber-prbs.webp)

### 88 PRBS 未锁定

对普通遥测数据运行 PRBS 分析，错误原因留在结果区，无法导出上次的结果。

[![PRBS 未锁定](screenshots/ber-unlocked.webp)](screenshots/ber-unlocked.webp)

### 89 比较范围越界

请求比较 40000 位，参考文件只有 32768 位。界面给出可比较的位数。

[![比较范围越界](screenshots/ber-range.webp)](screenshots/ber-range.webp)

### 90 参考文件提前结束

只有两侧共有的 32768 位参与比较。已比较部分没有误码，接收文件还有 32768 位未验证。

[![参考文件提前结束](screenshots/ber-incomplete.webp)](screenshots/ber-incomplete.webp)

### 91 同步码零误码

完整比较 512 个同步码，没有异常码字时显示明确结论。

[![同步码零误码](screenshots/ber-clean.webp)](screenshots/ber-clean.webp)

## 新版位图选区

### 92 1 px/bit 框选

深蓝与浅蓝分别保留黑、白位的明暗关系，选区范围在密集图案中仍然可见。

[![1 px/bit 框选](screenshots/selection-tint-1px.webp)](screenshots/selection-tint-1px.webp)

### 93 2 px/bit 框选

跨行框选只在外侧画蓝白边线。状态栏显示选区宽度和行数。

[![2 px/bit 框选](screenshots/selection-tint-2px.webp)](screenshots/selection-tint-2px.webp)

### 94 3 px/bit 网格

保留网格与数据之间的明暗差异。

[![3 px/bit 网格](screenshots/selection-grid-3px.webp)](screenshots/selection-grid-3px.webp)

### 95 单点定位

十字指向选中的 1 像素，中心保留原始位值。

[![单点定位](screenshots/selection-point.webp)](screenshots/selection-point.webp)

### 96 单行选区

宽度或高度不超过两个逻辑像素的细长矩形保留原色。

[![单行选区](screenshots/selection-line.webp)](screenshots/selection-line.webp)

### 97 跨行连续选择

首尾两行按实际起止位着色，中间完整行没有重复边框。

[![跨行连续选择](screenshots/selection-wrap.webp)](screenshots/selection-wrap.webp)

## 协议模板与自定义误码率

通过「帮助 → 打开协议与误码示例」复现。具体计算方式请参阅[协议与比较说明](protocol.md)。

### 98 协议模板

检查帧宽、同步字、计数器和 CRC32 的覆盖范围。载荷跨越 928 位，可直接参与比较。

[![协议模板](screenshots/proto-edit-layout.webp)](screenshots/proto-edit-layout.webp)

### 99 PRBS 参数

只勾选载荷。发送端的序列在帧头和 CRC 期间暂停，接收端应选择「仅有效字段连续」。

[![PRBS 参数](screenshots/proto-edit-ber.webp)](screenshots/proto-edit-ber.webp)

### 100 小窗口

840 × 622 窗口下检查参数、判定阈值和底部按钮。更矮的窗口可滚动中间设置区。

[![小窗口](screenshots/proto-edit-ber-small.webp)](screenshots/proto-edit-ber-small.webp)

### 101 TX 文件

两路文件可以分别设置采样起点、步进、字节内位序和反相。TX 只存载荷时勾选对应选项。

[![TX 文件](screenshots/proto-edit-tx.webp)](screenshots/proto-edit-tx.webp)

### 102 循环码型

示例中的 ? 跳过一个十六进制数字对应的四位，掩码中的 0 排除相应位。两者都会占用序列位置。

[![循环码型](screenshots/proto-edit-pattern.webp)](screenshots/proto-edit-pattern.webp)

### 103 首个 CRC 异常

第 3 帧起点为 2048，第一处错误在 2132。校验值和实际值都显示在字段表上方。

[![首个 CRC 异常](screenshots/proto-decode.webp)](screenshots/proto-decode.webp)

### 104 按窗口统计

每个窗口含 928 个有效位。第 3 段出现 1 个错误。点击该段会跳到首个错误位。

[![按窗口统计](screenshots/proto-seg.webp)](screenshots/proto-seg.webp)

### 105 按帧内列统计

切换到逐列页会跳到第一个有错误的列。本例第 84 列发生 1 次错误，分母是 256 帧。

[![按帧内列统计](screenshots/proto-cols.webp)](screenshots/proto-cols.webp)

### 106 突发错误

共 5 次。长度为 1 的有 2 次，长度为 2、3 和 58 的各 1 次。

[![突发错误](screenshots/proto-burst.webp)](screenshots/proto-burst.webp)

### 107 锁定与失锁

位 49,216 开始的窗口有 58 / 928 个错误，达到 6.25%。下一窗口回到 0，记录恢复。

[![锁定与失锁](screenshots/proto-state.webp)](screenshots/proto-state.webp)

### 108 原始坐标

第一处为 RX 位 2132，对应十六进制字节偏移 0x10A，字节内索引 4。

[![原始坐标](screenshots/proto-err.webp)](screenshots/proto-err.webp)

### 109 位图定位

8 px/bit 放大后可以检查连续 58 个误码。两种红色区分 0 和 1，关闭标记可看原始位图。

[![位图定位](screenshots/proto-zoom.webp)](screenshots/proto-zoom.webp)

### 110 对照 · 整帧连续

保持接收数据不变，只改序列推进策略。误码率达到 49.84%，结果区提示末窗失锁。

[![对照 · 整帧连续](screenshots/proto-wrong.webp)](screenshots/proto-wrong.webp)

### 111 对照 · 每帧复位

第一帧仍对齐，后面 255 帧均有错误。此时应该核对发送端是否真的会按帧复位。

[![对照 · 每帧复位](screenshots/proto-reset.webp)](screenshots/proto-reset.webp)

### 112 参考文件提前结束

这里特意只用接收文件的前 32 帧做 TX，演示覆盖率。重叠部分 29,696 位完全相同，另有 207,872 位没有参考，不能推断全文件无错误。

[![参考文件提前结束](screenshots/proto-tx.webp)](screenshots/proto-tx.webp)

### 113 非法 PRBS 种子

输入 0 后检查提示。未通过配置校验时保留草稿，用户可以直接修改。

[![非法 PRBS 种子](screenshots/proto-edit-fail.webp)](screenshots/proto-edit-fail.webp)
