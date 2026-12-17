use anyhow::{Result, ensure};
use fontdue::Font;

const FONT: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
pub const EXTRA: &str = "·•●○◆◇★☆✦←↑→↓";
const COLUMNS: usize = 32;

pub fn glyph(c: char) -> u16 {
    match c {
        ' '..='~' => c as u16 - 31,
        '─'..='▟' => 96 + (c as u16 - 0x2500),
        _ => EXTRA
            .chars()
            .position(|v| v == c)
            .map_or(b'?' as u16 - 31, |i| 256 + i as u16),
    }
}

pub struct Atlas {
    pub cell: [u32; 2],
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

impl Atlas {
    pub fn new(px: u32) -> Result<Self> {
        let font = Font::from_bytes(FONT, Default::default()).map_err(anyhow::Error::msg)?;
        let px = px as f32;
        let w = font.metrics('M', px).advance_width.round() as usize;
        let h = (px * 1.15).round() as usize;
        let stride = w * COLUMNS;
        let rows = (256 + EXTRA.chars().count()).div_ceil(COLUMNS);
        let mut pixels = vec![0; stride * rows * h];
        let baseline = (h as i32 + font.metrics('H', px).height as i32) / 2;
        for c in (' '..='~').chain('─'..='▟').chain(EXTRA.chars()) {
            let id = glyph(c) as usize;
            let offset = id / COLUMNS * h * stride + id % COLUMNS * w;
            if matches!(c, '★' | '☆' | '✦') {
                star(&mut pixels[offset..], stride, w, h, c);
                continue;
            }
            ensure!(font.has_glyph(c), "Missing glyph {c}");
            let (m, bitmap) = font.rasterize(c, px);
            for y in 0..m.height {
                let top = baseline - m.ymin - m.height as i32 + y as i32;
                if !(0..h as i32).contains(&top) {
                    continue;
                }
                for x in 0..m.width {
                    let left = m.xmin + x as i32;
                    if (0..w as i32).contains(&left) {
                        pixels[offset + top as usize * stride + left as usize] =
                            bitmap[y * m.width + x];
                    }
                }
            }
        }
        Ok(Self {
            cell: [w as u32, h as u32],
            size: [stride as u32, (rows * h) as u32],
            pixels,
        })
    }
}

// JetBrains Mono lacks the three stars. Supersample the alternating outer
// and inner vertices of a regular star, with an inset cutout for the outline.
fn star(tile: &mut [u8], stride: usize, w: usize, h: usize, c: char) {
    use std::f32::consts::PI;
    let tips = if c == '✦' { 4 } else { 5 };
    let step = PI / tips as f32;
    let inner = if tips == 4 { 0.32 } else { 0.46 };
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let dx = (x as f32 + (sx as f32 + 0.5) / 4.) * 2. / w as f32 - 1.;
                    let dy = (h as f32 - 2. * (y as f32 + (sy as f32 + 0.5) / 4.)) / w as f32;
                    let a = ((dx.atan2(dy) + step).rem_euclid(2. * step) - step).abs();
                    let radius = inner * step.sin() / ((step - a).sin() * inner + a.sin());
                    let distance = dx.hypot(dy);
                    if distance <= radius && (c != '☆' || distance > radius * 0.56) {
                        hits += 1;
                    }
                }
            }
            tile[y * stride + x] = (hits * 255 / 16) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_indices_and_visible_pixels() {
        for px in [8, 14, 23, 64] {
            let atlas = Atlas::new(px).unwrap();
            let [w, h] = atlas.cell.map(|v| v as usize);
            for (i, c) in (' '..='~')
                .chain('─'..='▟')
                .chain(EXTRA.chars())
                .enumerate()
            {
                let id = glyph(c) as usize;
                assert_eq!(id, i + 1);
                let start = id / COLUMNS * h * w * COLUMNS + id % COLUMNS * w;
                let visible = (0..h).any(|y| {
                    let pos = start + y * w * COLUMNS;
                    atlas.pixels[pos..pos + w].iter().any(|&p| p != 0)
                });
                assert_eq!(visible, c != ' ', "{px}px {c}");
            }
        }
    }
}
