use super::{
    atlas::EXTRA,
    grid::{Cell, Color, Grid, GridLayer},
};
use crate::config::Settings;

const NIGHT: Color = [8, 13, 24, 255];
const MINT: Color = [100, 246, 207, 255];
const ICE: Color = [162, 198, 255, 255];
const LILAC: Color = [202, 166, 255, 255];
const WHITE: Color = [231, 240, 251, 255];
const DIM: Color = [135, 159, 189, 255];
const LINE: Color = [46, 68, 95, 255];
const CLEAR: Color = [0; 4];
const RAMP: &[u8] = b" .:;-~=+*xX#%@";

fn blend(a: Color, b: Color, t: f32) -> Color {
    let mut result = [255; 4];
    for i in 0..3 {
        result[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8;
    }
    result
}

// Each column samples three moving waves. Time is independent of the
// number of updates and all glyph choices are deterministic at a given t.
pub fn waves(layer: &mut GridLayer, top: usize, height: usize, t: f32) {
    let w = layer.cols;
    for x in 0..w {
        let u = x as f32 / w as f32;
        let a = 0.45 + 0.23 * (u * 8.2 - t * 0.74).sin() + 0.085 * (u * 17. + t * 0.55).cos();
        let b = 0.51 + 0.23 * (u * 7.3 + t * 0.6 + 2.3).sin();
        let c = 0.51 + 0.16 * (u * 12.3 - t * 0.48 + 1.7).sin() + 0.11 * (u * 6. + t * 0.7).cos();
        let hue = blend(MINT, LILAC, u);
        for y in 0..height {
            let v = (y as f32 + 0.5) / height as f32;
            let da = v - a;
            let db = v - b;
            let dc = v - c;
            let light = (1. - da.abs() * 5.).max(0.).powi(2);
            let mid = (1. - db.abs() * 4.5).max(0.).powi(2);
            let edge = (1. - dc.abs() * 6.).max(0.).powi(2);
            let strength = (light + mid * 0.72 + edge * 0.58).min(1.);
            let tint = if light >= mid.max(edge) {
                hue
            } else if mid >= edge {
                ICE
            } else {
                LILAC
            };
            let crest = blend(tint, WHITE, (strength - 0.78).max(0.) * 3.);
            let shade = blend([29, 49, 73, 255], crest, strength.sqrt());
            let phase = (u * 2. - t * 0.22 + v * 0.6).rem_euclid(1.);
            let ramp = (strength * 12.5 + phase * 1.55) as usize;
            let ch = RAMP[ramp.min(RAMP.len() - 1)] as char;
            layer.cells[(top + y) * w + x] = Cell::new(ch, shade, NIGHT);
        }
    }
}

fn rule(layer: &mut GridLayer, x: usize, y: usize, width: usize) {
    layer.cells[y * layer.cols + x..y * layer.cols + x + width].fill(Cell::new('─', LINE, CLEAR));
}

fn specimen(
    layer: &mut GridLayer,
    x: usize,
    y: usize,
    width: usize,
    title: &str,
    chars: impl Iterator<Item = char>,
    color: Color,
) {
    layer.text(x, y, title, color, CLEAR);
    for (i, ch) in chars.enumerate() {
        let row = y + 2 + i / width;
        if row >= layer.rows {
            break;
        }
        layer.cells[row * layer.cols + x + i % width] = Cell::new(ch, WHITE, CLEAR);
    }
}

pub fn draw(grid: &mut Grid, seconds: f64, settings: &Settings, fps: f64) {
    let ui = &mut grid.ui;
    let (w, h) = (ui.cols, ui.rows);
    if w == 0 || h == 0 {
        return;
    }
    grid.background.cells.fill(Cell::new(' ', WHITE, NIGHT));
    grid.lyrics.cells.fill(Cell::default());
    ui.cells.fill(Cell::default());
    let pad = (w / 28).clamp(1, 6).min((w - 1) / 2);
    let inner = w - 2 * pad;
    let wide = inner >= 104;
    let panel = if wide {
        12
    } else {
        5 + 268_usize.div_ceil(inner)
    };
    let top = if h >= 20 { 5 } else { 0 };
    let show_panel = h >= top + panel + 3;
    let end = if show_panel { h - panel } else { h };
    waves(&mut grid.background, top, end - top, seconds as f32);
    if h >= 20 {
        ui.text(pad, 2, "▂▄▆█▅▃", MINT, CLEAR);
        ui.text(pad + 8, 2, "G L Y P H W A V E", WHITE, CLEAR);
        if inner >= 76 {
            ui.text(pad + 29, 2, "/   RENDER TEST", DIM, CLEAR);
        }
        if inner >= 60 {
            let cap = if settings.fps == 0 {
                "UNCAPPED".to_owned()
            } else {
                format!("{} FPS", settings.fps)
            };
            let info = format!(
                "{}   │   VSYNC {}",
                cap,
                if settings.vsync { "ON" } else { "OFF" }
            );
            ui.text(w - pad - info.chars().count(), 2, &info, MINT, CLEAR);
        }
        rule(ui, pad, 4, inner);
    }
    if show_panel {
        rule(ui, pad, end, inner);
        if wide {
            let unit = (inner - 8) / 8;
            specimen(
                ui,
                pad,
                end + 2,
                unit * 3,
                "01   PRINTABLE ASCII",
                ' '..='~',
                MINT,
            );
            specimen(
                ui,
                pad + unit * 3 + 4,
                end + 2,
                unit * 3,
                "02   BOX DRAWING",
                '─'..='╿',
                ICE,
            );
            specimen(
                ui,
                pad + unit * 6 + 8,
                end + 2,
                unit * 2,
                "03   BLOCKS + SYMBOLS",
                ('▀'..='▟').chain(EXTRA.chars()),
                LILAC,
            );
        } else {
            for (i, c) in (' '..='~')
                .chain('─'..='▟')
                .chain(EXTRA.chars())
                .enumerate()
            {
                ui.cells[(end + 1 + i / inner) * w + pad + i % inner] = Cell::new(c, ICE, CLEAR);
            }
        }
        rule(ui, pad, h - 3, inner);
        if inner >= 90 {
            ui.text(
                pad,
                h - 2,
                "[1] 30   [2] 60   [3] 120   [4] 240   [5] 360   [6] UNCAPPED",
                DIM,
                CLEAR,
            );
            if inner >= 114 {
                ui.text(pad + 66, h - 2, "[-/+] FONT SIZE", DIM, CLEAR);
            }
            ui.text(
                w - pad - 24,
                h - 2,
                "[V] VSYNC     [F3] STATS",
                WHITE,
                CLEAR,
            );
        } else {
            ui.text(pad, h - 2, "1-6 FPS   V VSYNC   F3 STATS", DIM, CLEAR);
        }
    }
    if settings.show_fps {
        stats(ui, fps);
    }
}

pub fn stats(ui: &mut GridLayer, fps: f64) {
    let (w, h) = (ui.cols, ui.rows);
    let pad = (w / 28).clamp(1, 6);
    if w > 0 && h > 0 {
        let stats = if fps > 0. {
            format!(" {fps:5.1} FPS   {:5.2} ms   {w} x {h} ", 1000. / fps)
        } else {
            format!(" Measuring...   {w} x {h} ")
        };
        ui.text(pad, 0, &stats, NIGHT, MINT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_clips_without_wrapping_or_panicking() {
        for (w, h) in [(0, 0), (1, 1), (3, 25), (60, 20), (114, 32), (400, 120)] {
            let mut grid = Grid::new(w, h);
            draw(
                &mut grid,
                2.,
                &Settings {
                    show_fps: true,
                    ..Default::default()
                },
                240.,
            );
            assert_eq!(grid.composite(60).len(), w * h);
        }
    }
    #[test]
    fn specimen_includes_every_glyph_above_footer() {
        for w in [60, 114, 150, 240] {
            let mut grid = Grid::new(w, 30);
            draw(&mut grid, 0., &Settings::default(), 60.);
            for id in 1..=268 {
                assert!(
                    grid.ui.cells[5 * w..27 * w].iter().any(|c| c.glyph == id),
                    "glyph {id} at {w}"
                );
            }
        }
    }
    #[test]
    fn same_animation_at_30_and_240() {
        let mut a = Grid::new(60, 20);
        let mut b = Grid::new(60, 20);
        let settings = Settings::default();
        for frame in 0..=240 {
            draw(&mut b, frame as f64 / 240., &settings, 240.);
            if frame % 8 == 0 {
                draw(&mut a, (frame / 8) as f64 / 30., &settings, 30.);
                assert_eq!(a.composite(60), b.composite(60));
            }
        }
    }
}
