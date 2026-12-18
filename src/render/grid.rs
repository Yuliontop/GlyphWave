use super::atlas::glyph;
use bytemuck::{Pod, Zeroable};

pub type Color = [u8; 4];

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Pod, Zeroable)]
pub struct Cell {
    pub glyph: u16,
    pub flags: u8,
    // Nonzero on carousel cells. Fractional row position in 1/254 steps + 1.
    pub scroll: u8,
    pub fg: Color,
    pub bg: Color,
}

impl Cell {
    pub fn new(c: char, fg: Color, bg: Color) -> Self {
        Self {
            glyph: glyph(c),
            fg,
            bg,
            ..Default::default()
        }
    }
    fn overlay(&mut self, top: Self) {
        if top.glyph != 0 {
            self.glyph = top.glyph;
            self.flags = top.flags;
            self.scroll = top.scroll;
        }
        self.bg = over(top.bg, self.bg);
        if top.glyph != 0 {
            self.fg = over(top.fg, self.fg);
        } else {
            self.fg = over(top.bg, self.fg);
        }
    }
}

fn over(src: Color, dst: Color) -> Color {
    let a = src[3] as u32;
    if a == 255 || dst[3] == 0 {
        return src;
    }
    if a == 0 {
        return dst;
    }
    let b = dst[3] as u32 * (255 - a);
    let alpha = a * 255 + b;
    let mut out = [0; 4];
    for i in 0..3 {
        out[i] = ((src[i] as u32 * a * 255 + dst[i] as u32 * b + alpha / 2) / alpha) as u8;
    }
    out[3] = ((alpha + 127) / 255) as u8;
    out
}

pub struct GridLayer {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
}
impl GridLayer {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
        }
    }
    pub fn text(&mut self, x: usize, y: usize, text: &str, fg: Color, bg: Color) {
        if y >= self.rows || x >= self.cols {
            return;
        }
        let start = y * self.cols + x;
        for (cell, c) in self.cells[start..(y + 1) * self.cols]
            .iter_mut()
            .zip(text.chars())
        {
            *cell = Cell::new(c, fg, bg);
        }
    }
}

pub struct Grid {
    pub background: GridLayer,
    pub lyrics: GridLayer,
    pub ui: GridLayer,
    mask: Vec<u8>,
    output: Vec<Cell>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            background: GridLayer::new(cols, rows),
            lyrics: GridLayer::new(cols, rows),
            ui: GridLayer::new(cols, rows),
            mask: vec![0; cols * rows],
            output: vec![Cell::default(); cols * rows],
        }
    }
    pub fn composite(&mut self, halo: u8) -> &[Cell] {
        let (w, h) = (self.lyrics.cols, self.lyrics.rows);
        self.mask.fill(0);
        if halo > 0 {
            for (i, c) in self.lyrics.cells.iter().enumerate() {
                if c.glyph <= 1 || c.fg[3] == 0 || c.scroll != 0 {
                    continue;
                }
                let (x, y) = (i % w, i / w);
                for row in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for a in &mut self.mask[row * w + x.saturating_sub(1)..row * w + (x + 2).min(w)]
                    {
                        *a = (*a).max(c.fg[3]);
                    }
                }
            }
        }
        for (i, out) in self.output.iter_mut().enumerate() {
            *out = self.background.cells[i];
            if self.mask[i] != 0 {
                let dim = [0, 0, 0, (self.mask[i] as u16 * halo as u16 / 100) as u8];
                out.fg = over(dim, out.fg);
                out.bg = over(dim, out.bg);
            }
            let lyric = self.lyrics.cells[i];
            if lyric.scroll != 0 && self.ui.cells[i] == Cell::default() {
                // Both Stage backgrounds use an ASCII ramp. Keep its tile and ink
                // in the unused paper channel so letters scroll over it seamlessly.
                let mut under = out.fg;
                under[3] = u8::try_from(out.glyph).unwrap_or(0);
                *out = lyric;
                // Carousel foreground is opaque. Its fourth byte carries the
                // glyph effect without increasing the GPU instance stride.
                out.fg[3] = lyric.bg[3];
                out.bg = under;
                continue;
            }
            out.overlay(lyric);
            out.overlay(self.ui.cells[i]);
        }
        &self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_and_alpha() {
        let mut g = Grid::new(1, 1);
        g.background.cells[0] = Cell::new('a', [0, 0, 255, 255], [0, 0, 0, 255]);
        g.lyrics.cells[0] = Cell::new('b', [255, 0, 0, 128], [255, 255, 255, 128]);
        assert_eq!(
            g.composite(0)[0],
            Cell::new('b', [128, 0, 127, 255], [128, 128, 128, 255])
        );
        g.ui.cells[0] = Cell::new('c', [1; 4], [0; 4]);
        assert_eq!(g.composite(0)[0].glyph, glyph('c'));
    }
    #[test]
    fn overlapping_halos_dim_once_and_clip() {
        let mut g = Grid::new(4, 3);
        g.background.cells.fill(Cell::new('x', [255; 4], [255; 4]));
        g.lyrics.text(0, 0, "ab", [255; 4], [0; 4]);
        let cells = g.composite(60);
        assert_eq!(cells[5].fg, [102, 102, 102, 255]);
        assert_eq!(cells[3].bg, [255; 4]);
        assert_eq!(cells[8].fg, [255; 4]);
        assert_eq!(cells[0].fg, [255; 4]);
    }
}
