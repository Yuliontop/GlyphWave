use super::ramp::RAMPS;
use crate::render::{atlas::glyph, grid::Cell};
use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    pub ramp: u8,
    pub brightness: i16,
    pub contrast: i16,
    pub gamma: i16,
    pub saturation: i16,
    pub mono: bool,
    pub invert: bool,
    pub edges: bool,
    pub dither: bool,
    pub framing: u8,
}
impl Default for Tone {
    fn default() -> Self {
        Self {
            ramp: 0,
            brightness: 0,
            contrast: 100,
            gamma: 100,
            saturation: 100,
            mono: false,
            invert: false,
            edges: false,
            dither: false,
            framing: 0,
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct Tile {
    pub cell: Cell,
    pub depth: u8,
    pub neighbor: u16,
    pub smooth: bool,
    pub sky: bool,
    pub highlight: bool,
}

fn sobel(l: &[f32], w: usize, i: usize) -> (f32, f32) {
    let x = i % w;
    let left = usize::from(x > 0);
    let right = usize::from(x + 1 < w);
    let a = i.saturating_sub(w).max(x);
    let b = if i + w < l.len() { i + w } else { i };
    let gx = l[a + right] + 2. * l[i + right] + l[b + right]
        - l[a - left]
        - 2. * l[i - left]
        - l[b - left];
    let gy = l[b - left] + 2. * l[b] + l[b + right] - l[a - left] - 2. * l[a] - l[a + right];
    (gx, gy)
}

// Flood from the entire top edge so separate windows of sky can collect weather.
fn mark_sky(tiles: &mut [Tile], w: usize) {
    let mut queue = Vec::new();
    for (i, c) in tiles[..w].iter_mut().enumerate() {
        if c.smooth {
            c.sky = true;
            queue.push(i)
        }
    }
    while let Some(i) = queue.pop() {
        for n in [
            i.saturating_sub(w),
            i + w,
            i - usize::from(i % w > 0),
            i + usize::from(i % w + 1 < w),
        ] {
            if let Some(tile) = tiles.get_mut(n)
                && tile.smooth
                && !tile.sky
            {
                tile.sky = true;
                queue.push(n)
            }
        }
    }
}

// Box-filter the whole footprint of each cell. The vertical stride covers
// two square samples, preserving the source aspect at 1:2 cell dimensions.
pub fn convert(img: &RgbaImage, w: usize, h: usize, t: Tone, tint: [u8; 3]) -> Vec<Tile> {
    assert!(w > 0 && h > 0);
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let (sx, sy) = (iw as f32 / w as f32, ih as f32 / (2 * h) as f32);
    let scale = if t.framing != 0 {
        sx.max(sy)
    } else {
        sx.min(sy)
    };
    let spans = |len: usize, count: usize, stride: f32, anchor: f32| {
        let base = (len as f32 - count as f32 * stride) * anchor;
        (0..count)
            .map(|i| {
                let a = base + i as f32 * stride;
                let lo = (a.round() as usize).min(len - 1);
                let hi = ((a + stride).round() as usize).clamp(lo + 1, len);
                (
                    lo,
                    hi,
                    a + stride * 0.5 >= 0. && a + stride * 0.5 < len as f32,
                )
            })
            .collect::<Vec<_>>()
    };
    let xs = spans(iw, w, scale, if t.framing == 2 { 0.94 } else { 0.5 });
    let ys = spans(ih, h, scale * 2., 0.5);
    let mut tiles = vec![
        Tile {
            cell: Cell {
                bg: [7, 12, 25, 255],
                ..Default::default()
            },
            ..Default::default()
        };
        w * h
    ];
    let mut levels = vec![0.; w * h];
    let mut hist = [0usize; 256];
    let mut visible = 0usize;
    let pixels = img.as_raw();
    for (y, (top, bottom, inside)) in ys.into_iter().enumerate() {
        for (x, &(left, right, in_x)) in xs.iter().enumerate() {
            if !inside || !in_x {
                continue;
            }
            let mut sum = [0u64; 4];
            for row in top..bottom {
                for p in pixels[4 * (row * iw + left)..4 * (row * iw + right)]
                    .as_chunks::<4>()
                    .0
                {
                    let alpha = p[3] as u64;
                    for k in 0..3 {
                        sum[k] += p[k] as u64 * alpha
                    }
                    sum[3] += alpha;
                }
            }
            if sum[3] == 0 {
                continue;
            }
            let alpha = sum[3] as f32 / (((bottom - top) * (right - left)) as f32 * 255.);
            let mut rgb = [0.; 3];
            for k in 0..3 {
                rgb[k] = sum[k] as f32 / sum[3] as f32
            }
            let l = rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
            let adj =
                ((l / 255. - 0.5) * (t.contrast as f32 / 100.) + 0.5 + t.brightness as f32 / 100.)
                    .clamp(0., 1.)
                    .powf(100. / t.gamma.max(1) as f32);
            let value = alpha * if t.invert { 1. - adj } else { adj };
            let i = y * w + x;
            levels[i] = value;
            let depth = (value * 255.) as u8;
            hist[depth as usize] += 1;
            visible += 1;
            let mut ink = [255; 4];
            for k in 0..3 {
                ink[k] = if t.mono {
                    tint[k] as f32 * (0.32 + 0.68 * value)
                } else {
                    let base = l + (rgb[k] - l) * (t.saturation as f32 / 100.);
                    (base + 255. * value - l * alpha).max(0.) * alpha
                } as u8;
            }
            tiles[i].cell = Cell::new(' ', ink, [7, 12, 25, 255]);
            tiles[i].depth = depth;
        }
    }
    let mut left = visible.div_ceil(100);
    let cutoff = (0..256)
        .rev()
        .find(|&i| {
            left = left.saturating_sub(hist[i]);
            left == 0
        })
        .unwrap_or(255);
    let ramp = RAMPS[t.ramp as usize % 4]
        .chars()
        .map(glyph)
        .collect::<Vec<_>>();
    let last = ramp.len() - 1;
    let mut errors = vec![0.; w * h + w + 1];
    for (i, c) in tiles.iter_mut().enumerate() {
        if c.cell.glyph == 0 {
            continue;
        }
        let (gx, gy) = sobel(&levels, w, i);
        let strength = gx * gx + gy * gy;
        c.smooth = strength < 0.17;
        c.highlight = c.depth as usize >= cutoff && c.depth > 135;
        let v = (levels[i] + errors[i]).clamp(0., 1.);
        let index = (v * last as f32).round() as usize;
        c.cell.glyph = if t.edges && strength > 0.85 {
            glyph(if gx.abs() > 2.414 * gy.abs() {
                '|'
            } else if gy.abs() > 2.414 * gx.abs() {
                '-'
            } else if gx * gy > 0. {
                '/'
            } else {
                '\\'
            })
        } else {
            ramp[index]
        };
        c.neighbor = ramp[if index == last || index > 0 && (i * 17 + i / w).is_multiple_of(3) {
            index - 1
        } else {
            index + 1
        }];
        if t.dither {
            let err = (v - index as f32 / last as f32) / 16.;
            if i % w + 1 < w {
                errors[i + 1] += 7. * err;
                errors[i + w + 1] += err
            }
            if i % w > 0 {
                errors[i + w - 1] += 3. * err
            }
            errors[i + w] += 5. * err;
        }
    }
    mark_sky(&mut tiles, w);
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    #[test]
    fn geometry_tone_transparency_and_edges() {
        let img = RgbaImage::from_fn(8, 8, |x, _| {
            Rgba(if x < 4 { [0, 0, 0, 255] } else { [255; 4] })
        });
        let tone = Tone {
            framing: 1,
            edges: true,
            ..Default::default()
        };
        let grid = convert(&img, 12, 4, tone, [255; 3]);
        assert_eq!(grid[1].cell.glyph, 0);
        assert_eq!(grid[2].cell.glyph, glyph(' '));
        assert_eq!(grid[5].cell.glyph, glyph('|'));
        assert_eq!(grid[7].cell.glyph, glyph('@'));
        let grid = convert(
            &img,
            12,
            4,
            Tone {
                invert: true,
                framing: 2,
                ..tone
            },
            [255; 3],
        );
        assert_eq!(grid[2].cell.glyph, 0);
        assert_eq!(grid[5].cell.glyph, glyph('@'));
        let blank = RgbaImage::new(1, 1);
        assert_eq!(convert(&blank, 1, 1, tone, [255; 3])[0].cell.glyph, 0);
        assert_eq!(RAMPS[1].chars().count(), 70);
    }
    #[test]
    fn sky_does_not_cross_ridge() {
        let mut tiles = vec![
            Tile {
                smooth: true,
                ..Default::default()
            };
            16
        ];
        for cell in &mut tiles[4..8] {
            cell.smooth = false
        }
        mark_sky(&mut tiles, 4);
        assert!(tiles[..4].iter().all(|v| v.sky));
        assert!(tiles[4..].iter().all(|v| !v.sky));
    }
    #[test]
    fn release_conversion_budget() {
        let img = RgbaImage::from_fn(1600, 1600, |x, y| Rgba([x as u8, y as u8, 150, 255]));
        let tone = Tone {
            edges: true,
            dither: true,
            gamma: 125,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let tiles = convert(&img, 200, 100, tone, [255; 3]);
        let elapsed = start.elapsed();
        assert_eq!(tiles.len(), 20000);
        eprintln!("1600 square to 200x100 with edges and dithering took {elapsed:?}");
        if !cfg!(debug_assertions) {
            assert!(elapsed.as_millis() < 30)
        }
    }
}
