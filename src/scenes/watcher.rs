use super::{GridLayer, ambient::*};

#[derive(Default)]
pub struct Eye {
    timer: f32,
    next: f32,
    index: i32,
    rotation: f32,
}
impl Eye {
    pub fn update(&mut self, dt: f32, f: &Frame) {
        self.timer += dt;
        if self.timer >= self.next {
            self.index += 1;
            self.timer = 0.;
            self.next = 4. + hash(self.index + 32) * 8.;
        }
        self.rotation += dt * (f.energy - 0.28).max(0.) * f.power * 1.7;
    }
    fn closed(&self) -> f32 {
        let mut t = self.timer;
        if self.index <= 1 {
            return 0.;
        }
        if t > 0.44 && hash(self.index + 99) < 0.15 {
            t -= 0.44;
        }
        (t / 0.12).min((0.30 - t) / 0.18).clamp(0., 1.)
    }
    pub fn draw(&self, f: &Frame, l: &mut GridLayer) {
        let cx = f.w / 2;
        let cy = f.y(0.48);
        let rx = (f.w as f32 * 0.39).min(f.h as f32 * 1.74);
        let ry = (rx * 0.233).max(1.);
        let closed = self.closed();
        let radius = ry * 0.88;
        let dx = f.gaze.0 * 0.44;
        let dy = f.gaze.1 * 0.38;
        let shift = dx.hypot(dy).max(0.54) / 0.54;
        for x in 0..f.w {
            let u = (x - cx) as f32 / rx;
            let arc = (1. - u.abs().powf(1.66)).max(0.);
            if arc <= 0. {
                continue;
            }
            let lower = arc * ry * 0.89;
            let upper = -arc * ry * (1. - closed) + lower * closed;
            let top = upper.round() as i32;
            let bottom = lower.round() as i32;
            let color = ink(LILAC, MINT, 0.5 + 0.48 * (u * 2.7 + f.t * 0.35).cos());
            let rim = ink(color, BRIGHT, 0.32);
            for y in top..=bottom {
                let a = (x - cx) as f32 / (radius * 2.);
                let b = y as f32 / radius;
                let d = (a * a + b * b).sqrt();
                let p = (a - dx / shift).hypot(b - dy / shift);
                let angle = b.atan2(a) + self.rotation;
                let streak = (angle * 19. + d * 4.).sin();
                let surge = ((f.power - 0.58) * 2.4).clamp(0., 1.)
                    * (0.5 + 0.5 * (angle * 5. - f.t * 1.7 + d * 6.).cos());
                let (ch, c) = if y == top || y == bottom {
                    (
                        if u.abs() < 0.26 {
                            '='
                        } else if (u < 0.) == (y == top) {
                            '/'
                        } else {
                            '\\'
                        },
                        rim,
                    )
                } else if p < 0.35 {
                    if p < 0.185 && a < dx / shift && b < dy / shift {
                        ('●', BRIGHT)
                    } else {
                        (' ', PAPER)
                    }
                } else if p < 0.415 {
                    ('%', ink(BRIGHT, LILAC, surge))
                } else if d < 1. {
                    let tile = if d > 0.86 {
                        ['@', '%', '#'][((angle * 8.).floor() as i32).rem_euclid(3) as usize]
                    } else if streak > 0.3 {
                        '+'
                    } else if streak < -0.3 {
                        ':'
                    } else {
                        '*'
                    };
                    (
                        tile,
                        tint(
                            ink(color, [255, 118, 213, 255], surge),
                            if d > 0.86 { 1. } else { 0.68 + streak * 0.26 },
                        ),
                    )
                } else {
                    (
                        if surge > 0.68 && d < 1.8 {
                            '*'
                        } else if d < 1.2 {
                            '+'
                        } else if (x + y) % 3 == 0 {
                            ':'
                        } else {
                            '.'
                        },
                        tint(MID, 0.62 - u.abs() * 0.28),
                    )
                };
                put(l, x, cy + y, ch, c);
            }
            let a = cy + top;
            if x % 4 == 0 {
                for j in 1..=f.y(0.045).max(1) {
                    put(
                        l,
                        x + (u * j as f32).round() as i32,
                        a - j,
                        if u.abs() < 0.2 {
                            '|'
                        } else if u < 0. {
                            '\\'
                        } else {
                            '/'
                        },
                        tint(color, 0.75),
                    );
                }
            }
            for j in 1..=3 {
                put(
                    l,
                    x,
                    a - 1 - j * f.y(0.059).max(1),
                    if j == 1 { '-' } else { '.' },
                    tint(color, 0.48 / j as f32),
                );
                put(
                    l,
                    x,
                    cy + bottom + j * f.y(0.055).max(1),
                    if j == 1 { '·' } else { '.' },
                    tint(color, 0.38 / j as f32),
                );
            }
        }
        stars(f, l, 0.15);
    }
}
