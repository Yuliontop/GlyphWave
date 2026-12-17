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
    pub fn bounds(&self, left: usize, cols: usize, y: usize, large: bool, compact: bool) -> Rect {
        let text = if large {
            self.art.width
        } else {
            self.label.len()
        };
        let width = (text + 8).min(cols - left);
        Rect {
            x: left,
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
        let pad = (r.width.saturating_sub(if large {
            self.art.width
        } else {
            self.label.len()
        }) / 2)
            .min(4);
        let ink = if active { MINT } else { WHITE };
        // Keep the moving pattern out of the letter spacing and brackets.
        for y in r.y..(r.y + r.height).min(layer.rows) {
            layer.cells[y * layer.cols + r.x..y * layer.cols + r.x + r.width]
                .fill(crate::render::grid::Cell::new(' ', ink, [7, 12, 25, 225]));
        }
        if large {
            for (dy, line) in self.art.lines.iter().enumerate() {
                layer.text(r.x + pad, r.y + dy, line, ink, CLEAR);
            }
        } else {
            layer.text(r.x + pad, r.y + r.height / 2, self.label, ink, CLEAR);
        }
        let width = if large {
            self.art.width
        } else {
            self.label.len()
        };
        if active && r.width >= width + 4 {
            let offset = if r.width >= width + 8 {
                (t * 4.).sin().is_sign_positive() as usize
            } else {
                0
            };
            let row = r.y + r.height / 2;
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
