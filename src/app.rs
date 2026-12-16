use crate::canvas;
use crate::dialog;
use crate::grid::{self, Grid, GridSpec, Selection};
use crate::menu::{self, Menus};
use crate::view::{self, Document, HorizontalScroll, OffsetFormat, View};
use crate::win::*;
use bitraster::{Alignment, Binary, BitFormat, Pattern, Period};
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::mem::{size_of, zeroed, MaybeUninit};
use std::ops::Range;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

use bitraster::studio::{self, Code, Kind, Region, Report};
#[path = "guide.rs"]
mod guide;
#[path = "labui.rs"]
mod labui;
#[path = "settings.rs"]
pub(crate) mod settings;
#[path = "theme.rs"]
mod theme;
#[path = "workbench.rs"]
mod workbench;
const TIMER_JOB: usize = 1;
const UI_BG: u32 = color(246, 248, 252);
const PAPER: u32 = color(255, 255, 255);
const TEXT: u32 = color(27, 40, 61);
const MUTED: u32 = color(82, 100, 126);
const SW_SHOW: i32 = 5;
const BM_SETCHECK: u32 = 0x00f1;
const DEFAULT_VIEW: View = View::HexAscii;
const DEFAULT_FORMAT_INDEX: usize = 4;
const ZOOM_LEVELS: [i32; 9] = [1, 2, 3, 4, 6, 8, 12, 16, 24];

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum C {
    Title = 0,
    Open,
    File,
    OffsetLabel,
    Offset,
    WidthLabel,
    Width,
    Apply,
    Format,
    Mode,
    Order,
    Invert,
    Details,
    Columns,
    Data,
    Scroll,
    FindTitle,
    FindKind,
    Pattern,
    Aligned,
    Whole,
    Find,
    Cancel,
    PeriodTitle,
    PeriodFromLabel,
    PeriodFrom,
    RowsLabel,
    Rows,
    StableLabel,
    Stable,
    Period,
    FrameTitle,
    Frame,
    FrameGo,
    FramePrev,
    FrameNext,
    Map,
    HScroll,
    Zoom,
    Tools,
    Guides,
    WidthLess,
    WidthMore,
    Align,
    Copy,
    Cursor,
    Export,
    StepLabel,
    Step,
    Status,
    DocumentList,
    OffsetUnit,
    ZoomLabel,
    ZoomLess,
    ZoomMore,
    DisplayLabel,
    Sidebar,
    Welcome,
    ScanAll,
    Ber,
    Summary,
    Scope,
    Results,
    ColHead,
    ApplyPeriod,
    PrevPage,
    NextPage,
    PageNum,
    Csv,
    HideResults,
    Lab,
    Layer,
    Bench,
    Peer,
    Resume,
    Guide,
    Options,
    Demo,
}

const BASE_ID: i32 = 1000;
const COUNT: usize = C::Demo as usize + 1;
const BUTTON: u32 = WS_TABSTOP;
const CHECK: u32 = BUTTON | 0x0003;
const EDIT: u32 = WS_TABSTOP | 0x0080;
const COMBO: u32 = WS_TABSTOP | 0x0003 | 0x0400; // CBS_DROPDOWNLIST | CBS_NOINTEGRALHEIGHT
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const LB_SETHORIZONTALEXTENT: u32 = 0x0194;

struct Job {
    started: bitraster::lab::Scope,
    worker: thread::JoinHandle<()>,
    cancel: Arc<AtomicBool>,
    done: mpsc::Receiver<io::Result<JobOutput>>,
}

enum JobOutput {
    Lab(labui::ResultData),
    Analysis(Report),
    Written(String, bool),
    Hit(Option<u64>, u64),
    Period(Option<Period>, u64),
}

struct ViewState {
    panels: (bool, bool, usize, bool),
    width: usize,
    stride: u64,
    origin: u64,
    offset: u64,
    view: View,
    format: BitFormat,
    column: usize,
    zoom: i32,
    guides: bool,
    caret: Option<u64>,
    selection: Option<Selection>,
    hit: Option<Range<u64>>,
    stable: Vec<usize>,
    last_hit: Option<u64>,
}

struct InactiveDocument {
    document: Document,
    view: ViewState,
}

struct App {
    store: bitraster::prefs::Store,
    save_failed: bool,
    window: Hwnd,
    report: Option<Arc<Report>>,
    lab: labui::Workspace,
    dock: bool,
    page: usize,
    menus: Menus,
    controls: [Hwnd; COUNT],
    fonts: [Handle; 6],
    background: Handle,
    paper: Handle,
    dpi: i32,
    rows: usize,
    char_size: Point,
    width: usize,
    stride: u64,
    frame_origin: u64,
    offset: u64,
    offsets: OffsetFormat,
    shown_origin: Option<u64>,
    view: View,
    format: BitFormat,
    wheel_remainder: i32,
    zoom_wheel_remainder: i32,
    column: usize,
    zoom: i32,
    guides: bool,
    side_open: bool,
    chart: Option<Grid>,
    caret: Option<u64>,
    select: Option<Selection>,
    hit: Option<Range<u64>>,
    stable: Vec<usize>,
    document: Option<Document>,
    documents: Vec<Option<InactiveDocument>>,
    active: Option<usize>,
    group_open: bool,
    recent: Vec<PathBuf>,
    job: Option<Job>,
    last_hit: Option<u64>,
}

impl App {
    unsafe fn new(window: Hwnd) -> io::Result<Self> {
        let dpi = (GetDpiForSystem() as i32).max(96);
        let font = |name: &str, px, weight| {
            CreateFontW(
                -scale(px, dpi),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide(name).as_ptr(),
            )
        };
        let ui_font = ui_family();
        let mut app = Self {
            store: settings::load(),
            save_failed: false,
            window,
            report: None,
            lab: Default::default(),
            dock: false,
            page: 0,
            menus: Menus::attach(window)?,
            controls: [null_mut(); COUNT],
            fonts: [
                font(ui_font, 14, 400),
                font(ui_font, 14, 650),
                font(VIEWER_FONT, 15, 400),
                font(ui_font, 15, 650),
                font(ui_font, 13, 400),
                font(ui_font, 20, 650),
            ],
            background: CreateSolidBrush(UI_BG),
            paper: CreateSolidBrush(PAPER),
            dpi,
            rows: 24,
            char_size: Point {
                x: scale(8, dpi),
                y: scale(21, dpi),
            },
            width: 128,
            stride: 1,
            frame_origin: 0,
            offset: 0,
            offsets: OffsetFormat::default(),
            shown_origin: None,
            view: DEFAULT_VIEW,
            format: BitFormat::default(),
            wheel_remainder: 0,
            zoom_wheel_remainder: 0,
            column: 0,
            zoom: 4,
            guides: true,
            side_open: false,
            chart: None,
            caret: None,
            select: None,
            hit: None,
            stable: Vec::new(),
            document: None,
            documents: Vec::new(),
            active: None,
            group_open: true,
            recent: Vec::new(),
            job: None,
            last_hit: None,
        };
        if app.fonts.contains(&null_mut()) || app.background.is_null() || app.paper.is_null() {
            return Err(io::Error::last_os_error());
        }
        for (control, class, text, style, font) in [
            (C::Title, "STATIC", "已打开文件", 0, 1),
            (C::Open, "BUTTON", "打开文件", BUTTON, 0),
            (C::File, "STATIC", "拖入数据文件即可查看", 0x8080, 0),
            (C::OffsetLabel, "STATIC", "偏移", 0, 0),
            (C::Offset, "EDIT", "0", EDIT, 2),
            (C::WidthLabel, "STATIC", "列数", 0, 0),
            (C::Width, "EDIT", "128", EDIT, 2),
            (C::Apply, "BUTTON", "定位", BUTTON, 0),
            (C::Format, "COMBOBOX", "", COMBO, 0),
            (C::Mode, "COMBOBOX", "", COMBO, 0),
            (C::Order, "BUTTON", "低位在前", CHECK, 0),
            (C::Invert, "BUTTON", "反相", CHECK, 0),
            (C::Details, "STATIC", "", 0x4000, 0),
            (C::Columns, "STATIC", "", 0, 2),
            (C::Data, "EDIT", "", EDIT | 0x0004 | 0x0800, 2),
            (C::Scroll, "SCROLLBAR", "", 1, 0),
            (C::FindTitle, "STATIC", "搜索数据", 0, 3),
            (C::FindKind, "COMBOBOX", "", COMBO, 0),
            (C::Pattern, "EDIT", "", EDIT, 2),
            (C::Aligned, "BUTTON", "字节对齐", CHECK, 0),
            (C::Whole, "BUTTON", "从文件开头", CHECK, 0),
            (C::Find, "BUTTON", "查找下一个", BUTTON, 0),
            (C::Cancel, "BUTTON", "取消", BUTTON, 0),
            (C::PeriodTitle, "STATIC", "检测帧长", 0, 3),
            (C::PeriodFromLabel, "STATIC", "候选列数从哪里开始", 0, 0),
            (C::PeriodFrom, "COMBOBOX", "", COMBO, 0),
            (C::RowsLabel, "STATIC", "检测行数", 0, 0),
            (C::Rows, "EDIT", "30", EDIT, 2),
            (C::StableLabel, "STATIC", "最少同步列", 0, 0),
            (C::Stable, "EDIT", "2", EDIT, 2),
            (C::Period, "BUTTON", "开始检测", BUTTON, 0),
            (C::FrameTitle, "STATIC", "帧索引", 0, 3),
            (C::Frame, "EDIT", "0", EDIT, 2),
            (C::FrameGo, "BUTTON", "查看", BUTTON, 0),
            (C::FramePrev, "BUTTON", "上一帧", BUTTON, 0),
            (C::FrameNext, "BUTTON", "下一帧", BUTTON, 0),
            (C::Map, canvas::CLASS, "", WS_TABSTOP, 2),
            (C::HScroll, "SCROLLBAR", "", 0, 0),
            (C::Zoom, "COMBOBOX", "", COMBO, 0),
            (C::Tools, "BUTTON", "分析面板", BUTTON, 0),
            (C::Guides, "BUTTON", "网格", CHECK, 0),
            (C::WidthLess, "BUTTON", "−1", BUTTON, 0),
            (C::WidthMore, "BUTTON", "+1", BUTTON, 0),
            (C::Align, "BUTTON", "设为行首", BUTTON, 0),
            (C::Copy, "BUTTON", "复制位串", BUTTON, 0),
            (C::Cursor, "STATIC", "", 0x4000, 2),
            (C::Export, "BUTTON", "导出 BMP", BUTTON, 0),
            (C::StepLabel, "STATIC", "步进", 0, 0),
            (C::Step, "EDIT", "1", EDIT, 2),
            (C::Status, "STATIC", "Ctrl+O 打开文件", 0x4000, 0),
            (
                C::DocumentList,
                "LISTBOX",
                "",
                WS_TABSTOP | WS_HSCROLL | 0x0020_0000 | 0x0151,
                0,
            ),
            (C::OffsetUnit, "COMBOBOX", "", COMBO, 0),
            (C::ZoomLabel, "STATIC", "缩放", 0, 0),
            (C::ZoomLess, "BUTTON", "−", BUTTON, 0),
            (C::ZoomMore, "BUTTON", "+", BUTTON, 0),
            (C::DisplayLabel, "STATIC", "显示", 0, 0),
            (C::Sidebar, "BUTTON", "文件列表", BUTTON, 0),
            (C::Welcome, "BUTTON", "打开文件", BUTTON, 0),
            (C::ScanAll, "BUTTON", "查找全部…", BUTTON, 0),
            (C::Ber, "BUTTON", "误码率…", BUTTON, 0),
            (C::Summary, "STATIC", "", 0, 1),
            (C::Scope, "STATIC", "", 0, 4),
            (
                C::Results,
                "LISTBOX",
                "",
                WS_TABSTOP | 0x0020_0000 | 0x0151,
                0,
            ),
            (C::ColHead, "STATIC", "", 0, 4),
            (C::ApplyPeriod, "BUTTON", "按间距对齐", BUTTON, 0),
            (C::PrevPage, "BUTTON", "上页", BUTTON, 0),
            (C::NextPage, "BUTTON", "下页", BUTTON, 0),
            (C::PageNum, "STATIC", "", 0, 0),
            (C::Csv, "BUTTON", "导出 CSV", BUTTON, 0),
            (C::HideResults, "BUTTON", "收起", BUTTON, 0),
            (C::Lab, "BUTTON", "码流分析", BUTTON, 0),
            (C::Layer, "COMBOBOX", "", COMBO, 0),
            (C::Bench, "STATIC", "", 0x100, 0),
            (C::Peer, canvas::CLASS, "", 0, 2),
            (C::Resume, "BUTTON", "继续上次", BUTTON, 0),
            (C::Guide, "BUTTON", "使用指南  F1", BUTTON, 0),
            (C::Options, "BUTTON", "偏好设置", BUTTON, 0),
            (C::Demo, "BUTTON", "打开示例", BUTTON, 0),
        ] {
            let handle = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                window,
                (BASE_ID as usize + control as usize) as Handle,
                GetModuleHandleW(null()),
                null_mut(),
            );
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            app.controls[control as usize] = handle;
            SendMessageW(handle, WM_SETFONT, app.fonts[font] as usize, 0);
            if matches!(class, "BUTTON" | "COMBOBOX" | "STATIC") && !theme::install(handle, control)
            {
                return Err(io::Error::other("无法初始化界面。"));
            }
            if class == "EDIT" && !edit_shortcuts(handle, control != C::Data) {
                return Err(io::Error::other("无法初始化编辑快捷键。"));
            }
        }
        SendMessageW(app.get(C::DocumentList), 0x01a0, 0, scale(56, dpi) as isize);
        SendMessageW(app.get(C::Results), 0x01a0, 0, scale(25, dpi) as isize);
        for (control, choices) in [
            (C::Format, &menu::VIEW_LABELS[..]),
            (C::Layer, labui::LAYERS),
            (C::Mode, &["原始数据", "分帧数据"][..]),
            (C::FindKind, &["十六进制", "位串", "文本"][..]),
            (C::OffsetUnit, &OffsetFormat::LABELS[..]),
            (
                C::PeriodFrom,
                &["从第一候选列数开始", "从当前列数开始", "从下一列数开始"][..],
            ),
            (
                C::Zoom,
                &[
                    "1 px/bit",
                    "2 px/bit",
                    "3 px/bit",
                    "4 px/bit",
                    "6 px/bit",
                    "8 px/bit",
                    "12 px/bit",
                    "16 px/bit",
                    "24 px/bit",
                ][..],
            ),
        ] {
            let handle = app.get(control);
            SendMessageW(
                handle,
                CB_SETITEMHEIGHT,
                usize::MAX,
                scale(24, dpi) as isize,
            );
            SendMessageW(handle, CB_SETITEMHEIGHT, 0, scale(28, dpi) as isize);
            for item in choices {
                if SendMessageW(handle, CB_ADDSTRING, 0, wide(item).as_ptr() as isize) < 0 {
                    return Err(io::Error::other("无法填充下拉列表。"));
                }
            }
            combo(
                app.get(control),
                if control == C::Format {
                    DEFAULT_FORMAT_INDEX
                } else {
                    0
                },
            );
        }
        SendMessageW(app.get(C::Guides), BM_SETCHECK, 1, 0);
        combo(app.get(C::Zoom), 3);
        for control in [
            C::Offset,
            C::Width,
            C::Pattern,
            C::Step,
            C::Rows,
            C::Stable,
            C::Frame,
        ] {
            let limit = if control == C::Pattern { 4096 } else { 24 };
            SendMessageW(app.get(control), EM_SETLIMITTEXT, limit, 0);
        }
        let dc = GetDC(window);
        let old = SelectObject(dc, app.fonts[2]);
        let mut size = Point::default();
        if GetTextExtentPoint32W(dc, wide("0").as_ptr(), 1, &mut size) != 0
            && size.x > 0
            && size.y > 0
        {
            app.char_size = size;
        }
        SelectObject(dc, old);
        ReleaseDC(window, dc);
        let margin = scale(12, dpi) as isize;
        SendMessageW(app.get(C::Data), EM_SETMARGINS, 3, margin | (margin << 16));
        SendMessageW(app.get(C::Data), EM_SETLIMITTEXT, 8_000_000, 0);
        DragAcceptFiles(window, 1);
        app.init_settings();
        Ok(app)
    }

    fn get(&self, control: C) -> Hwnd {
        self.controls[control as usize]
    }

    unsafe fn say(&self, text: &str) {
        set_text(self.get(C::Status), text);
    }

    unsafe fn error(&self, error: impl std::fmt::Display) {
        self.say(&format!("错误  ·  {error}"));
    }

    unsafe fn layout(&mut self) {
        let mut client = Rect::default();
        GetClientRect(self.window, &mut client);
        let w = client.right * 96 / self.dpi;
        let h = client.bottom * 96 / self.dpi;
        if w < 720 || h < 360 {
            return;
        }
        let present = self.document.is_some();
        let bitmap = matches!(self.view, View::Bitmap) && present;
        let has_frames = self.has_frames();
        let content = theme::rail(w, self.group_open);
        let inner = content + 16;
        let right = if self.side_open { w - 288 } else { w };
        let side = w - 272;
        let dock = self.dock && self.report.is_some();
        let lab = bitmap && self.lab.open && !dock && self.raw_available();
        let split = bitmap && self.layer() == 6 && self.lab.peer.is_some();
        let chart_w = if split {
            (right - content - 23) / 2
        } else {
            right - content - 17
        };
        let lab_height = self.lab.height.clamp(214, (h - 354).max(214));
        let panel = if lab { h - 32 - lab_height } else { h - 255 };
        let bottom = if lab || dock { panel - 18 } else { h - 49 };
        let data_top = if bitmap { 150 } else { 138 };
        let display = w - 534;
        let gap = if w - content < 830 { 0 } else { 14 };
        let wc = inner + 407 + gap;
        let child = |c, x, y, cw, ch| {
            MoveWindow(
                self.get(c),
                scale(x, self.dpi),
                scale(y, self.dpi),
                scale(x + cw, self.dpi) - scale(x, self.dpi),
                scale(y + ch, self.dpi) - scale(y, self.dpi),
                1,
            );
        };
        for (c, x, y, cw, ch) in [
            (C::Sidebar, 12, 11, 32, 32),
            (C::Open, 54, 11, 110, 32),
            (C::File, 182, 11, display - 300, 32),
            (C::Lab, display - 106, 11, 94, 32),
            (C::Layer, inner + 300, 111, 139, 250),
            (C::Bench, content, panel, right - content, lab_height),
            (
                C::Peer,
                content + chart_w + 6,
                data_top,
                chart_w,
                bottom - data_top,
            ),
            (C::DisplayLabel, display, 12, 36, 30),
            (C::Format, display + 39, 12, 168, 197),
            (C::Order, display + 225, 12, 88, 30),
            (C::Invert, display + 326, 12, 56, 30),
            (C::Tools, w - 127, 11, 111, 32),
            (C::Title, 16, 60, (content - 32).max(0), 36),
            (C::DocumentList, 8, 100, (content - 16).max(0), h - 139),
            (C::OffsetLabel, inner, 65, 34, 30),
            (C::Offset, inner + 42, 70, 116, 20),
            (C::OffsetUnit, inner + 172, 65, 166, 133),
            (C::Apply, inner + 345, 65, 54, 30),
            (C::WidthLabel, wc + 8, 65, 32, 30),
            (C::Width, wc + 49, 70, 74, 20),
            (C::WidthLess, wc + 137, 65, 34, 30),
            (C::WidthMore, wc + 175, 65, 34, 30),
            (C::StepLabel, wc + 223, 65, 34, 30),
            (C::Step, wc + 265, 70, 46, 20),
            (C::ZoomLabel, inner, 111, 34, 30),
            (C::ZoomLess, inner + 34, 111, 30, 30),
            (C::Zoom, inner + 68, 111, 110, 310),
            (C::ZoomMore, inner + 182, 111, 30, 30),
            (C::Guides, inner + 229, 111, 62, 30),
            (
                C::Mode,
                if bitmap { inner + 294 } else { w - 132 },
                if bitmap { 111 } else { 65 },
                110,
                106,
            ),
            (C::Align, w - 328, 111, 101, 30),
            (C::Copy, w - 223, 111, 101, 30),
            (C::Export, w - 118, 111, 102, 30),
            (C::Columns, content + 12, 106, right - content - 26, 32),
            (
                C::Data,
                content,
                data_top,
                right - content - 17,
                bottom - data_top,
            ),
            (C::Map, content, data_top, chart_w, bottom - data_top),
            (C::Scroll, right - 17, data_top, 17, bottom - data_top),
            (C::HScroll, content, bottom, right - content - 17, 17),
            (C::FindTitle, side, 158, 256, 32),
            (C::FindKind, side, 198, 99, 140),
            (C::Pattern, side + 114, 203, 135, 20),
            (C::Aligned, side, 234, 112, 30),
            (C::Whole, side + 132, 234, 124, 30),
            (C::Find, side, 273, 123, 31),
            (C::Cancel, side + 133, 273, 123, 31),
            (C::ScanAll, side, 316, 123, 31),
            (C::Ber, side + 133, 316, 123, 31),
            (
                C::Summary,
                content + 12,
                panel + 4,
                right - content - 24,
                27,
            ),
            (C::Scope, content + 12, panel + 31, right - content - 24, 21),
            (C::ApplyPeriod, content + 12, panel + 57, 92, 28),
            (C::PrevPage, content + 112, panel + 57, 54, 28),
            (C::PageNum, content + 169, panel + 57, 100, 28),
            (C::NextPage, content + 272, panel + 57, 54, 28),
            (C::Csv, right - 158, panel + 57, 84, 28),
            (C::HideResults, right - 68, panel + 57, 56, 28),
            (C::ColHead, content, panel + 92, right - content, 25),
            (C::Results, content, panel + 117, right - content, 105),
            (C::PeriodTitle, side, 331, 256, 30),
            (C::PeriodFromLabel, side, 365, 256, 22),
            (C::PeriodFrom, side, 391, 256, 136),
            (C::RowsLabel, side, 431, 120, 24),
            (C::StableLabel, side + 133, 431, 123, 24),
            (C::Rows, side + 7, 465, 109, 20),
            (C::Stable, side + 140, 465, 109, 20),
            (C::Period, side, 502, 256, 31),
            (C::FrameTitle, side, 550, 256, 28),
            (C::Frame, side + 7, 588, 109, 20),
            (C::FrameGo, side + 133, 583, 123, 30),
            (C::FramePrev, side, 621, 123, 30),
            (C::FrameNext, side + 133, 621, 123, 30),
            (C::Cursor, (w - 585).min(525), h - 31, 270, 30),
            (C::Status, 16, h - 31, (w - 615).min(490), 30),
            (
                C::Details,
                (w - 585).min(525) + 273,
                h - 31,
                w - (w - 585).min(525) - 289,
                30,
            ),
            (
                C::Welcome,
                (content + right) / 2 - if self.recent.is_empty() { 141 } else { 214 },
                (h + 22) / 2 + 42,
                136,
                36,
            ),
            (
                C::Demo,
                (content + right) / 2 + if self.recent.is_empty() { 5 } else { -68 },
                (h + 22) / 2 + 42,
                136,
                36,
            ),
            (
                C::Resume,
                (content + right) / 2 + 78,
                (h + 22) / 2 + 42,
                136,
                36,
            ),
            (
                C::Guide,
                (content + right) / 2 - 141,
                (h + 22) / 2 + 102,
                136,
                31,
            ),
            (
                C::Options,
                (content + right) / 2 + 5,
                (h + 22) / 2 + 102,
                136,
                31,
            ),
        ] {
            // The two new shortcuts share the raw-data panel only.
            let y = if !has_frames
                && (C::PeriodTitle as usize..=C::Period as usize).contains(&(c as usize))
            {
                y + 43
            } else {
                y
            };
            let compact = has_frames
                && h < 700
                && (C::FindTitle as usize..=C::FrameNext as usize).contains(&(c as usize));
            let y = if compact {
                y - ((y - 156).max(0) * (700 - h).min(135) / 460)
            } else {
                y
            };
            child(c, x, y, cw.max(0), ch.max(0));
        }
        for c in [C::Welcome, C::Guide, C::Options, C::Demo, C::Resume] {
            ShowWindow(
                self.get(c),
                if present || (c == C::Resume && self.recent.is_empty()) {
                    SW_HIDE
                } else {
                    SW_SHOW
                },
            );
        }
        for c in [
            C::OffsetLabel,
            C::Offset,
            C::OffsetUnit,
            C::Apply,
            C::WidthLabel,
            C::Width,
            C::WidthLess,
            C::WidthMore,
            C::Scroll,
            C::HScroll,
        ] {
            ShowWindow(self.get(c), if present { SW_SHOW } else { SW_HIDE });
        }
        for (c, vis) in [
            (C::Lab, present),
            (C::Layer, bitmap && !has_frames),
            (C::Bench, lab),
            (C::Peer, split),
        ] {
            ShowWindow(self.get(c), if vis { SW_SHOW } else { SW_HIDE });
        }
        for c in [C::ScanAll, C::Ber] {
            ShowWindow(
                self.get(c),
                if present && self.side_open && !has_frames {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
        for c in [
            C::Summary,
            C::Scope,
            C::Results,
            C::ColHead,
            C::ApplyPeriod,
            C::PrevPage,
            C::NextPage,
            C::PageNum,
            C::Csv,
            C::HideResults,
        ] {
            ShowWindow(self.get(c), if dock { SW_SHOW } else { SW_HIDE });
        }
        for c in [C::DisplayLabel, C::Format, C::Invert, C::Order, C::Tools] {
            ShowWindow(self.get(c), if present { SW_SHOW } else { SW_HIDE });
        }
        for control in [
            C::FindTitle,
            C::FindKind,
            C::Pattern,
            C::Aligned,
            C::Whole,
            C::Find,
            C::Cancel,
            C::PeriodTitle,
            C::PeriodFromLabel,
            C::PeriodFrom,
            C::RowsLabel,
            C::Rows,
            C::StableLabel,
            C::Stable,
            C::Period,
            C::FrameTitle,
            C::Frame,
            C::FrameGo,
            C::FramePrev,
            C::FrameNext,
        ] {
            ShowWindow(
                self.get(control),
                if self.side_open
                    && (has_frames
                        || !matches!(
                            control,
                            C::FrameTitle | C::Frame | C::FrameGo | C::FramePrev | C::FrameNext
                        ))
                {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
        for control in [
            C::Map,
            C::ZoomLabel,
            C::ZoomLess,
            C::Zoom,
            C::ZoomMore,
            C::Guides,
            C::Align,
            C::Copy,
            C::Export,
            C::StepLabel,
            C::Step,
        ] {
            ShowWindow(self.get(control), if bitmap { SW_SHOW } else { SW_HIDE });
        }
        for control in [C::Data, C::Columns] {
            ShowWindow(
                self.get(control),
                if bitmap || !present { SW_HIDE } else { SW_SHOW },
            );
        }
        for control in [C::Title, C::DocumentList] {
            ShowWindow(
                self.get(control),
                if self.group_open { SW_SHOW } else { SW_HIDE },
            );
        }
        ShowWindow(
            self.get(C::Mode),
            if has_frames { SW_SHOW } else { SW_HIDE },
        );
        self.fit_rows();
        InvalidateRect(self.window, null(), 1);
        self.refresh();
        for &control in &self.controls {
            InvalidateRect(control, null(), 1);
        }
    }

    unsafe fn set_enabled(&self) {
        let present = self.document.is_some();
        let available = self.has_frames();
        let raw = self.document.as_ref().is_some_and(|d| d.selected.is_none());
        let idle = self.job.is_none();
        self.enable_workbench();
        self.enable_lab();
        for control in [
            C::Offset,
            C::OffsetUnit,
            C::Width,
            C::Apply,
            C::Format,
            C::Order,
            C::Invert,
            C::Scroll,
            C::HScroll,
            C::WidthLess,
            C::WidthMore,
        ] {
            EnableWindow(self.get(control), i32::from(present));
        }
        for control in [
            C::FindKind,
            C::Pattern,
            C::Aligned,
            C::Whole,
            C::Find,
            C::PeriodFrom,
            C::Rows,
            C::Stable,
            C::Period,
        ] {
            EnableWindow(self.get(control), i32::from(raw && idle));
        }
        for control in [C::Mode, C::Frame, C::FrameGo, C::FramePrev, C::FrameNext] {
            EnableWindow(self.get(control), i32::from(available));
        }
        EnableWindow(self.get(C::Cancel), i32::from(!idle));
        let bitmap = matches!(self.view, View::Bitmap);
        for control in [C::Zoom, C::Guides, C::Export, C::Step] {
            EnableWindow(self.get(control), i32::from(bitmap && present));
        }
        let zoom = self.zoom_index();
        EnableWindow(
            self.get(C::ZoomLess),
            i32::from(bitmap && present && zoom > 0),
        );
        EnableWindow(
            self.get(C::ZoomMore),
            i32::from(bitmap && present && zoom + 1 < ZOOM_LEVELS.len() as isize),
        );
        for control in [C::Align, C::Copy] {
            EnableWindow(self.get(control), i32::from(bitmap && self.caret.is_some()));
        }
        for (command, enabled) in [
            (menu::CLOSE, present),
            (menu::CLOSE_ALL, present),
            (menu::COPY, present && (!bitmap || self.caret.is_some())),
            (menu::FIND, raw && idle),
            (menu::PERIOD, raw && idle),
            (menu::SET_START, bitmap && self.caret.is_some()),
            (menu::INVERT, present),
            (menu::REVERSE, present),
            (menu::FRAMES, available),
            (menu::RULER, bitmap && present),
            (menu::ZOOM_IN, bitmap && present),
            (menu::ZOOM_OUT, bitmap && present),
            (menu::ZOOM_RESET, bitmap && present),
        ] {
            self.menus.enable(command, enabled);
        }
        for index in 0..menu::VIEW_LABELS.len() {
            let item = menu::VIEW_FIRST + index as u16;
            self.menus.enable(item, present);
            self.menus
                .check(item, present && self.view_index() == index);
        }
        self.menus.check(menu::INVERT, self.format.invert);
        self.menus
            .check(menu::REVERSE, self.format.order == bitraster::BitOrder::Lsb);
        self.menus.check(menu::RULER, self.guides);
        self.menus.check(menu::GROUP, self.group_open);
    }

    fn has_frames(&self) -> bool {
        self.document
            .as_ref()
            .and_then(|d| d.frames.as_ref())
            .is_some_and(|frames| frames.frame_count() != 0)
    }

    unsafe fn refresh(&mut self) {
        let scroller = self.horizontal_scroll();
        let quantum = self.view.column_quantum();
        self.column = (self.column.min(scroller.last()) / quantum) * quantum;
        let visible_columns = self.column_slots().min(self.width - self.column);
        set_text(
            self.get(C::Columns),
            &self
                .view
                .heading(visible_columns, self.offsets, self.column),
        );
        let mut info = ScrollInfo::new(SIF_RANGE | SIF_PAGE | SIF_POS);
        info.max = scroller.max;
        info.page = scroller.page;
        info.position = scroller.position(self.column);
        SetScrollInfo(self.get(C::HScroll), SB_CTL, &info, 1);
        ShowWindow(
            self.get(C::HScroll),
            if self.document.is_some() && scroller.last() > 0 {
                SW_SHOW
            } else {
                SW_HIDE
            },
        );
        self.update_offset_input(false);
        let Some(doc) = self.document.as_mut() else {
            set_text(self.get(C::Data), "");
            set_text(self.get(C::Details), "");
            set_text(self.get(C::Cursor), "");
            self.chart = None;
            self.paint_chart();
            return;
        };
        let (base, len) = doc.bit_range();
        let label = self.controls[C::Details as usize];
        match doc.selected {
            Some(entry) => set_text(
                label,
                &format!(
                    "帧 {} / {}    ·    {} 位    ·    载荷偏移 0x{:X}",
                    doc.frame_number,
                    doc.frames.as_ref().unwrap().frame_count() - 1,
                    entry.bit_len,
                    entry.payload_offset()
                ),
            ),
            None => set_text(
                label,
                &format!("{} 字节    ·    {} 位", doc.raw.byte_len(), len),
            ),
        }
        let bitmap = matches!(self.view, View::Bitmap);
        let details = (!bitmap).then(|| {
            view::render(
                &mut doc.raw,
                GridSpec {
                    base,
                    bit_len: len,
                    top: self.offset,
                    width: self.width,
                    stride: 1,
                    column: self.column,
                    cols: visible_columns,
                    rows: self.rows,
                },
                self.view,
                self.format,
                self.offsets,
            )
        });
        match details {
            Some(Ok(text)) => set_text(
                self.get(C::Data),
                if text.is_empty() { "（空）" } else { &text },
            ),
            Some(Err(error)) => {
                set_text(self.get(C::Data), "");
                self.error(error);
            }
            None => self.load_chart(base, len),
        }
        self.set_cursor_text(self.caret);
        let mut info = ScrollInfo::new(SIF_RANGE | SIF_PAGE | SIF_POS);
        let phase = self.frame_origin;
        let travel = self.last_start().saturating_sub(phase);
        info.max = if travel == 0 {
            0
        } else {
            view::SLIDER_MAX as i32
        };
        info.page = 1;
        info.position = view::slider_position(self.offset.saturating_sub(phase), travel);
        SetScrollInfo(self.get(C::Scroll), SB_CTL, &info, 1);
        ShowWindow(
            self.get(C::Scroll),
            if travel > 0 { SW_SHOW } else { SW_HIDE },
        );
    }

    fn absolute_origin(&self) -> Option<u64> {
        self.document
            .as_ref()
            .map(|doc| doc.bit_range().0 + self.frame_origin)
    }

    unsafe fn update_offset_input(&mut self, force: bool) {
        let origin = self.absolute_origin();
        if force || self.shown_origin != origin {
            self.shown_origin = origin;
            set_text(
                self.get(C::Offset),
                &self.offsets.format(origin.unwrap_or(0), false),
            );
        }
    }

    unsafe fn set_offset_format(&mut self) {
        let index = selection(self.get(C::OffsetUnit));
        let Some(&format) = usize::try_from(index)
            .ok()
            .and_then(|index| OffsetFormat::ALL.get(index))
        else {
            return;
        };
        let entry = self.offsets.parse(&text(self.get(C::Offset)));
        let at_right_edge = self.column != 0 && self.column == self.horizontal_scroll().last();
        self.offsets = format;
        if at_right_edge {
            self.column = usize::MAX;
        }
        self.refresh();
        if let Some(entry) = entry {
            set_text(self.get(C::Offset), &format.format(entry, false));
        } else {
            self.update_offset_input(true);
        }
    }

    fn last_start(&self) -> u64 {
        let Some(doc) = self.document.as_ref() else {
            return 0;
        };
        let (_, len) = doc.bit_range();
        let width = self.pitch();
        let phase = self.frame_origin;
        phase
            + len
                .saturating_sub(phase)
                .div_ceil(width)
                .saturating_sub(self.rows as u64)
                * width
    }

    unsafe fn open(&mut self, path: &Path) {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("brproj"))
        {
            if let Err(e) = self.load_project(path) {
                self.error(e);
            }
            return;
        }
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        if let Some(index) = (0..self.documents.len())
            .find(|&i| self.document_at(i).is_some_and(|doc| doc.path == path))
        {
            self.select_document(index);
            return;
        }
        match Document::open(&path) {
            Ok(mut doc) => {
                self.stop_job();
                self.park_document();
                self.offset = 0;
                self.frame_origin = 0;
                self.clear_marks();
                if doc
                    .frames
                    .as_ref()
                    .is_some_and(|frames| frames.frame_count() > 0)
                {
                    if let Err(error) = doc.select_frame(0) {
                        doc.frame_error = Some(error.to_string());
                    }
                }

                self.active = Some(self.documents.len());
                self.documents.push(None);
                self.document = Some(doc);
                self.resume_view();
                self.touch();
                self.sync_document_controls();
            }
            Err(error) => self.error(error),
        }
    }

    fn document_at(&self, index: usize) -> Option<&Document> {
        if self.active == Some(index) {
            self.document.as_ref()
        } else {
            self.documents
                .get(index)?
                .as_ref()
                .map(|item| &item.document)
        }
    }

    unsafe fn park_document(&mut self) {
        if self.active.is_some() {
            self.persist();
        }
        let Some(index) = self.active.take() else {
            return;
        };
        let Some(document) = self.document.take() else {
            return;
        };
        self.documents[index] = Some(InactiveDocument {
            document,
            view: ViewState {
                panels: (self.side_open, self.lab.open, self.lab.page, self.lab.fixed),
                width: self.width,
                stride: self.stride,
                origin: self.frame_origin,
                offset: self.offset,
                view: self.view,
                format: self.format,
                column: self.column,
                zoom: self.zoom,
                guides: self.guides,
                caret: self.caret,
                selection: self.select.take(),
                hit: self.hit.take(),
                stable: std::mem::take(&mut self.stable),
                last_hit: self.last_hit,
            },
        });
    }

    unsafe fn select_document(&mut self, index: usize) {
        if self.active == Some(index) {
            return;
        }
        let Some(InactiveDocument { document, view }) =
            self.documents.get_mut(index).and_then(Option::take)
        else {
            return;
        };
        self.stop_job();
        self.park_document();
        self.active = Some(index);
        self.document = Some(document);
        (self.side_open, self.lab.open, self.lab.page, self.lab.fixed) = view.panels;
        self.touch();
        self.width = view.width;
        self.stride = view.stride;
        self.frame_origin = view.origin;
        self.offset = view.offset;
        self.view = view.view;
        self.format = view.format;
        self.column = view.column;
        self.zoom = view.zoom;
        self.guides = view.guides;
        self.caret = view.caret;
        self.select = view.selection;
        self.hit = view.hit;
        self.stable = view.stable;
        self.last_hit = view.last_hit;
        self.sync_document_controls();
    }

    unsafe fn close_documents(&mut self, all: bool) {
        self.persist();
        let Some(index) = self.active.take() else {
            return;
        };
        self.stop_job();
        self.document = None;
        if all {
            self.documents.clear();
        } else {
            self.documents.remove(index);
        }
        if self.documents.is_empty() {
            self.offset = 0;
            self.frame_origin = 0;
            self.clear_marks();
            self.sync_document_controls();
        } else {
            self.select_document(index.min(self.documents.len() - 1));
        }
    }

    unsafe fn sync_document_controls(&mut self) {
        self.reset_lab();
        self.report = None;
        self.dock = false;
        let list = self.get(C::DocumentList);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        let mut name_width = 0;
        let dc = GetDC(list);
        let old = SelectObject(dc, self.fonts[0]);
        for index in 0..self.documents.len() {
            if let Some(doc) = self.document_at(index) {
                let name = doc
                    .path
                    .file_name()
                    .unwrap_or(doc.path.as_os_str())
                    .to_string_lossy();
                let mut ext = Point::default();
                let label = wide(&name);
                GetTextExtentPoint32W(dc, label.as_ptr(), (label.len() - 1) as i32, &mut ext);
                name_width = name_width.max(ext.x + scale(44, self.dpi));
                SendMessageW(list, LB_ADDSTRING, 0, wide(&name).as_ptr() as isize);
            }
        }
        SelectObject(dc, old);
        ReleaseDC(list, dc);
        SendMessageW(list, LB_SETHORIZONTALEXTENT, name_width as usize, 0);
        if let Some(index) = self.active {
            SendMessageW(list, LB_SETCURSEL, index, 0);
        }
        if self.document.is_none() {
            self.side_open = false;
        }
        set_text(
            self.get(C::Tools),
            if self.side_open {
                "收起分析"
            } else {
                "分析面板"
            },
        );
        let doc = self.document.as_ref();
        let path = doc.map(|doc| {
            if doc.history.dirty() {
                format!("* 已修改    {}", display_path(&doc.path))
            } else {
                display_path(&doc.path)
            }
        });
        set_text(
            self.get(C::File),
            path.as_deref().unwrap_or("拖入数据文件即可查看"),
        );
        self.say(match doc.and_then(|doc| doc.frame_error.as_deref()) {
            Some(error) => error,
            None if doc.is_some() => "就绪",
            None => "Ctrl+O 打开文件",
        });
        set_text(
            self.get(C::Frame),
            &doc.map_or(0, |doc| doc.frame_number).to_string(),
        );
        set_text(self.get(C::Width), &self.width.to_string());
        set_text(self.get(C::Step), &self.stride.to_string());
        combo(self.get(C::Format), self.view_index());
        combo(
            self.get(C::Mode),
            usize::from(doc.is_some_and(|doc| doc.selected.is_some())),
        );
        if let Some(index) = ZOOM_LEVELS.iter().position(|&zoom| zoom == self.zoom) {
            combo(self.get(C::Zoom), index);
        }
        for (control, state) in [
            (C::Order, self.format.order == bitraster::BitOrder::Lsb),
            (C::Invert, self.format.invert),
            (C::Guides, self.guides),
        ] {
            SendMessageW(self.get(control), BM_SETCHECK, usize::from(state), 0);
        }
        self.set_enabled();
        self.update_offset_input(true);
        self.layout();
        SetFocus(if self.document.is_some() {
            self.active_view()
        } else {
            self.get(C::Open)
        });
    }

    unsafe fn jump(&mut self) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let (base, len) = doc.bit_range();
        let Some(offset) = self
            .offsets
            .parse(&text(self.get(C::Offset)))
            .and_then(|absolute| absolute.checked_sub(base))
            .filter(|offset| *offset < len || (len == 0 && *offset == 0))
        else {
            self.say(match self.offsets {
                OffsetFormat::HexBytes => "请输入范围内的十六进制字节偏移，位下标为 .0–.7。",
                OffsetFormat::DecimalBytes => "请输入范围内的十进制字节偏移，位下标为 .0–.7。",
                OffsetFormat::DecimalBits => "请输入范围内的十进制位编号。",
            });
            return;
        };
        let stride = if matches!(self.view, View::Bitmap) {
            let Some(step) = text(self.get(C::Step))
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|&step| step != 0)
            else {
                self.say("步进须为正整数。");
                return;
            };
            step
        } else {
            self.stride
        };
        let max_width = view::max_frame_columns(stride);
        let Some(width) = text(self.get(C::Width))
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|width| (1..=max_width).contains(width))
        else {
            self.say(&format!("当前步进下每行列数须在 1 到 {max_width} 之间。"));
            return;
        };
        self.width = width;
        self.stride = stride;
        set_text(self.get(C::Width), &width.to_string());
        set_text(self.get(C::Step), &stride.to_string());
        self.offset = offset;
        self.frame_origin = offset;
        self.clear_marks();
        self.caret = (offset < len).then_some(offset);
        self.set_enabled();
        self.update_offset_input(true);
        self.refresh();
        if self.job.is_none() {
            self.say("就绪");
        }
    }

    unsafe fn shift(&mut self, lines: i32) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let step = u64::from(lines.unsigned_abs()).saturating_mul(self.pitch());
        let (_, len) = doc.bit_range();
        let last = len.saturating_sub(1);
        let next = if lines < 0 {
            self.offset.saturating_sub(step).max(self.frame_origin)
        } else if self.offset >= self.last_start() {
            self.offset
        } else {
            self.offset
                .saturating_add(step)
                .min(self.last_start())
                .min(last)
        };
        if self.offset != next {
            self.offset = next;
            self.refresh();
        }
    }

    unsafe fn scroll(&mut self, action: u16) {
        match action {
            0 => self.shift(-1),
            1 => self.shift(1),
            2 => self.shift(-(self.rows as i32)),
            3 => self.shift(self.rows as i32),
            4 | 5 => {
                let mut info = ScrollInfo::new(SIF_TRACKPOS);
                if GetScrollInfo(self.get(C::Scroll), SB_CTL, &mut info) != 0 {
                    let phase = self.frame_origin;
                    self.offset = phase
                        + view::slider_offset(
                            info.track,
                            self.last_start().saturating_sub(phase),
                            self.pitch(),
                        );
                    self.refresh();
                }
            }
            6 | 7 => {
                self.offset = if action == 6 {
                    self.frame_origin
                } else {
                    self.last_start()
                };
                self.refresh();
            }
            _ => {}
        }
    }

    unsafe fn wheel(&mut self, delta: i32) {
        self.wheel_remainder += delta;
        let lines = self.wheel_remainder / 120;
        self.wheel_remainder %= 120;
        if lines != 0 {
            self.shift(-lines * 3);
        }
    }

    unsafe fn choose_frame(&mut self, action: C) {
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        let current = doc.frame_number;
        let index = match action {
            C::FramePrev => Some(current.saturating_sub(1)),
            C::FrameNext => {
                let last = doc
                    .frames
                    .as_ref()
                    .map_or(0, |f| f.frame_count().saturating_sub(1));
                Some(current.saturating_add(1).min(last))
            }
            _ => text(self.get(C::Frame)).trim().parse().ok(),
        };
        let Some(index) = index else {
            self.say("请输入从 0 开始的帧号。");
            return;
        };
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        if let Err(error) = doc.select_frame(index) {
            self.error(error);
            return;
        }
        self.offset = 0;
        self.frame_origin = 0;
        self.clear_marks();
        self.stop_job();
        self.report = None;
        self.dock = false;
        self.layout();
        combo(self.get(C::Mode), 1);
        set_text(self.get(C::Frame), &index.to_string());
        self.set_enabled();
        self.refresh();
        self.say("就绪");
    }

    unsafe fn set_view(&mut self) {
        let at_right_edge = self.column != 0 && self.column == self.horizontal_scroll().last();
        self.view = match selection(self.get(C::Format)) {
            0 => View::Bitmap,
            1 => View::Binary,
            2 => View::Hex,
            3 => View::Text,
            _ => DEFAULT_VIEW,
        };
        if at_right_edge {
            self.column = usize::MAX;
        }
        self.restore_row_phase();
        set_text(self.get(C::Width), &self.width.to_string());
        self.set_enabled();
        self.layout();
        SetFocus(self.active_view());
    }

    fn view_index(&self) -> usize {
        match self.view {
            View::Bitmap => 0,
            View::Binary => 1,
            View::Hex => 2,
            View::Text => 3,
            View::HexAscii => DEFAULT_FORMAT_INDEX,
        }
    }

    unsafe fn set_format(&mut self) {
        self.stop_job();
        self.report = None;
        self.dock = false;
        self.format = view::bit_format(checked(self.get(C::Order)), checked(self.get(C::Invert)));
        self.last_hit = None;
        self.hit = None;
        self.set_enabled();
        self.layout();
        self.say("就绪");
    }

    unsafe fn toggle_mode(&mut self) {
        self.stop_job();
        self.report = None;
        self.dock = false;
        if selection(self.get(C::Mode)) == 1 {
            self.choose_frame(C::FrameGo);
            if self.document.as_ref().is_some_and(|d| d.selected.is_none()) {
                combo(self.get(C::Mode), 0);
            }
        } else if let Some(doc) = &mut self.document {
            doc.selected = None;
            self.offset = 0;
            self.frame_origin = 0;
            self.clear_marks();
            self.set_enabled();
            self.layout();
        }
    }

    unsafe fn start_find(&mut self) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        if doc.selected.is_some() || self.job.is_some() {
            return;
        }
        let input = text(self.get(C::Pattern));
        let needle = match selection(self.get(C::FindKind)) {
            1 => Pattern::from_binary(&input),
            2 => ansi_bytes(&input).and_then(Pattern::from_bytes),
            _ => Pattern::from_hex(&input),
        };
        let pattern = match needle {
            Ok(pattern) => pattern,
            Err(error) => {
                self.error(error);
                return;
            }
        };
        let start = if checked(self.get(C::Whole)) {
            0
        } else if let Some(last) = self.last_hit {
            last.saturating_add(1)
        } else {
            self.caret.unwrap_or(self.offset)
        };
        let length = pattern.bit_len() as u64;
        let align = if checked(self.get(C::Aligned)) {
            Alignment::Byte
        } else {
            Alignment::Bit
        };
        let revision = doc.history.current();
        let format = self.format;
        self.start_job("正在搜索…", move |cancel| {
            let mut file = revision.reader()?;
            let mut hit = None;
            let end = file.bit_len();
            if start < end {
                file.find_cancellable(
                    &pattern,
                    start..end,
                    format,
                    align,
                    Some(cancel),
                    |offset| {
                        hit = Some(offset);
                        Ok(false)
                    },
                )?;
            }
            Ok(JobOutput::Hit(hit, length))
        });
    }

    unsafe fn start_period(&mut self) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        if doc.selected.is_some() || self.job.is_some() {
            return;
        }
        let parse = |c, default| text(self.get(c)).trim().parse::<i32>().unwrap_or(default);
        let rows = parse(C::Rows, 32).max(3) as u64;
        let stable = parse(C::Stable, 2).max(1) as u64;
        let min = match selection(self.get(C::PeriodFrom)) {
            1 => self.width as u64,
            2 => self.width as u64 + 1,
            _ => 2,
        };
        set_text(self.get(C::Rows), &rows.to_string());
        set_text(self.get(C::Stable), &stable.to_string());
        let revision = doc.history.current();
        let start = self.frame_origin;
        let format = self.format;
        let stride = self.sample_stride();
        let max = view::max_frame_columns(self.stride) as u64;
        self.start_job("正在检测帧长…", move |cancel| {
            let mut file = revision.reader()?;
            let found = if min <= max {
                file.detect_period_cancellable(
                    start,
                    min..=max,
                    rows,
                    stable,
                    stride,
                    format,
                    Some(cancel),
                )?
            } else {
                None
            };
            Ok(JobOutput::Period(found, start))
        });
    }

    unsafe fn start_job(
        &mut self,
        message: &str,
        work: impl FnOnce(&AtomicBool) -> io::Result<JobOutput> + Send + 'static,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let (send, done) = mpsc::channel();
        if SetTimer(self.window, TIMER_JOB, 45, null_mut()) == 0 {
            self.error(io::Error::last_os_error());
            return;
        }
        let worker = match thread::Builder::new().spawn(move || {
            let _ = send.send(work(&flag));
        }) {
            Ok(worker) => worker,
            Err(error) => {
                KillTimer(self.window, TIMER_JOB);
                self.error(error);
                return;
            }
        };
        self.job = Some(Job {
            started: self.scope_lab(),
            worker,
            cancel,
            done,
        });
        self.set_enabled();
        self.say(message);
    }

    unsafe fn stop_job(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            let _ = job.worker.join();
            KillTimer(self.window, TIMER_JOB);
        }
    }

    unsafe fn finish_job(&mut self) {
        let Some(job) = self.job.as_ref() else { return };
        let outcome = match job.done.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(io::Error::other("搜索线程已停止。")),
        };
        let changed = job.started != self.scope_lab();
        self.stop_job();
        self.set_enabled();
        match outcome {
            Ok(JobOutput::Lab(_)) if changed => self.say("帧参数已变化，请重新分析。"),
            Ok(JobOutput::Lab(out)) => self.finish_lab(out),
            Ok(JobOutput::Analysis(report)) => self.show_report(report),
            Ok(JobOutput::Written(message, saved)) => {
                if saved {
                    if let Some(doc) = self.document.as_mut() {
                        doc.history.saved();
                        let name = display_path(&doc.path);
                        set_text(self.get(C::File), &name);
                        InvalidateRect(self.get(C::DocumentList), null(), 1);
                    }
                }
                self.say(&message);
            }
            Ok(JobOutput::Hit(Some(offset), length)) => {
                self.select = None;
                self.hit = Some(offset..offset + length);
                if offset < self.frame_origin {
                    self.frame_origin = 0;
                    self.offset = 0;
                }
                self.reveal(offset);
                self.last_hit = Some(offset);
                self.set_enabled();
                SendMessageW(self.get(C::Whole), BM_SETCHECK, 0, 0);
                self.refresh();
                self.say(&format!(
                    "找到匹配  ·  {}    ·    第 {offset} 位",
                    self.offsets.format(offset, false)
                ));
            }
            Ok(JobOutput::Hit(None, _)) => self.say("从当前位置开始未找到匹配。"),
            Ok(JobOutput::Period(Some(period), start)) => {
                let columns = period
                    .stable
                    .iter()
                    .take(8)
                    .map(|column| format!("{}={}", column.index, column.value))
                    .collect::<Vec<_>>()
                    .join(", ");
                if let Ok(width) = usize::try_from(period.columns) {
                    if width <= view::max_frame_columns(self.stride) {
                        let old_row = self.offset.saturating_sub(self.frame_origin) / self.pitch();
                        self.width = width;
                        self.frame_origin = start;
                        let len = self.document.as_ref().map_or(0, |doc| doc.bit_range().1);
                        let last_row =
                            len.saturating_sub(start).saturating_sub(1) / period.pitch_bits;
                        self.offset = start + old_row.min(last_row) * period.pitch_bits;
                        self.column = 0;
                        self.caret = period.stable.first().map(|column| {
                            self.offset
                                .saturating_add(column.index * self.sample_stride())
                                .min(len.saturating_sub(1))
                        });
                        self.select = None;
                        self.stable = period
                            .stable
                            .iter()
                            .map(|item| item.index as usize)
                            .collect();
                        set_text(self.get(C::Width), &width.to_string());
                        self.set_enabled();
                        self.refresh();
                    }
                }
                self.say(&format!(
                    "帧长 {} 列（{} 位）    ·    {} 个同步列    ·    {}",
                    period.columns,
                    period.pitch_bits,
                    period.stable.len(),
                    columns
                ));
            }
            Ok(JobOutput::Period(None, _)) => self.say("没有候选帧长满足同步列要求。"),
            Err(error) => self.error(error),
        }
    }
    fn sample_stride(&self) -> u64 {
        if matches!(self.view, View::Bitmap) {
            self.stride
        } else {
            1
        }
    }

    fn pitch(&self) -> u64 {
        self.width as u64 * self.sample_stride()
    }

    fn restore_row_phase(&mut self) {
        let delta = self.offset.saturating_sub(self.frame_origin);
        self.offset = self.frame_origin + delta / self.pitch() * self.pitch();
    }

    fn active_view(&self) -> Hwnd {
        self.get(if matches!(self.view, View::Bitmap) {
            C::Map
        } else {
            C::Data
        })
    }

    fn clear_marks(&mut self) {
        self.column = 0;
        self.caret = None;
        self.select = None;
        self.hit = None;
        self.last_hit = None;
        self.stable.clear();
    }

    fn chart_origin(&self) -> (i32, i32) {
        let max_address = self.document.as_ref().map_or(0, |doc| {
            let (base, len) = doc.bit_range();
            base + len.saturating_sub(1)
        });
        canvas::margin(self.dpi, self.offsets.format(max_address, false).len())
    }

    fn fit_rows(&mut self) {
        let mut rect = Rect::default();
        unsafe {
            GetClientRect(self.active_view(), &mut rect);
        }
        let (header, row) = if matches!(self.view, View::Bitmap) {
            (self.chart_origin().1, self.zoom)
        } else {
            (2, self.char_size.y)
        };
        self.rows = (rect.bottom.saturating_sub(header) / row).max(1) as usize;
    }

    fn column_slots(&self) -> usize {
        let mut rect = Rect::default();
        unsafe {
            GetClientRect(self.active_view(), &mut rect);
        }
        if matches!(self.view, View::Bitmap) {
            (rect.right.saturating_sub(self.chart_origin().0) / self.zoom).max(1) as usize
        } else {
            let chars = rect.right.saturating_sub(scale(24, self.dpi)).max(0) / self.char_size.x;
            self.view.text_columns(chars as usize, self.offsets)
        }
    }

    fn horizontal_scroll(&self) -> HorizontalScroll {
        HorizontalScroll::new(self.width, self.column_slots(), self.view.column_quantum())
    }

    unsafe fn load_chart(&mut self, base: u64, bit_len: u64) {
        let slots = self.column_slots();
        let spec = GridSpec {
            base,
            bit_len,
            top: self.offset,
            width: self.width,
            stride: self.sample_stride(),
            column: self.column,
            cols: slots.min(self.width - self.column),
            rows: self.rows,
        };
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        match Grid::load(&mut doc.raw, spec, self.format) {
            Ok(grid) => self.chart = Some(grid),
            Err(error) => {
                self.chart = None;
                self.error(error);
            }
        }
        self.rebuild_lab();
        self.paint_chart();
    }

    unsafe fn paint_chart(&self) {
        InvalidateRect(self.get(C::Bench), null(), 0);
        canvas::with(self.get(C::Map), |canvas| {
            canvas.origin = self.chart_origin();
            canvas.cell = self.zoom;
            canvas.offsets = self.offsets;
            canvas.caret = self.caret;
            canvas.guides = self.guides;
            if let Some(chart) = &self.chart {
                canvas.spec = Some(chart.spec);
                self.plot_pixels(chart, &mut canvas.pixels);
            } else {
                canvas.spec = None;
                canvas.pixels.clear();
            }
        });
    }

    unsafe fn horizontal(&mut self, code: u16) {
        let scroll = self.horizontal_scroll();
        let last = scroll.last();
        let step = self.view.column_quantum();
        let page = self.column_slots().saturating_sub(step).max(step);
        let next = match code {
            0 => self.column.saturating_sub(step),
            1 => self.column.saturating_add(step).min(last),
            2 => self.column.saturating_sub(page),
            3 => self.column.saturating_add(page).min(last),
            4 | 5 => {
                let mut info = ScrollInfo::new(SIF_TRACKPOS);
                if GetScrollInfo(self.get(C::HScroll), SB_CTL, &mut info) == 0 {
                    return;
                }
                scroll.column(info.track)
            }
            6 => 0,
            7 => last,
            _ => return,
        };
        if next != self.column {
            self.column = next;
            self.refresh();
        }
    }

    fn set_cursor_text(&self, caret: Option<u64>) {
        let value = match caret {
            Some(relative) => {
                let Some(doc) = self.document.as_ref() else {
                    return;
                };
                let absolute = doc.bit_range().0 + relative;
                let col = ((relative as i128 - self.frame_origin as i128)
                    .rem_euclid(self.pitch() as i128)
                    / self.sample_stride() as i128) as usize;
                let value = self.chart.as_ref().and_then(|chart| {
                    let relative = relative.checked_sub(chart.spec.top)?;
                    let slot = relative % chart.spec.pitch();
                    if slot % chart.spec.stride != 0 {
                        return None;
                    }
                    let x = (slot / chart.spec.stride) as usize;
                    let x = x.checked_sub(chart.spec.column)?;
                    chart
                        .value(x, (relative / chart.spec.pitch()) as usize)
                        .map(|(_, bit)| bit)
                });
                format!(
                    "{}  ·  列 {}{}",
                    self.offsets.format(absolute, false),
                    col,
                    value.map_or(String::new(), |bit| format!("  值 {bit}"))
                )
            }
            None => String::new(),
        };
        unsafe {
            set_text(self.get(C::Cursor), &value);
        }
    }

    fn reveal(&mut self, bit: u64) {
        let width = self.pitch();
        let phase = self.frame_origin;
        let relative = bit.saturating_sub(phase);
        let row_offset = phase + relative / width * width;
        let column = (relative % width / self.sample_stride()) as usize;
        let slots = self.column_slots();
        if row_offset < self.offset {
            self.offset = row_offset;
        } else if (row_offset - self.offset) / width >= self.rows as u64 {
            self.offset = row_offset
                .saturating_sub((self.rows.saturating_sub(1) as u64).saturating_mul(width));
        }
        if column < self.column {
            self.column = column;
        } else if column >= self.column.saturating_add(slots) {
            self.column = column.saturating_add(1).saturating_sub(slots);
        }
        self.caret = Some(bit);
    }

    unsafe fn move_caret(&mut self, delta: i64, extend: bool) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let (_, len) = doc.bit_range();
        if len == 0 {
            return;
        }
        let current = self.caret.unwrap_or(self.offset);
        let next = current
            .saturating_add_signed(delta)
            .clamp(self.frame_origin, len - 1);
        self.select = extend.then(|| Selection {
            first: self.select.map_or(current, |select| select.first),
            last: next,
            rect: false,
        });
        self.last_hit = None;
        self.reveal(next);
        self.set_enabled();
        self.refresh();
    }

    unsafe fn width_delta(&mut self, delta: i32) {
        let width = text(self.get(C::Width))
            .trim()
            .parse::<usize>()
            .unwrap_or(self.width);
        self.width = width
            .saturating_add_signed(delta as isize)
            .clamp(1, view::max_frame_columns(self.stride));
        self.restore_row_phase();
        set_text(self.get(C::Width), &self.width.to_string());
        self.select = None;
        self.stable.clear();
        self.last_hit = None;
        self.refresh();
    }

    unsafe fn set_alignment(&mut self) {
        let Some(caret) = self.caret else { return };
        self.offset = caret;
        self.frame_origin = caret;
        self.column = 0;
        self.select = None;
        self.stable.clear();
        self.last_hit = None;
        self.refresh();
        self.say("已将选中位设为行首");
    }

    fn zoom_index(&self) -> isize {
        ZOOM_LEVELS
            .iter()
            .position(|&zoom| zoom == self.zoom)
            .unwrap_or(3) as isize
    }

    unsafe fn set_zoom(&mut self, index: isize, anchor: Option<(i32, i32)>) {
        if self.document.is_none() || !matches!(self.view, View::Bitmap) {
            return;
        }
        let index = index.clamp(0, ZOOM_LEVELS.len() as isize - 1) as usize;
        let zoom = ZOOM_LEVELS[index];
        if self.zoom == zoom {
            return;
        }
        if let Some((x, y)) = anchor {
            let origin = self.chart_origin();
            if let (Some((x0, y0)), Some((x1, y1))) = (
                canvas::hit(x, y, self.zoom, origin),
                canvas::hit(x, y, zoom, origin),
            ) {
                let phase = self.frame_origin;
                let row = (self.offset.saturating_sub(phase) / self.pitch() + y0 as u64)
                    .saturating_sub(y1 as u64);
                let last = self
                    .document
                    .as_ref()
                    .map_or(0, |doc| doc.bit_range().1.saturating_sub(1));
                let last_row = last.saturating_sub(phase) / self.pitch();
                self.offset = phase + row.min(last_row) * self.pitch();
                self.column = (self.column + x0).saturating_sub(x1);
            }
        }
        self.zoom = zoom;
        combo(self.get(C::Zoom), index);
        self.fit_rows();
        self.set_enabled();
        self.refresh();
    }

    unsafe fn chart_event(&mut self, message: u32, keys: usize, x: i32, y: i32) {
        let from_pointer = canvas::hit(x, y, self.zoom, self.chart_origin())
            .and_then(|(x, y)| self.chart.as_ref()?.value(x, y).map(|(offset, _)| offset));
        if message == WM_LBUTTONUP {
            return;
        }
        if message == WM_RBUTTONUP {
            if let Some(bit) = from_pointer {
                if !self
                    .select
                    .is_some_and(|region| region.contains(bit, self.pitch(), self.frame_origin))
                {
                    self.caret = Some(bit);
                    self.select = None;
                    self.set_enabled();
                    self.paint_chart();
                }
                self.set_cursor_text(self.caret);
            }
            return;
        }
        let Some(bit) = from_pointer else { return };
        self.set_cursor_text(Some(bit));
        if message == WM_MOUSEMOVE && keys & 1 == 0 {
            return;
        }
        if message == WM_LBUTTONDBLCLK {
            self.caret = Some(bit);
            self.set_alignment();
            return;
        }
        if message == WM_LBUTTONDOWN {
            let first = if keys & 4 != 0 {
                self.select
                    .map_or(self.caret.unwrap_or(bit), |selection| selection.first)
            } else {
                bit
            };
            self.select = Some(Selection {
                first,
                last: bit,
                rect: GetKeyState(0x12) < 0,
            });
        } else if let Some(select) = self.select.as_mut() {
            if select.last == bit {
                return;
            }
            select.last = bit;
        }
        self.caret = Some(bit);
        self.last_hit = None;
        self.set_enabled();
        self.paint_chart();
    }

    unsafe fn copy_selection(&mut self) {
        let Some(caret) = self.caret else { return };
        let pitch = self.pitch();
        let stride = self.sample_stride();
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        let (base, len) = doc.bit_range();
        let select = self.select.unwrap_or(Selection {
            first: caret,
            last: caret,
            rect: false,
        });
        match grid::selection_text(
            &mut doc.raw,
            base,
            len,
            self.format,
            select,
            pitch,
            self.frame_origin,
            stride,
        )
        .and_then(|text| set_clipboard(self.window, &text).map(|()| text))
        {
            Ok(text) => self.say(&format!(
                "已复制 {} 位",
                text.bytes().filter(|b| *b == b'0' || *b == b'1').count()
            )),
            Err(error) => self.error(error),
        }
    }

    unsafe fn export_bitmap(&self, path: &Path) -> io::Result<()> {
        let Some(chart) = self.chart.as_ref() else {
            return Err(io::Error::other("请先打开数据文件。"));
        };
        let mut pixels = Vec::new();
        self.plot_pixels(chart, &mut pixels);
        let file = std::io::BufWriter::new(File::create(path)?);
        let mut file = file;
        grid::write_bitmap(&mut file, chart.spec.cols, chart.spec.rows, &pixels)?;
        std::io::Write::flush(&mut file)
    }

    unsafe fn tools(&mut self, show: bool) {
        self.side_open = show;
        set_text(
            self.get(C::Tools),
            if show { "收起分析" } else { "分析面板" },
        );
        self.layout();
    }

    unsafe fn mouse_wheel(&mut self, word: usize, long: isize) {
        let delta = (word >> 16) as i16 as i32;
        let keys = word as u16;
        if matches!(self.view, View::Bitmap) && keys & 8 != 0 && delta != 0 {
            let mut point = Point {
                x: signed_lo(long),
                y: signed_hi(long),
            };
            ScreenToClient(self.get(C::Map), &mut point);
            self.zoom_wheel_remainder += delta;
            let steps = self.zoom_wheel_remainder / 120;
            self.zoom_wheel_remainder %= 120;
            if steps != 0 {
                self.set_zoom(self.zoom_index() + steps as isize, Some((point.x, point.y)));
            }
        } else if keys & 4 != 0 && delta != 0 {
            self.horizontal(if delta > 0 { 2 } else { 3 });
        } else {
            self.wheel(delta);
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            self.stop_job();
            SetMenu(self.window, null_mut());
            DestroyMenu(self.menus.bar);
            for object in self.fonts.into_iter().chain([self.background, self.paper]) {
                if !object.is_null() {
                    DeleteObject(object);
                }
            }
        }
    }
}

fn scale(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
}

unsafe fn choose_path(window: Hwnd) -> io::Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32_768];
    let filter = wide("所有文件\0*.*\0二进制文件 (*.bin, *.dat, *.log)\0*.bin;*.dat;*.log\0");
    let title = wide("打开数据文件");
    let mut dialog: OpenFileName = zeroed();
    dialog.size = size_of::<OpenFileName>() as u32;
    dialog.owner = window;
    dialog.filter = filter.as_ptr();
    dialog.filter_index = 1;
    dialog.file = path.as_mut_ptr();
    dialog.max_file = path.len() as u32;
    dialog.title = title.as_ptr();
    dialog.flags = 0x0008_0000 | 0x0000_1000 | 0x0000_0800 | 0x0000_0008;
    if GetOpenFileNameW(&mut dialog) == 0 {
        let code = CommDlgExtendedError();
        return if code == 0 {
            Ok(None)
        } else {
            Err(io::Error::other(format!("文件选择窗口出错（{code:#x}）。")))
        };
    }
    let end = path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&path[..end]))))
}

unsafe fn dropped_path(handle: Handle) -> Option<PathBuf> {
    let size = DragQueryFileW(handle, 0, null_mut(), 0);
    let mut path = vec![0u16; size as usize + 1];
    let count = DragQueryFileW(handle, 0, path.as_mut_ptr(), size + 1);
    DragFinish(handle);
    (count != 0).then(|| PathBuf::from(OsString::from_wide(&path[..count as usize])))
}

unsafe fn app_ptr(window: Hwnd) -> *mut App {
    GetWindowLongPtrW(window, GWLP_USERDATA) as *mut App
}

unsafe extern "system" fn window_proc(
    window: Hwnd,
    message: u32,
    word: usize,
    long: isize,
) -> isize {
    if message == WM_MEASUREITEM && word == 0 && menu::measure(window, long as *mut MeasureItem) {
        return 1;
    }
    if message == WM_DRAWITEM && word == 0 && menu::draw(long as *const DrawItem) {
        return 1;
    }
    if message == WM_MENUCHAR {
        if let Some(result) = menu::mnemonic(long as Handle, word as u16) {
            return result;
        }
    }
    if message == WM_CREATE {
        return match App::new(window) {
            Ok(app) => {
                SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(Box::new(app)) as isize);
                0
            }
            Err(_) => -1,
        };
    }
    if message == WM_GETMINMAXINFO {
        let info = &mut *(long as *mut MinMaxInfo);
        let dpi = (GetDpiForSystem() as i32).max(96);
        info.min_track_size = Point {
            x: scale(1000, dpi),
            y: scale(670, dpi),
        };
        return 0;
    }
    if message == WM_DESTROY {
        let ptr = app_ptr(window);
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        if !ptr.is_null() {
            drop(Box::from_raw(ptr));
        }
        PostQuitMessage(0);
        return 0;
    }
    let ptr = app_ptr(window);
    if ptr.is_null() {
        return DefWindowProcW(window, message, word, long);
    }
    match message {
        0x0010 => {
            if workbench::can_close(window, true) {
                (&mut *ptr).persist();
                return DefWindowProcW(window, message, word, long);
            }
            return 0;
        }
        WM_DRAWITEM if word == BASE_ID as usize + C::Results as usize => {
            theme::result_row(&*ptr, &*(long as *const DrawItem));
            return 1;
        }
        WM_DRAWITEM if word == BASE_ID as usize + C::DocumentList as usize => {
            theme::document(&*ptr, &*(long as *const DrawItem));
            return 1;
        }
        0x0134 if long as Hwnd == (*ptr).get(C::DocumentList) => {
            SetBkColor(word as Handle, UI_BG);
            return (*ptr).background as isize;
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let control = GetDlgCtrlID(long as Hwnd) - BASE_ID;

            let muted = [C::File, C::Status, C::Details, C::Columns]
                .iter()
                .any(|c| *c as i32 == control);
            let dc = word as Handle;
            SetTextColor(dc, if muted { MUTED } else { TEXT });
            SetBkColor(dc, PAPER);
            return (*ptr).paper as isize;
        }
        WM_ERASEBKGND => {
            let mut rect = Rect::default();
            GetClientRect(window, &mut rect);
            theme::backdrop(&*ptr, word as Handle, rect);
            return 1;
        }
        WM_SIZE => (&mut *ptr).layout(),
        WM_TIMER if word == settings::SAVE_TICK => {
            if IsWindowEnabled(window) != 0 {
                (&mut *ptr).persist();
            }
        }
        0x0011 => {
            (&mut *ptr).persist();
            return 1;
        }
        WM_TIMER if word == TIMER_JOB => (&mut *ptr).finish_job(),
        WM_TIMER if word == 77 => (&mut *ptr).follow_tick(),
        WM_VSCROLL if long as Hwnd == (*ptr).get(C::Scroll) => (&mut *ptr).scroll(word as u16),
        WM_HSCROLL if long as Hwnd == (*ptr).get(C::HScroll) => (&mut *ptr).horizontal(word as u16),
        WM_MOUSEWHEEL => (&mut *ptr).mouse_wheel(word, long),
        WM_MOUSEHWHEEL => {
            (&mut *ptr).horizontal(if (word >> 16) as i16 > 0 { 3 } else { 2 });
        }
        canvas::EVENT => {
            let event = word as u16 as u32;
            let (x, y) = (signed_lo(long), signed_hi(long));
            (&mut *ptr).chart_event(event, word >> 16, x, y);
            if event == WM_RBUTTONUP {
                bitmap_menu(window, x, y);
            }
        }
        WM_DROPFILES => {
            if let Some(path) = dropped_path(word as Handle) {
                (&mut *ptr).open(&path);
            }
        }
        WM_COMMAND => {
            let command = word as u16;
            let id = i32::from(command) - BASE_ID;
            let event = (word >> 16) as u16;
            if event == 0 && command >= menu::OPEN && long == 0 {
                handle_menu(window, command);
                return 0;
            }
            if event == 0 && id >= C::Resume as i32 && id <= C::Demo as i32 {
                handle_menu(
                    window,
                    [
                        settings::CONTINUE,
                        settings::HELP,
                        settings::PREF,
                        settings::SAMPLE,
                    ][(id - C::Resume as i32) as usize],
                );
                return 0;
            }
            if event == 0 && id == C::Lab as i32 {
                labui::action(window, menu::LAB);
                return 0;
            }
            if event == 1 && id == C::Layer as i32 {
                let l = selection((*ptr).get(C::Layer)).max(0);
                labui::action(window, menu::LAYER + l as u16);
                return 0;
            }
            if event == 2 && id == C::Results as i32 {
                (&mut *ptr).visit_result();
                return 0;
            }
            if event == 0 && id >= C::ScanAll as i32 && id <= C::HideResults as i32 {
                workbench::button(window, id);
                return 0;
            }
            if event == 0 && id == C::Sidebar as i32 {
                handle_menu(window, menu::GROUP);
                return 0;
            }
            if event == 0 && (id == C::Open as i32 || id == C::Welcome as i32) {
                let result = choose_path(window);
                if let Some(app) = app_ptr(window).as_mut() {
                    match result {
                        Ok(Some(path)) => app.open(&path),
                        Err(error) => app.error(error),
                        Ok(None) => {}
                    }
                }
                return 0;
            }
            if event == 0 && id == C::Export as i32 {
                if (*ptr).chart.is_none() {
                    return 0;
                }
                let result = save_bitmap_path(window);
                if let Some(app) = app_ptr(window).as_mut() {
                    match result {
                        Ok(Some(path)) => match app.export_bitmap(&path) {
                            Ok(()) => app.say("当前位图已导出"),
                            Err(error) => app.error(error),
                        },
                        Ok(None) => {}
                        Err(error) => app.error(error),
                    }
                }
                return 0;
            }
            if event == 1 {
                if id == C::Format as i32 {
                    (&mut *ptr).set_view();
                } else if id == C::Mode as i32 {
                    (&mut *ptr).toggle_mode();
                } else if id == C::Zoom as i32 {
                    let app = &mut *ptr;
                    app.set_zoom(selection(app.get(C::Zoom)), None);
                } else if id == C::OffsetUnit as i32 {
                    (&mut *ptr).set_offset_format();
                } else if id == C::FindKind as i32 {
                    let app = &mut *ptr;
                    app.last_hit = None;
                } else if id == C::DocumentList as i32 {
                    let app = &mut *ptr;
                    let index = SendMessageW(app.get(C::DocumentList), LB_GETCURSEL, 0, 0);
                    if let Ok(index) = usize::try_from(index) {
                        app.select_document(index);
                    }
                }
                return 0;
            }
            if matches!(event, 0x0100 | 0x0200) && id != C::Data as i32 {
                theme::field_redraw(window, long as Hwnd, (*ptr).dpi);
            }
            if event == 0x0300 && id == C::Pattern as i32 {
                (*ptr).last_hit = None;
            }
            if event != 0 {
                return 0;
            }
            if id == C::Tools as i32 {
                let app = &mut *ptr;
                app.tools(!app.side_open);
            }
            if id == C::Guides as i32 {
                let app = &mut *ptr;
                app.guides = checked(app.get(C::Guides));
                app.set_enabled();
                app.paint_chart();
            }
            if id == C::ZoomLess as i32 || id == C::ZoomMore as i32 {
                let app = &mut *ptr;
                let step = if id == C::ZoomLess as i32 { -1 } else { 1 };
                app.set_zoom(app.zoom_index() + step, None);
            }
            if id == C::Align as i32 {
                (&mut *ptr).set_alignment();
            }
            if id == C::Copy as i32 {
                (&mut *ptr).copy_selection();
            }
            if id == C::WidthLess as i32 {
                (&mut *ptr).width_delta(-1);
            }
            if id == C::WidthMore as i32 {
                (&mut *ptr).width_delta(1);
            }
            if id == C::Apply as i32 {
                (&mut *ptr).jump();
            }
            if id == C::Order as i32 || id == C::Invert as i32 {
                (&mut *ptr).set_format();
            }
            if id == C::Aligned as i32 {
                (*ptr).last_hit = None;
            }
            if id == C::Find as i32 {
                (&mut *ptr).start_find();
            }
            if id == C::Period as i32 {
                (&mut *ptr).start_period();
            }
            if id == C::FrameGo as i32 {
                (&mut *ptr).choose_frame(C::FrameGo);
            }
            if id == C::FramePrev as i32 {
                (&mut *ptr).choose_frame(C::FramePrev);
            }
            if id == C::FrameNext as i32 {
                (&mut *ptr).choose_frame(C::FrameNext);
            }
            if id == C::Cancel as i32 {
                let app = &mut *ptr;
                app.stop_job();
                app.set_enabled();
                app.say("操作已取消");
            }
        }
        _ => return DefWindowProcW(window, message, word, long),
    }
    0
}

unsafe fn handle_menu(window: Hwnd, command: u16) {
    let ptr = app_ptr(window);
    if ptr.is_null() {
        return;
    }
    if (settings::PREF..=settings::RESET).contains(&command) {
        settings::command(window, command);
        return;
    }
    if (menu::LAB..menu::RECIPE + 40).contains(&command) {
        labui::action(window, command);
        return;
    }
    if (menu::SCAN..=menu::EXPORT_CSV).contains(&command) {
        workbench::action(window, command);
        return;
    }
    if matches!(command, menu::CLOSE | menu::CLOSE_ALL)
        && !workbench::can_close(window, command == menu::CLOSE_ALL)
    {
        return;
    }
    if matches!(command, menu::FIND | menu::PERIOD | menu::FRAMES) {
        let can_open = (&*ptr).job.is_none()
            && (&*ptr).document.is_some()
            && (command != menu::FRAMES || (&*ptr).has_frames())
            && (command == menu::FRAMES
                || (&*ptr)
                    .document
                    .as_ref()
                    .is_some_and(|doc| doc.selected.is_none()));
        if can_open {
            show_tool_dialog(window, command);
        }
        return;
    }
    if command == menu::OPEN {
        SendMessageW(window, WM_COMMAND, BASE_ID as usize + C::Open as usize, 0);
        return;
    }
    if command == menu::EXIT {
        SendMessageW(window, 0x0010, 0, 0);
        return;
    }
    if command == menu::ABOUT {
        MessageBoxW(
            window,
            wide("BitRaster  0.1.0\n二进制数据与比特帧查看工具").as_ptr(),
            wide("关于 BitRaster").as_ptr(),
            0x40,
        );
        return;
    }
    let app = &mut *ptr;
    let present = app.document.is_some();
    match command {
        menu::CLOSE | menu::CLOSE_ALL => app.close_documents(command == menu::CLOSE_ALL),
        menu::COPY if present => {
            if matches!(app.view, View::Bitmap) {
                app.copy_selection();
            } else {
                SendMessageW(app.get(C::Data), 0x0301, 0, 0);
            }
        }
        menu::SET_START => app.set_alignment(),
        menu::INVERT | menu::REVERSE if present => {
            let c = if command == menu::INVERT {
                C::Invert
            } else {
                C::Order
            };
            let hwnd = app.get(c);
            SendMessageW(hwnd, BM_SETCHECK, usize::from(!checked(hwnd)), 0);
            app.set_format();
        }
        menu::RULER if present => {
            app.guides = !app.guides;
            SendMessageW(app.get(C::Guides), BM_SETCHECK, usize::from(app.guides), 0);
            app.set_enabled();
            app.paint_chart();
        }
        menu::ZOOM_IN | menu::ZOOM_OUT | menu::ZOOM_RESET if present => {
            let index = app.zoom_index();
            app.set_zoom(
                match command {
                    menu::ZOOM_IN => index + 1,
                    menu::ZOOM_OUT => index - 1,
                    _ => 3,
                },
                None,
            );
        }
        menu::GROUP => {
            app.group_open = !app.group_open;
            app.set_enabled();
            app.layout();
        }
        _ if command >= menu::VIEW_FIRST
            && usize::from(command - menu::VIEW_FIRST) < menu::VIEW_LABELS.len()
            && present =>
        {
            combo(app.get(C::Format), usize::from(command - menu::VIEW_FIRST));
            app.set_view();
        }
        _ if command >= menu::RECENT_FIRST => {
            if let Some(path) = app
                .recent
                .get(usize::from(command - menu::RECENT_FIRST))
                .cloned()
            {
                app.open(&path);
            }
        }
        _ => {}
    }
    DrawMenuBar(window);
}

const TOOL_TEXT: u16 = 50;
const TOOL_AUX: u16 = 51;
const TOOL_STATUS: u16 = 52;
const TOOL_RADIO: u16 = 60;

struct ToolDialog {
    parent: Hwnd,
    command: u16,
    ran: bool,
}

unsafe fn show_tool_dialog(parent: Hwnd, command: u16) {
    use dialog::{Control, BUTTON, EDIT, INPUT, LABEL, RADIO};

    let status = |y| Control::new(LABEL, TOOL_STATUS, 0, "", [12, y, 216, 22]);
    let input = |id, x, y, width| Control::new(EDIT, id, INPUT, "", [x, y, width, 14]);
    let label = |caption, x, y, width| Control::new(LABEL, 0xffff, 0, caption, [x, y, width, 12]);
    let radio = |index, caption, x, y, width| {
        Control::new(
            BUTTON,
            TOOL_RADIO + index,
            RADIO | if index == 0 { 0x0002_0000 } else { 0 },
            caption,
            [x, y, width, 14],
        )
    };
    let ok = |caption, y| {
        Control::new(
            BUTTON,
            dialog::OK,
            WS_TABSTOP | 0x0002_0001,
            caption,
            [111, y, 54, 16],
        )
    };
    let close = |y| Control::new(BUTTON, dialog::CLOSE, WS_TABSTOP, "关闭", [173, y, 54, 16]);
    let (caption, height, controls) = match command {
        menu::FIND => (
            "查找同步字",
            110,
            vec![
                label("格式", 12, 11, 30),
                radio(0, "二进制", 47, 10, 50),
                radio(1, "十六进制", 106, 10, 60),
                radio(2, "字符", 178, 10, 48),
                label("同步字", 12, 36, 36),
                input(TOOL_TEXT, 54, 34, 173),
                status(59),
                ok("查找", 83),
                close(83),
            ],
        ),
        menu::PERIOD => (
            "搜索帧长",
            141,
            vec![
                label("搜索范围", 12, 11, 45),
                radio(0, "从头开始", 70, 9, 155),
                radio(1, "从当前帧长开始", 70, 26, 155),
                radio(2, "从下一帧长开始", 70, 43, 155),
                label("检测行数", 12, 69, 52),
                input(TOOL_TEXT, 67, 66, 40),
                label("最少同步列数", 113, 69, 66),
                input(TOOL_AUX, 184, 66, 43),
                status(91),
                ok("搜索", 114),
                close(114),
            ],
        ),
        _ => (
            "按帧号定位",
            90,
            vec![
                label("帧号", 12, 13, 35),
                input(TOOL_TEXT, 53, 10, 174),
                status(34),
                ok("查看", 64),
                close(64),
            ],
        ),
    };
    let mut state = ToolDialog {
        parent,
        command,
        ran: false,
    };
    dialog::show(
        parent,
        caption,
        [240, height],
        &controls,
        tool_dialog_proc,
        &mut state as *mut ToolDialog as isize,
    );
}

unsafe fn tool_radio(dialog: Hwnd) -> usize {
    (0..3)
        .find(|&i| checked(GetDlgItem(dialog, i32::from(TOOL_RADIO) + i as i32)))
        .unwrap_or(0)
}

unsafe extern "system" fn tool_dialog_proc(
    window: Hwnd,
    msg: u32,
    word: usize,
    long: isize,
) -> isize {
    if !matches!(msg, WM_INITDIALOG | WM_COMMAND | WM_TIMER) {
        return 0;
    }
    if msg == WM_COMMAND && word as u16 == TOOL_TEXT && word >> 16 == 0x0300 {
        let input = GetDlgItem(window, TOOL_TEXT.into());
        EnableWindow(
            GetDlgItem(window, dialog::OK.into()),
            i32::from(!text(input).trim().is_empty()),
        );
        return 1;
    }
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(window, GWLP_USERDATA, long);
    }
    let Some(state) = (GetWindowLongPtrW(window, GWLP_USERDATA) as *mut ToolDialog).as_mut() else {
        return 0;
    };
    let Some(app) = app_ptr(state.parent).as_mut() else {
        return 0;
    };
    let field = GetDlgItem(window, TOOL_TEXT.into());
    let aux = GetDlgItem(window, TOOL_AUX.into());
    let status = GetDlgItem(window, TOOL_STATUS.into());
    let run = GetDlgItem(window, dialog::OK.into());
    match msg {
        WM_INITDIALOG => {
            edit_shortcuts(field, true);
            if !aux.is_null() {
                edit_shortcuts(aux, true);
            }
            let (first, second, radio) = match state.command {
                menu::FIND => (
                    C::Pattern,
                    None,
                    Some([1, 0, 2][selection(app.get(C::FindKind)).clamp(0, 2) as usize]),
                ),
                menu::PERIOD => (
                    C::Rows,
                    Some(C::Stable),
                    Some(selection(app.get(C::PeriodFrom)).clamp(0, 2) as usize),
                ),
                _ => (C::Frame, None, None),
            };
            set_text(field, &text(app.get(first)));
            SendMessageW(
                field,
                EM_SETLIMITTEXT,
                if state.command == menu::FIND {
                    4096
                } else {
                    24
                },
                0,
            );
            if let Some(control) = second {
                set_text(aux, &text(app.get(control)));
                SendMessageW(aux, EM_SETLIMITTEXT, 8, 0);
            }
            if let Some(index) = radio {
                SendMessageW(
                    GetDlgItem(window, i32::from(TOOL_RADIO) + index as i32),
                    BM_SETCHECK,
                    1,
                    0,
                );
            }
            if state.command == menu::FRAMES {
                let count = app
                    .document
                    .as_ref()
                    .and_then(|doc| doc.frames.as_ref())
                    .map_or(0, |file| file.frame_count());
                set_text(status, &format!("共 {count} 帧，帧号从 0 开始"));
            }
            EnableWindow(run, i32::from(!text(field).trim().is_empty()));
            SetFocus(field);
            return 0;
        }
        WM_COMMAND if word as u16 == dialog::CLOSE => {
            if state.ran && app.job.is_some() {
                app.stop_job();
                app.set_enabled();
                app.say("操作已取消");
            }
            EndDialog(window, 0);
        }
        WM_COMMAND if word as u16 == dialog::OK => {
            if app.job.is_some() || text(field).trim().is_empty() {
                return 1;
            }
            match state.command {
                menu::FIND => {
                    let index = [1, 0, 2][tool_radio(window)];
                    let value = text(field);
                    if value != text(app.get(C::Pattern))
                        || selection(app.get(C::FindKind)) != index as isize
                    {
                        app.last_hit = None;
                        set_text(app.get(C::Pattern), &value);
                        combo(app.get(C::FindKind), index);
                    }
                    app.start_find();
                }
                menu::PERIOD => {
                    set_text(app.get(C::Rows), &text(field));
                    set_text(app.get(C::Stable), &text(aux));
                    combo(app.get(C::PeriodFrom), tool_radio(window));
                    app.start_period();
                    set_text(field, &text(app.get(C::Rows)));
                    set_text(aux, &text(app.get(C::Stable)));
                }
                _ => {
                    set_text(app.get(C::Frame), &text(field));
                    app.choose_frame(C::FrameGo);
                    if text(app.get(C::Status)) == "就绪" {
                        EndDialog(window, 1);
                        return 1;
                    }
                }
            }
            state.ran = true;
            set_text(status, &text(app.get(C::Status)));
            if app.job.is_some() {
                EnableWindow(run, 0);
                SetTimer(window, TIMER_JOB, 60, null_mut());
            }
        }
        WM_TIMER if word == TIMER_JOB => {
            set_text(status, &text(app.get(C::Status)));
            if app.job.is_none() {
                KillTimer(window, TIMER_JOB);
                EnableWindow(run, i32::from(!text(field).trim().is_empty()));
            }
        }
        _ => return 0,
    }
    1
}

unsafe fn shortcut(window: Hwnd, message: &Msg) -> bool {
    let ptr = app_ptr(window);
    if ptr.is_null() {
        return false;
    }
    if message.message == WM_MOUSEWHEEL && message.window == (*ptr).get(C::Data) {
        (&mut *ptr).mouse_wheel(message.word, message.long);
        return true;
    }
    if message.message != WM_KEYDOWN {
        return false;
    }
    let send_click = |c: C| {
        SendMessageW(
            window,
            WM_COMMAND,
            BASE_ID as usize + c as usize,
            (*ptr).get(c) as isize,
        );
    };
    let control = GetKeyState(0x11) < 0;
    let shift = GetKeyState(0x10) < 0;
    let data = message.window == (*ptr).active_view();
    match (control, message.word) {
        (false, 0x70) => handle_menu(window, settings::HELP),
        (true, 0xbc) => handle_menu(window, settings::PREF),
        (true, 0x4f) if shift => handle_menu(window, settings::CONTINUE),
        (false, 0x75) => handle_menu(window, menu::LAB),
        (false, 0x73) => handle_menu(window, menu::NEWFIELD),
        (true, 0x44) => handle_menu(window, menu::BOOKMARK),
        (true, 0x4d) => handle_menu(window, menu::MEASURE),
        (false, 0x71) => handle_menu(window, menu::CHANGE),
        (true, 0x45) => handle_menu(window, menu::EXTRACT),
        (true, 0x53) if shift => handle_menu(window, menu::SAVE),
        (true, 0x46) if shift => handle_menu(window, menu::SCAN),
        (true, 0x5a) if data => handle_menu(window, menu::UNDO),
        (true, 0x59) if data => handle_menu(window, menu::REDO),
        (false, 0x0d) if message.window == (*ptr).get(C::Results) => (&mut *ptr).visit_result(),
        (true, 0x4f) => send_click(C::Open),
        (true, 0x46) => handle_menu(window, menu::FIND),
        (true, 0x42) => handle_menu(window, menu::SET_START),
        (true, 0x47) => {
            let input = (*ptr).get(C::Offset);
            SetFocus(input);
            SendMessageW(input, EM_SETSEL, 0, -1);
        }
        (true, 0x43) if message.window == (*ptr).get(C::Map) => send_click(C::Copy),
        (true, 0xbb | 0x6b | 0xbd | 0x6d | 0x30 | 0x60) if message.window == (*ptr).get(C::Map) => {
            let app = &mut *ptr;
            let index = match message.word {
                0xbb | 0x6b => app.zoom_index() + 1,
                0xbd | 0x6d => app.zoom_index() - 1,
                _ => 3,
            };
            app.set_zoom(index, None);
        }
        (true, 0x31..=0x35) => {
            combo((*ptr).get(C::Format), message.word - 0x31);
            (&mut *ptr).set_view();
        }
        (false, 0x25..=0x28) if message.window == (*ptr).get(C::Map) => {
            let app = &mut *ptr;
            let width = app.pitch() as i64;
            let delta = match message.word {
                0x25 => -(app.sample_stride() as i64),
                0x26 => -width,
                0x27 => app.sample_stride() as i64,
                _ => width,
            };
            app.move_caret(delta, GetKeyState(0x10) < 0);
        }
        (false, 0x0d) if message.window == (*ptr).get(C::Map) => send_click(C::Align),
        (_, 0x1b) if (*ptr).job.is_some() => send_click(C::Cancel),
        (_, 0x1b) if message.window == (*ptr).get(C::Map) => {
            let app = &mut *ptr;
            app.select = None;
            app.paint_chart();
        }
        (false, 0x0d) => {
            let matches = |c| message.window == (*ptr).get(c);
            if matches(C::Offset) || matches(C::Width) || matches(C::Step) {
                send_click(C::Apply);
            } else if matches(C::Pattern) {
                send_click(C::Find);
            } else if matches(C::Frame) {
                send_click(C::FrameGo);
            } else if [C::Rows, C::Stable].into_iter().any(matches) {
                send_click(C::Period);
            } else {
                return false;
            }
        }
        (false, 0x21 | 0x22) if message.window == (*ptr).active_view() => {
            (&mut *ptr).scroll(if message.word == 0x21 { 2 } else { 3 });
        }
        (true, 0x24 | 0x23) if message.window == (*ptr).active_view() => {
            (&mut *ptr).scroll(if message.word == 0x24 { 6 } else { 7 });
        }
        _ => return false,
    }
    true
}

pub fn run() {
    unsafe {
        SetProcessDPIAware();
        let dpi = (GetDpiForSystem() as i32).max(96);
        let instance = GetModuleHandleW(null());
        let class_name = wide("BitRasterWindow");
        let class = WndClass {
            style: 0,
            callback: window_proc,
            extra_class: 0,
            extra_window: 0,
            instance,
            icon: LoadIconW(instance, 101usize as *const u16),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            background: (5 + 1) as Handle,
            menu: null(),
            name: class_name.as_ptr(),
        };
        if !canvas::register(instance) || RegisterClassW(&class) == 0 {
            show_error(null_mut(), "无法注册应用窗口。");
            return;
        }
        // Size the normal window within the work area, even if the shell
        // substitutes its own startup show command for SW_SHOWMAXIMIZED.
        let (width, height) = (scale(1250, dpi), scale(780, dpi));
        let mut work = Rect::default();
        if SystemParametersInfoW(0x0030, 0, &mut work, 0) == 0
            || work.right <= work.left
            || work.bottom <= work.top
        {
            work = Rect {
                left: 0,
                top: 0,
                right: GetSystemMetrics(0),
                bottom: GetSystemMetrics(1),
            };
        }
        let (available_w, available_h) = (work.right - work.left, work.bottom - work.top);
        let oversized = width > available_w || height > available_h;
        let (x, y, w, h) = if oversized {
            let w = width.min(available_w);
            let h = height.min(available_h);
            (
                work.left + (available_w - w) / 2,
                work.top + (available_h - h) / 2,
                w,
                h,
            )
        } else {
            (CW_USEDEFAULT, CW_USEDEFAULT, width, height)
        };
        let window = CreateWindowExW(
            0x0001_0000,
            class_name.as_ptr(),
            wide("BitRaster").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if window.is_null() {
            show_error(null_mut(), "无法创建应用窗口。");
            return;
        }
        let maximize = (&*app_ptr(window)).restore_size(&work).unwrap_or(oversized);
        ShowWindow(window, SW_SHOW);
        if maximize {
            ShowWindow(window, 3);
        }
        UpdateWindow(window);
        if let Some(path) = std::env::args_os().nth(1) {
            if let Some(app) = app_ptr(window).as_mut() {
                app.open(Path::new(&path));
            }
        } else {
            (&mut *app_ptr(window)).resume_last(true);
        }
        let mut message = MaybeUninit::<Msg>::uninit();
        while GetMessageW(message.as_mut_ptr(), null_mut(), 0, 0) > 0 {
            let message = message.assume_init_mut();
            if !shortcut(window, message) {
                if matches!(message.message, WM_KEYDOWN)
                    && message.word == 9
                    && IsDialogMessageW(window, message) != 0
                {
                    continue;
                }
                TranslateMessage(message);
                DispatchMessageW(message);
            }
        }
    }
}

unsafe fn set_clipboard(window: Hwnd, value: &str) -> io::Result<()> {
    let value = wide(value);
    let allocation = GlobalAlloc(2, value.len() * size_of::<u16>());
    if allocation.is_null() {
        return Err(io::Error::last_os_error());
    }
    let locked = GlobalLock(allocation).cast::<u16>();
    if locked.is_null() {
        let error = io::Error::last_os_error();
        GlobalFree(allocation);
        return Err(error);
    }
    locked.copy_from_nonoverlapping(value.as_ptr(), value.len());
    GlobalUnlock(allocation);
    if OpenClipboard(window) == 0 {
        let error = io::Error::last_os_error();
        GlobalFree(allocation);
        return Err(error);
    }
    let result = if EmptyClipboard() != 0 && !SetClipboardData(13, allocation).is_null() {
        Ok(())
    } else {
        let error = io::Error::last_os_error();
        GlobalFree(allocation);
        Err(error)
    };
    CloseClipboard();
    result
}

unsafe fn save_bitmap_path(window: Hwnd) -> io::Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32_768];
    let name = wide("bit-map.bmp");
    path[..name.len()].copy_from_slice(&name);
    let filter = wide("位图文件 (*.bmp)\0*.bmp\0");
    let title = wide("导出当前位图");
    let extension = wide("bmp");
    let mut dialog: OpenFileName = zeroed();
    dialog.size = size_of::<OpenFileName>() as u32;
    dialog.owner = window;
    dialog.filter = filter.as_ptr();
    dialog.filter_index = 1;
    dialog.file = path.as_mut_ptr();
    dialog.max_file = path.len() as u32;
    dialog.title = title.as_ptr();
    dialog.default_extension = extension.as_ptr();
    dialog.flags = 0x0008_0000 | 0x0000_0800 | 0x0000_0008 | 2;
    if GetSaveFileNameW(&mut dialog) == 0 {
        let code = CommDlgExtendedError();
        return if code == 0 {
            Ok(None)
        } else {
            Err(io::Error::other(format!("保存窗口出错（{code:#x}）。")))
        };
    }
    let end = path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&path[..end]))))
}

unsafe fn bitmap_menu(window: Hwnd, x: i32, y: i32) {
    let Some(app) = app_ptr(window).as_ref() else {
        return;
    };
    if app.caret.is_none() {
        return;
    }
    let map = app.get(C::Map);
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    for (item, caption) in [
        (C::Align, "设为行首"),
        (C::Copy, "复制位串"),
        (C::Export, "导出当前位图…"),
    ] {
        AppendMenuW(
            menu,
            0,
            BASE_ID as usize + item as usize,
            wide(caption).as_ptr(),
        );
    }
    AppendMenuW(
        menu,
        0,
        menu::CHANGE as usize,
        wide("编辑位串 / HEX…").as_ptr(),
    );
    AppendMenuW(menu, 0, menu::EXTRACT as usize, wide("提取选区…").as_ptr());
    for (id, title) in [
        (menu::NEWFIELD, "定义为字段…"),
        (menu::MEASURE, "测量选区…"),
        (menu::BASE, "当前帧设为基准"),
        (menu::BOOKMARK, "添加书签…"),
        (menu::CHAIN, "变换预览…"),
    ] {
        AppendMenuW(menu, 0, id as usize, wide(title).as_ptr());
    }
    let mut screen = Point { x, y };
    ClientToScreen(map, &mut screen);
    let item = TrackPopupMenu(menu, 0x0102, screen.x, screen.y, 0, window, null());
    DestroyMenu(menu);
    if item != 0 {
        SendMessageW(window, WM_COMMAND, item as usize, 0);
    }
}
