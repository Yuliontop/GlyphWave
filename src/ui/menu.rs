use super::widgets::{AsciiButton, AsciiList, CLEAR, DIM, WHITE};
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
    left: usize,
    title_y: usize,
    large_title: bool,
    large: bool,
    buttons: [Rect; 3],
    status: usize,
}

pub struct Menu {
    status: String,
    title: Banner,
    list: AsciiList<3>,
}

impl Menu {
    pub fn new() -> Result<Self> {
        let font = figlet_rs::FIGlet::from_content(include_str!(
            "../../assets/figlet/glyphwave-compact.flf"
        ))
        .map_err(anyhow::Error::msg)?;
        let button = |label| -> Result<AsciiButton> {
            Ok(AsciiButton {
                label,
                art: Banner::new(&font, label, false)?,
            })
        };
        Ok(Self {
            status: String::new(),
            title: Banner::new(&menu_font()?, "GlyphWave", false)?,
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
        let left = (cols / 24).clamp(1, 7).min(cols.saturating_sub(1));
        let title_y = if rows >= 24 { 3 } else { 1 };
        let large_title = cols >= self.title.width + 2 * left && rows >= 22;
        let large = cols >= self.list.buttons[0].art.width + 2 * left + 8 && rows >= 26;
        let compact = rows < 16;
        let stride = if compact {
            1
        } else if large {
            4
        } else {
            3
        };
        let height = if compact { 1 } else { 3 };
        let footer = if rows >= 22 {
            5
        } else if rows >= 9 {
            3
        } else {
            0
        };
        let top = rows.saturating_sub(2 * stride + height + footer);
        let buttons = std::array::from_fn(|i| {
            self.list.buttons[i].bounds(left, cols, top + i * stride, large, compact)
        });
        Layout {
            left,
            title_y,
            large_title,
            large,
            buttons,
            status: rows.saturating_sub(if rows >= 22 { 3 } else { 2 }),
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
    pub fn draw(&mut self, ui: &mut GridLayer, t: f64, media: Option<&crate::media::Media>) {
        let (w, h) = (ui.cols, ui.rows);
        let layout = self.layout(w, h);
        let x = layout.left;
        if layout.large_title {
            self.draw_title(ui, x, layout.title_y);
        } else if h >= 9 {
            ui.text(x, layout.title_y, "GlyphWave", WHITE, CLEAR);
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
        if h >= 9
            && let Some(media) = media
        {
            let available = if w >= 126 && h >= 22 {
                w - x * 2 - 49
            } else {
                w.saturating_sub(2 * x)
            };
            media.status(available, &mut self.status);
            ui.text(
                x,
                layout.status,
                &self.status,
                if media.playing() {
                    super::widgets::MINT
                } else {
                    DIM
                },
                [7, 12, 25, 235],
            );
        }
        if w >= 126 && h >= 22 {
            let hint = "↑ ↓  Move    Enter  Select    1 2 3  Shortcuts";
            ui.text(
                w - x - hint.chars().count(),
                layout.status,
                hint,
                DIM,
                [7, 12, 25, 235],
            );
        }
    }
    pub fn welcome(&self, ui: &mut GridLayer, reduced: bool) {
        let layout = self.layout(ui.cols, ui.rows);
        let x = layout.left;
        let width = ui.cols.saturating_sub(2 * x);
        if ui.rows < 9 || width < 18 {
            return;
        }
        let label = if reduced {
            "Reduce flashing ON"
        } else {
            "Reduce flashing OFF"
        };
        let bg = [7, 12, 25, 246];
        let y = layout.title_y
            + if layout.large_title {
                self.title.lines.len() + 2
            } else {
                2
            };
        if y + 3 < layout.buttons[0].y && width >= 49 {
            ui.text(x, y, label, super::widgets::MINT, bg);
            ui.text(
                x,
                y + 1,
                "Change this in Settings → Accessibility.",
                WHITE,
                bg,
            );
            ui.text(
                x,
                y + 3,
                "Play a song, then choose Start Listening.",
                WHITE,
                bg,
            );
        } else {
            ui.cells[layout.status * ui.cols..(layout.status + 1) * ui.cols]
                .fill(Cell::new(' ', WHITE, CLEAR));
            ui.text(x, layout.status, label, super::widgets::MINT, bg);
            if width >= 46 {
                ui.text(x + 20, layout.status, "Settings → Accessibility", WHITE, bg);
            }
        }
    }
    fn draw_title(&self, ui: &mut GridLayer, left: usize, y: usize) {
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
            menu.draw(&mut grid.ui, 0., None);
            let layout = menu.layout(w, h);
            if w < 60 {
                assert!(!layout.large);
            }
            for (i, r) in layout.buttons.iter().enumerate() {
                assert_eq!(
                    menu.point(&grid.ui, ((r.x + r.width / 2) as f32, r.y as f32 + 0.5)),
                    Some(ITEMS[i])
                );
                assert_eq!(menu.key(KeyCode::Enter), Some(ITEMS[i]));
            }
            assert_eq!(menu.point(&grid.ui, (0., 0.)), None);
            assert!(layout.left < w / 4 && layout.title_y < h / 3);
            assert!(
                layout
                    .buttons
                    .iter()
                    .all(|r| r.x == layout.left && r.y >= h / 3 && r.y + r.height <= layout.status)
            );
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
                menu.draw(&mut Grid::new(w, h).ui, 1., None);
                menu.welcome(&mut Grid::new(w, h).ui, true);
            }
        }
    }
}
