use super::{Point, Scene, SceneCtx};
use crate::render::grid::{Cell, GridLayer};
use noise::{NoiseFn, Simplex};

const RAMP: [char; 8] = [' ', '.', '·', ':', '-', '=', '+', '*'];
const TRAIL: f64 = 1.2;
const RING: f64 = 1.7;

#[derive(Default)]
pub struct Field {
    noise: Simplex,
    crests: Vec<f32>,
    width: usize,
    height: usize,
    // The wake stores a local expiry time. Drawing it costs the same after
    // a long mouse stroke as after a single movement.
    wake: Vec<f64>,
    rings: Vec<(Point, f64)>,
    cursor: Option<Point>,
    last_point: Option<(Point, f64)>,
    last_input: f64,
    time: f64,
    stage: bool,
    pulse: f32,
    motion: f32,
}

impl Field {
    pub fn stage() -> Self {
        Self {
            stage: true,
            ..Default::default()
        }
    }
    fn stroke(&mut self, from: Point, to: Point, speed: f32, t: f64) {
        let dx = to.0 - from.0;
        let dy = to.1 - from.1;
        let steps = (dx.abs().max(dy.abs()).ceil() as usize).max(1);
        let weight = (speed / 90.).clamp(0.15, 1.);
        for step in 0..=steps {
            let u = step as f32 / steps as f32;
            let (cx, cy) = (from.0 + dx * u, from.1 + dy * u);
            for y in (cy - 4.) as usize..((cy + 4.).ceil() as usize).min(self.height) {
                for x in (cx - 7.) as usize..((cx + 7.).ceil() as usize).min(self.width) {
                    let d2 = (x as f32 + 0.5 - cx).powi(2) + 4. * (y as f32 + 0.5 - cy).powi(2);
                    let strength = weight * (1. - d2 / 49.).max(0.);
                    let expiry = &mut self.wake[y * self.width + x];
                    *expiry = expiry.max(t + TRAIL * strength as f64);
                }
            }
        }
    }
}

impl Scene for Field {
    fn name(&self) -> &'static str {
        "Field"
    }
    fn resize(&mut self, cols: u16, rows: u16) {
        self.width = cols as usize;
        self.height = rows as usize;
        self.wake = vec![0.; self.width * self.height];
        self.rings.clear();
        self.last_point = None;
        self.cursor = None;
    }
    fn pointer_moved(&mut self, at: Point, t: f64) {
        // Receive every input sample, even when the app draws only 10 FPS.
        if let Some((from, previous)) = self.last_point {
            let elapsed = (t - previous) as f32;
            if elapsed < 0.12 {
                let distance = (at.0 - from.0).hypot(2. * (at.1 - from.1));
                if distance > 0. {
                    self.stroke(from, at, distance / elapsed.max(0.001), t);
                }
            }
        }
        self.last_point = Some((at, t));
        self.last_input = t;
    }
    fn click(&mut self, at: Point, t: f64) {
        if self.rings.len() == 5 {
            self.rings.remove(0);
        }
        self.rings.push((at, t));
        self.last_input = t;
    }
    fn update(&mut self, ctx: &mut SceneCtx<'_>) {
        if (ctx.cols as usize, ctx.rows as usize) != (self.width, self.height) {
            self.resize(ctx.cols, ctx.rows);
        }
        self.time = ctx.t;
        self.motion = if ctx.reduce_motion { 0.3 } else { 1. };
        self.rings.retain(|(_, t)| ctx.t - *t < RING);
        if self.cursor != ctx.cursor {
            self.cursor = ctx.cursor;
            self.last_input = ctx.t;
        }
        let idle = (ctx.t - self.last_input - 10.).max(0.) as f32;
        self.pulse = 0.10 * (1. - (idle * self.motion * 1.05).cos());
        let w = self.width;
        let t = self.time as f32 * self.motion;
        self.crests.clear();
        for x in 0..w {
            let u = x as f32 / w as f32;
            let swell = 0.19 * (u * 7.3 + t * 0.25).sin() + 0.06 * (u * 16.5 - t * 0.21).cos();
            self.crests.push(swell);
        }
    }
    fn draw(&self, layer: &mut GridLayer) {
        let w = self.width;
        let h = self.height;
        for (i, cell) in layer.cells.iter_mut().enumerate() {
            let col = i % w;
            let (x, y) = (col as f32 + 0.5, (i / w) as f32 + 0.5);
            let (mut sx, mut sy) = (x, y);
            let mut glow = ((self.wake[i] - self.time) / TRAIL).max(0.) as f32 * 0.8;
            if let Some((cx, cy)) = self.cursor {
                let (dx, dy) = (x - cx, y - cy);
                let r = (dx * dx + 4. * dy * dy).sqrt();
                let influence = (1. - r / 12.).max(0.);
                // Inverse sampling moves the visible pattern away from the pointer.
                sx -= dx * influence * 1.7 * self.motion;
                sy -= dy * influence * 1.7 * self.motion;
                glow = glow.max(influence * 1.18);
            }
            for &((cx, cy), born) in &self.rings {
                let age = (self.time - born) as f32;
                let d = ((x - cx).powi(2) + 4. * (y - cy).powi(2)).sqrt();
                let delta = d - age * 31. * self.motion;
                let wave = (1. - delta.abs() / 2.8).max(0.) * (1. - age / RING as f32);
                glow += wave * 1.5;
                sx -= wave * (x - cx) / d.max(1.) * 2.;
                sy -= wave * (y - cy) / d.max(1.) * 2.;
            }
            let (u, v) = (sx / w as f32, sy / h as f32);
            let side = if self.stage { 1. } else { u };
            let n = self.noise.get([
                u as f64 * 5.3,
                v as f64 * 3.5,
                self.time * 0.075 * self.motion as f64,
            ]) as f32;
            let dist = (v - 0.5 - self.crests[col] - 0.48 * n).abs();
            let strand = (1. - dist * 3.6).max(0.);
            let mask = (side * 1.55 + (0.5 - (v - 0.5).abs()) * 0.7 - 0.31).clamp(0., 1.);
            let base = if self.stage {
                let ribbon = (1. - (v - 0.47 - self.crests[col] - 0.19 * n).abs() * 3.9).max(0.);
                (ribbon * (0.9 + 0.5 * n) + 0.14 + 0.63 * n).clamp(0., 1.)
            } else {
                ((0.34 + 1.85 * n + strand * 0.55 + self.pulse) * mask).clamp(0., 1.)
            };
            let density = (base + glow * 0.84).clamp(0., 1.);
            let amount = (base * base * 0.86 + glow).min(1.);
            let violet = ((u - 0.4) * 1.65 + 0.18 * n).clamp(0., 1.);
            let fg = [
                (24. + amount * (60. + 104. * violet)) as u8,
                (47. + amount * (191. - 105. * violet)) as u8,
                (70. + amount * 182.) as u8,
                255,
            ];
            *cell = Cell::new(RAMP[(density * 7.8) as usize], fg, [7, 12, 25, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::grid::Grid;
    use rand_pcg::Pcg32;

    fn frame(field: &mut Field, t: f64, cursor: Option<Point>) -> GridLayer {
        let mut layer = Grid::new(100, 40).background;
        field.update(&mut SceneCtx {
            t,
            dt: 0.02,
            cols: 100,
            rows: 40,
            cursor,
            cursor_velocity: (145., 0.),
            song_time: None,
            intensity: 0.,
            reduce_motion: false,
            reduce_flashing: true,
            style: Default::default(),
            rng: &mut Pcg32::new(12, 17),
        });
        field.draw(&mut layer);
        layer
    }

    #[test]
    fn cursor_pushes_up_the_ramp_and_the_trail_expires() {
        let mut field = Field::default();
        let base = frame(&mut Field::default(), 0., None);
        let start = frame(&mut field, 0., Some((32.5, 20.5)));
        let index = 20 * 100 + 32;
        assert!(start.cells[index].fg[1] > base.cells[index].fg[1]);
        assert_ne!(start.cells[index].glyph, base.cells[index].glyph);
        field.pointer_moved((32.5, 20.5), 0.15);
        field.pointer_moved((65.5, 20.5), 0.2);
        let drag = frame(&mut field, 0.2, Some((65.5, 20.5)));
        let mid = 20 * 100 + 49;
        assert!(drag.cells[mid].fg[1] > 150);
        let faded = frame(&mut field, 1.5, None);
        assert_eq!(faded.cells, frame(&mut Field::default(), 1.5, None).cells);
    }

    #[test]
    fn click_moves_outward_and_idle_pulse_has_a_delay() {
        let mut field = Field::default();
        frame(&mut field, 0., None);
        field.click((50.5, 20.5), 0.);
        let first = frame(&mut field, 0.3, None);
        let later = frame(&mut field, 0.7, None);
        let left = 20 * 100 + 59;
        let right = 20 * 100 + 72;
        assert!(first.cells[left].fg[1] > later.cells[left].fg[1]);
        assert!(later.cells[right].fg[1] > first.cells[right].fg[1]);
        frame(&mut field, 9.99, None);
        assert!(field.rings.is_empty());
        assert_eq!(field.pulse, 0.);
        frame(&mut field, 12., None);
        assert!(field.pulse > 0.);
        frame(&mut field, 12.1, Some((4., 4.)));
        assert_eq!(field.pulse, 0.);
    }

    #[test]
    fn motion_between_redraws_survives_a_pointer_exit() {
        let mut field = Field::default();
        frame(&mut field, 0., None);
        field.pointer_moved((20., 20.), 0.002);
        field.pointer_moved((40., 20.), 0.008);
        let next = frame(&mut field, 1. / 30., None);
        assert!(next.cells[20 * 100 + 30].fg[1] > 150);
    }

    #[test]
    fn identical_frames_at_shared_times() {
        let mut field = Field::default();
        frame(&mut field, 0., None);
        field.click((20., 10.), 0.);
        let mut reference = Field::default();
        frame(&mut reference, 0., None);
        reference.click((20., 10.), 0.);
        for i in 1..=24 {
            let fast = frame(&mut field, i as f64 / 240., None);
            if i % 8 == 0 {
                assert_eq!(
                    fast.cells,
                    frame(&mut reference, (i / 8) as f64 / 30., None).cells
                );
            }
        }
    }
}
