pub mod dock;
pub mod menu;
mod settings;
pub mod widgets;

use crate::{
    render::grid::GridLayer,
    scenes::{Point, Rect},
};
use widgets::{CLEAR, MINT, WHITE, centered};

pub fn back(cols: usize) -> (Rect, &'static str) {
    let label = if cols >= 36 { "[ Esc ]  Back" } else { "Back" };
    (
        Rect {
            x: if cols >= 36 { 3 } else { 0 },
            y: 1,
            width: label.len(),
            height: 3,
        },
        label,
    )
}

pub fn provider_rect(ui: &GridLayer) -> Rect {
    let width = ui.cols.saturating_sub(4).min(54);
    Rect {
        x: (ui.cols - width) / 2,
        y: (ui.rows / 2).saturating_sub(1),
        width,
        height: if ui.rows >= 14 && ui.cols >= 32 { 3 } else { 0 },
    }
}
pub fn settings_panel(ui: &mut GridLayer, cursor: Option<Point>, enabled: Option<bool>) {
    if ui.rows >= 14 && ui.cols >= 32 {
        let r = provider_rect(ui);
        let hover = enabled.is_some() && cursor.is_some_and(|p| r.contains(p));
        ui.text(r.x, r.y - 3, "LYRICS  /  SOURCES", MINT, CLEAR);
        ui.text(r.x, r.y - 1, "Primary               LRCLIB", WHITE, CLEAR);
        let state = match enabled {
            Some(true) => "ON",
            Some(false) => "OFF",
            None => "OFFLINE",
        };
        let bg = if hover {
            [30, 57, 73, 255]
        } else {
            [15, 24, 43, 255]
        };
        for y in r.y..r.y + 3 {
            ui.text(r.x, y, &" ".repeat(r.width), WHITE, bg);
        }
        ui.text(r.x + 1, r.y + 1, "[ N ] NetEase", WHITE, bg);
        ui.text(r.x + r.width - state.len() - 1, r.y + 1, state, MINT, bg);
        let lines = if r.width >= 51 {
            [
                "Experimental fallback for missing or untimed lyrics.",
                "Uses unofficial NetEase endpoints. May stop working.",
                "Sends the song title and artist when needed.",
            ]
        } else {
            [
                "Experimental fallback",
                "Unofficial, may stop working",
                "Shares title and artist",
            ]
        };
        for (i, line) in lines.iter().enumerate() {
            ui.text(r.x, r.y + 4 + i, line, widgets::DIM, CLEAR);
        }
    } else if ui.rows >= 8 {
        centered(ui, ui.rows / 2, "S E T T I N G S", WHITE);
    }
    let (r, label) = back(ui.cols);
    let ink = if cursor.is_some_and(|p| r.contains(p)) {
        MINT
    } else {
        WHITE
    };
    ui.text(r.x, r.y + 1, label, ink, CLEAR);
}
