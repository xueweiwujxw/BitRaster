// The real Win32 controls retain input, focus, accessibility and notifications.
// Paint only their surfaces. Data pixels never go through the UI palette.
use super::*;
const BLUE: u32 = color(35, 93, 207);
const DARK: u32 = color(23, 72, 171);
const TINT: u32 = color(227, 237, 255);
const LINE: u32 = color(222, 229, 239);
const EDGE: u32 = color(198, 209, 223);
const DIM: u32 = color(138, 152, 173);
const HOVER: u32 = color(239, 244, 252);
const PALE: u32 = color(241, 245, 251);
const CENTER: u32 = 1;
const RIGHT: u32 = 2;
const PATH: u32 = 0x4000;
const END: u32 = 0x8000;
#[link(name = "user32")]
extern "system" {
    fn GetFocus() -> Hwnd;
    fn IsWindowEnabled(w: Hwnd) -> i32;
    fn IsWindowVisible(w: Hwnd) -> i32;
    fn GetWindowRect(w: Hwnd, r: *mut Rect) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn TrackMouseEvent(t: *mut Track) -> i32;
}
#[repr(C)]
struct Track {
    size: u32,
    flags: u32,
    win: Hwnd,
    time: u32,
}
#[link(name = "gdi32")]
extern "system" {
    fn RoundRect(dc: Handle, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    fn CreatePen(style: i32, w: i32, c: u32) -> Handle;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
    fn BitBlt(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        from: Handle,
        sx: i32,
        sy: i32,
        op: u32,
    ) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
}
pub fn rail(w: i32, show: bool) -> i32 {
    if show {
        (w / 6).clamp(185, 224)
    } else {
        0
    }
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn fill(dc: Handle, r: Rect, c: u32) {
    let b = CreateSolidBrush(c);
    FillRect(dc, &r, b);
    DeleteObject(b);
}
unsafe fn rounded(dc: Handle, r: Rect, d: i32, bg: u32, edge: u32) {
    let brush = CreateSolidBrush(bg);
    let pen = CreatePen(0, 1, edge);
    let old_b = SelectObject(dc, brush);
    let old_p = SelectObject(dc, pen);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, d, d);
    SelectObject(dc, old_p);
    SelectObject(dc, old_b);
    DeleteObject(pen);
    DeleteObject(brush);
}
unsafe fn label(dc: Handle, font: Handle, mut r: Rect, s: &str, c: u32, flags: u32) {
    let prev = SelectObject(dc, font);
    SetBkMode(dc, 1);
    SetTextColor(dc, c);
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, 4 | 32 | 0x800 | flags);
    SelectObject(dc, prev);
}
#[derive(Clone, Copy)]
enum Icon {
    Sidebar,
    Folder,
    Panel,
    Align,
    Copy,
    Export,
    Tick,
    Down,
    File,
    Search,
    Signal,
    Grid,
    Minus,
    Plus,
}
impl Icon {
    fn segments(self) -> &'static [(i32, i32, i32, i32)] {
        match self {
            Self::Sidebar => &[
                (2, 3, 16, 3),
                (16, 3, 16, 15),
                (16, 15, 2, 15),
                (2, 15, 2, 3),
                (7, 3, 7, 15),
            ],
            Self::Folder => &[
                (2, 14, 2, 3),
                (2, 3, 7, 3),
                (7, 3, 9, 5),
                (9, 5, 15, 5),
                (15, 5, 15, 8),
                (2, 14, 15, 14),
                (15, 14, 17, 8),
                (17, 8, 5, 8),
                (5, 8, 2, 14),
            ],
            Self::Panel => &[
                (2, 3, 16, 3),
                (16, 3, 16, 15),
                (16, 15, 2, 15),
                (2, 15, 2, 3),
                (11, 3, 11, 15),
                (4, 11, 4, 9),
                (6, 11, 6, 7),
                (8, 11, 8, 8),
            ],
            Self::Align => &[(3, 2, 3, 16), (6, 9, 16, 9), (6, 9, 10, 5), (6, 9, 10, 13)],
            Self::Copy => &[
                (2, 11, 2, 2),
                (2, 2, 11, 2),
                (6, 6, 15, 6),
                (15, 6, 15, 16),
                (15, 16, 6, 16),
                (6, 16, 6, 6),
            ],
            Self::Export => &[
                (9, 2, 9, 11),
                (5, 7, 9, 11),
                (13, 7, 9, 11),
                (2, 12, 2, 15),
                (2, 15, 16, 15),
                (16, 15, 16, 12),
            ],
            Self::Tick => &[(4, 9, 8, 13), (8, 13, 15, 5)],
            Self::Down => &[(5, 7, 9, 11), (9, 11, 13, 7)],
            Self::File => &[
                (3, 2, 11, 2),
                (11, 2, 15, 6),
                (15, 6, 15, 16),
                (15, 16, 3, 16),
                (3, 16, 3, 2),
                (11, 2, 11, 6),
                (11, 6, 15, 6),
                (6, 9, 12, 9),
                (6, 12, 10, 12),
            ],
            Self::Search => &[
                (5, 2, 10, 2),
                (10, 2, 13, 5),
                (13, 5, 13, 10),
                (13, 10, 10, 13),
                (10, 13, 5, 13),
                (5, 13, 2, 10),
                (2, 10, 2, 5),
                (2, 5, 5, 2),
                (12, 12, 16, 16),
            ],
            Self::Signal => &[
                (1, 10, 4, 10),
                (4, 10, 4, 5),
                (4, 5, 9, 5),
                (9, 5, 9, 13),
                (9, 13, 14, 13),
                (14, 13, 14, 8),
                (14, 8, 17, 8),
            ],
            Self::Grid => &[
                (2, 2, 16, 2),
                (16, 2, 16, 16),
                (16, 16, 2, 16),
                (2, 16, 2, 2),
                (9, 2, 9, 16),
                (2, 9, 16, 9),
            ],
            Self::Minus => &[(4, 9, 14, 9)],
            Self::Plus => &[(4, 9, 14, 9), (9, 4, 9, 14)],
        }
    }
}
// Antialias the short line icons directly at the current DPI, with round caps.
unsafe fn icon(dc: Handle, kind: Icon, x: i32, cy: i32, size: i32, ink: u32, bg: u32) {
    let mut pixels = Vec::with_capacity((size * size) as usize);
    let unit = size as f32 / 18.;
    let stroke = if matches!(kind, Icon::Tick) { 1.1 } else { 0.8 };
    for y in 0..size {
        for x in 0..size {
            let (u, v) = ((x as f32 + 0.5) / unit, (y as f32 + 0.5) / unit);
            let mut dist = 1e5_f32;
            for &(a, b, c, d) in kind.segments() {
                let (dx, dy) = ((c - a) as f32, (d - b) as f32);
                let (px, py) = (u - a as f32, v - b as f32);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                dist = dist.min((px - t * dx).powi(2) + (py - t * dy).powi(2));
            }
            let alpha = (((stroke - dist.sqrt()) * unit + 0.5).clamp(0., 1.) * 255.) as u32;
            let mix = |i: u32| {
                (((ink >> i) & 255) * alpha + ((bg >> i) & 255) * (255 - alpha) + 127) / 255
            };
            pixels.push((mix(0) << 16) | (mix(8) << 8) | mix(16));
        }
    }
    let info = BitmapInfoHeader {
        size: size_of::<BitmapInfoHeader>() as u32,
        width: size,
        height: -size,
        planes: 1,
        bit_count: 32,
        ..zeroed()
    };
    StretchDIBits(
        dc,
        x,
        cy - size / 2,
        size,
        size,
        0,
        0,
        size,
        size,
        pixels.as_ptr().cast(),
        &info,
        0,
        0xcc0020,
    );
}

unsafe fn field_rect(parent: Hwnd, child: Hwnd, dpi: i32) -> Rect {
    let mut r = Rect::default();
    GetWindowRect(child, &mut r);
    let mut pt = Point {
        x: r.left,
        y: r.top,
    };
    ScreenToClient(parent, &mut pt);
    let dx = scale(7, dpi);
    let dy = scale(5, dpi);
    rect(
        pt.x - dx,
        pt.y - dy,
        r.right - r.left + 2 * dx,
        r.bottom - r.top + 2 * dy,
    )
}
pub unsafe fn field_redraw(parent: Hwnd, child: Hwnd, dpi: i32) {
    let r = field_rect(parent, child, dpi);
    InvalidateRect(parent, &r, 1);
}
pub unsafe fn backdrop(app: &App, dc: Handle, area: Rect) {
    let s = |n| scale(n, app.dpi);
    let w = area.right;
    let h = area.bottom;
    let left = s(rail(w * 96 / app.dpi, app.group_open));
    let bottom = h - s(32);
    let right = if app.side_open { w - s(288) } else { w };
    let bitmap = matches!(app.view, View::Bitmap);
    fill(dc, area, PAPER);
    if left > 0 {
        fill(dc, rect(0, s(54), left, bottom - s(54)), UI_BG);
        fill(dc, rect(left - 1, s(54), 1, bottom - s(54)), LINE);
    }
    fill(dc, rect(0, s(54), w, 1), LINE);
    fill(dc, rect(0, bottom, w, 1), LINE);
    if app.document.is_none() {
        let cx = (left + right) / 2;
        let cy = (h + s(22)) / 2;
        rounded(
            dc,
            rect(cx - s(28), cy - s(91), s(56), s(56)),
            s(24),
            TINT,
            TINT,
        );
        icon(dc, Icon::Signal, cx - s(16), cy - s(63), s(32), BLUE, TINT);
        label(
            dc,
            app.fonts[5],
            rect(left, cy - s(22), right - left, s(32)),
            "拖入文件开始查看",
            TEXT,
            CENTER,
        );
        label(
            dc,
            app.fonts[0],
            rect(left, cy + s(10), right - left, s(24)),
            &app.recent
                .first()
                .and_then(|p| p.file_name())
                .map(|name| format!("上次打开    {}", name.to_string_lossy()))
                .unwrap_or_else(|| "Ctrl+O 打开文件    ·    首次使用可以从示例开始".into()),
            MUTED,
            CENTER,
        );
        return;
    }
    fill(dc, rect(left, s(105), w - left, 1), LINE);
    if app.dock && app.report.is_some() {
        fill(dc, rect(left, h - s(255), right - left, 1), EDGE);
    }
    if !bitmap {
        fill(dc, rect(left, s(106), right - left, s(32)), PALE);
    }
    if app.side_open {
        let t = s(if bitmap { 150 } else { 106 });
        fill(dc, rect(right, t, w - right, bottom - t), UI_BG);
        fill(dc, rect(right, t, 1, bottom - t), LINE);
        for c in [C::PeriodTitle, C::FrameTitle] {
            if IsWindowVisible(app.get(c)) != 0 {
                let r = field_rect(app.window, app.get(c), app.dpi);
                fill(dc, rect(right + s(16), r.top - s(5), s(256), 1), LINE);
            }
        }
    }
    if bitmap {
        fill(dc, rect(left, s(150) - 1, w - left, 1), LINE);
    }
    for c in [
        C::Offset,
        C::Width,
        C::Step,
        C::Pattern,
        C::Rows,
        C::Stable,
        C::Frame,
    ] {
        let e = app.get(c);
        if IsWindowVisible(e) == 0 {
            continue;
        }
        let r = field_rect(app.window, e, app.dpi);
        let focus = GetFocus() == e;
        rounded(dc, r, s(10), PAPER, if focus { BLUE } else { EDGE });
        if focus {
            fill(
                dc,
                rect(r.left + s(3), r.bottom - 2, r.right - r.left - 2 * s(3), 2),
                BLUE,
            );
        }
    }
}

pub unsafe fn document(app: &App, item: &DrawItem) {
    let dc = item.dc;
    let s = |n| scale(n, app.dpi);
    let mut r = item.rect;
    fill(dc, r, UI_BG);
    let Some(doc) = app.document_at(item.item as usize) else {
        return;
    };
    let chosen = item.state & 1 != 0;
    let bg = if chosen { TINT } else { UI_BG };
    r.top += s(2);
    r.bottom -= s(2);
    if chosen || item.state & 16 != 0 {
        rounded(
            dc,
            r,
            s(12),
            bg,
            if item.state & 16 != 0 { BLUE } else { bg },
        );
    }
    let x = r.left + s(38);
    let name = doc
        .path
        .file_name()
        .unwrap_or(doc.path.as_os_str())
        .to_string_lossy();
    let name = if doc.history.dirty() {
        format!("* {name}")
    } else {
        name.into_owned()
    };
    let ink = if chosen { DARK } else { TEXT };
    icon(
        dc,
        Icon::File,
        r.left + s(10),
        r.top + s(17),
        s(18),
        if chosen { BLUE } else { MUTED },
        bg,
    );
    label(
        dc,
        app.fonts[0],
        rect(x, r.top + s(5), r.right - x - s(4), s(22)),
        &name,
        ink,
        END,
    );
    let bytes = doc.raw.byte_len();
    let size = if bytes >= 1048576 {
        format!("{:.2} MiB", bytes as f64 / 1048576.)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    };
    label(
        dc,
        app.fonts[4],
        rect(x, r.top + s(27), r.right - x - s(4), s(19)),
        &size,
        MUTED,
        END,
    );
}

pub unsafe fn install(win: Hwnd, c: C) -> bool {
    SetWindowSubclass(win, paint_proc, 2, c as usize) != 0
}
unsafe extern "system" fn paint_proc(
    win: Hwnd,
    msg: u32,
    wp: usize,
    lp: isize,
    sub: usize,
    tag: usize,
) -> isize {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(win, paint_proc, sub);
        return DefSubclassProc(win, msg, wp, lp);
    }
    // Only install() produces the data tag and C is repr(usize).
    let c = std::mem::transmute::<usize, C>(tag);
    let app = app_ptr(GetParent(win));
    if app.is_null() {
        return DefSubclassProc(win, msg, wp, lp);
    }
    if c == C::Bench
        && matches!(
            msg,
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_LBUTTONDBLCLK
        )
    {
        labui::mouse(app, win, msg, wp, lp);
        return 0;
    }
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT | 0x0318 => {
            let mut ps = zeroed();
            let dc = if msg == WM_PAINT {
                BeginPaint(win, &mut ps)
            } else {
                wp as Handle
            };
            let mut r = Rect::default();
            GetClientRect(win, &mut r);
            if !dc.is_null() && r.right > 0 && r.bottom > 0 {
                let mem = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
                if mem.is_null() || bmp.is_null() {
                    draw_control(&*app, win, c, dc, r);
                } else {
                    let old = SelectObject(mem, bmp);
                    draw_control(&*app, win, c, mem, r);
                    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, 0xcc0020);
                    SelectObject(mem, old);
                }
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                if !mem.is_null() {
                    DeleteDC(mem);
                }
            }
            if msg == WM_PAINT {
                EndPaint(win, &ps);
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            let mut tr = Track {
                size: size_of::<Track>() as u32,
                flags: 2,
                win,
                time: 0,
            };
            TrackMouseEvent(&mut tr);
        }
        _ => {}
    }
    let result = DefSubclassProc(win, msg, wp, lp);
    if matches!(
        msg,
        WM_MOUSEMOVE
            | 0x02a3
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_SETTEXT
            | WM_KEYDOWN
            | 0x101
            | 0x0007
            | 0x0008
            | 0x000a
            | 0x00f3
            | BM_SETCHECK
            | CB_SETCURSEL
            | 0x014f
            | 0x0111
            | WM_MOUSEWHEEL
            | 0x0128
    ) {
        InvalidateRect(win, null(), 0);
    }
    result
}

unsafe fn draw_control(app: &App, win: Hwnd, c: C, dc: Handle, r: Rect) {
    let s = |v| scale(v, app.dpi);
    let mut p = Point::default();
    GetCursorPos(&mut p);
    ScreenToClient(win, &mut p);
    let enabled = IsWindowEnabled(win) != 0;
    let hot = enabled && p.x >= 0 && p.x < r.right && p.y >= 0 && p.y < r.bottom;
    let focus = GetFocus() == win;
    let cy = r.bottom / 2;
    let in_side = matches!(c, C::ScanAll | C::Ber)
        || (C::FindTitle as usize..=C::FrameNext as usize).contains(&(c as usize));
    let bg = if c == C::Columns {
        PALE
    } else if in_side || c == C::Title {
        UI_BG
    } else {
        PAPER
    };
    fill(dc, r, bg);
    let v = text(win);
    let ink = if enabled { TEXT } else { DIM };
    let border = if focus {
        BLUE
    } else if hot {
        color(137, 163, 205)
    } else if enabled {
        EDGE
    } else {
        LINE
    };
    let font = app.fonts[0];
    match c {
        C::Bench => dashboard(app, dc, r),
        C::Summary => label(dc, app.fonts[1], r, &v, DARK, END),
        C::Scope => label(dc, app.fonts[0], r, &v, MUTED, END),
        C::PageNum => label(dc, app.fonts[4], r, &v, MUTED, CENTER | END),
        C::ColHead => {
            fill(dc, r, PALE);
            if let Some(rep) = app.report.as_ref() {
                let titles = match rep.kind {
                    Kind::Search => ["序号", "起始位", "相邻间距", "差错 / 已知位", "间距状态"],
                    Kind::Sync => [
                        "码字序号",
                        "起始位",
                        "首个错误位",
                        "差错 / 比较位",
                        "码字 BER",
                    ],
                    Kind::Reference => {
                        ["块序号", "起始位", "首个错误位", "差错 / 比较位", "块 BER"]
                    }
                };
                for (i, title) in titles.iter().enumerate() {
                    label(dc, app.fonts[0], cell(r, app.dpi, i), title, MUTED, END);
                }
            }
        }
        C::Title => {
            label(dc, app.fonts[1], r, &v, TEXT, 0);
            let count = app.documents.len();
            let rw = s(if count > 99 { 40 } else { 28 });
            rounded(
                dc,
                rect(r.right - rw, cy - s(10), rw, s(20)),
                s(12),
                color(231, 236, 244),
                color(231, 236, 244),
            );
            label(
                dc,
                app.fonts[4],
                rect(r.right - rw, 0, rw, r.bottom),
                &count.to_string(),
                MUTED,
                CENTER,
            );
        }
        C::FindTitle | C::PeriodTitle | C::FrameTitle => {
            let sym = match c {
                C::FindTitle => Icon::Search,
                C::PeriodTitle => Icon::Signal,
                _ => Icon::Grid,
            };
            icon(dc, sym, 0, cy, s(18), BLUE, bg);
            label(dc, app.fonts[3], Rect { left: s(26), ..r }, &v, TEXT, 0);
        }
        C::File => label(dc, font, r, &v, MUTED, PATH | END),
        C::Columns => label(dc, app.fonts[2], r, &v, MUTED, 0),
        C::Status => {
            let col = if v.starts_with("错误") {
                color(203, 60, 51)
            } else if v == "就绪" {
                color(6, 151, 117)
            } else {
                BLUE
            };
            rounded(dc, rect(0, cy - s(4), s(8), s(8)), s(8), col, col);
            label(dc, app.fonts[4], Rect { left: s(16), ..r }, &v, MUTED, END);
        }
        C::Cursor => label(dc, font, r, &v, DARK, END),
        C::Details => label(dc, font, r, &v, MUTED, RIGHT | END),
        C::OffsetLabel
        | C::ZoomLabel
        | C::WidthLabel
        | C::StepLabel
        | C::DisplayLabel
        | C::PeriodFromLabel
        | C::RowsLabel
        | C::StableLabel => label(dc, font, r, &v, MUTED, 0),
        C::Order | C::Invert | C::Aligned | C::Whole | C::Guides => {
            let yes = checked(win);
            let box_bg = if !enabled {
                PALE
            } else if yes {
                BLUE
            } else if hot {
                TINT
            } else {
                PAPER
            };
            let edge = if yes || focus || hot { BLUE } else { DIM };
            let n = s(16);
            rounded(dc, rect(s(1), cy - n / 2, n, n), s(7), box_bg, edge);
            if yes {
                icon(
                    dc,
                    Icon::Tick,
                    s(2),
                    cy,
                    n - s(2),
                    if enabled { PAPER } else { DIM },
                    box_bg,
                );
            }
            label(
                dc,
                font,
                Rect { left: s(24), ..r },
                &v,
                if focus { BLUE } else { ink },
                0,
            );
            if focus {
                fill(dc, rect(s(23), r.bottom - s(3), r.right - s(26), 1), BLUE);
            }
        }
        C::OffsetUnit | C::Zoom | C::Format | C::FindKind | C::PeriodFrom | C::Mode | C::Layer => {
            let surface = if enabled { PAPER } else { PALE };
            rounded(dc, r, s(10), surface, border);
            let value = match c {
                C::OffsetUnit => OffsetFormat::LABELS.get(selection(win) as usize).copied(),
                C::Layer => labui::LAYERS.get(selection(win) as usize).copied(),
                C::Format => menu::VIEW_LABELS.get(selection(win) as usize).copied(),
                _ => None,
            }
            .unwrap_or(&v);
            label(
                dc,
                font,
                Rect {
                    left: s(10),
                    right: r.right - s(22),
                    ..r
                },
                value,
                ink,
                END,
            );
            icon(
                dc,
                Icon::Down,
                r.right - s(22),
                cy,
                s(16),
                if focus { BLUE } else { MUTED },
                surface,
            );
            if focus {
                fill(dc, rect(s(4), r.bottom - 2, r.right - s(8), 2), BLUE);
            }
        }
        _ => {
            let down = SendMessageW(win, 0x00f2, 0, 0) & 4 != 0;
            let primary = matches!(c, C::Open | C::Welcome | C::Find);
            let secondary = matches!(c, C::Apply | C::Period | C::Lab | C::Resume | C::Demo)
                || c == C::Tools && app.side_open;
            let flat = matches!(c, C::Align | C::Copy | C::Export | C::Sidebar);
            let (surface, edge, fg) = if !enabled {
                (
                    if flat { bg } else { PALE },
                    if flat { bg } else { LINE },
                    DIM,
                )
            } else if primary {
                let b = if down {
                    color(19, 56, 150)
                } else if hot {
                    DARK
                } else {
                    BLUE
                };
                (b, if focus { TEXT } else { b }, PAPER)
            } else if secondary {
                let bg = if down {
                    color(192, 217, 255)
                } else if hot {
                    color(211, 228, 255)
                } else {
                    TINT
                };
                (bg, if focus { BLUE } else { bg }, DARK)
            } else if flat {
                let b = if down {
                    TINT
                } else if hot {
                    HOVER
                } else {
                    bg
                };
                (
                    b,
                    if focus { BLUE } else { b },
                    if hot { DARK } else { ink },
                )
            } else {
                (
                    if down {
                        TINT
                    } else if hot {
                        HOVER
                    } else {
                        PAPER
                    },
                    border,
                    ink,
                )
            };
            rounded(dc, r, s(11), surface, edge);
            let glyph = match c {
                C::Sidebar => Some(Icon::Sidebar),
                C::Open | C::Welcome => Some(Icon::Folder),
                C::Tools => Some(Icon::Panel),
                C::Align => Some(Icon::Align),
                C::Copy => Some(Icon::Copy),
                C::Export => Some(Icon::Export),
                C::ZoomLess => Some(Icon::Minus),
                C::ZoomMore => Some(Icon::Plus),
                _ => None,
            };
            let only = matches!(c, C::Sidebar | C::ZoomLess | C::ZoomMore);
            if let Some(glyph) = glyph {
                let x = if only {
                    r.right / 2 - s(9)
                } else {
                    (r.right - s(80)) / 2
                };
                icon(dc, glyph, x, cy, s(18), fg, surface);
            }
            if !only {
                let l = if glyph.is_some() { s(24) } else { 0 };
                label(dc, font, Rect { left: l, ..r }, &v, fg, CENTER);
            }
        }
    }
}

fn cell(r: Rect, dpi: i32, i: usize) -> Rect {
    let s = |x| scale(x, dpi);
    let w = r.right - r.left;
    let cols = [0, 15, 37, 59, 80, 100];
    rect(
        r.left + w * cols[i] / 100 + s(10),
        r.top,
        w * (cols[i + 1] - cols[i]) / 100 - s(12),
        r.bottom - r.top,
    )
}
pub unsafe fn result_row(app: &App, item: &DrawItem) {
    let dc = item.dc;
    let mut r = item.rect;
    let Some(rep) = app.report.as_ref() else {
        return;
    };
    if item.item == u32::MAX {
        return;
    }
    let i = app.page * 256 + item.item as usize;
    let bg = if item.state & 1 != 0 {
        TINT
    } else if i % 2 == 0 {
        PAPER
    } else {
        color(249, 251, 254)
    };
    fill(dc, r, bg);
    let Some(row) = rep.rows.get(i) else {
        if rep.rows.is_empty() {
            label(
                dc,
                app.fonts[0],
                r,
                if rep.kind == Kind::Search {
                    "未找到匹配"
                } else {
                    "比较范围内未检出误码"
                },
                MUTED,
                CENTER,
            );
        }
        return;
    };
    let mut header = Rect::default();
    GetClientRect(app.get(C::ColHead), &mut header);
    r.right = header.right.max(r.right);
    let gap = rep.gap(i);
    let anomalous = gap.zip(rep.period).is_some_and(|(g, p)| g != p);
    let (idx, where_at, status) = if rep.kind == Kind::Search {
        let state = if gap.is_none() {
            "首个命中"
        } else if rep.period.is_none() {
            "待确认"
        } else if anomalous {
            "异常"
        } else {
            "一致"
        };
        (i as u64 + 1, gap, state.to_string())
    } else {
        (
            rep.ordinal(i),
            row.first,
            format!("{:.4e}", row.errors as f64 / row.compared as f64),
        )
    };
    for (j, v) in [
        idx.to_string(),
        row.pos.to_string(),
        where_at.map_or_else(|| "—".into(), |v| v.to_string()),
        format!("{} / {}", row.errors, row.compared),
        status,
    ]
    .iter()
    .enumerate()
    {
        let ink =
            if (j == 3 && row.errors > 0) || (j == 4 && (rep.kind != Kind::Search || anomalous)) {
                color(182, 59, 30)
            } else if j == 1 {
                DARK
            } else if j == 0 {
                MUTED
            } else {
                TEXT
            };
        let f = if j == 4 && rep.kind == Kind::Search {
            0
        } else {
            4
        };
        label(dc, app.fonts[f], cell(r, app.dpi, j), v, ink, END);
    }
}

include!("dashboard.rs");
