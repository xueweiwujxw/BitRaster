use crate::win::*;
use std::ptr::null;

pub const OK: u16 = 1;
pub const CLOSE: u16 = 2;
pub const BUTTON: u16 = 0x80;
pub const EDIT: u16 = 0x81;
pub const LABEL: u16 = 0x82;
pub const RADIO: u32 = WS_TABSTOP | 9;
pub const INPUT: u32 = WS_TABSTOP | WS_BORDER | 0x80;

pub struct Control {
    kind: u16,
    id: u16,
    style: u32,
    label: &'static str,
    rect: [u16; 4],
}

impl Control {
    pub const fn new(kind: u16, id: u16, style: u32, label: &'static str, rect: [u16; 4]) -> Self {
        Self {
            kind,
            id,
            style,
            label,
            rect,
        }
    }
}

pub unsafe fn show(
    parent: Hwnd,
    caption: &str,
    size: [u16; 2],
    controls: &[Control],
    callback: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    data: isize,
) {
    let mut value = Vec::<u16>::new();
    let push_u32 = |data: &mut Vec<u16>, value: u32| {
        data.extend([value as u16, (value >> 16) as u16]);
    };
    // WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_CENTER | DS_SETFONT.
    push_u32(&mut value, 0x80c8_0840);
    push_u32(&mut value, 0);
    value.extend([controls.len() as u16, 0, 0, size[0], size[1], 0, 0]);
    value.extend(wide(caption));
    value.push(9);
    value.extend(wide(ui_family()));
    for control in controls {
        if value.len() % 2 != 0 {
            value.push(0);
        }
        push_u32(&mut value, WS_CHILD | WS_VISIBLE | control.style);
        push_u32(&mut value, 0);
        value.extend(control.rect);
        value.extend([control.id, 0xffff, control.kind]);
        value.extend(wide(control.label));
        value.push(0);
    }
    if value.len() % 2 != 0 {
        value.push(0);
    }
    let aligned: Vec<u32> = value
        .chunks_exact(2)
        .map(|word| u32::from(word[0]) | (u32::from(word[1]) << 16))
        .collect();
    if DialogBoxIndirectParamW(
        GetModuleHandleW(null()),
        aligned.as_ptr(),
        parent,
        callback,
        data,
    ) == -1
    {
        show_error(parent, "无法创建工具对话框。");
    }
}
