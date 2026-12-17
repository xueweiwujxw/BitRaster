use super::*;

fn frame(
    ctx: &Context,
    app: &mut App,
    size: egui::Vec2,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) -> usize {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        modifiers,
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| app.draw(ctx).unwrap());
    let mut pixels = 0;
    for (id, delta) in output.textures_delta.set {
        if id != egui::TextureId::Managed(0) {
            let [w, h] = delta.image.size();
            pixels += w * h;
        }
    }
    std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
    pixels
}
fn wheel(x: f32, y: f32, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(x, y),
        modifiers,
    }
}
fn example() -> (Context, App) {
    let ctx = Context::default();
    fonts(&ctx);
    let store =
        Store::load(&env::temp_dir().join(format!("br-interaction-{}", std::process::id())));
    let app = App::with_store(store, None, true);
    (ctx, app)
}

// Wall time includes egui layout, decoding and tessellation. It excludes the GPU and vsync.
#[test]
#[ignore = "interactive performance measurement, run with --release --ignored --nocapture"]
fn measure_viewport() {
    let path = env::temp_dir().join(format!("bitraster-scroll-{}.bin", std::process::id()));
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    for _ in 0..2048 {
        file.write_all(include_bytes!("../samples/telemetry.bin"))
            .unwrap();
    }
    drop(file);
    for (name, mode, zoom, width, motion) in [
        ("bitmap-1", 0, 0, 4096, 1),
        ("bitmap-2", 0, 1, 4096, 1),
        ("long-frame", 0, 0, 131072, 1),
        ("bitmap-horizontal", 0, 0, 4096, 2),
        ("bitmap-jump", 0, 0, 4096, 3),
        ("hex-scroll", 4, 1, 256, 1),
        ("hex-hover", 4, 1, 256, 0),
        ("fields", 0, 5, 128, 1),
    ] {
        let (ctx, mut app) = example();
        if name != "fields" {
            app.open(&path).unwrap();
        }
        let index = app.index;
        let t = &mut app.tabs[index];
        t.v.mode = mode;
        t.v.width = width;
        t.v.zoom = zoom;
        let mut times = vec![];
        let mut uploaded = 0usize;
        for n in 0..90 {
            let m = egui::Modifiers::NONE;
            let mut events = vec![egui::Event::PointerMoved(pos2(
                490. + (n % 32) as f32 * 15.,
                330.,
            ))];
            let d = if n % 20 < 10 { -24. } else { 24. };
            match motion {
                1 => events.push(wheel(0., d, m)),
                2 => events.push(wheel(d, 0., m)),
                3 => events.push(wheel(0., d * 50., m)),
                _ => {}
            }
            let start = Instant::now();
            let pixels = frame(&ctx, &mut app, vec2(1920., 1080.), events, m);
            if n >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1e3);
                uploaded += pixels * 4;
            }
        }
        times.sort_by(f64::total_cmp);
        eprintln!(
            "{name:20} p50 {:6.3} ms   p95 {:6.3} ms   bitmap {:8} B/frame   loads {}",
            times[39],
            times[75],
            uploaded / times.len(),
            app.tabs[index].paint.loads
        );
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn wrapped_texture_matches_a_fresh_render_and_bmp() {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.reference = Some(
        Binary::new(File::open(sample().with_file_name("sample-errors.bin")).unwrap()).unwrap(),
    );
    t.doc.lab.base = 128;
    for layer in 0..=4 {
        t.doc.lab.mode = layer;
        for stride in [1, 3] {
            t.v.stride = stride;
            t.v.lsb = stride == 3;
            t.v.invert = layer % 2 == 1;
            for (row, col) in [
                (0, 0),
                (1, 0),
                (1, 7),
                (4, 2),
                (6, 8),
                (3, 8),
                (0, 1),
                (12, 31),
                (13, 27),
                (14, 22),
                (15, 32),
                (13, 29),
                (164, 7),
                (165, 8),
                (166, 9),
                (508, 3),
                (509, 0),
            ] {
                let spec = GridSpec {
                    base: 0,
                    bit_len: t.bits(),
                    width: 128,
                    stride,
                    column: col,
                    top: row * 128 * stride + 3,
                    cols: 89,
                    rows: 11,
                };
                let _ = ctx.run(Default::default(), |ctx| {
                    t.load_view(ctx, spec, View::Bitmap).unwrap();
                });
                let expected = t.bitmap_region(spec).unwrap();
                let actual = t.paint.bitmap_pixels().unwrap();
                assert_eq!(
                    actual.as_ref(),
                    expected.pixels.as_slice(),
                    "layer {layer} row {row} col {col} stride {stride}"
                );
                let encode = |pixels: &[Color]| {
                    let mut encoded = Vec::new();
                    grid::write_bitmap(&mut encoded, spec.cols, spec.rows, pixels, |c| shade(*c))
                        .unwrap();
                    encoded
                };
                assert_eq!(encode(&actual), encode(&expected.pixels));
            }
        }
    }
}

fn button(p: Pos2, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton {
        pos: p,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers,
    }
}
fn wide_example() -> (Context, App) {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.v.width = 1024;
    t.v.zoom = 3;
    t.panel = Panel::None;
    t.doc.lab.mode = 0;
    t.col = 100;
    t.top = 1024 * 6;
    for _ in 0..3 {
        frame(
            &ctx,
            &mut app,
            vec2(1440., 944.),
            vec![],
            egui::Modifiers::NONE,
        );
    }
    (ctx, app)
}

#[test]
fn fresh_drag_anchors_on_press_then_tracks_release() {
    let (ctx, mut app) = wide_example();
    let size = vec2(1440., 944.);
    let a = pos2(530., 240.);
    let b = a + vec2(104., 12.);
    let m = egui::Modifiers::ALT;
    let moved = egui::Event::PointerMoved;
    app.tabs[0].sel = Some(Selection {
        first: 0,
        last: 45,
        rect: false,
    });
    frame(&ctx, &mut app, size, vec![moved(a), button(a, true, m)], m);
    let start = app.tabs[0].paint.hover.unwrap();
    assert_eq!(app.tabs[0].caret, start);
    frame(&ctx, &mut app, size, vec![moved(b)], m);
    let last = start + 26 + 3 * 1024;
    assert_eq!(
        app.tabs[0].sel,
        Some(Selection {
            first: start,
            last,
            rect: true
        })
    );
    frame(&ctx, &mut app, size, vec![button(b, false, m)], m);
    assert_eq!(app.tabs[0].caret, last);
    let shift = egui::Modifiers::SHIFT;
    frame(
        &ctx,
        &mut app,
        size,
        vec![moved(a), button(a, true, shift)],
        shift,
    );
    frame(&ctx, &mut app, size, vec![button(a, false, shift)], shift);
    assert_eq!(
        app.tabs[0].sel,
        Some(Selection {
            first: last,
            last: start,
            rect: false
        })
    );
}

#[test]
fn wheel_keeps_cursor_bit_and_updates_only_new_texels() {
    let (ctx, mut app) = wide_example();
    let size = vec2(1440., 944.);
    let p = pos2(585., 248.);
    let plain = egui::Modifiers::NONE;
    let send = |app: &mut App, x, y, m| {
        frame(
            &ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(p), wheel(x, y, m)],
            m,
        )
    };
    let prev = app.tabs[0].top;
    for _ in 0..3 {
        assert_eq!(send(&mut app, -1., -1., plain), 0);
    }
    assert_eq!(app.tabs[0].top, prev);
    let pixels = send(&mut app, -1., -1., plain);
    let t = &app.tabs[0];
    assert_eq!(t.top, prev + 1024);
    assert_eq!(t.col, 101);
    assert_eq!(pixels, t.paint.visible + t.paint.rows - 1);
    let focus = t.paint.hover.unwrap();
    let ctrl = egui::Modifiers {
        command: true,
        ctrl: true,
        ..Default::default()
    };
    send(&mut app, 0., 24., ctrl);
    assert_eq!(app.tabs[0].v.zoom, 4);
    assert_eq!(app.tabs[0].paint.hover, Some(focus));
    send(&mut app, 0., -24., ctrl);
    assert_eq!(app.tabs[0].paint.hover, Some(focus));
    assert_eq!(app.tabs[0].v.zoom, 3);
}

#[test]
fn scroll_thumb_retains_grab_offset_on_large_files() {
    let ctx = Context::default();
    let m = egui::Modifiers::NONE;
    let max = 7_000_000_000u64;
    let mut at = max / 2;
    let mut draw = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(550., 560.))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                at = bar(
                    ui,
                    Rect::from_min_size(pos2(500., 20.), vec2(12., 500.)),
                    true,
                    at,
                    max,
                    100,
                    true,
                );
            });
        });
        at
    };
    draw(vec![]);
    let p = pos2(506., 258.);
    assert_eq!(
        draw(vec![egui::Event::PointerMoved(p), button(p, true, m)]),
        max / 2
    );
    let end = p + vec2(0., 47.);
    assert_eq!(draw(vec![egui::Event::PointerMoved(end)]), max * 6 / 10);
    assert_eq!(draw(vec![button(end, false, m)]), max * 6 / 10);
}

#[test]
fn field_cache_follows_scroll_in_both_directions() {
    let (ctx, mut app) = example();
    for line in [0, 3, 11, 4, 320, 319, 2] {
        app.tabs[0].top = 128 * line;
        frame(
            &ctx,
            &mut app,
            vec2(1440., 944.),
            vec![],
            egui::Modifiers::NONE,
        );
        let t = &mut app.tabs[0];
        let sc = t.scope();
        let f = &t.doc.lab.fields[t.doc.lab.active];
        let expected = (0..256.min((t.bits() - t.top) / 128))
            .map(|i| f.read(&mut t.doc.raw, sc, t.top + 128 * i).unwrap().0)
            .collect::<Vec<_>>();
        assert_eq!(t.paint.trace, expected);
        for (&index, value) in &t.paint.field_values {
            assert_eq!(
                *value,
                t.doc.lab.fields[index]
                    .read(&mut t.doc.raw, sc, t.top)
                    .unwrap()
                    .1
            );
        }
    }
}

// Drive the same widgets that ship in the app. Find popup actions by their
// painted labels so the tests tolerate platform-specific glyph widths.
fn menu_frame(ctx: &Context, app: &mut App, events: Vec<egui::Event>) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 944.))),
            events,
            ..Default::default()
        },
        |ctx| app.draw(ctx).unwrap(),
    )
}
fn label_point(out: &egui::FullOutput, label: &str) -> Pos2 {
    out.shapes
        .iter()
        .rev()
        .find_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                if t.galley.text() == label {
                    return Some(t.pos + t.galley.size() * 0.5);
                }
            }
            None
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}
fn click(ctx: &Context, app: &mut App, pos: Pos2, button: egui::PointerButton) -> egui::FullOutput {
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Default::default(),
    };
    menu_frame(ctx, app, vec![egui::Event::PointerMoved(pos), press(true)]);
    menu_frame(ctx, app, vec![press(false)])
}
fn menu_choose(ctx: &Context, app: &mut App, pos: Pos2, title: &str) -> egui::FullOutput {
    for _ in 0..3 {
        menu_frame(ctx, app, vec![]);
    }
    click(ctx, app, pos, egui::PointerButton::Secondary);
    menu_frame(ctx, app, vec![]);
    let popup = menu_frame(ctx, app, vec![]);
    let point = label_point(&popup, title);
    let out = click(ctx, app, point, egui::PointerButton::Primary);
    assert!(!ctx.is_context_menu_open());
    out
}

#[test]
fn context_bitmap_preserves_rectangle_and_uses_clicked_row() {
    let (ctx, mut app) = wide_example();
    let p = pos2(530., 240.);
    menu_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(p)]);
    let t = &mut app.tabs[0];
    let at = t.paint.hover.unwrap();
    let rect = Selection {
        first: at - 1,
        last: at + 1024 + 6,
        rect: true,
    };
    t.sel = Some(rect);
    let expected = t.row_at(at);
    assert_ne!(expected, t.top);
    menu_choose(&ctx, &mut app, p, "用此行作差分基准");
    let t = &app.tabs[0];
    assert_eq!(t.caret, at);
    assert_eq!(t.sel, Some(rect));
    assert_eq!(t.doc.lab.base, expected);
    assert_eq!(t.doc.lab.mode, 3);
    menu_choose(&ctx, &mut app, p + vec2(52., 0.), "添加书签");
    let t = &app.tabs[0];
    assert_eq!(t.caret, at + 13);
    assert_eq!(t.region().width, 1);
    assert_eq!(t.doc.lab.marks.last().unwrap().0, at + 13);
    assert_eq!(
        t.form.editing_mark.as_ref().unwrap().0,
        t.doc.lab.marks.len() - 1
    );
}

#[test]
fn context_hex_copies_bytes_and_keeps_partial_rows_bounded() {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.switch_view(4);
    t.panel = Panel::None;
    t.v.width = 128;
    let out = menu_choose(&ctx, &mut app, pos2(447., 186.), "复制 HEX");
    let t = &mut app.tabs[0];
    assert_eq!(t.region().width, 8);
    let expected = as_hex(&t.selection_text().unwrap()).unwrap();
    assert!(out
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c,egui::OutputCommand::CopyText(s) if *s==expected)));
    assert_eq!(t.cell_range(16, 0, false).bounds(), 0..24);
    assert_eq!(t.cell_range(0, 16, false).bounds(), 0..24);
    t.v.width = 19;
    assert_eq!(t.cell_range(16, 16, false).bounds(), 16..19);
    assert_eq!(t.cell_end(t.bits() - 2), t.bits() - 1);
    assert_eq!(
        as_hex("1010101000000001\r\n1111000000001111").unwrap(),
        "AA 01\r\nF0 0F"
    );
    assert!(as_hex("10101010\r\n1").is_err());
}

#[test]
fn context_gutter_selects_sampled_bits_and_clips_the_last_row() {
    let (ctx, mut app) = wide_example();
    app.tabs[0].v.stride = 3;
    menu_choose(&ctx, &mut app, pos2(273., 209.), "提取选区…");
    let t = &mut app.tabs[0];
    assert_eq!(t.form.step, 3);
    assert_eq!(t.form.width, 1024);
    assert_eq!(t.form.count, 1);
    assert_eq!(t.form.start % t.pitch(), 0);
    let tail = t.row_at(t.bits() - 1);
    t.select_row(tail);
    let r = t.region();
    assert_eq!(r.width, (t.bits() - tail).div_ceil(3));
    r.dimensions(t.bits()).unwrap();
}

#[test]
fn context_file_compare_keeps_active_tab_and_close_protects_edits() {
    let (ctx, mut app) = example();
    app.open(&sample().with_file_name("sample-errors.bin"))
        .unwrap();
    let p = pos2(99., 174.);
    menu_choose(&ctx, &mut app, p, "与当前文件并排对照");
    assert_eq!(app.index, 1);
    assert_eq!(
        app.tabs[1].peer.as_ref().unwrap().doc.path,
        app.tabs[0].doc.path
    );
    app.tabs[0].edit(0, 8, None).unwrap();
    menu_choose(&ctx, &mut app, p, "关闭文件");
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.index, 0);
    assert!(app.ask == Some(Ask::Close));
}

#[test]
fn context_field_and_mark_edit_the_clicked_record() {
    let (ctx, mut app) = example();
    for _ in 0..3 {
        menu_frame(&ctx, &mut app, vec![]);
    }
    let labels = menu_frame(&ctx, &mut app, vec![]);
    let t = &app.tabs[0];
    let index = (t.doc.lab.active + 1) % 3;
    let field = &t.doc.lab.fields[index];
    let p = label_point(&labels, &field.name);
    let definition = field.line();
    menu_choose(&ctx, &mut app, p, "编辑字段…");
    let t = &mut app.tabs[0];
    assert_eq!(t.doc.lab.active, index);
    assert_eq!(t.form.field, definition);
    t.panel = Panel::Marks;
    t.doc.lab.marks = vec![(123, "first".into()), (456, "second".into())];
    for _ in 0..3 {
        menu_frame(&ctx, &mut app, vec![]);
    }
    let p = label_point(&menu_frame(&ctx, &mut app, vec![]), "second");
    menu_choose(&ctx, &mut app, p, "编辑备注…");
    assert_eq!(app.tabs[0].form.editing_mark, Some((1, "second".into())));
}

#[test]
fn context_text_selection_and_paste_keep_input_focus() {
    let (ctx, mut app) = wide_example();
    let p = pos2(283., 120.);
    menu_choose(&ctx, &mut app, p, "全选");
    let out = menu_choose(&ctx, &mut app, p, "粘贴");
    assert!(out.viewport_output.values().any(|v| v
        .commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::RequestPaste))));
    menu_frame(&ctx, &mut app, vec![egui::Event::Paste("A.7".into())]);
    assert_eq!(app.tabs[0].offset, "A.7");
}

#[test]
fn context_analysis_copies_the_clicked_row_without_applying_it() {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.panel = Panel::Results;
    t.form.action = 1;
    t.report = Arc::new(Output::Audit(
        signal::Audit {
            rows: vec![signal::Event {
                pos: 133,
                span: 273,
                data: "A0B1".into(),
                reason: "candidate".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        1,
    ));
    for _ in 0..3 {
        menu_frame(&ctx, &mut app, vec![]);
    }
    let p = label_point(&menu_frame(&ctx, &mut app, vec![]), "candidate");
    let out = menu_choose(&ctx, &mut app, p, "复制此行");
    assert!(out
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c,egui::OutputCommand::CopyText(s) if s=="133\t273\tA0B1\tcandidate")));
    assert_eq!(app.tabs[0].v.width, 128);
    menu_choose(&ctx, &mut app, p, "应用候选帧长");
    assert_eq!(app.tabs[0].origin, 133);
    assert_eq!(app.tabs[0].v.width, 273);
}

#[test]
fn context_closing_an_inactive_file_retains_the_current_document() {
    let (ctx, mut app) = example();
    app.open(&sample().with_file_name("sample-errors.bin"))
        .unwrap();
    app.open(&sample().with_file_name("prbs15.bin")).unwrap();
    let path = app.tabs[app.index].doc.path.clone();
    menu_choose(&ctx, &mut app, pos2(99., 174.), "关闭文件");
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.tabs[app.index].doc.path, path);
}

#[test]
fn selection_outline_never_overwrites_a_bit() {
    let origin = pos2(120., 30.);
    for &zoom in &ZOOMS {
        let z = zoom as f32;
        let mut bands = BitmapBands::default();
        for y in 0..1100 {
            let (a, b) = match y {
                0 => (125, 128),
                1099 => (0, 17),
                _ => (0, 128),
            };
            bands.push(Rect::from_min_max(
                origin + vec2(a as f32 * z, y as f32 * z),
                origin + vec2(b as f32 * z, (y + 1) as f32 * z),
            ));
        }
        assert_eq!(bands.0.len(), 3);
        let mesh = bands.outline(origin, false);
        assert!((16..=240).contains(&mesh.vertices.len()));
        for quad in mesh.vertices.chunks_exact(4) {
            let mut bounds = Rect::NOTHING;
            for v in quad {
                bounds.extend_with(v.pos);
            }
            assert!(bands.0.iter().all(|r| !r.intersect(bounds).is_positive()));
        }
    }
}

#[test]
fn binary_caret_tracks_rendered_glyphs_across_scales() {
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let (ctx, mut app) = wide_example();
        ctx.set_pixels_per_point(scale);
        let t = &mut app.tabs[0];
        t.switch_view(1);
        for _ in 0..3 {
            menu_frame(&ctx, &mut app, vec![]);
        }
        let out = menu_frame(&ctx, &mut app, vec![]);
        assert!((out.pixels_per_point - scale).abs() < 0.01);
        let t = &app.tabs[0];
        let spec = t.paint.key.unwrap().0;
        let row = 3;
        let expected = &t.paint.lines[row][t.unit().field_width()..];
        let line = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == expected => Some(t),
                _ => None,
            })
            .find(|t| t.pos.y > 0.)
            .unwrap();
        let run = &line.galley.rows[0];
        let i = run.glyphs.len() - 1;
        let left = line.pos.x + run.x_offset(i);
        let right = line.pos.x + run.x_offset(i + 1);
        let pt = pos2((left + right) / 2., line.pos.y + line.galley.size().y * 0.5);
        assert_eq!(
            binary_hit(&line.galley, (run.x_offset(8) + run.x_offset(9)) / 2.),
            None
        );
        let out = click(&ctx, &mut app, pt, egui::PointerButton::Primary);
        assert_eq!(
            Some(app.tabs[0].caret),
            spec.position(spec.cols - 1, row),
            "DPI {scale}"
        );
        assert!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(r)
            if r.rect.contains(pt) && (r.rect.left()-left).abs()<0.01 && (r.rect.right()-right).abs()<0.01)),"DPI {scale}");
    }
}

fn finish_analysis(ctx: &Context, t: &mut Tab) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while t.job.is_some() {
        assert!(Instant::now() < deadline);
        t.poll(ctx).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn ber_failures_replace_results_and_remain_visible_on_hover() {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.form.action = 3;
    t.form.reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/sample-128bit.bin");
    t.start(Work::Analyze).unwrap();
    finish_analysis(&ctx, t);
    assert!(
        matches!(t.report.as_ref(),Output::Quality(q) if q.all.n==32768 && q.uncompared==32768)
    );
    t.form.reference.clear();
    t.start(Work::Analyze).unwrap();
    assert!(matches!(t.report.as_ref(), Output::Analyzing));
    finish_analysis(&ctx, t);
    let Output::Failed(msg) = t.report.as_ref() else {
        panic!()
    };
    let reason = msg.clone();
    assert!(reason.contains("参考文件"));
    for _ in 0..3 {
        let out = menu_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(pos2(441., 258.))],
        );
        label_point(&out, &reason);
    }
    let t = &mut app.tabs[0];
    t.form.action = 4;
    t.form.limit = 100;
    t.start(Work::Analyze).unwrap();
    finish_analysis(&ctx, t);
    assert!(
        matches!(t.report.as_ref(),Output::Failed(s) if s.contains("256") && s.contains("100"))
    );
    t.form.limit = 0;
    t.start(Work::Analyze).unwrap();
    finish_analysis(&ctx, t);
    assert!(matches!(t.report.as_ref(),Output::Failed(s) if s.contains("PRBS")));
    t.form.action = 2;
    t.form.word = "??".into();
    t.start(Work::Analyze).unwrap();
    finish_analysis(&ctx, t);
    assert!(matches!(t.report.as_ref(),Output::Failed(s) if s.contains("已知位")));
    t.form.word = "D3A57C96".into();
    t.discard_stale_analysis();
    assert!(matches!(t.report.as_ref(), Output::Empty));
    t.start(Work::Analyze).unwrap();
    t.job.as_ref().unwrap().stop.store(true, Ordering::Relaxed);
    finish_analysis(&ctx, t);
    assert!(matches!(t.report.as_ref(), Output::Cancelled));
}

#[test]
fn reference_ber_rejects_invalid_ranges_and_has_exact_segment_offsets() {
    let (ctx, mut app) = example();
    let t = &mut app.tabs[0];
    t.form.action = 3;
    t.form.reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/sample-128bit.bin");
    for (tx, radius, limit, expected) in [
        (32768, 0, 0, "TX"),
        (32767, 1, 0, "129"),
        (0, 0, 40000, "32768"),
    ] {
        t.form.tx = tx;
        t.form.radius = radius;
        t.form.limit = limit;
        t.start(Work::Analyze).unwrap();
        finish_analysis(&ctx, t);
        assert!(matches!(t.report.as_ref(),Output::Failed(s) if s.contains(expected)));
    }
    t.set_origin(131);
    t.form.limit = 1027;
    t.start(Work::Analyze).unwrap();
    finish_analysis(&ctx, t);
    let Output::Quality(q) = t.report.as_ref() else {
        panic!()
    };
    assert_eq!((q.all.n, q.fer.n, q.uncompared), (1027, 8, 0));
    let mut next = 131;
    for (i, b) in q.series.iter().enumerate() {
        assert_eq!(q.segment_start(i), next);
        next += b.n;
    }
    assert_eq!(next, 1158);
    t.form.limit = 4096;
    t.start(Work::Analyze).unwrap();
    t.form.tx = 1;
    finish_analysis(&ctx, t);
    assert!(matches!(t.report.as_ref(), Output::Empty));
}

#[test]
fn bitmap_selection_tint_retains_contrast_and_skips_hairlines() {
    let origin = pos2(100., 30.);
    for (w, h) in [(1., 1.), (1., 300.), (240., 2.), (2., 2.), (280., 144.)] {
        let r = Rect::from_min_size(origin + vec2(13., 7.), vec2(w, h));
        let bands = BitmapBands(vec![r]);
        let border = bands.outline(origin, true);
        for quad in border.vertices.chunks_exact(4) {
            let mut bounds = Rect::NOTHING;
            for v in quad {
                bounds.extend_with(v.pos);
            }
            assert!(!r.intersect(bounds).is_positive());
        }
        for layer in 0..=4 {
            let tint = bands.fill(layer);
            if w.min(h) <= 2. {
                assert!(tint.is_empty());
                continue;
            }
            assert_eq!(tint.vertices.len(), 4);
            for v in tint.vertices {
                let c = v.color;
                assert!(r.contains(v.pos));
                assert!((48..=85).contains(&c.a()));
                assert!(c.b() > c.g() && c.g() > c.r() && c.b() <= c.a());
            }
        }
    }
}

#[test]
fn dragging_a_bitmap_selection_never_reloads_or_uploads_texels() {
    let (ctx, mut app) = wide_example();
    let size = vec2(1440., 944.);
    let a = pos2(440., 189.);
    let m = egui::Modifiers::ALT;
    for zoom in 0..3 {
        app.tabs[0].v.zoom = zoom;
        frame(&ctx, &mut app, size, vec![], m);
        let loads = app.tabs[0].paint.loads;
        let b = pos2(733., 218.);
        for events in [
            vec![egui::Event::PointerMoved(a), button(a, true, m)],
            vec![egui::Event::PointerMoved(b)],
            vec![button(b, false, m)],
        ] {
            assert_eq!(frame(&ctx, &mut app, size, events, m), 0);
        }
        assert_eq!(app.tabs[0].paint.loads, loads);
        assert!(app.tabs[0].sel.is_some_and(|s| s.rect && s.first != s.last));
    }
}

fn protocol_app() -> (Context, App) {
    let (ctx, mut app) = example();
    app.open(&sample().with_file_name("payload.bin")).unwrap();
    let t = &mut app.tabs[app.index];
    t.v.width = 1024;
    t.v.zoom = 0;
    t.v.mode = 0;
    t.v.stride = 1;
    t.panel = Panel::None;
    for _ in 0..3 {
        menu_frame(&ctx, &mut app, vec![]);
    }
    (ctx, app)
}
fn hit_label(ctx: &Context, app: &mut App, title: &str) {
    for _ in 0..3 {
        menu_frame(ctx, app, vec![]);
    }
    let output = menu_frame(ctx, app, vec![]);
    let at = label_point(&output, title);
    click(ctx, app, at, egui::PointerButton::Primary);
}
#[test]
fn protocol_gui_run_locate_and_toggle_cached_overlay() {
    let (ctx, mut app) = protocol_app();
    app.command(80, &ctx).unwrap();
    app.pick = Some(Pick::OpenLayout);
    app.selected(sample().with_file_name("payload.toml"))
        .unwrap();
    hit_label(&ctx, &mut app, "误码率");
    assert!(app.tabs[app.index].designer.as_ref().unwrap().ber);
    hit_label(&ctx, &mut app, "运行比较");
    let t = &mut app.tabs[app.index];
    assert!(t.designer.is_none());
    finish_analysis(&ctx, t);
    assert!(matches!(t.report.as_ref(),Output::Measured(r) if r.all.errors==65));
    hit_label(&ctx, &mut app, "错误位置");
    let t = &mut app.tabs[app.index];
    assert_eq!(t.report_page, 4);
    let spec = t.paint.key.unwrap().0;
    let loads = t.paint.loads;
    let marked = t.paint.image.as_ref().unwrap().pixels[2 * spec.cols + 84];
    assert!([Color::from_rgb(189, 0, 49), Color::from_rgb(255, 107, 114)].contains(&marked));
    menu_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.tabs[app.index].paint.loads, loads);
    hit_label(&ctx, &mut app, "位图标记");
    menu_frame(&ctx, &mut app, vec![]);
    let t = &app.tabs[app.index];
    assert_ne!(
        marked,
        t.paint.image.as_ref().unwrap().pixels[2 * spec.cols + 84]
    );
    hit_label(&ctx, &mut app, "下一错误");
    assert_eq!(app.tabs[app.index].caret, 2132);
    hit_label(&ctx, &mut app, "上一错误");
    assert_eq!(app.tabs[app.index].caret, 221 * 1024 + 864);
    for title in ["分段", "逐列", "突发", "锁定状态"] {
        hit_label(&ctx, &mut app, title);
    }
    app.command(80, &ctx).unwrap();
    hit_label(&ctx, &mut app, "协议解码");
    finish_analysis(&ctx, &mut app.tabs[app.index]);
    hit_label(&ctx, &mut app, "首个异常");
    let t = &app.tabs[app.index];
    assert_eq!((t.caret, t.report_row), (2048, 2));
}
#[test]
fn protocol_gui_long_selection_and_invalid_draft_are_transactional() {
    let (ctx, mut app) = protocol_app();
    let i = app.index;
    app.tabs[i].sel = Some(Selection {
        first: 1024 + 64,
        last: 1024 + 991,
        rect: false,
    });
    app.command(82, &ctx).unwrap();
    let d = app.tabs[i].designer.as_mut().unwrap();
    let r = &d.doc.fields[d.index];
    assert_eq!((r.start, r.width, r.typ.as_str()), (64, 928, "HEX"));
    d.doc.ber.source = ber::Source::Prbs;
    d.doc.ber.seed = "0".into();
    d.ber = true;
    hit_label(&ctx, &mut app, "运行比较");
    assert!(app.tabs[i]
        .designer
        .as_ref()
        .unwrap()
        .error
        .contains("种子"));
    assert!(app.tabs[i].form.protocol.is_none());
    app.pick = Some(Pick::OpenLayout);
    assert!(app
        .selected(sample().with_file_name("telemetry.brfields"))
        .is_err());
    assert_eq!(
        app.tabs[i].designer.as_ref().unwrap().doc.fields[0].width,
        928
    );
    hit_label(&ctx, &mut app, "取消");
    assert!(app.tabs[i].designer.is_none());
    assert!(app.tabs[i].form.protocol.is_none());
    assert_eq!(app.tabs[i].region().width, 928);
}
#[test]
fn protocol_gui_restores_only_with_consent_and_clears_paths() {
    let (ctx, mut app) = protocol_app();
    let i = app.index;
    app.command(81, &ctx).unwrap();
    let d = app.tabs[i].designer.as_mut().unwrap();
    d.doc = protocol::Template::parse(include_str!("../samples/payload.toml")).unwrap();
    d.doc.ber.source = ber::Source::Reference;
    d.tx_path = sample().with_file_name("telemetry.bin");
    d.doc.ber.tx.invert = true;
    hit_label(&ctx, &mut app, "应用");
    let t = &mut app.tabs[i];
    assert!(t.form.protocol.is_some() && t.job.is_none());
    t.show_errors = false;
    let path = env::temp_dir().join(format!(
        "bitraster-protocol-prefs-{}.conf",
        std::process::id()
    ));
    let mut store = Store::load(&path);
    t.remember(&mut store);
    store.flush().unwrap();
    let mut copy = Store::load(&path);
    let reopened = Tab::open(&t.doc.path, &copy).unwrap();
    assert_eq!(reopened.form.protocol, t.form.protocol);
    assert_eq!(reopened.form.tx_path, t.form.tx_path);
    assert!(!reopened.show_errors);
    copy.prefs.global.set("params", false);
    copy.prefs.privacy();
    let m = copy
        .prefs
        .lookup(&t.doc.path.to_string_lossy(), &t.doc.revision)
        .unwrap();
    for key in ["protocol", "compare_tx", "mark_errors"] {
        assert!(m.get(key).is_none());
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn protocol_gui_example_from_help_fits_small_screen() {
    let (ctx, mut app) = example();
    app.command(83, &ctx).unwrap();
    let d = app.tabs[app.index].designer.as_ref().unwrap();
    assert_eq!(d.doc.fields[2].width, 928);
    for &(width, height) in &[(840., 622.), (780., 500.), (1440., 944.)] {
        for _ in 0..4 {
            frame(
                &ctx,
                &mut app,
                vec2(width, height),
                vec![],
                Default::default(),
            );
        }
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                ..Default::default()
            },
            |ctx| app.draw(ctx).unwrap(),
        );
        for title in ["运行比较", "误码率", "协议模板", "导入 TOML"] {
            let at = label_point(&out, title);
            assert!(
                at.x >= 0. && at.x < width && at.y >= 0. && at.y < height,
                "{title} at {at:?}"
            );
        }
    }
}
