#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod ascii;
mod config;
mod lyrics;
mod media;
mod render;
pub mod scenes;
mod ui;

use anyhow::Result;
use winit::event_loop::EventLoop;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    let settings = config::Settings::load().unwrap_or_else(|error| {
        tracing::warn!(%error,"Using default settings");
        Default::default()
    });
    tracing::info!(
        fps = settings.fps,
        vsync = settings.vsync,
        "Starting Glyphwave"
    );
    let mut app = app::App::new(settings, std::env::args_os().any(|arg| arg == "--pattern"))?;
    EventLoop::new()?.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}
