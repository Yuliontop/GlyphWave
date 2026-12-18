use super::{GridLayer, ambient::*};
#[derive(Default)]
pub struct Fire {
    heat: Vec<f32>,
    ticks: i32,
    carry: f32,
    w: usize,
    h: usize,
}
impl Fire {
    pub fn update(&mut self, dt: f32, f: &Frame) {
        if self.heat.is_empty() {
            self.w = f.x(0.59).max(6) as usize;
            self.h = f.y(0.56).max(4) as usize;
            self.heat = vec![0.; self.w * self.h];
            self.carry = self.h as f32;
        }
        self.carry += dt * 23.;
        while self.carry >= 1. {
            self.carry -= 1.;
            self.ticks += 1;
            let w = self.w;
            let h = self.h;
            let seed = self.ticks.wrapping_mul(191);
            for x in 0..w {
                let u = (x as f32 / w as f32 - 0.5).abs();
                let fuel = (1. - (u * 2.84).powi(2)).max(0.);
                let time = (self.ticks % 100000) as f32 * 0.064;
                let tongues = noise(x as f32 * 0.12 + time) + noise(x as f32 * 0.28 - time * 0.76);
                self.heat[(h - 1) * w + x] = fuel * (0.30 + 0.65 * tongues);
            }
            let decay = (1.57 - f.power * (0.29 + f.energy * 0.26)) / h as f32;
            for y in 0..h - 1 {
                for x in 1..w - 1 {
                    let i = y * w + x;
                    let r = hash(seed.wrapping_add(i as i32));
                    let j = i + w;
                    let heat =
                        self.heat[j] * 0.74 + self.heat[j - 1] * 0.13 + self.heat[j + 1] * 0.13;
                    self.heat[i] = (heat - decay * (r * 1.55 + 0.14)).max(0.);
                }
            }
        }
    }
    pub fn draw(&self, f: &Frame, l: &mut GridLayer) {
        stars(f, l, 0.53);
        let cx = f.x(0.745);
        let base = f.y(0.81);
        let wind = if let Some((x, y)) = f.cursor {
            let dx = (cx as f32 - x) / f.w as f32;
            (dx * 15.).clamp(-1., 1.)
                * (1. - dx.abs() * 3. - ((y / f.h as f32) - 0.65).abs() * 2.).max(0.)
                * 0.13
        } else {
            0.
        };
        let lean = |v: f32| f.x(v * (wind + 0.027 * (f.t * 1.7 + v * 4.).sin()));
        for y in 0..self.h {
            let v = 1. - y as f32 / self.h as f32;
            for x in 0..self.w {
                let a = self.heat[y * self.w + x];
                if a <= 0. {
                    continue;
                }
                let ch = b" .:*sS#$"[(a * 8.8).min(7.) as usize] as char;
                let color = if a < 0.5 {
                    ink([159, 43, 60, 255], [255, 103, 35, 255], a * 2.)
                } else {
                    ink([255, 103, 35, 255], [255, 247, 159, 255], a * 2. - 1.)
                };
                put(
                    l,
                    cx + x as i32 - self.w as i32 / 2 + lean(v),
                    base + y as i32 - self.h as i32,
                    ch,
                    color,
                );
            }
        }
        let half = f.x(0.19);
        for x in -half..=half {
            for s in [-1, 1] {
                let y = base + (x as f32 * s as f32 * 0.065).round() as i32;
                put(l, cx + x, y, '▓', [126, 65, 47, 255]);
                put(
                    l,
                    cx + x,
                    y + 1,
                    if x.abs() == half { 'O' } else { '▒' },
                    [69, 40, 48, 255],
                );
            }
        }
        for i in 1..f.x(0.10 + f.power * (0.25 + f.energy * 0.32)) {
            let p = (f.t * (0.18 + 0.2 * hash(i + 88)) + hash(i)).fract();
            let x =
                f.x(0.32 * (hash(i + 190) - 0.5) + 0.028 * (f.t * 1.37 + i as f32 + p * 6.).sin());
            let y = base - f.y(0.15 + p * 0.68);
            put(
                l,
                cx + x + lean(p),
                y,
                ['\'', '.', '*'][i as usize % 3],
                tint(AMBER, 1. - p * p),
            );
        }
    }
}
