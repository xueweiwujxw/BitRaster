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
