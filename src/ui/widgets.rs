use crate::{
    ascii::figlet::Banner,
    render::grid::{Color, GridLayer},
    scenes::{Point, Rect},
};

pub const MINT: Color = [100, 246, 207, 255];
pub const WHITE: Color = [220, 234, 251, 255];
pub const DIM: Color = [135, 158, 194, 255];
pub const CLEAR: Color = [0; 4];

pub fn centered(layer: &mut GridLayer, y: usize, line: &str, color: Color) {
    layer.text(
        layer.cols.saturating_sub(line.chars().count()) / 2,
        y,
        line,
        color,
        CLEAR,
    );
}

pub struct AsciiButton {
    pub label: &'static str,
    pub art: Banner,
}
impl AsciiButton {
    pub fn bounds(&self, cols: usize, y: usize, large: bool, compact: bool) -> Rect {
        let text = if large {
            self.art.width
        } else {
            self.label.len()
        };
        let width = (text + 10).min(cols);
        Rect {
            x: (cols - width) / 2,
            y,
            width,
            height: if compact {
                1
            } else if large {
                self.art.lines.len()
            } else {
                3
            },
        }
    }
    pub fn draw(&self, layer: &mut GridLayer, r: Rect, large: bool, active: bool, t: f64) {
        let ink = if active { MINT } else { WHITE };
        if large {
            for (dy, line) in self.art.lines.iter().enumerate() {
                centered(layer, r.y + dy, line, ink);
            }
        } else {
            centered(layer, r.y + r.height / 2, self.label, ink);
        }
        let width = if large {
            self.art.width
        } else {
            self.label.len()
        };
        if active && r.width >= width + 4 {
            let offset = if r.width >= width + 10 {
                1 + (t * 4.).sin().is_sign_positive() as usize
            } else {
                0
            };
            let row = r.y + r.height / 2;
            if large {
                for (dy, (a, b)) in [("╲", "╱"), ("╱", "╲")].into_iter().enumerate() {
                    layer.text(r.x + offset, row - 1 + dy, a, MINT, CLEAR);
                    layer.text(r.x + r.width - 1 - offset, row - 1 + dy, b, MINT, CLEAR);
                }
                return;
            }
            layer.text(r.x + offset, row, ">", MINT, CLEAR);
            layer.text(r.x + r.width - 1 - offset, row, "<", MINT, CLEAR);
        }
    }
}

pub struct AsciiList<const N: usize> {
    pub buttons: [AsciiButton; N],
    pub selected: usize,
}

impl<const N: usize> AsciiList<N> {
    pub fn step(&mut self, direction: isize) {
        self.selected = (self.selected as isize + direction).rem_euclid(N as isize) as usize;
    }
    pub fn hit(&self, rects: &[Rect; N], point: Point) -> Option<usize> {
        rects.iter().position(|r| r.contains(point))
    }
}
