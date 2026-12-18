pub mod dock;
pub mod menu;
pub mod settings;
pub mod widgets;

use crate::scenes::Rect;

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
