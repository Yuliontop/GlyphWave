mod dock;
pub mod menu;
mod settings;
pub mod widgets;

use crate::{
    render::grid::GridLayer,
    scenes::{Point, Rect},
};
use menu::{Action, Screen};
use widgets::{CLEAR, MINT, WHITE, centered};

fn controls(screen: Screen, cols: usize) -> [(Action, &'static str, Rect); 2] {
    let back = if cols >= 36 { "[ Esc ]  Back" } else { "Back" };
    let settings = if screen != Screen::Stage {
        ""
    } else if cols >= 36 {
        "[ S ]  Settings"
    } else {
        "Settings"
    };
    let x = if cols >= 36 { 3 } else { 0 };
    [
        (
            Action::Back,
            back,
            Rect {
                x,
                y: 1,
                width: back.len(),
                height: 3,
            },
        ),
        (
            Action::Settings,
            settings,
            Rect {
                x: cols.saturating_sub(settings.len() + x),
                y: 1,
                width: settings.len(),
                height: 3,
            },
        ),
    ]
}

pub fn hit(screen: Screen, cols: usize, at: Point) -> Option<Action> {
    controls(screen, cols)
        .into_iter()
        .find(|(_, _, r)| r.contains(at))
        .map(|(a, _, _)| a)
}

pub fn placeholder(ui: &mut GridLayer, screen: Screen, cursor: Option<Point>) {
    let title = if screen == Screen::Stage {
        "S T A G E"
    } else {
        "S E T T I N G S"
    };
    if ui.rows >= 8 {
        centered(ui, ui.rows / 2, title, WHITE);
    }
    for (_, label, r) in controls(screen, ui.cols) {
        let ink = if cursor.is_some_and(|p| r.contains(p)) {
            MINT
        } else {
            WHITE
        };
        ui.text(r.x, r.y + 1, label, ink, CLEAR);
    }
}
