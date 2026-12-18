use anyhow::{Result, ensure};
use fontdue::Font;
use std::sync::Arc;

const LARGE: u16 = 288;
const TRIPLE: u16 = LARGE + 384;
pub const OVERFLOW: u16 = TRIPLE + 960;
pub fn triple_glyph(c: char) -> u16 {
    let i = glyph(c) - 1;
    TRIPLE + (i / 10) * 96 + (i % 10) * 3
}
pub fn large_glyph(c: char) -> u16 {
    let i = glyph(c) - 1;
    LARGE + (i / 16) * 64 + (i % 16) * 2
}
pub const EXTRA_LIMIT: usize = 512;

const FONT: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
pub const EXTRA: &str = "·•●○◆◇★☆✦←↑→↓—";
// Each transport symbol spans two adjacent character cells.
#[derive(Clone, Copy)]
pub enum Icon {
    Previous,
    Play,
    Pause,
    Next,
    Settings,
}
impl Icon {
    pub fn first(self) -> u16 {
        256 + EXTRA.chars().count() as u16 + 2 * self as u16
    }
    fn ink(self, x: f32, y: f32) -> bool {
        match self {
            Self::Previous => Self::Next.ink(-x, y),
            Self::Next => {
                (x >= -0.76 && y.abs() < (0.38 - x) * 0.62)
                    || ((0.45..0.75).contains(&x) && y.abs() < 0.7)
            }
            Self::Pause => (0.16..0.62).contains(&x.abs()) && y.abs() < 0.74,
            Self::Play => x >= -0.56 && y.abs() < (0.84 - x) * 0.56,
            Self::Settings => {
                let r = x.hypot(y);
                r >= 0.29 && (r < 0.66 || (r < 0.87 && (8. * x.atan2(y)).cos() > 0.))
            }
        }
    }
}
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
    pub symbols: Arc<[char]>,
    pub cell: [u32; 2],
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

impl Atlas {
    pub fn new(px: u32) -> Result<Self> {
        Self::with_symbols(px, Arc::default())
    }
    pub fn with_symbols(px: u32, symbols: Arc<[char]>) -> Result<Self> {
        ensure!(symbols.len() <= EXTRA_LIMIT, "Too many extra symbols");
        let font = Font::from_bytes(FONT, Default::default()).map_err(anyhow::Error::msg)?;
        let px = px as f32;
        let w = font.metrics('M', px).advance_width.round() as usize;
        let h = (px * 1.15).round() as usize;
        let stride = w * COLUMNS;
        let rows = (OVERFLOW as usize + symbols.len()).div_ceil(COLUMNS);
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
        // Rasterize both scaled faces directly. Each 2x2 or 3x3 group
        // references one atlas tile and chooses a subregion in the shader.
        for scale in [2, 3] {
            let size = scale as f32 * px;
            let scaled_baseline = (scale * h as i32 + font.metrics('H', size).height as i32) / 2;
            for c in ' '..='~' {
                let id = if scale == 2 {
                    large_glyph(c)
                } else {
                    triple_glyph(c)
                } as usize;
                let offset = id / COLUMNS * h * stride + id % COLUMNS * w;
                let (m, bitmap) = font.rasterize(c, size);
                for y in 0..m.height {
                    let row = scaled_baseline - m.ymin - m.height as i32 + y as i32;
                    if !(0..scale * h as i32).contains(&row) {
                        continue;
                    }
                    for x in 0..m.width {
                        let col = m.xmin + x as i32;
                        if (0..scale * w as i32).contains(&col) {
                            pixels[offset + row as usize * stride + col as usize] =
                                bitmap[y * m.width + x];
                        }
                    }
                }
            }
        }
        for icon in [
            Icon::Previous,
            Icon::Play,
            Icon::Pause,
            Icon::Next,
            Icon::Settings,
        ] {
            let id = icon.first() as usize;
            let start = id / COLUMNS * h * stride + id % COLUMNS * w;
            for y in 0..h {
                for x in 0..2 * w {
                    let mut hits = 0;
                    for dy in 0..4 {
                        for dx in 0..4 {
                            let u = ((4 * x + dx) as f32 + 0.5) / (4 * w) as f32 - 1.;
                            let v = ((4 * y + dy) as f32 + 0.5 - 2. * h as f32) / (4 * w) as f32;
                            hits += i32::from(icon.ink(u, v));
                        }
                    }
                    pixels[start + y * stride + x] = (255 * hits / 16) as u8;
                }
            }
        }
        // Only load an installed fallback font on the atlas worker when needed.
        let mut fallback = [None, None, None];
        for (i, &ch) in symbols.iter().enumerate() {
            let id = OVERFLOW as usize + i;
            let start = id / COLUMNS * h * stride + id % COLUMNS * w;
            let face = if font.has_glyph(ch) {
                &font
            } else {
                let slot = match ch {
                    '\u{ac00}'..='\u{d7af}' => 0,
                    '\u{3040}'..='\u{9fff}' => 1,
                    _ => 2,
                };
                fallback[slot]
                    .get_or_insert_with(|| system_font(ch, slot))
                    .as_ref()
                    .unwrap_or(&font)
            };
            let (m, bitmap) = if face.has_glyph(ch) {
                face.rasterize(ch, px)
            } else {
                font.rasterize('?', px)
            };
            let width = m.width.min(w);
            let height = m.height.min(h);
            let top = (baseline - m.ymin - m.height as i32).clamp(0, (h - height) as i32) as usize;
            for y in 0..height {
                for x in 0..width {
                    let left = x * m.width / width;
                    let right = (x + 1) * m.width / width;
                    let row = y * m.height / height * m.width;
                    pixels[start + (y + top) * stride + x + (w - width) / 2] = bitmap
                        [row + left..row + right]
                        .iter()
                        .copied()
                        .max()
                        .unwrap_or_default();
                }
            }
        }
        Ok(Self {
            symbols,
            cell: [w as u32, h as u32],
            size: [stride as u32, (rows * h) as u32],
            pixels,
        })
    }
}

#[cfg(windows)]
fn system_font(ch: char, slot: usize) -> Option<Font> {
    let root = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
    let names = match slot {
        0 => ["malgun.ttf", "msyh.ttc"],
        1 => ["msyh.ttc", "msgothic.ttc"],
        _ => ["segoeui.ttf", "seguisym.ttf"],
    };
    names.into_iter().find_map(|name| {
        let data = std::fs::read(root.join(name)).ok()?;
        let f = Font::from_bytes(
            data,
            fontdue::FontSettings {
                load_substitutions: false,
                ..Default::default()
            },
        )
        .ok()?;
        f.has_glyph(ch).then_some(f)
    })
}
#[cfg(not(windows))]
fn system_font(_: char, _: usize) -> Option<Font> {
    None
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
