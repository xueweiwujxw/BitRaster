use std::ffi::c_void;

pub type Handle = *mut c_void;
pub type Hwnd = Handle;
pub const VIEWER_FONT: &str = "Consolas";

pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00cf_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const CW_USEDEFAULT: i32 = i32::MIN;

pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETTEXT: u32 = 0x000c;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_INITDIALOG: u32 = 0x0110;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_DRAWITEM: u32 = 0x002b;
pub const WM_MEASUREITEM: u32 = 0x002c;
pub const WM_MENUCHAR: u32 = 0x0120;
pub const WM_VSCROLL: u32 = 0x0115;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_MOUSEWHEEL: u32 = 0x020a;
pub const WM_DROPFILES: u32 = 0x0233;
pub const GWLP_USERDATA: i32 = -21;

pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_SETCURSEL: u32 = 0x014e;
pub const CB_SETITEMHEIGHT: u32 = 0x0153;
pub const BM_GETCHECK: u32 = 0x00f0;
pub const EM_SETMARGINS: u32 = 0x00d3;
pub const EM_SETLIMITTEXT: u32 = 0x00c5;
const EM_GETSEL: u32 = 0x00b0;
pub const EM_SETSEL: u32 = 0x00b1;
const EM_REPLACESEL: u32 = 0x00c2;
pub const SB_CTL: i32 = 2;
pub const SIF_RANGE: u32 = 1;
pub const SIF_PAGE: u32 = 2;
pub const SIF_POS: u32 = 4;
pub const SIF_TRACKPOS: u32 = 16;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct MinMaxInfo {
    pub reserved: Point,
    pub max_size: Point,
    pub max_position: Point,
    pub min_track_size: Point,
    pub max_track_size: Point,
}

#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MenuItemInfo {
    pub size: u32,
    pub mask: u32,
    pub kind: u32,
    pub state: u32,
    pub id: u32,
    pub submenu: Handle,
    pub checked: Handle,
    pub unchecked: Handle,
    pub data: usize,
    pub text: *mut u16,
    pub chars: u32,
    pub bitmap: Handle,
}

#[repr(C)]
pub struct MeasureItem {
    pub kind: u32,
    pub control: u32,
    pub item: u32,
    pub width: u32,
    pub height: u32,
    pub data: usize,
}

#[repr(C)]
pub struct DrawItem {
    pub kind: u32,
    pub control: u32,
    pub item: u32,
    pub action: u32,
    pub state: u32,
    pub menu: Handle,
    pub dc: Handle,
    pub rect: Rect,
    pub data: usize,
}

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub callback: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    pub extra_class: i32,
    pub extra_window: i32,
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub background: Handle,
    pub menu: *const u16,
    pub name: *const u16,
}

#[repr(C)]
pub struct Msg {
    pub window: Hwnd,
    pub message: u32,
    pub word: usize,
    pub long: isize,
    pub time: u32,
    pub point: Point,
    pub private: u32,
}

#[repr(C)]
pub struct ScrollInfo {
    pub size: u32,
    pub mask: u32,
    pub min: i32,
    pub max: i32,
    pub page: u32,
    pub position: i32,
    pub track: i32,
}

impl ScrollInfo {
    pub fn new(mask: u32) -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            mask,
            min: 0,
            max: 0,
            page: 0,
            position: 0,
            track: 0,
        }
    }
}

#[repr(C)]
pub struct OpenFileName {
    pub size: u32,
    pub owner: Hwnd,
    pub instance: Handle,
    pub filter: *const u16,
    pub custom_filter: *mut u16,
    pub max_filter: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub max_file: u32,
    pub file_title: *mut u16,
    pub max_file_title: u32,
    pub initial_dir: *const u16,
    pub title: *const u16,
    pub flags: u32,
    pub file_offset: u16,
    pub extension_offset: u16,
    pub default_extension: *const u16,
    pub custom_data: isize,
    pub hook: Handle,
    pub template: *const u16,
    pub reserved_ptr: Handle,
    pub reserved: u32,
    pub flags_ex: u32,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    fn WideCharToMultiByte(
        codepage: u32,
        flags: u32,
        input: *const u16,
        count: i32,
        output: *mut u8,
        capacity: i32,
        replacement: *const u8,
        used_replacement: *mut i32,
    ) -> i32;
}

pub fn ansi_bytes(text: &str) -> std::io::Result<Vec<u8>> {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.is_empty() {
        return Ok(Vec::new());
    }
    unsafe {
        let size = WideCharToMultiByte(
            0,
            0,
            utf16.as_ptr(),
            utf16.len() as i32,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
            std::ptr::null_mut(),
        );
        if size <= 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut bytes = vec![0; size as usize];
        if WideCharToMultiByte(
            0,
            0,
            utf16.as_ptr(),
            utf16.len() as i32,
            bytes.as_mut_ptr(),
            size,
            std::ptr::null(),
            std::ptr::null_mut(),
        ) != size
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(bytes)
    }
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(class: *const WndClass) -> u16;
    pub fn LoadIconW(instance: Handle, name: *const u16) -> Handle;
    pub fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    pub fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        text: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Hwnd;
    pub fn DefWindowProcW(w: Hwnd, m: u32, wp: usize, lp: isize) -> isize;
    pub fn GetMessageW(message: *mut Msg, w: Hwnd, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(message: *const Msg) -> i32;
    pub fn DispatchMessageW(message: *const Msg) -> isize;
    pub fn IsDialogMessageW(w: Hwnd, message: *mut Msg) -> i32;
    pub fn IsWindowEnabled(w: Hwnd) -> i32;
    pub fn ShowWindow(w: Hwnd, command: i32) -> i32;
    pub fn UpdateWindow(w: Hwnd) -> i32;
    pub fn MoveWindow(w: Hwnd, x: i32, y: i32, width: i32, height: i32, repaint: i32) -> i32;
    pub fn GetClientRect(w: Hwnd, rect: *mut Rect) -> i32;
    pub fn SetWindowLongPtrW(w: Hwnd, index: i32, value: isize) -> isize;
    pub fn GetWindowLongPtrW(w: Hwnd, index: i32) -> isize;
    pub fn GetWindowTextLengthW(w: Hwnd) -> i32;
    pub fn GetWindowTextW(w: Hwnd, buffer: *mut u16, size: i32) -> i32;
    pub fn SendMessageW(w: Hwnd, m: u32, wp: usize, lp: isize) -> isize;
    pub fn EnableWindow(w: Hwnd, enable: i32) -> i32;
    pub fn GetDlgCtrlID(w: Hwnd) -> i32;
    pub fn GetDlgItem(w: Hwnd, id: i32) -> Hwnd;
    pub fn SetMenu(w: Hwnd, menu: Handle) -> i32;
    pub fn CreateMenu() -> Handle;
    pub fn DrawMenuBar(w: Hwnd) -> i32;
    pub fn EnableMenuItem(menu: Handle, item: u32, flags: u32) -> u32;
    pub fn CheckMenuItem(menu: Handle, item: u32, flags: u32) -> u32;
    pub fn RemoveMenu(menu: Handle, item: u32, flags: u32) -> i32;
    pub fn GetMenuItemCount(menu: Handle) -> i32;
    pub fn GetMenuItemInfoW(
        menu: Handle,
        item: u32,
        by_position: i32,
        info: *mut MenuItemInfo,
    ) -> i32;
    pub fn SetMenuItemInfoW(
        menu: Handle,
        item: u32,
        by_position: i32,
        info: *const MenuItemInfo,
    ) -> i32;
    pub fn GetSysColor(index: i32) -> u32;
    pub fn GetSysColorBrush(index: i32) -> Handle;
    pub fn DrawTextW(dc: Handle, text: *const u16, count: i32, rect: *mut Rect, format: u32)
        -> i32;
    pub fn GetDC(window: Hwnd) -> Handle;
    pub fn ReleaseDC(window: Hwnd, dc: Handle) -> i32;
    pub fn DialogBoxIndirectParamW(
        instance: Handle,
        template: *const u32,
        owner: Hwnd,
        callback: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
        data: isize,
    ) -> isize;
    pub fn EndDialog(w: Hwnd, result: isize) -> i32;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn SetFocus(w: Hwnd) -> Hwnd;
    pub fn InvalidateRect(w: Hwnd, rect: *const Rect, erase: i32) -> i32;
    pub fn PostQuitMessage(status: i32);
    pub fn SetTimer(w: Hwnd, id: usize, interval: u32, callback: Handle) -> usize;
    pub fn KillTimer(w: Hwnd, id: usize) -> i32;
    pub fn SetScrollInfo(w: Hwnd, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
    pub fn GetScrollInfo(w: Hwnd, bar: i32, info: *mut ScrollInfo) -> i32;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, out: *mut Rect, flags: u32) -> i32;
    pub fn SetProcessDPIAware() -> i32;
    pub fn GetDpiForSystem() -> u32;
    pub fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    pub fn MessageBoxW(w: Hwnd, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateSolidBrush(color: u32) -> Handle;
    pub fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub fn SetBkColor(dc: Handle, color: u32) -> u32;
    pub fn DeleteObject(object: Handle) -> i32;

    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(dialog: *mut OpenFileName) -> i32;
    pub fn CommDlgExtendedError() -> u32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn DragAcceptFiles(w: Hwnd, accept: i32);
    pub fn DragQueryFileW(drop: Handle, index: u32, path: *mut u16, len: u32) -> u32;
    pub fn DragFinish(drop: Handle);
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub const fn color(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}

pub unsafe fn set_text(w: Hwnd, text: &str) {
    SendMessageW(w, WM_SETTEXT, 0, wide(text).as_ptr() as isize);
}

pub unsafe fn text(w: Hwnd) -> String {
    let size = GetWindowTextLengthW(w).max(0) as usize + 1;
    let mut buffer = vec![0; size];
    let count = GetWindowTextW(w, buffer.as_mut_ptr(), size as i32).max(0) as usize;
    String::from_utf16_lossy(&buffer[..count])
}

type SubclassProc = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;

#[link(name = "comctl32")]
extern "system" {
    pub fn SetWindowSubclass(window: Hwnd, proc: SubclassProc, id: usize, data: usize) -> i32;
    pub fn RemoveWindowSubclass(window: Hwnd, proc: SubclassProc, id: usize) -> i32;
    pub fn DefSubclassProc(window: Hwnd, message: u32, word: usize, long: isize) -> isize;
}

pub unsafe fn edit_shortcuts(window: Hwnd, editable: bool) -> bool {
    SetWindowSubclass(window, edit_proc, 1, usize::from(editable)) != 0
}

unsafe extern "system" fn edit_proc(
    window: Hwnd,
    message: u32,
    word: usize,
    long: isize,
    id: usize,
    editable: usize,
) -> isize {
    if message == WM_NCDESTROY {
        RemoveWindowSubclass(window, edit_proc, id);
    } else if message == WM_KEYDOWN
        && GetKeyState(0x11) < 0
        && GetKeyState(0x12) >= 0
        && GetKeyState(0x10) >= 0
    {
        match word {
            0x41 => {
                SendMessageW(window, EM_SETSEL, 0, -1);
                return 0;
            }
            0x43 => {
                SendMessageW(window, 0x0301, 0, 0);
                return 0;
            }
            0x58 | 0x56 | 0x5a if editable != 0 => {
                let command = match word {
                    0x58 => 0x0300,
                    0x56 => 0x0302,
                    _ => 0x00c7,
                };
                SendMessageW(window, command, 0, 0);
                return 0;
            }
            0x08 | 0x2e if editable != 0 => {
                delete_word(window, word == 0x08);
                return 0;
            }
            _ => {}
        }
    } else if message == WM_CHAR && matches!(word, 1 | 3 | 22 | 24 | 26 | 127) {
        return 0;
    }
    DefSubclassProc(window, message, word, long)
}

unsafe fn delete_word(window: Hwnd, backward: bool) {
    let mut first = 0u32;
    let mut last = 0u32;
    SendMessageW(
        window,
        EM_GETSEL,
        &mut first as *mut u32 as usize,
        &mut last as *mut u32 as isize,
    );
    let units: Vec<u16> = text(window).encode_utf16().collect();
    let (mut first, mut last) = (
        (first as usize).min(units.len()),
        (last as usize).min(units.len()),
    );
    let space = |unit| char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace);
    if first == last {
        if backward {
            let previous = units[..first].iter().rev().copied();
            let spaces = previous.clone().take_while(|&unit| space(unit)).count();
            let word = previous
                .skip(spaces)
                .take_while(|&unit| !space(unit))
                .count();
            first -= spaces + word;
        } else {
            let next = units[last..].iter().copied();
            let word = next.clone().take_while(|&unit| !space(unit)).count();
            let spaces = next.skip(word).take_while(|&unit| space(unit)).count();
            last += word + spaces;
        }
    }
    if first != last {
        let empty = [0u16];
        SendMessageW(window, EM_SETSEL, first, last as isize);
        SendMessageW(window, EM_REPLACESEL, 1, empty.as_ptr() as isize);
    }
}

pub unsafe fn combo(w: Hwnd, index: usize) {
    SendMessageW(w, CB_SETCURSEL, index, 0);
}

pub unsafe fn selection(w: Hwnd) -> isize {
    SendMessageW(w, CB_GETCURSEL, 0, 0)
}

pub unsafe fn checked(w: Hwnd) -> bool {
    SendMessageW(w, BM_GETCHECK, 0, 0) == 1
}

pub unsafe fn show_error(window: Hwnd, message: &str) {
    let caption = wide("BitRaster");
    let message = wide(message);
    MessageBoxW(window, message.as_ptr(), caption.as_ptr(), 0x30);
}

pub const WM_PAINT: u32 = 0x000f;
pub const WM_NCDESTROY: u32 = 0x0082;
pub const WM_HSCROLL: u32 = 0x0114;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSEHWHEEL: u32 = 0x020e;
pub const WM_APP: u32 = 0x8000;
pub const SW_HIDE: i32 = 0;

#[repr(C)]
pub struct PaintStruct {
    pub dc: Handle,
    pub erase: i32,
    pub rect: Rect,
    pub restore: i32,
    pub update: i32,
    pub reserved: [u8; 32],
}

#[repr(C)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub image_size: u32,
    pub x_resolution: i32,
    pub y_resolution: i32,
    pub colors_used: u32,
    pub important_colors: u32,
}

#[link(name = "user32")]
extern "system" {
    pub fn BeginPaint(w: Hwnd, paint: *mut PaintStruct) -> Handle;
    pub fn EndPaint(w: Hwnd, paint: *const PaintStruct) -> i32;
    pub fn FrameRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    pub fn GetParent(w: Hwnd) -> Hwnd;
    pub fn SetCapture(w: Hwnd) -> Hwnd;
    pub fn ReleaseCapture() -> i32;
    pub fn ClientToScreen(w: Hwnd, point: *mut Point) -> i32;
    pub fn ScreenToClient(w: Hwnd, point: *mut Point) -> i32;
    pub fn CreatePopupMenu() -> Handle;
    pub fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        window: Hwnd,
        exclusion: *const Rect,
    ) -> i32;
    pub fn DestroyMenu(menu: Handle) -> i32;
    pub fn OpenClipboard(window: Hwnd) -> i32;
    pub fn EmptyClipboard() -> i32;
    pub fn SetClipboardData(format: u32, data: Handle) -> Handle;
    pub fn CloseClipboard() -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetTextFaceW(dc: Handle, count: i32, family: *mut u16) -> i32;
    pub fn GetTextExtentPoint32W(dc: Handle, text: *const u16, count: i32, size: *mut Point)
        -> i32;
    pub fn SelectObject(dc: Handle, object: Handle) -> Handle;
    pub fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    pub fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;
    pub fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        source_x: i32,
        source_y: i32,
        source_w: i32,
        source_h: i32,
        bits: *const c_void,
        bmi: *const BitmapInfoHeader,
        usage: u32,
        operation: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    pub fn GlobalLock(object: Handle) -> Handle;
    pub fn GlobalUnlock(object: Handle) -> i32;
    pub fn GlobalFree(object: Handle) -> Handle;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetSaveFileNameW(dialog: *mut OpenFileName) -> i32;
}

pub fn signed_lo(value: isize) -> i32 {
    value as i16 as i32
}
pub fn signed_hi(value: isize) -> i32 {
    (value >> 16) as i16 as i32
}

// Prefer a locally installed CJK family for the interface.
pub unsafe fn ui_family() -> &'static str {
    static NAME: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        for family in [
            "Microsoft YaHei UI",
            "Microsoft YaHei",
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "SimSun",
            "DengXian",
            "Noto Sans CJK JP",
        ] {
            let f = CreateFontW(
                -14,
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
                wide(family).as_ptr(),
            );
            if f.is_null() {
                continue;
            }
            let dc = GetDC(std::ptr::null_mut());
            let old = SelectObject(dc, f);
            let mut name = [0u16; 64];
            GetTextFaceW(dc, 64, name.as_mut_ptr());
            SelectObject(dc, old);
            DeleteObject(f);
            ReleaseDC(std::ptr::null_mut(), dc);
            let count = name.iter().position(|&ch| ch == 0).unwrap_or(name.len());
            let face = String::from_utf16_lossy(&name[..count]);
            if face.eq_ignore_ascii_case(family) || face.starts_with("微软雅黑") {
                return family;
            }
        }
        "Segoe UI"
    })
}
