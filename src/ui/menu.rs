use super::widgets::{AsciiButton, AsciiList, CLEAR, DIM, WHITE, centered};
use crate::{
    ascii::figlet::{Banner, menu_font},
    render::grid::{Cell, GridLayer},
    scenes::{Point, Rect},
};
use anyhow::Result;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Menu,
    Stage,
    Settings,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Listen,
    Settings,
    Quit,
    Back,
}

const ITEMS: [Action; 3] = [Action::Listen, Action::Settings, Action::Quit];

struct Layout {
    title_y: usize,
    large_title: bool,
    large: bool,
    buttons: [Rect; 3],
    status: usize,
}

pub struct Menu {
    title: Banner,
    list: AsciiList<3>,
}

impl Menu {
    pub fn new() -> Result<Self> {
        let font = menu_font()?;
        let button = |label| -> Result<AsciiButton> {
            Ok(AsciiButton {
                label,
                art: Banner::new(&font, label, false)?,
            })
        };
        Ok(Self {
            title: Banner::new(&font, "GLYPHWAVE", true)?,
            list: AsciiList {
                buttons: [
                    button("START LISTENING")?,
                    button("SETTINGS")?,
                    button("QUIT")?,
                ],
                selected: 0,
            },
        })
    }
    fn layout(&self, cols: usize, rows: usize) -> Layout {
        let large = cols >= 60 && cols >= self.list.buttons[0].art.width + 12 && rows >= 25;
        let large_title = cols >= self.title.width + 4 && rows >= 32;
        let compact = rows < 16;
        let stride = if compact {
            1
        } else if large && rows >= 36 {
            6
        } else if large || rows >= 32 {
            5
        } else if rows >= 22 {
            4
        } else {
            3
        };
        let menu_h = 2 * stride
            + if compact {
                1
            } else if large {
                4
            } else {
                3
            };
        let above = if large_title {
            10
        } else if rows >= 16 {
            4
        } else if rows >= 9 {
            2
        } else {
            0
        };
        let below = if rows >= 22 {
            5
        } else if rows >= 9 {
            3
        } else {
            0
        };
        let top = rows.saturating_sub(above + menu_h + below) / 2;
        let buttons = std::array::from_fn(|i| {
            self.list.buttons[i].bounds(cols, top + above + i * stride, large, compact)
        });
        Layout {
            large_title,
            large,
            title_y: top,
            buttons,
            status: top + above + menu_h + if rows >= 22 { 2 } else { 1 },
        }
    }
    pub fn key(&mut self, key: KeyCode) -> Option<Action> {
        use KeyCode::*;
        match key {
            ArrowUp => self.list.step(-1),
            ArrowDown => self.list.step(1),
            Enter | NumpadEnter => return Some(ITEMS[self.list.selected]),
            Digit1 | Numpad1 => return Some(Action::Listen),
            Digit2 | Numpad2 => return Some(Action::Settings),
            Digit3 | Numpad3 => return Some(Action::Quit),
            _ => {}
        }
        None
    }
    pub fn point(&mut self, layer: &GridLayer, at: Point) -> Option<Action> {
        let bounds = self.layout(layer.cols, layer.rows).buttons;
        let i = self.list.hit(&bounds, at)?;
        self.list.selected = i;
        Some(ITEMS[i])
    }
    pub fn draw(&self, ui: &mut GridLayer, t: f64) {
        let (w, h) = (ui.cols, ui.rows);
        let layout = self.layout(w, h);
        if layout.large_title {
            self.draw_title(ui, layout.title_y);
        } else if h >= 9 {
            centered(
                ui,
                layout.title_y,
                if w >= 22 {
                    "G L Y P H W A V E"
                } else {
                    "GLYPHWAVE"
                },
                WHITE,
            );
        }
        for (i, button) in self.list.buttons.iter().enumerate() {
            button.draw(
                ui,
                layout.buttons[i],
                layout.large,
                i == self.list.selected,
                t,
            );
        }
        let status = if w >= 54 {
            "○ Nothing playing yet  ─  Start a song anywhere"
        } else {
            "○ Nothing playing yet"
        };
        if h >= 9 {
            centered(ui, layout.status, status, DIM);
        }
        if w >= 58 && h > layout.status + 4 {
            centered(
                ui,
                h - 3,
                "↑ ↓  Move      Enter  Select      1 2 3  Shortcuts",
                DIM,
            );
        }
    }
    fn draw_title(&self, ui: &mut GridLayer, y: usize) {
        let left = (ui.cols - self.title.width) / 2;
        for (row, line) in self.title.lines.iter().enumerate() {
            for (col, c) in line.chars().enumerate() {
                if c == ' ' {
                    continue;
                }
                let p = col as f32 / self.title.width as f32;
                let ink = [
                    (107. + p * 92.) as u8,
                    (250. - p * 74.) as u8,
                    (220. + p * 35.) as u8,
                    255,
                ];
                let i = (y + row) * ui.cols + left + col;
                ui.cells[i + ui.cols + 1] = Cell::new('░', [70, 102, 156, 255], CLEAR);
                ui.cells[i] = Cell::new(c, ink, CLEAR);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::grid::Grid;
    #[test]
    fn keyboard_wraps_and_mouse_hits_match_layout() {
        let mut menu = Menu::new().unwrap();
        assert_eq!(menu.key(KeyCode::ArrowUp), None);
        assert_eq!(menu.key(KeyCode::Enter), Some(Action::Quit));
        menu.key(KeyCode::ArrowDown);
        assert_eq!(menu.key(KeyCode::Enter), Some(Action::Listen));
        for (w, h) in [(150, 45), (80, 25), (59, 20), (24, 9), (400, 120)] {
            let mut grid = Grid::new(w, h);
            menu.draw(&mut grid.ui, 0.);
            let layout = menu.layout(w, h);
            if w < 60 {
                assert!(!layout.large);
            }
            for (i, r) in layout.buttons.iter().enumerate() {
                assert_eq!(
                    menu.point(&grid.ui, ((w / 2) as f32, r.y as f32 + 0.5)),
                    Some(ITEMS[i])
                );
                assert_eq!(menu.key(KeyCode::Enter), Some(ITEMS[i]));
            }
            assert_eq!(menu.point(&grid.ui, (0., 0.)), None);
        }
    }
    #[test]
    fn shortcuts_and_small_windows() {
        let mut menu = Menu::new().unwrap();
        for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
            .into_iter()
            .enumerate()
        {
            assert_eq!(menu.key(key), Some(ITEMS[i]));
        }
        for w in [0, 1, 9, 59, 60, 90, 100, 240] {
            for h in 0..40 {
                menu.draw(&mut Grid::new(w, h).ui, 1.);
            }
        }
    }
}
