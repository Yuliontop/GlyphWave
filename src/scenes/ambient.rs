use super::{menu_field::Field, *};
use crate::{
    config::Style,
    render::{
        grid::{Cell, Color},
        pattern,
    },
};

pub const PAPER: Color = [7, 12, 25, 255];
pub const DIM: Color = [50, 79, 122, 255];
pub const MID: Color = [91, 157, 215, 255];
pub const BRIGHT: Color = [196, 232, 255, 255];
pub const MINT: Color = [100, 248, 208, 255];
pub const LILAC: Color = [186, 143, 255, 255];
pub const AMBER: Color = [255, 187, 97, 255];

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Ridge,
    Watcher,
    Ember,
    Rain,
    Tide,
    Aurora,
    Drift,
    Pond,
    Field,
    Waves,
}
impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Ridge,
        Self::Watcher,
        Self::Ember,
        Self::Rain,
        Self::Tide,
        Self::Aurora,
        Self::Drift,
        Self::Pond,
        Self::Field,
        Self::Waves,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Ridge => "Midnight Ridge",
            Self::Watcher => "The Watcher",
            Self::Ember => "Ember Pit",
            Self::Rain => "Night Rain",
            Self::Tide => "Tidewater",
            Self::Aurora => "Aurora",
            Self::Drift => "Deep Drift",
            Self::Pond => "Lantern Pond",
            Self::Field => "Field",
            Self::Waves => "Waves",
        }
    }
    pub fn next(self, back: bool) -> Self {
        let n = Self::ALL.len();
        Self::ALL[(self as usize + if back { n - 1 } else { 1 }) % n]
    }
}

#[derive(Default)]
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub t: f32,
    pub energy: f32,
    pub power: f32,
    pub gaze: Point,
    pub cursor: Option<Point>,
    pub soft: bool,
}
impl Frame {
    pub fn x(&self, u: f32) -> i32 {
        (u * self.w as f32).round() as i32
    }
    pub fn y(&self, v: f32) -> i32 {
        (v * self.h as f32).round() as i32
    }
}
#[derive(Default)]
pub struct Backdrop {
    pub kind: Kind,
    frame: Frame,
    fire: ember::Fire,
    eye: watcher::Eye,
    sky: ridge::Sky,
    pond: lantern_pond::Pond,
    field: Field,
    clock: f64,
    gain: f32,
    motion: crate::config::Motion,
    halo: Option<u8>,
    edges: Vec<usize>,
}
impl Backdrop {
    pub fn configure(&mut self, s: &crate::config::Settings) {
        let kind = if s.album_art || !s.imported.is_empty() {
            Kind::Ridge
        } else {
            s.scene
        };
        if self.kind != kind {
            *self = Self {
                kind,
                field: Field::stage(),
                ..Default::default()
            };
        }
        self.motion = s.motion;
        self.halo = Some(if s.high_contrast {
            s.halo.max(92)
        } else {
            s.halo
        });
    }
    pub fn cycle(&mut self, back: bool) {
        self.configure(&crate::config::Settings {
            scene: self.kind.next(back),
            ..Default::default()
        })
    }
    // Attenuate the scene around the actual text, leaving open sky and
    // the right edge clear. Feather past wrapped lines and the dock labels.
    pub fn shade(&mut self, bg: &mut GridLayer, lyrics: &GridLayer) {
        let w = bg.cols;
        if w == 0 {
            return;
        }
        // Feather a continuous reading column instead of drawing dark stripes
        // along the top and bottom of individual rows.
        let level = (self.gain * 256.) as u16;
        self.edges.clear();
        self.edges.extend(
            lyrics
                .cells
                .chunks_exact(w)
                .map(|line| line.iter().rposition(|c| c.scroll != 0).unwrap_or(0)),
        );
        let carousel = self.edges.iter().any(|&x| x > 0);
        let fade = (w / 5).max(6);
        for (y, row) in bg.cells.chunks_mut(w).enumerate() {
            let header = if y <= 3 { level.min(88) } else { level };
            let start = y.saturating_sub(4);
            let mut edge = 0;
            let mut distance = 5;
            if carousel {
                for (i, &right) in self.edges[start..(y + 5).min(bg.rows)].iter().enumerate() {
                    let dy = (i + start).abs_diff(y);
                    if right > 0 {
                        distance = distance.min(dy);
                        edge = edge.max(right.saturating_sub(dy * fade / 5));
                    }
                }
            }
            let low = if carousel {
                let mask = self.halo.unwrap_or(60) as u16;
                let floor = header.saturating_sub(mask * 2);
                (floor + distance as u16 * 9).min(header)
            } else {
                header
            };
            for (x, c) in row.iter_mut().enumerate() {
                if c.glyph <= 1 {
                    continue;
                }
                let a = if !carousel {
                    header
                } else {
                    let d = x.saturating_sub(edge.max(w * 2 / 5));
                    let reveal = (d as f32 / fade as f32).min(1.);
                    let side = (x as f32 / w as f32 - 0.13).abs().min(1.);
                    let mix = reveal * reveal * (3. - 2. * reveal);
                    let extra = 0.28 * side * side;
                    low + ((header - low) as f32 * (extra + (1. - extra) * mix)) as u16
                };
                for (ch, base) in c.fg[..3].iter_mut().zip([7u16, 12, 25]) {
                    *ch = (base + ((u16::from(*ch).saturating_sub(base) * a) >> 8)) as u8;
                }
            }
        }
    }
}
impl Scene for Backdrop {
    fn name(&self) -> &'static str {
        self.kind.label()
    }
    fn resize(&mut self, cols: u16, rows: u16) {
        self.frame.w = i32::from(cols);
        self.frame.h = i32::from(rows);
        self.pond = Default::default();
        self.fire = Default::default();
    }
    fn update(&mut self, c: &mut SceneCtx<'_>) {
        if (self.frame.w, self.frame.h) != (c.cols.into(), c.rows.into()) {
            self.resize(c.cols, c.rows)
        }
        let f = &mut self.frame;
        let dt = c.dt.clamp(0., 0.12);
        let (amount, speed) = match c.style {
            Style::Calm => (0.08, 0.24),
            Style::Cinematic => (0.55, 0.82),
            Style::Wild => (1., 1.42),
        };
        let ease = 1. - (-dt * 4.).exp();
        f.power += (amount - f.power) * if self.clock == 0. { 1. } else { ease };
        f.energy += (c.intensity.clamp(0., 1.) - f.energy) * ease;
        let motion = if c.reduce_motion { 0.3 } else { 1. };
        let step = dt * motion * self.motion.speed();
        let travel = step * speed * (1. + f.energy * f.power * 0.84);
        self.clock += travel as f64;
        f.t = self.clock as f32;
        f.soft = c.reduce_flashing || c.reduce_motion;
        f.cursor = c.cursor;
        let (gx, gy) = c.cursor.map_or((0., 0.), |(x, y)| {
            (
                (2. * x / f.w.max(1) as f32 - 1.).clamp(-1., 1.),
                (2. * y / f.h.max(1) as f32 - 1.).clamp(-1., 1.),
            )
        });
        let follow = 1. - (-step * 7.).exp();
        f.gaze.0 += (gx - f.gaze.0) * follow;
        f.gaze.1 += (gy - f.gaze.1) * follow;
        self.gain = (0.50 + 0.28 * f.power + 0.13 * f.energy * f.power) * (1. - (-12. * f.t).exp());
        match self.kind {
            Kind::Watcher => self.eye.update(step, f),
            Kind::Ridge => self.sky.update(step, f),
            Kind::Ember => self.fire.update(travel, f),
            Kind::Pond => self.pond.update(f, c.cursor_velocity),
            Kind::Field => {
                let t = c.t;
                c.t = self.clock;
                self.field.update(c);
                c.t = t;
            }
            _ => {}
        }
    }
    fn draw(&self, l: &mut GridLayer) {
        let f = &self.frame;
        l.cells.fill(Cell::new(' ', PAPER, PAPER));
        if f.w < 4 || f.h < 4 {
            return;
        }
        match self.kind {
            Kind::Ridge => self.sky.draw(f, l),
            Kind::Watcher => self.eye.draw(f, l),
            Kind::Ember => self.fire.draw(f, l),
            Kind::Rain => night_rain::draw(f, l),
            Kind::Tide => tidewater::draw(f, l),
            Kind::Aurora => aurora::draw(f, l),
            Kind::Drift => deep_drift::draw(f, l),
            Kind::Pond => self.pond.draw(f, l),
            Kind::Field => self.field.draw(l),
            Kind::Waves => pattern::waves(l, 0, l.rows, f.t * 0.55),
        }
    }
    fn lyric_zones(&self) -> Vec<Rect> {
        let f = &self.frame;
        let zone = |a, b| Rect {
            x: 0,
            y: f.y(a) as usize,
            width: f.w as usize,
            height: (f.y(b) - f.y(a)) as usize,
        };
        match self.kind {
            Kind::Watcher => vec![zone(0., 0.32), zone(0.68, 1.)],
            Kind::Ridge | Kind::Ember | Kind::Rain | Kind::Tide | Kind::Pond => {
                vec![zone(0., 0.58)]
            }
            Kind::Aurora => vec![zone(0.18, 0.73)],
            _ => vec![zone(0.12, 0.85)],
        }
    }
}

pub fn ink(a: Color, b: Color, p: f32) -> Color {
    let mut c = [255; 4];
    let p = p.clamp(0., 1.);
    for i in 0..3 {
        c[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * p) as u8
    }
    c
}
pub fn tint(a: Color, p: f32) -> Color {
    ink(PAPER, a, p)
}
pub fn put(l: &mut GridLayer, x: i32, y: i32, ch: char, fg: Color) {
    if (x as usize) < l.cols && (y as usize) < l.rows {
        l.cells[y as usize * l.cols + x as usize] = Cell::new(ch, fg, PAPER)
    }
}
// Stateless samples stay fixed through resizes and changes in frame rate.
pub fn hash(i: i32) -> f32 {
    let mut n = (i as u32).wrapping_mul(0x9e3779b9);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    (n ^ (n >> 15)) as f32 / 4294967296.
}
pub fn noise(x: f32) -> f32 {
    let i = x.floor() as i32;
    let a = x - i as f32;
    let u = hash(i);
    u + (hash(i + 1) - u) * a * a * (3. - 2. * a)
}
pub fn stars(f: &Frame, l: &mut GridLayer, bottom: f32) {
    for i in 1..((f.w * f.h) as f32 * bottom * (0.026 + 0.027 * f.power)) as i32 {
        let x = f.x(hash(i) + 0.008 * f.gaze.0);
        let y = f.y(hash(i + 3124) * bottom);
        let b = hash(i + 278);
        let pulse = 0.72 + (0.06 + 0.21 * f.power) * (b * 41. + f.t * (0.4 + b)).sin();
        let ch = if b > 0.975 {
            '✦'
        } else if b > 0.89 {
            '*'
        } else if b > 0.54 {
            '·'
        } else {
            '.'
        };
        put(
            l,
            x,
            y,
            ch,
            tint(ink(MID, BRIGHT, b), pulse * (0.48 + 0.52 * b)),
        );
    }
}
pub fn moon(f: &Frame, l: &mut GridLayer, u: f32, v: f32, r: f32, crescent: bool) {
    let cx = f.x(u);
    let cy = f.y(v);
    let r = (r * f.h as f32).min(f.w as f32 * 0.09).max(1.6);
    let n = (r * 1.9).ceil() as i32;
    for y in -n..=n {
        for x in -2 * n..=2 * n {
            let a = x as f32 / (r * 2.);
            let b = y as f32 / r;
            let d = (a * a + b * b).sqrt();
            if d > 1.85 {
                continue;
            }
            let shadow = crescent && (a - 0.39).powi(2) + (b + 0.28).powi(2) < 0.86;
            let (ch, c) = if d <= 1. && !shadow {
                let face = hash(x * 73 + y * 123);
                (
                    if d > 0.91 {
                        '▒'
                    } else if face > 0.85 {
                        '▓'
                    } else {
                        '█'
                    },
                    ink(BRIGHT, [255, 236, 194, 255], face),
                )
            } else if d < 1. {
                (' ', PAPER)
            } else {
                (
                    if d < 1.2 { '·' } else { '.' },
                    tint(MID, (1.85 - d) * 0.48),
                )
            };
            put(l, cx + x, cy + y, ch, c);
        }
    }
}
pub fn pine(l: &mut GridLayer, x: i32, y: i32, h: i32, c: Color) {
    for k in 0..h {
        let w = (k * 2 / 3 - k % 3 / 2).max(0);
        for j in -w..=w {
            let ch = if k == 0 {
                '^'
            } else if j == 0 {
                '│'
            } else if j < 0 {
                '/'
            } else {
                '\\'
            };
            put(l, x + j, y - h + k, ch, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::grid::Grid;
    fn step(b: &mut Backdrop, w: u16, h: u16, style: Style, reduce_motion: bool, energy: f32) {
        b.update(&mut SceneCtx {
            cols: w,
            rows: h,
            dt: 0.1,
            t: 0.,
            cursor: Some((w as f32 * 0.77, h as f32 * 0.61)),
            cursor_velocity: (32., 11.),
            song_time: None,
            intensity: energy,
            reduce_motion,
            reduce_flashing: true,
            style,
            rng: &mut Pcg32::new(42, 1),
        })
    }
    #[test]
    fn cycle_both_ways_render_resize_and_check_zones() {
        let mut b = Backdrop::default();
        for kind in Kind::ALL {
            assert_eq!(b.kind, kind);
            assert_eq!(kind.next(true).next(false), kind);
            for (w, h) in [(60, 20), (400, 120), (76, 96), (150, 45)] {
                let mut g = Grid::new(w, h);
                for style in Style::ALL {
                    step(&mut b, w as u16, h as u16, style, false, 0.8);
                    b.draw(&mut g.background);
                    b.shade(&mut g.background, &g.lyrics);
                    assert!(
                        g.background.cells.iter().filter(|c| c.glyph > 1).count() > 10,
                        "{kind:?}"
                    );
                    assert!(!b.lyric_zones().is_empty());
                    for r in b.lyric_zones() {
                        assert!(r.x + r.width <= w && r.y + r.height <= h && r.height > 0)
                    }
                }
            }
            b.cycle(false);
        }
        assert_eq!(b.kind, Kind::Ridge);
        b.cycle(true);
        assert_eq!(b.kind, Kind::Waves);
    }
    #[test]
    fn speed_follows_style_energy_and_accessibility() {
        let measure = |style, reduced, energy| {
            let mut b = Backdrop::default();
            for _ in 0..10 {
                step(&mut b, 60, 20, style, reduced, energy)
            }
            b.clock
        };
        let regular = measure(Style::Cinematic, false, 0.);
        assert!(measure(Style::Calm, false, 0.) < regular);
        assert!(measure(Style::Wild, false, 0.) > regular);
        assert!(measure(Style::Cinematic, false, 1.) > regular);
        assert!((measure(Style::Cinematic, true, 0.) / regular - 0.3).abs() < 0.001);
    }
}
