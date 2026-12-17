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

pub fn placeholder(ui: &mut GridLayer, cursor: Option<Point>) {
    if ui.rows >= 8 {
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
