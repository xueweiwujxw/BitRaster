#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod grid;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod view;
#[cfg(windows)]
mod win;
#[cfg(windows)]
fn main() {
    app::run();
}
#[cfg(unix)]
mod desktop;
#[cfg(unix)]
fn main() -> std::io::Result<()> {
    desktop::run()
}
