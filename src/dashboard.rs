#[link(name = "gdi32")]
extern "system" {
    fn Polyline(dc: Handle, points: *const Point, count: i32) -> i32;
}
unsafe fn trace(dc: Handle, points: &[Point], width: i32, ink: u32) {
    if points.len() < 2 {
        return;
    }
    let pen = CreatePen(0, width.max(1), ink);
    let old = SelectObject(dc, pen);
    Polyline(dc, points.as_ptr(), points.len() as i32);
    SelectObject(dc, old);
    DeleteObject(pen);
}
unsafe fn dashboard(a: &App, dc: Handle, r: Rect) {
    let l = &a.lab;
    let Some(d) = &a.document else { return };
    let s = |n| scale(n, a.dpi);
    let w = r.right * 96 / a.dpi;
    let h = r.bottom * 96 / a.dpi;
    if w < 360 || h < 150 {
        return;
    }
    let dark = l.dark;
    let (bg, pale, edge, txt, dim, accent, tint, green, amber) = if dark {
        (
            color(19, 29, 45),
            color(29, 42, 62),
            color(52, 69, 91),
            color(229, 237, 250),
            color(165, 184, 208),
            color(124, 176, 255),
            color(42, 65, 104),
            color(46, 206, 164),
            color(252, 157, 83),
        )
    } else {
        (
            PAPER,
            PALE,
            LINE,
            TEXT,
            MUTED,
            BLUE,
            TINT,
            color(8, 151, 130),
            color(213, 98, 38),
        )
    };
    let area = |x, y, b, k| rect(s(x), s(y), s(x + b) - s(x), s(y + k) - s(y));
    let boxfill = |x, y, b, k, c| fill(dc, area(x, y, b, k), c);
    let put = |x, y, b, k, text: &str, f: usize, c, flags| {
        label(dc, a.fonts[f], area(x, y, b, k), text, c, flags | END)
    };
    let sub = |x, y, b, text: &str| put(x, y, b, 22, text, 4, dim, 0);
    let title = |x, y, b, text: &str| put(x, y, b, 23, text, 1, txt, 0);
    let text = |x, y, b, text: &str| put(x, y, b, 22, text, 0, txt, 0);
    fill(dc, r, bg);
    boxfill(0, 0, w, 1, edge);
    rounded(dc, area(w / 2 - 24, 2, 48, 3), s(3), DIM, DIM);
    let tabw = labui::tabsize(w);
    let bw = labui::buttonsize(w);
    for (i, tab) in labui::TABS.iter().enumerate() {
        let x = i as i32 * tabw;
        let active = i == l.page;
        put(
            x,
            7,
            tabw,
            30,
            tab,
            if active { 1 } else { 0 },
            if active { accent } else { dim },
            CENTER,
        );
        if active {
            boxfill(x + 9, 38, tabw - 18, 3, accent);
        }
    }
    if w > 810 {
        put(
            6 * tabw + 5,
            8,
            w - 6 * tabw - 65,
            29,
            if l.follow {
                "跟踪追加中"
            } else {
                "F6   收起分析区"
            },
            4,
            dim,
            RIGHT,
        );
    }
    put(w - 45, 7, 40, 30, "×", 5, dim, CENTER);
    boxfill(0, 41, w, 1, edge);
    for (i, name) in labui::BUTTONS[l.page].iter().enumerate() {
        let on = i == 0 || l.page == 0 && i == 2 && l.fixed;
        let x = 10 + i as i32 * bw;
        rounded(
            dc,
            area(x, 48, bw - 6, 26),
            s(8),
            if on { tint } else { bg },
            if on { tint } else { edge },
        );
        put(
            x,
            48,
            bw - 6,
            26,
            name,
            4,
            if on { accent } else { txt },
            CENTER,
        );
    }
    let mode = labui::LAYERS[a.layer()];
    if w > 740 {
        let info = if a.layer() >= 5 {
            format!(
                "{}   ·   {}",
                mode,
                l.peer
                    .as_ref()
                    .and_then(|(p, _)| p.file_name())
                    .unwrap_or_default()
                    .to_string_lossy()
            )
        } else {
            format!("{mode}    ·    每帧 {} 位", a.width)
        };
        put(5 * bw + 18, 49, w - 5 * bw - 33, 24, &info, 4, dim, RIGHT);
    }
    let frame = a
        .caret
        .filter(|&p| {
            p >= a.offset
                && p < a
                    .offset
                    .saturating_add(a.pitch().saturating_mul(a.rows as u64))
        })
        .unwrap_or(a.offset)
        .saturating_sub(a.frame_origin)
        / a.pitch();
    let empty = |msg: &str| {
        put(15, 90, w - 30, h - 106, msg, 0, dim, CENTER);
    };
    match l.page {
        0 => {
            let Some(chart) = &a.chart else {
                return;
            };
            let sp = chart.spec;
            let count = sp.cols;
            let x0 = a.chart_origin().0;
            let x1 = (x0 + a.zoom * count as i32).min(r.right);
            let col = a.caret.unwrap_or(a.offset).saturating_sub(a.frame_origin) % a.pitch();
            let cur = (col / sp.stride) as usize;
            let cur = if (sp.column..sp.column + count).contains(&cur) {
                cur
            } else {
                sp.column
            };
            let c = if cur >= sp.column && cur < sp.column + count {
                l.col(sp.column, cur - sp.column)
            } else {
                l.col(sp.column, 0)
            };
            let fixed = (0..count).filter(|&i| l.col(sp.column, i).fixed()).count();
            let range = if let Some(full) = &l.full {
                format!("全部 {} 帧", full.n)
            } else {
                format!("视窗 {} 行", l.local.iter().map(|v| v.n).max().unwrap_or(0))
            };
            title(14,79,w-28,&format!("{range}    ·    当前固定列 {fixed}/{count}    ·    列 {cur}    1 占比 {:.2}%     翻转 {:.2}%     熵 {:.3}",100.*c.p(),100.*c.flip(),c.h()));
            let dy = (h - 138) / 3;
            for row in 0..3 {
                let y = 106 + row * dy;
                put(
                    13,
                    y,
                    x0 * 96 / a.dpi - 18,
                    dy - 2,
                    ["1 占比", "翻转率", "二元熵"][row as usize],
                    4,
                    [accent, green, amber][row as usize],
                    0,
                );
                fill(dc, rect(x0, s(y), x1 - x0, s(dy - 3)), pale);
                for i in 0..count {
                    let stat = l.col(sp.column, i);
                    let ratio = [stat.p(), stat.flip(), stat.h()][row as usize];
                    let x = x0 + i as i32 * a.zoom;
                    let bar = if stat.n == 0 {
                        0
                    } else {
                        (ratio * s(dy - 4) as f64).round() as i32
                    };
                    if bar != 0 {
                        fill(
                            dc,
                            rect(
                                x,
                                s(y + dy - 3) - bar,
                                (a.zoom - i32::from(a.zoom > 3)).max(1),
                                bar,
                            ),
                            [accent, green, amber][row as usize],
                        );
                    }
                }
            }
            if cur >= sp.column && cur < sp.column + count {
                fill(
                    dc,
                    rect(x0 + (cur - sp.column) as i32 * a.zoom, s(105), 1, s(3 * dy)),
                    if dark { PAPER } else { TEXT },
                );
            }
            if let Some(p) = &l.full {
                sub(14, h - 29, 90, "文件概览");
                let width = w - 126;
                boxfill(110, h - 26, width, 18, pale);
                for (i, &v) in p.overview.iter().enumerate() {
                    let from = width * i as i32 / p.overview.len() as i32;
                    let to = width * (i + 1) as i32 / p.overview.len() as i32;
                    let depth = (v * 200.).round() as u8;
                    boxfill(
                        110 + from,
                        h - 26,
                        (to - from).max(1),
                        18,
                        color(
                            235 - depth,
                            245 - (depth as u16 * 3 / 4) as u8,
                            251 - depth / 3,
                        ),
                    );
                }
                let dx = (width as u128 * frame as u128 / p.n.max(1) as u128) as i32;
                boxfill((110 + dx).min(w - 19), h - 28, 3, 22, amber);
            } else {
                sub(
                    14,
                    h - 29,
                    w - 25,
                    "点击曲线定位列    ·    全帧统计可生成文件概览并按位置跳转",
                );
            }
        }
        1 => {
            if d.lab.fields.is_empty() {
                empty("拖选位图后按 F4 定义字段，或从“字段”菜单导入模板");
                return;
            }
            let left = labui::wave_start(w);
            boxfill(left, 83, 1, h - 95, edge);
            let x2 = (left * 43 / 100).max(96);
            sub(15, 80, x2 - 18, "字段");
            sub(x2, 80, 73, "起点 / 宽");
            sub(x2 + 74, 80, left - x2 - 76, &format!("帧 {}", frame + 1));
            for (i, (j, values)) in l.fields.iter().take(labui::field_rows(h)).enumerate() {
                let field = &d.lab.fields[*j];
                let y = 103 + i as i32 * 25;
                if *j == d.lab.active {
                    boxfill(8, y, left - 17, 24, tint);
                } else if i % 2 == 1 {
                    boxfill(8, y, left - 17, 24, pale);
                }
                boxfill(
                    12,
                    y + 5,
                    3,
                    14,
                    [accent, green, color(128, 78, 190), amber][*j % 4],
                );
                text(22, y, x2 - 28, &field.name);
                sub(x2, y, 72, &format!("{} / {}", field.start, field.width));
                let val = values
                    .get(frame.saturating_sub(l.field_first) as usize)
                    .map_or("—", |v| v.1.as_str());
                put(
                    x2 + 74,
                    y,
                    left - x2 - 82,
                    23,
                    val,
                    0,
                    if *j == d.lab.active { accent } else { txt },
                    0,
                );
            }
            if let Some((j, vals)) = l.fields.iter().find(|(j, _)| *j == d.lab.active) {
                let f = &d.lab.fields[*j];
                let x = left + 15;
                let b = w - left - 30;
                title(
                    x,
                    80,
                    b,
                    &format!(
                        "{}    ·    {} {}    ·    帧 {}–{}",
                        f.name,
                        f.typ,
                        f.order,
                        l.field_first + 1,
                        l.field_first + vals.len() as u64
                    ),
                );
                let lo = vals
                    .iter()
                    .map(|v| v.0)
                    .filter(|v| v.is_finite())
                    .fold(f64::INFINITY, f64::min);
                let hi = vals
                    .iter()
                    .map(|v| v.0)
                    .filter(|v| v.is_finite())
                    .fold(f64::NEG_INFINITY, f64::max);
                let span = (hi - lo).max(f64::MIN_POSITIVE);
                let y0 = 112;
                let bh = h - 151;
                for k in 0..=4 {
                    boxfill(x, y0 + k * bh / 4, b, 1, edge);
                }
                let mut pts = vec![];
                let mut marker = None;
                for (k, (v, _)) in vals.iter().enumerate() {
                    if !v.is_finite() {
                        trace(dc, &pts, s(2), accent);
                        pts.clear();
                        continue;
                    }
                    let dx = x + (b - 1) * k as i32 / (vals.len() as i32 - 1).max(1);
                    let y = if hi == lo {
                        y0 + bh / 2
                    } else {
                        y0 + bh - (((v - lo) / span) * bh as f64) as i32
                    };
                    pts.push(Point { x: s(dx), y: s(y) });
                    if k as u64 + l.field_first == frame {
                        marker = Some((dx, y));
                    }
                }
                trace(dc, &pts, s(2), accent);
                if let Some((dx, y)) = marker {
                    boxfill(dx, y0, 1, bh, green);
                    rounded(dc, area(dx - 4, y - 4, 8, 8), s(8), green, green);
                }
                if lo.is_finite() {
                    sub(
                        x,
                        h - 30,
                        b,
                        &format!("最小 {lo:.4}    ·    最大 {hi:.4}    ·    点击曲线定位帧"),
                    );
                }
            } else {
                sub(left + 15, 91, w - left - 30, "字段超出当前帧宽或没有完整帧");
            }
        }
        2 | 5 => {
            let marks = l.page == 5;
            let audit = l.audit.as_ref();
            let n = if marks {
                d.lab.marks.len()
            } else {
                audit.map_or(0, |v| v.rows.len())
            };
            if marks {
                title(
                    14,
                    79,
                    w - 26,
                    &format!("{n} 个书签    ·    点击跳转，保存工程时包含注释"),
                );
            } else if let Some(v) = audit {
                title(14, 79, w - 28, &format!("{}    ·    {}", v.title, v.note));
            } else {
                empty("查找候选帧长、检查同步码位移，或用“分析”菜单推测字段");
                return;
            }
            let index = if marks { l.mark } else { l.selected };
            let rows = labui::rows(h);
            if n == 0 {
                empty(if marks {
                    "还没有书签。按 Ctrl+D 添加注释。"
                } else {
                    "没有符合条件的记录"
                });
                return;
            }
            let first = labui::row_first(index, rows, n);
            let x1 = w * 23 / 100;
            let x2 = w * 43 / 100;
            let x3 = w * 66 / 100;
            boxfill(0, 104, w, 23, pale);
            sub(14, 104, x1 - 17, "起始位");
            sub(
                x1,
                104,
                x2 - x1,
                if marks {
                    "注释"
                } else if audit.unwrap().rows[0].kind == 1 {
                    "候选帧长"
                } else {
                    "长度（位）"
                },
            );
            if !marks {
                sub(x2, 104, x3 - x2, "数值 / 码字");
                sub(x3, 104, w - x3 - 12, &format!("说明    {}/{n}", index + 1));
            }
            for k in first..(first + rows).min(n) {
                let y = 129 + (k - first) as i32 * 25;
                if k == index {
                    boxfill(0, y, w, 24, tint);
                }
                if marks {
                    let (pos, name) = &d.lab.marks[k];
                    text(14, y, x1 - 20, &pos.to_string());
                    text(x1, y, w - x1 - 12, name);
                } else {
                    let e = &audit.unwrap().rows[k];
                    text(14, y, x1 - 20, &e.pos.to_string());
                    text(x1, y, x2 - x1 - 10, &e.span.to_string());
                    text(x2, y, x3 - x2 - 10, &e.data);
                    put(
                        x3,
                        y,
                        w - x3 - 9,
                        23,
                        &e.reason,
                        0,
                        if e.kind == 0 { amber } else { accent },
                        0,
                    );
                }
            }
        }
        3 => {
            let Some(q) = l.quality.as_ref() else {
                empty("选择 PRBS 或已知参考文件，查看分段误码、误帧率和错误列");
                return;
            };
            let fer = if q.fer.n == 0 {
                "无完整帧".into()
            } else {
                format!(
                    "FER  {} / {}  ({:.3}%)",
                    q.fer.errors,
                    q.fer.n,
                    q.fer.rate() * 100.
                )
            };
            title(
                14,
                79,
                w - 28,
                &format!(
                    "BER  {} / {}  ({:.5e})    ·    {fer}",
                    q.all.errors,
                    q.all.n,
                    q.all.rate()
                ),
            );
            sub(
                14,
                101,
                w - 28,
                &format!(
                    "{}    ·    最长连续误码 {} 位    ·    点击有错区间定位",
                    q.name,
                    q.bursts.keys().next_back().unwrap_or(&0)
                ),
            );
            for (row, data) in [&q.series, &q.columns].iter().enumerate() {
                let (y, dy, name) = if row == 0 {
                    (129, h - 177, "误码趋势")
                } else {
                    (h - 40, 25, "帧内误码")
                };
                sub(14, y + dy / 2 - 12, 88, name);
                let width = w - 122;
                boxfill(105, y, width, dy, pale);
                let peak = data
                    .iter()
                    .map(|c| c.rate())
                    .fold(0f64, f64::max)
                    .max(1e-20);
                for (i, c) in data.iter().enumerate() {
                    if c.errors == 0 {
                        continue;
                    }
                    let from = width * i as i32 / data.len() as i32;
                    let to = width * (i + 1) as i32 / data.len() as i32;
                    let bh = (dy as f64 * c.rate() / peak).ceil() as i32;
                    boxfill(
                        105 + from,
                        y + dy - bh,
                        (to - from).max(1),
                        bh,
                        if row == 0 { accent } else { amber },
                    );
                }
            }
        }
        4 => {
            if let Some(pre) = &l.preview {
                title(
                    14,
                    80,
                    w - 29,
                    &format!(
                        "{}    ·    起点 {}    ·    {} → {} 位    ·    等待应用",
                        pre.chain,
                        pre.at,
                        pre.before.len(),
                        pre.after.len()
                    ),
                );
                for (i, arr) in [&pre.before, &pre.after].iter().enumerate() {
                    let y = 112 + i as i32 * 43;
                    sub(14, y, 81, if i == 0 { "原数据" } else { "预览" });
                    let n = arr.len().min(384);
                    let hex = bitraster::lab::pack(&arr[..n])
                        .iter()
                        .map(|b| format!("{b:02X} "))
                        .collect::<String>();
                    put(102, y, w - 118, 23, &hex, 2, txt, 0);
                    for (j, &v) in arr.iter().take(((w - 117) / 3) as usize).enumerate() {
                        boxfill(
                            102 + j as i32 * 3,
                            y + 24,
                            3,
                            10,
                            if v == 1 { accent } else { pale },
                        );
                    }
                }
                sub(
                    14,
                    h - 28,
                    w - 28,
                    "仅预览头部。点击应用写入编辑副本，随后可撤销、重做或另存。",
                );
            } else if !d.lab.log.is_empty() {
                title(14, 85, w - 25, "已执行的变换（含已撤销记录）");
                for (i, item) in d.lab.log.iter().rev().take(labui::rows(h)).enumerate() {
                    text(14, 115 + i as i32 * 25, w - 28, item);
                }
            } else {
                empty("选择变换或设置组合参数，生成预览后再应用");
            }
        }
        _ => {}
    }
}
