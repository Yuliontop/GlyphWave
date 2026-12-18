use super::{GridLayer, ambient::*};

#[derive(Default)]
pub struct Sky {
    timer: f32,
    next: f32,
    index: i32,
}
impl Sky {
    pub fn update(&mut self, dt: f32, f: &Frame) {
        self.timer += dt;
        if self.timer >= self.next {
            self.index += 1;
            self.timer = 0.;
            self.next =
                6. + 14. * (0.35 + 0.65 * hash(self.index + 35)) * (1. - f.energy * 0.85 * f.power);
        }
    }
    pub fn draw(&self, f: &Frame, l: &mut GridLayer) {
        stars(f, l, 0.78);
        moon(f, l, 0.854 + f.gaze.0 * 0.009, 0.245, 0.103, true);
        let age = self.timer / (1.65 - 0.78 * f.power);
        if age < 1. && f.power > 0.18 {
            let u = hash(self.index + 178) * 0.46 + 0.02;
            for j in 0..f.w / 5 {
                let p = age - j as f32 / f.w as f32 * 1.9;
                if p <= 0. {
                    break;
                }
                let power = (1. - (age - p) * 2.6) * (1. - age.powi(5)) * f.power;
                if f.power > 0.7 {
                    let q = p * 1.08;
                    put(
                        l,
                        f.x(0.98 - q * 0.43),
                        f.y(0.17 + q * 0.23 + 0.04 * q * q),
                        if j == 0 { '✦' } else { '-' },
                        tint(LILAC, power * (f.power - 0.7) * 2.7),
                    );
                }
                let ch = if j == 0 {
                    '✦'
                } else if j < 6 {
                    '='
                } else {
                    '-'
                };
                put(
                    l,
                    f.x(u + p * 0.46),
                    f.y(0.095 + 0.22 * p + 0.08 * p * p),
                    ch,
                    tint(BRIGHT, power),
                );
            }
        }
        for depth in 0..3 {
            let k = depth as f32;
            let height = |x: i32| {
                let u = x as f32 / f.w as f32 + (0.008 + k * 0.015) * f.gaze.0;
                let p = u * 5.5 + depth as f32 * 37. + 0.025 * (f.t * 0.21 + k).sin();
                let rough = noise(p) * 0.19
                    + noise(p * 3.1) * 0.065
                    + noise(p * 9.3) * 0.04
                    + noise(p * 28.) * 0.015;
                let peak = (1. - ((u - 0.74) * 4.).abs()).max(0.);
                f.y(0.73 + k * 0.102 - rough + (0.087 * (u * 6. - 1.8).cos()) - 0.071 * peak)
            };
            for x in 0..f.w {
                let top = height(x);
                let slope = height(x + 1) - height(x - 1);
                let edge = match slope {
                    ..=-1 => '/',
                    0 if height(x - 1) > top => '^',
                    0 => '_',
                    _ => '\\',
                };
                let color = [MID, [73, 120, 186, 255], [41, 80, 119, 255]][depth];
                for y in top..f.h {
                    let d = (y - top) as f32 / f.h as f32;
                    let snow = d < 0.025 + hash(x + 24) * 0.04 && slope <= 0 && depth == 0;
                    let (ch, c) = if y == top {
                        (edge, ink(color, BRIGHT, 0.46 - k * 0.16))
                    } else if snow {
                        ('▒', tint(BRIGHT, 0.61 - d * 4.))
                    } else {
                        (
                            ['░', '▒', '▓'][depth],
                            tint(color, (0.86 - d * 2.3).max(0.16)),
                        )
                    };
                    put(l, x, y, ch, c)
                }
            }
        }
        for i in 0..f.w / 3 {
            let u = hash(170 + i);
            if (0.18..0.72).contains(&u) {
                continue;
            }
            pine(
                l,
                f.x(u + 0.024 * f.gaze.0),
                f.h,
                f.y(0.18 + hash(i + 86) * 0.18),
                [23, 48, 74, 255],
            );
        }
    }
}
