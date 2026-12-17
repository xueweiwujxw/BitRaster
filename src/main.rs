#![cfg_attr(windows, windows_subsystem = "windows")]

#[allow(dead_code)]
mod grid;
#[allow(dead_code)]
mod view;

use bitraster::{
    ber,
    lab::{self, Field, Project, Scope},
    prefs::{Display, Store, Values, ZOOMS},
    protocol, signal,
    studio::{self, Code, History, Region, Revision},
    transform, Binary, BitOrder,
};
use eframe::egui::emath::GuiRounding;
use eframe::egui::{
    self, pos2, vec2, Color32 as Color, Context, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui,
};
use egui_file_dialog::{DialogState, FileDialog};
use grid::{Grid, GridSpec, Selection};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
use view::{Document, OffsetFormat, View};
type Res<T> = io::Result<T>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const BLUE: Color = Color::from_rgb(37, 91, 222);
const TEAL: Color = Color::from_rgb(0, 120, 115);
const INK: Color = Color::from_rgb(28, 43, 68);
const MUTED: Color = Color::from_rgb(84, 103, 130);
const PAPER: Color = Color::from_rgb(245, 248, 252);
const VIEWS: [&str; 5] = ["比特位图", "二进制", "十六进制", "文本", "十六进制 + 文本"];
const PAIRS: [(Color, Color); 6] = [
    (Color::from_rgb(229, 238, 255), Color::from_rgb(29, 67, 126)),
    (Color::from_rgb(213, 247, 236), Color::from_rgb(3, 104, 92)),
    (
        Color::from_rgb(240, 225, 255),
        Color::from_rgb(113, 59, 158),
    ),
    (Color::from_rgb(255, 237, 201), Color::from_rgb(162, 82, 10)),
    (Color::from_rgb(255, 223, 230), Color::from_rgb(168, 48, 72)),
    (
        Color::from_rgb(220, 243, 255),
        Color::from_rgb(18, 105, 153),
    ),
];
fn err(s: impl ToString) -> io::Error {
    io::Error::other(s.to_string())
}
fn settings_path() -> PathBuf {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(|x| PathBuf::from(x).join("BitRaster"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|x| PathBuf::from(x).join(".config")))
            .map(|p| p.join("bitraster"))
    };
    base.unwrap_or_else(|| env::temp_dir().join("BitRaster"))
        .join("settings.v1")
}
fn sample() -> PathBuf {
    let parent = env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(Path::new("."))
        .to_owned();
    for p in [
        parent.join("samples"),
        parent.join("../Resources/samples"),
        PathBuf::from("samples"),
    ] {
        let s = p.join("telemetry.brproj");
        if s.is_file() {
            return s;
        }
    }
    parent.join("samples/telemetry.brproj")
}
fn fonts(ctx: &Context) {
    let mut defs = egui::FontDefinitions::default();
    let name = "BitRasterSC".to_owned();
    defs.font_data.insert(
        name.clone(),
        // Center CJK ink alongside the Latin capitals and figures on the same line.
        egui::FontData::from_static(include_bytes!("../assets/ui.otf"))
            .tweak(egui::FontTweak {
                y_offset_factor: -0.073,
                ..Default::default()
            })
            .into(),
    );
    for family in defs.families.values_mut() {
        family.push(name.clone());
    }
    for (id, data) in [
        ("sans", include_bytes!("../assets/sans.ttf").as_slice()),
        ("strong", include_bytes!("../assets/strong.ttf").as_slice()),
    ] {
        defs.font_data
            .insert(id.into(), egui::FontData::from_static(data).into());
    }
    let prop = defs
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap();
    prop.insert(0, "sans".into());
    let mut strong = prop.clone();
    strong.insert(0, "strong".into());
    defs.families
        .insert(egui::FontFamily::Name("strong".into()), strong);
    ctx.set_fonts(defs);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = Color::WHITE;
    style.visuals.extreme_bg_color = Color::WHITE;
    style.visuals.window_fill = Color::WHITE;
    style.visuals.window_corner_radius = egui::CornerRadius::same(12);
    style.visuals.window_stroke = Stroke::new(1., BORDER);
    style.visuals.selection.bg_fill = TINT;
    style.visuals.selection.stroke = Stroke::new(1.5, BLUE);
    style.visuals.hyperlink_color = BLUE;
    let v = &mut style.visuals.widgets;
    v.noninteractive.bg_stroke = Stroke::new(1., BORDER);
    v.noninteractive.fg_stroke = Stroke::new(1.3, INK);
    v.inactive.weak_bg_fill = Color::WHITE;
    v.inactive.bg_fill = Color::WHITE;
    v.inactive.bg_stroke = Stroke::new(1., Color::from_rgb(205, 215, 229));
    v.inactive.fg_stroke = Stroke::new(1.5, INK);
    for s in [&mut v.hovered, &mut v.active, &mut v.open] {
        s.bg_fill = TINT;
        s.weak_bg_fill = TINT;
        s.bg_stroke = Stroke::new(1., Color::from_rgb(149, 181, 244));
        s.fg_stroke = Stroke::new(1.6, BLUE);
        s.expansion = 0.;
    }
    for s in [
        &mut v.inactive,
        &mut v.hovered,
        &mut v.active,
        &mut v.open,
        &mut v.noninteractive,
    ] {
        s.corner_radius = egui::CornerRadius::same(6);
    }
    style.spacing.interact_size = vec2(36., 29.);
    style.spacing.item_spacing = vec2(8., 7.);
    style.spacing.button_padding = vec2(9., 4.);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.icon_width = 16.;
    style.spacing.icon_spacing = 6.;
    for s in style.text_styles.values_mut() {
        s.size = s.size.max(14.);
    }
    ctx.set_style(style)
}
fn icon() -> egui::IconData {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let (i, j) = ((x - 10i32).div_euclid(12), (y - 10i32).div_euclid(12));
            let lit = (0..4).contains(&i)
                && (0..4).contains(&j)
                && (x - 10) % 12 < 8
                && (y - 10) % 12 < 8
                && [5, 9, 7, 12][j as usize] & (1 << i) != 0;
            rgba.extend(if lit {
                [255, 255, 255, 255]
            } else {
                [15, 109, 139, 255]
            });
        }
    }
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
fn window_size(g: &Values) -> [f32; 3] {
    if let Some(s) = g.get("size") {
        let mut parts = s.split_whitespace().map(str::parse::<u32>);
        if let (Some(Ok(w @ 780..=16384)), Some(Ok(h @ 500..=16384)), Some(Ok(m @ 0..=1))) =
            (parts.next(), parts.next(), parts.next())
        {
            return [w as f32, h as f32, m as f32];
        }
    }
    [1440., 920., 0.]
}
fn main() -> eframe::Result<()> {
    let app = App::new();
    let [width, height, maximized] = window_size(&app.store.prefs.global);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_maximized(maximized > 0.)
            .with_min_inner_size([780., 500.])
            .with_icon(icon()),
        vsync: true,
        #[cfg(windows)]
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            desired_maximum_frame_latency: Some(1),
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "BitRaster",
        opts,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
include!("context.rs");
include!("chrome.rs");
include!("workspace.rs");
include!("analysis.rs");
include!("viewport.rs");
include!("interface.rs");
include!("designer.rs");
include!("shell.rs");

#[cfg(test)]
mod viewport_tests;
