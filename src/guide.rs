use super::*;
use dialog::{Control, BUTTON, EDIT, INPUT, LABEL};
struct Guide {
    topics: Vec<(&'static str, &'static str)>,
    filtered: Vec<usize>,
    action: u16,
}
unsafe fn update(w: Hwnd, g: &Guide) {
    let i = SendMessageW(GetDlgItem(w, 501), LB_GETCURSEL, 0, 0) as usize;
    let (name, body) = g.filtered.get(i).map(|j| g.topics[*j]).unwrap_or((
        "没有匹配的主题",
        "请换一个关键词，或删除搜索内容查看全部主题。",
    ));
    set_text(GetDlgItem(w, 502), name);
    let ed = GetDlgItem(w, 503);
    set_text(ed, &body.replace('\n', "\r\n"));
    SendMessageW(ed, EM_SETSEL, 0, 0);
    SendMessageW(ed, 0x00b7, 0, 0);
}
unsafe fn filter(w: Hwnd, g: &mut Guide) {
    let list = GetDlgItem(w, 501);
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    let q = text(GetDlgItem(w, 500)).trim().to_lowercase();
    g.filtered.clear();
    for (i, (name, body)) in g.topics.iter().enumerate() {
        if name.to_lowercase().contains(&q) || body.to_lowercase().contains(&q) {
            g.filtered.push(i);
            SendMessageW(
                list,
                LB_ADDSTRING,
                0,
                wide(&format!("  {name}")).as_ptr() as isize,
            );
        }
    }
    SendMessageW(list, LB_SETCURSEL, 0, 0);
    update(w, g)
}
unsafe extern "system" fn guide_proc(w: Hwnd, m: u32, wp: usize, lp: isize) -> isize {
    if m == WM_INITDIALOG {
        SetWindowLongPtrW(w, GWLP_USERDATA, lp);
        edit_shortcuts(GetDlgItem(w, 500), true);
        edit_shortcuts(GetDlgItem(w, 503), false);
        filter(w, &mut *(lp as *mut Guide));
        SetFocus(GetDlgItem(w, 500));
        return 0;
    }
    if m != WM_COMMAND {
        return 0;
    }
    let Some(g) = (GetWindowLongPtrW(w, GWLP_USERDATA) as *mut Guide).as_mut() else {
        return 0;
    };
    match wp as u16 {
        500 if wp >> 16 == 0x300 => filter(w, g),
        501 if wp >> 16 == 1 => update(w, g),
        504 | 505 | 2 => {
            g.action = match wp as u16 {
                504 => settings::SAMPLE,
                505 => settings::PREF,
                _ => 0,
            };
            EndDialog(w, 1);
        }
        1 => {
            SetFocus(GetDlgItem(w, 501));
        }
        _ => return 0,
    }
    1
}
pub(super) unsafe fn show(w: Hwnd) {
    let topics = include_str!("../assets/guide.txt")
        .trim_start_matches("# ")
        .split("\n# ")
        .filter_map(|s| s.split_once('\n'))
        .collect();
    let mut g = Guide {
        topics,
        filtered: vec![],
        action: 0,
    };
    let c = Control::new;
    dialog::show(
        w,
        "BitRaster    ·    使用指南",
        [508, 286],
        &[
            c(LABEL, 0xffff, 0, "搜索主题或正文", [12, 11, 120, 14]),
            c(EDIT, 500, INPUT, "", [12, 29, 116, 16]),
            c(
                0x83,
                501,
                WS_TABSTOP | WS_BORDER | 0x00200001,
                "",
                [12, 53, 116, 192],
            ),
            c(LABEL, 502, 0, "", [143, 11, 349, 15]),
            c(
                EDIT,
                503,
                WS_TABSTOP | WS_BORDER | 0x00200844,
                "",
                [143, 29, 352, 216],
            ),
            c(BUTTON, 504, WS_TABSTOP, "打开示例", [12, 256, 78, 18]),
            c(BUTTON, 505, WS_TABSTOP, "偏好设置", [98, 256, 78, 18]),
            c(BUTTON, 2, WS_TABSTOP, "关闭", [424, 256, 71, 18]),
        ],
        guide_proc,
        &mut g as *mut _ as isize,
    );
    if g.action != 0 {
        SendMessageW(w, WM_COMMAND, g.action as usize, 0);
    }
}
