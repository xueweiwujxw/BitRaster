use crate::grid::GridSpec;
use crate::view::OffsetFormat;
use crate::win::*;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

pub const CLASS: &str = "BitRasterCanvas";
pub const EVENT: u32 = WM_APP + 1;
const BG: u32 = color(255, 255, 255);
const RULER: u32 = color(241, 245, 251);
const INK: u32 = color(78, 99, 128);
const GUIDE: u32 = color(124, 156, 198);
const FOCUS: u32 = color(238, 140, 33);

pub fn margin(dpi: i32, digits: usize) -> (i32, i32) {
    let horizontal = (digits as i32 * 8 + 24).max(96);
    ((horizontal * dpi + 48) / 96, (32 * dpi + 48) / 96)
}

pub fn hit(x: i32, y: i32, cell: i32, (left, top): (i32, i32)) -> Option<(usize, usize)> {
    if x < left || y < top {
        return None;
    }
    Some((((x - left) / cell) as usize, ((y - top) / cell) as usize))
}

pub struct Canvas {
    pub origin: (i32, i32),
    pub cell: i32,
    pub offsets: OffsetFormat,
    pub spec: Option<GridSpec>,
    pub pixels: Vec<u32>,
    pub caret: Option<u64>,
    pub guides: bool,
    font: Handle,
    brushes: [Handle; 4],
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for brush in self.brushes {
                if !brush.is_null() {
                    DeleteObject(brush);
                }
            }
        }
    }
}

unsafe fn ptr(window: Hwnd) -> *mut Canvas {
    GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Canvas
}

pub unsafe fn with(window: Hwnd, update: impl FnOnce(&mut Canvas)) {
    if let Some(canvas) = ptr(window).as_mut() {
        update(canvas);
    }
    InvalidateRect(window, null(), 0);
}

pub unsafe fn register(instance: Handle) -> bool {
    let name = wide(CLASS);
    let class = WndClass {
        style: 8,
        callback: proc,
        extra_class: 0,
        extra_window: 0,
        instance,
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), 32515usize as *const u16),
        background: null_mut(),
        menu: null(),
        name: name.as_ptr(),
    };
    RegisterClassW(&class) != 0
}

unsafe extern "system" fn proc(window: Hwnd, message: u32, word: usize, long: isize) -> isize {
    match message {
        WM_CREATE => {
            let canvas = Canvas {
                origin: margin(96, 8),
                cell: 4,
                offsets: OffsetFormat::default(),
                spec: None,
                pixels: Vec::new(),
                caret: None,
                guides: true,
                font: null_mut(),
                brushes: [BG, RULER, GUIDE, FOCUS].map(|color| CreateSolidBrush(color)),
            };
            SetWindowLongPtrW(
                window,
                GWLP_USERDATA,
                Box::into_raw(Box::new(canvas)) as isize,
            );
        }
        WM_NCDESTROY => {
            let ptr = ptr(window);
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            return DefWindowProcW(window, message, word, long);
        }
        WM_ERASEBKGND => return 1,
        WM_SETFONT => {
            if let Some(canvas) = ptr(window).as_mut() {
                canvas.font = word as Handle;
            }
        }
        WM_PAINT => {
            let mut paint: PaintStruct = zeroed();
            let dc = BeginPaint(window, &mut paint);
            if let Some(canvas) = ptr(window).as_ref() {
                canvas.paint(window, dc);
            }
            EndPaint(window, &paint);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP => {
            if message == WM_LBUTTONDOWN {
                SetFocus(window);
                SetCapture(window);
            }
            if message == WM_LBUTTONUP {
                ReleaseCapture();
            }
            SendMessageW(
                GetParent(window),
                EVENT,
                message as usize | (word << 16),
                long,
            );
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            SendMessageW(GetParent(window), message, word, long);
        }
        _ => return DefWindowProcW(window, message, word, long),
    }
    0
}

unsafe fn draw_text(dc: Handle, x: i32, y: i32, value: &str) {
    let text = wide(value);
    TextOutW(dc, x, y, text.as_ptr(), (text.len() - 1) as i32);
}

impl Canvas {
    unsafe fn paint(&self, window: Hwnd, dc: Handle) {
        let mut rect = Rect::default();
        GetClientRect(window, &mut rect);
        FillRect(dc, &rect, self.brushes[0]);
        let (left, top) = self.origin;
        let old_font = if self.font.is_null() {
            null_mut()
        } else {
            SelectObject(dc, self.font)
        };
        SetBkMode(dc, 1);
        SetTextColor(dc, INK);
        let Some(spec) = self.spec else {
            draw_text(dc, 16, 16, "打开或拖入数据文件");
            if !old_font.is_null() {
                SelectObject(dc, old_font);
            }
            return;
        };
        let cell = self.cell;
        let (cols, rows) = (spec.cols as i32, spec.rows as i32);
        let w = cols * cell;
        let h = rows * cell;
        FillRect(
            dc,
            &Rect {
                left: 0,
                top: 0,
                right: rect.right,
                bottom: top,
            },
            self.brushes[1],
        );
        FillRect(
            dc,
            &Rect {
                left: 0,
                top,
                right: left,
                bottom: rect.bottom,
            },
            self.brushes[1],
        );
        if cols > 0 && rows > 0 && self.pixels.len() == spec.cols * spec.rows {
            let info = BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: cols,
                height: -rows,
                planes: 1,
                bit_count: 32,
                compression: 0,
                image_size: 0,
                x_resolution: 0,
                y_resolution: 0,
                colors_used: 0,
                important_colors: 0,
            };
            SetStretchBltMode(dc, 3);
            StretchDIBits(
                dc,
                left,
                top,
                w,
                h,
                0,
                0,
                cols,
                rows,
                self.pixels.as_ptr().cast(),
                &info,
                0,
                0x00cc_0020,
            );
        }
        let digits = (spec.column + spec.cols).to_string().len() as i32;
        let spacing = ((digits + 2) * 8).max(60) * top / 32;
        let major = ((spacing.div_euclid(cell.max(1))) as u32)
            .next_power_of_two()
            .max(8) as usize;
        let row_step = ((top * 7 / 8 / cell.max(1)) as u32)
            .next_power_of_two()
            .max(1) as usize;
        draw_text(
            dc,
            8,
            (top - (top * 21 / 32)) / 2,
            self.offsets.ruler_label(),
        );
        for column in 0..spec.cols {
            let logical = spec.column + column;
            let x = left + column as i32 * cell;
            if column == 0
                || (logical % major == 0
                    && x - left >= spacing - 10
                    && x + digits * 8 * top / 32 < rect.right)
            {
                draw_text(dc, x + 2, (top - (top * 21 / 32)) / 2, &logical.to_string());
            }
            if self.guides && cell >= 3 && logical % 8 == 0 {
                let brush = self.brushes[2];
                FillRect(
                    dc,
                    &Rect {
                        left: x,
                        top: top - 6,
                        right: x + 1,
                        bottom: top + h,
                    },
                    brush,
                );
            }
        }
        for row in 0..spec.rows {
            let row_offset = spec.row_start(row as usize);
            if row_offset >= spec.bit_len {
                break;
            }
            let y = top + row as i32 * cell;
            if row % row_step == 0 && y + top * 21 / 32 <= rect.bottom {
                let offset = spec.base + row_offset;
                draw_text(dc, 8, y, &self.offsets.format(offset, false));
            }
            if self.guides && cell >= 3 && (row_offset / spec.pitch()) % 8 == 0 {
                FillRect(
                    dc,
                    &Rect {
                        left: left - 7,
                        top: y,
                        right: left + w,
                        bottom: y + 1,
                    },
                    self.brushes[2],
                );
            }
        }
        if let Some(relative) = self.caret.and_then(|caret| caret.checked_sub(spec.top)) {
            let row = relative / spec.pitch();
            let col = (relative % spec.pitch() / spec.stride).checked_sub(spec.column as u64);
            if let Some(col) = col.filter(|col| {
                *col < spec.cols as u64 && row < spec.rows as u64 && relative % spec.stride == 0
            }) {
                let x = left + col as i32 * cell;
                let y = top + row as i32 * cell;
                let extent = cell.max(2);
                FrameRect(
                    dc,
                    &Rect {
                        left: x,
                        top: y,
                        right: x + extent,
                        bottom: y + extent,
                    },
                    self.brushes[3],
                );
            }
        }
        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }
    }
}
