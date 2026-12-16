use crate::app::settings;
use crate::win::*;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

pub const OPEN: u16 = 2000;
pub const CLOSE: u16 = 2001;
pub const CLOSE_ALL: u16 = 2002;
pub const EXIT: u16 = 2003;
pub const COPY: u16 = 2004;
pub const FIND: u16 = 2005;
pub const PERIOD: u16 = 2006;
pub const SET_START: u16 = 2007;
pub const INVERT: u16 = 2008;
pub const REVERSE: u16 = 2009;
pub const RULER: u16 = 2010;
pub const ZOOM_IN: u16 = 2011;
pub const ZOOM_OUT: u16 = 2012;
pub const ZOOM_RESET: u16 = 2013;
pub const GROUP: u16 = 2014;
pub const ABOUT: u16 = 2015;
pub const FRAMES: u16 = 2016;
pub const SCAN: u16 = 2100;
pub const SYNC: u16 = 2101;
pub const COMPARE: u16 = 2102;
pub const EXTRACT: u16 = 2103;
pub const CHANGE: u16 = 2104;
pub const UNDO: u16 = 2105;
pub const REDO: u16 = 2106;
pub const SAVE: u16 = 2107;
pub const REOPEN: u16 = 2108;
pub const EXPORT_CSV: u16 = 2109;
pub const LAB: u16 = 2200;
pub const FULL: u16 = 2201;
pub const MEASURE: u16 = 2202;
pub const BASE: u16 = 2203;
pub const NEWFIELD: u16 = 2204;
pub const EDITFIELD: u16 = 2205;
pub const DELFIELD: u16 = 2206;
pub const LOADFIELDS: u16 = 2207;
pub const SAVEFIELDS: u16 = 2208;
pub const FIELDTABLE: u16 = 2209;
pub const DISCOVER: u16 = 2210;
pub const STRUCTURE: u16 = 2211;
pub const CHECKSEQ: u16 = 2212;
pub const RESYNC: u16 = 2213;
pub const RECOVER: u16 = 2214;
pub const PRBS: u16 = 2215;
pub const QUALITY: u16 = 2216;
pub const CHAIN: u16 = 2217;
pub const APPLYCHAIN: u16 = 2218;
pub const BATCH: u16 = 2219;
pub const MERGE: u16 = 2220;
pub const SPLIT: u16 = 2221;
pub const PROJECT: u16 = 2222;
pub const OPENPROJECT: u16 = 2223;
pub const BOOKMARK: u16 = 2224;
pub const FOLLOW: u16 = 2225;
pub const PEER: u16 = 2226;
pub const DARK: u16 = 2227;
pub const THEME: u16 = 2228;
pub const EXPORTLAB: u16 = 2229;
pub const FILENAV: u16 = 2230;
pub const LAYER: u16 = 2260;
pub const RECIPE: u16 = 2300;
pub const VIEW_FIRST: u16 = 2020;
pub const RECENT_FIRST: u16 = 2040;
pub const RECENT_COUNT: usize = 10;
pub const VIEW_LABELS: [&str; 5] = [
    "比特位图",
    "等长帧比特字符",
    "等长帧十六进制",
    "字符方式",
    "十六进制字符对应",
];

const POPUP: u32 = 0x10;
const SEPARATOR: u32 = 0x800;
const DISABLED: u32 = 0x03;
const CHECKED: u32 = 0x08;
const BY_POSITION: u32 = 0x400;

pub struct Menus {
    pub bar: Handle,
    recent: Handle,
    _labels: Labels,
    recent_labels: Labels,
}

struct Pending(Handle);

impl Pending {
    fn release(mut self) -> Handle {
        std::mem::replace(&mut self.0, null_mut())
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DestroyMenu(self.0) };
        }
    }
}

impl Menus {
    pub unsafe fn attach(window: Hwnd) -> io::Result<Self> {
        let bar = Pending(CreateMenu());
        if bar.0.is_null() {
            return Err(io::Error::last_os_error());
        }

        let mut labels = Labels::default();
        let file = labels.popup(bar.0, true, "文件(&F)")?;
        labels.items(
            file,
            &[
                (OPEN, "打开…\tCtrl+O"),
                (settings::CONTINUE, "继续上次文件\tCtrl+Shift+O"),
                (SAVE, "另存为原始数据…\tCtrl+Shift+S"),
                (EXTRACT, "提取数据…\tCtrl+E"),
                (0, ""),
                (OPENPROJECT, "打开分析工程…"),
                (PROJECT, "保存分析工程…"),
                (FOLLOW, "跟踪文件追加"),
                (0, ""),
                (CLOSE, "关闭"),
                (CLOSE_ALL, "全部关闭"),
                (0, ""),
            ],
        )?;
        let recent = labels.popup(file, false, "最近打开文件")?;
        labels.items(file, &[(0, ""), (EXIT, "退出")])?;

        let edit = labels.popup(bar.0, true, "编辑(&E)")?;
        labels.items(
            edit,
            &[
                (CHANGE, "编辑位串 / HEX…\tF2"),
                (UNDO, "撤销数据修改\tCtrl+Z"),
                (REDO, "重做数据修改\tCtrl+Y"),
                (0, ""),
                (COPY, "复制\tCtrl+C"),
                (0, ""),
                (FIND, "同步字查找…\tCtrl+F"),
                (PERIOD, "帧长查找…"),
            ],
        )?;

        let view = labels.popup(bar.0, true, "查看(&V)")?;
        labels.items(view, &[(SET_START, "设为起点\tCtrl+B")])?;
        let mode = labels.popup(view, false, "显示")?;
        for (index, label) in VIEW_LABELS.iter().enumerate() {
            labels.append(
                mode,
                false,
                0,
                usize::from(VIEW_FIRST) + index,
                &format!("{label}\tCtrl+{}", index + 1),
            )?;
        }
        labels.items(
            view,
            &[
                (FRAMES, "按帧号定位…"),
                (INVERT, "取反"),
                (REVERSE, "倒序"),
                (0, ""),
                (RULER, "标尺"),
                (LAB, "码流分析区\tF6"),
                (DARK, "深色分析区"),
                (THEME, "位图配色…"),
                (ZOOM_IN, "放大"),
                (ZOOM_OUT, "缩小"),
                (ZOOM_RESET, "恢复"),
            ],
        )?;

        let analysis = labels.popup(bar.0, true, "分析(&A)")?;
        labels.items(
            analysis,
            &[
                (SCAN, "查找全部与帧同步…\tCtrl+Shift+F"),
                (SYNC, "同步码误码率…"),
                (COMPARE, "参考文件误码率…"),
                (0, ""),
                (REOPEN, "显示分析结果"),
                (EXPORT_CSV, "导出结果 CSV…"),
            ],
        )?;
        labels.items(
            analysis,
            &[
                (0, ""),
                (FULL, "全部帧列统计"),
                (MEASURE, "测量选区…\tCtrl+M"),
                (BASE, "当前帧设为基准"),
                (0, ""),
                (DISCOVER, "同步字与帧长候选…"),
                (STRUCTURE, "推测字段布局"),
                (CHECKSEQ, "检查当前计数器"),
                (RESYNC, "检测位滑移与重同步…"),
                (RECOVER, "导出匹配帧…"),
                (0, ""),
                (PRBS, "PRBS 锁定与误码分布…"),
                (QUALITY, "参考对齐与误码分布…"),
                (EXPORTLAB, "导出当前分析页 CSV…"),
            ],
        )?;
        let fields = labels.popup(bar.0, true, "字段(&D)")?;
        labels.items(
            fields,
            &[
                (NEWFIELD, "从选区定义字段…\tF4"),
                (EDITFIELD, "修改选中字段…"),
                (DELFIELD, "移除选中字段"),
                (0, ""),
                (LOADFIELDS, "导入字段模板…"),
                (SAVEFIELDS, "保存字段模板…"),
                (FIELDTABLE, "导出每帧字段 CSV…"),
                (0, ""),
                (BOOKMARK, "添加书签与注释…\tCtrl+D"),
                (FILENAV, "查看书签"),
            ],
        )?;
        let trans = labels.popup(bar.0, true, "变换(&T)")?;
        labels.items(
            trans,
            &[
                (CHAIN, "设置变换与预览…"),
                (APPLYCHAIN, "应用已预览变换"),
                (0, ""),
            ],
        )?;
        for (i, (name, _)) in bitraster::transform::CHOICES.iter().enumerate() {
            if i == 0 || i == 12 {
                let group = labels.popup(
                    trans,
                    false,
                    if i == 0 {
                        "位运算与字节序"
                    } else {
                        "交织与编解码"
                    },
                )?;
                for (j, (label, _)) in bitraster::transform::CHOICES
                    .iter()
                    .enumerate()
                    .skip(i)
                    .take(if i == 0 { 12 } else { 20 })
                {
                    labels.append(group, false, 0, RECIPE as usize + j, label)?;
                }
            }
            let _ = name;
        }
        labels.items(
            trans,
            &[
                (0, ""),
                (BATCH, "批量处理已打开的文件…"),
                (MERGE, "按列表顺序拼接…"),
                (SPLIT, "按字节拆分…"),
            ],
        )?;
        let window_menu = labels.popup(bar.0, true, "窗口(&W)")?;
        labels.items(window_menu, &[(GROUP, "窗口分组"), (PEER, "并排对照文件…")])?;
        let options = labels.popup(bar.0, true, "设置(&S)")?;
        labels.items(
            options,
            &[
                (settings::PREF, "偏好设置…\tCtrl+,"),
                (settings::PIN, "将当前显示固定为新文件默认值"),
                (settings::FOLLOW, "新文件沿用上次显示"),
                (0, ""),
                (settings::EXPORT, "导出配置预设…"),
                (settings::IMPORT, "应用配置预设…"),
                (0, ""),
                (settings::CLEAR, "清除历史记录…"),
                (settings::RESET, "恢复初始设置…"),
            ],
        )?;
        let help = labels.popup(bar.0, true, "帮助(&H)")?;
        labels.items(
            help,
            &[
                (settings::HELP, "使用指南…\tF1"),
                (settings::SAMPLE, "打开遥测示例"),
                (0, ""),
                (ABOUT, "关于…"),
            ],
        )?;

        let mut recent_labels = Labels::default();
        recent_labels.append(
            recent,
            false,
            DISABLED,
            usize::from(RECENT_FIRST),
            "无最近打开的文件",
        )?;
        if SetMenu(window, bar.0) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            bar: bar.release(),
            recent,
            _labels: labels,
            recent_labels,
        })
    }

    pub unsafe fn enable(&self, command: u16, enabled: bool) {
        EnableMenuItem(self.bar, command.into(), if enabled { 0 } else { DISABLED });
    }

    pub unsafe fn check(&self, command: u16, selected: bool) {
        CheckMenuItem(self.bar, command.into(), if selected { CHECKED } else { 0 });
    }

    pub unsafe fn recent(&mut self, captions: impl IntoIterator<Item = String>) {
        for i in (0..GetMenuItemCount(self.recent)).rev() {
            if RemoveMenu(self.recent, i as u32, BY_POSITION) == 0 {
                return;
            }
        }
        self.recent_labels.0.clear();
        for (index, caption) in captions.into_iter().take(RECENT_COUNT).enumerate() {
            let escaped = caption.replace('&', "&&");
            let _ = self.recent_labels.append(
                self.recent,
                false,
                0,
                usize::from(RECENT_FIRST) + index,
                &escaped,
            );
        }
        if GetMenuItemCount(self.recent) == 0 {
            let _ = self.recent_labels.append(
                self.recent,
                false,
                DISABLED,
                usize::from(RECENT_FIRST),
                "无最近打开的文件",
            );
        }
    }
}

#[derive(Default)]
struct Labels(Vec<Box<Label>>);

struct Label {
    caption: Vec<u16>,
    key_text: Vec<u16>,
    bar: bool,
    mnemonic: Option<u8>,
}

impl Label {
    fn new(text: &str, bar: bool) -> Self {
        let (label, shortcut) = text.split_once('\t').unwrap_or((text, ""));
        let mnemonic = label
            .bytes()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|pair| pair[0] == b'&' && pair[1].is_ascii_alphanumeric())
            .map(|pair| pair[1].to_ascii_uppercase());
        Self {
            caption: wide(label),
            key_text: wide(shortcut),
            bar,
            mnemonic,
        }
    }
}

impl Labels {
    unsafe fn append(
        &mut self,
        menu: Handle,
        bar: bool,
        flags: u32,
        id: usize,
        text: &str,
    ) -> io::Result<()> {
        let caption = wide(text);
        if AppendMenuW(menu, flags, id, caption.as_ptr()) == 0 {
            return Err(io::Error::last_os_error());
        }
        if flags == SEPARATOR {
            return Ok(());
        }
        let data = Box::new(Label::new(text, bar));
        let mut info: MenuItemInfo = zeroed();
        info.size = size_of::<MenuItemInfo>() as u32;
        info.mask = 0x0100 | 0x0020; // MIIM_FTYPE | MIIM_DATA
        info.kind = 0x0100; // MFT_OWNERDRAW
        info.data = data.as_ref() as *const Label as usize;
        let position = (GetMenuItemCount(menu) - 1) as u32;
        if SetMenuItemInfoW(menu, position, 1, &info) == 0 {
            let error = io::Error::last_os_error();
            RemoveMenu(menu, position, BY_POSITION);
            return Err(error);
        }
        self.0.push(data);
        Ok(())
    }

    unsafe fn popup(&mut self, parent: Handle, bar: bool, caption: &str) -> io::Result<Handle> {
        let child = Pending(CreatePopupMenu());
        if child.0.is_null() {
            return Err(io::Error::last_os_error());
        }
        // Appending transfers ownership of the submenu to the parent.
        self.append(parent, bar, POPUP, child.0 as usize, caption)?;
        Ok(child.release())
    }

    unsafe fn items(&mut self, menu: Handle, commands: &[(u16, &str)]) -> io::Result<()> {
        for &(id, text) in commands {
            self.append(
                menu,
                false,
                if id == 0 { SEPARATOR } else { 0 },
                id.into(),
                text,
            )?;
        }
        Ok(())
    }
}

unsafe fn menu_font(dc: Handle) -> (Handle, Handle, i32) {
    let dpi = GetDpiForSystem().max(96) as i32;
    let font = CreateFontW(
        -(14 * dpi + 48) / 96,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(ui_family()).as_ptr(),
    );
    let previous = SelectObject(dc, font);
    (font, previous, dpi)
}

unsafe fn measure_text(dc: Handle, caption: &[u16]) -> i32 {
    let mut rect = Rect::default();
    DrawTextW(dc, caption.as_ptr(), -1, &mut rect, 0x0400 | 0x20);
    rect.right
}

pub unsafe fn measure(window: Hwnd, item: *mut MeasureItem) -> bool {
    let Some(item) = item
        .as_mut()
        .filter(|item| item.kind == 1 && item.data != 0)
    else {
        return false;
    };
    let label = &*(item.data as *const Label);
    let dc = GetDC(window);
    let (font, previous, dpi) = menu_font(dc);
    let label_width = measure_text(dc, &label.caption);
    let shortcut_width = if label.key_text.len() > 1 {
        measure_text(dc, &label.key_text)
    } else {
        0
    };
    item.height = ((if label.bar { 23 } else { 27 }) * dpi / 96) as u32;
    item.width = (label_width
        + shortcut_width
        + (if label.bar {
            17
        } else if shortcut_width != 0 {
            59
        } else {
            44
        }) * dpi
            / 96) as u32;
    SelectObject(dc, previous);
    DeleteObject(font);
    ReleaseDC(window, dc);
    true
}

pub unsafe fn draw(item: *const DrawItem) -> bool {
    let Some(item) = item
        .as_ref()
        .filter(|item| item.kind == 1 && item.data != 0)
    else {
        return false;
    };
    let label = &*(item.data as *const Label);
    let (font, previous, dpi) = menu_font(item.dc);
    let selected = item.state & 1 != 0;
    let disabled = item.state & 6 != 0;
    let background = if selected {
        13
    } else if label.bar {
        30
    } else {
        4
    };
    FillRect(item.dc, &item.rect, GetSysColorBrush(background));
    SetBkMode(item.dc, 1);
    SetTextColor(
        item.dc,
        if !selected && !disabled {
            color(42, 55, 76)
        } else {
            GetSysColor(if disabled {
                17
            } else if selected {
                14
            } else {
                7
            })
        },
    );
    let flags = 0x20
        | 0x4
        | if item.state & 0x100 != 0 {
            0x0010_0000
        } else {
            0
        };
    let pad = if label.bar { 6 } else { 25 } * dpi / 96;
    let mut rect = Rect {
        left: item.rect.left + pad,
        top: item.rect.top,
        right: item.rect.right - 12 * dpi / 96,
        bottom: item.rect.bottom,
    };
    if item.state & 8 != 0 && !label.bar {
        let mut mark = Rect {
            left: item.rect.left + 6 * dpi / 96,
            top: rect.top,
            right: rect.left,
            bottom: rect.bottom,
        };
        DrawTextW(item.dc, wide("✓").as_ptr(), -1, &mut mark, flags);
    }
    DrawTextW(item.dc, label.caption.as_ptr(), -1, &mut rect, flags);
    if label.key_text.len() > 1 {
        DrawTextW(item.dc, label.key_text.as_ptr(), -1, &mut rect, flags | 2);
    }
    SelectObject(item.dc, previous);
    DeleteObject(font);
    true
}

pub unsafe fn mnemonic(menu: Handle, key: u16) -> Option<isize> {
    let key = u8::try_from(key).ok()?.to_ascii_uppercase();
    for index in 0..GetMenuItemCount(menu) {
        let mut info: MenuItemInfo = zeroed();
        info.size = size_of::<MenuItemInfo>() as u32;
        info.mask = 0x0020; // MIIM_DATA
        if GetMenuItemInfoW(menu, index as u32, 1, &mut info) != 0 && info.data != 0 {
            let label = &*(info.data as *const Label);
            if label.mnemonic == Some(key) {
                return Some(0x0002_0000 | index as isize); // MNC_EXECUTE
            }
        }
    }
    None
}
