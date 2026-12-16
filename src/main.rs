#![cfg_attr(windows, windows_subsystem = "windows")]

#[allow(dead_code)]
mod grid;
#[allow(dead_code)]
mod view;

use bitraster::{
    lab::{self, Field, Project, Scope},
    prefs::{Display, Store, Values, ZOOMS},
    signal,
    studio::{self, Code, History, Region, Revision},
    transform, Binary, BitOrder,
};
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
const BLUE: Color = Color::from_rgb(32, 87, 195);
const TEAL: Color = Color::from_rgb(0, 113, 105);
const INK: Color = Color::from_rgb(32, 54, 84);
const MUTED: Color = Color::from_rgb(80, 103, 132);
const PAPER: Color = Color::from_rgb(243, 247, 252);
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
        egui::FontData::from_static(include_bytes!("../assets/ui.otf")).into(),
    );
    for family in defs.families.values_mut() {
        family.push(name.clone());
    }
    ctx.set_fonts(defs);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = Color::WHITE;
    style.visuals.extreme_bg_color = PAPER;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1., Color::from_rgb(211, 222, 237));
    style.visuals.window_fill = Color::WHITE;
    style.visuals.selection.bg_fill = Color::from_rgb(192, 218, 255);
    style.visuals.selection.stroke = Stroke::new(1., BLUE);
    style.visuals.override_text_color = Some(INK);
    style.visuals.widgets.inactive.bg_fill = PAPER;
    style.visuals.widgets.inactive.weak_bg_fill = Color::from_rgb(235, 241, 250);
    style.spacing.interact_size.y = 26.;
    style.spacing.item_spacing = vec2(7., 5.);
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
    [1360., 900., 0.]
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
include!("workspace.rs");
include!("analysis.rs");
include!("viewport.rs");
include!("interface.rs");
include!("shell.rs");
