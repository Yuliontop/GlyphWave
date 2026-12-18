use super::{GridLayer, Point, ambient::*};
#[derive(Default)]
pub struct Pond {
    rings: Vec<(Point, f32)>,
}
impl Pond {
    pub fn update(&mut self, f: &Frame, velocity: Point) {
        self.rings.retain(|(_, born)| f.t - born < 2.6);
        if let Some(p) = f.cursor
            && p.1 > f.h as f32 * 0.45
            && velocity.0.hypot(velocity.1) > 1.
            && self.rings.last().is_none_or(|(_, born)| f.t - born > 0.13)
        {
            self.rings.push((p, f.t));
        }
    }
    pub fn draw(&self, f: &Frame, l: &mut GridLayer) {
        stars(f, l, 0.4);
        let shore = f.y(0.46);
        for x in 0..f.w {
            let top = shore - f.y(0.125 * noise(x as f32 * 0.06 + 52.));
            for y in top..shore {
                put(l, x, y, '░', DIM)
            }
            for y in shore..f.h {
                let a = noise(x as f32 * 0.16 + y as f32 * 3.72 + f.t * 0.25);
                if a > 0.57 {
                    put(l, x, y, '-', tint(MID, (a - 0.46) * 0.63))
                }
            }
        }
        for &((x, y), born) in &self.rings {
            let age = f.t - born;
            let r = age * 10.;
            for i in 0..96 {
                let a = i as f32 * std::f32::consts::TAU / 96.;
                let yy = (y + r * 0.46 * a.sin()) as i32;
                if yy >= shore {
                    put(
                        l,
                        (x + r * a.cos()) as i32,
                        yy,
                        '·',
                        tint(MINT, 0.72 - age * 0.27),
                    )
                }
            }
        }
        for i in 0..7 {
            let u = (0.08 + i as f32 * 0.144 + f.t * 0.003).fract();
            let v = 0.5 + 0.29 * hash(i + 155) + 0.024 * (f.t * 0.91 + i as f32).cos();
            let (x, y) = (f.x(u), f.y(v));
            let warm = ink(AMBER, [255, 110, 74, 255], hash(i + 80));
            let glow = 0.88 + 0.11 * (i as f32 + f.t * 1.8).sin();
            let large = v > 0.6 && f.w > 85;
            if large {
                for j in -4..=3 {
                    for k in -7..=7 {
                        let r = (k as f32).hypot(2. * (j + 1) as f32);
                        if r < 7. {
                            put(
                                l,
                                x + k,
                                y + j,
                                '·',
                                tint(warm, (1. - r / 7.) * glow * f.power),
                            )
                        }
                    }
                }
            }
            for j in 1..=f.y(0.15) {
                let x = x + (f.t * 1.5 + j as f32 * 2.).sin().round() as i32;
                let c = tint(warm, (1. - j as f32 / (0.15 * f.h as f32)) * 0.61);
                put(l, x, y + j, '=', c);
                put(l, x - 1, y + j, '-', c);
                put(l, x + 1, y + j, '-', c);
            }
            if large {
                for (j, ch) in "╭─╮".chars().enumerate() {
                    put(l, x + j as i32 - 1, y - 2, ch, warm)
                }
                put(l, x, y - 1, '█', tint(AMBER, glow));
                for k in [-1, 1] {
                    put(l, x + k, y - 1, '│', warm)
                }
            }
            for (j, ch) in "[o]".chars().enumerate() {
                put(l, x + j as i32 - 1, y, ch, tint(warm, glow))
            }
        }
        for i in 1..f.x(0.13 + 0.33 * f.power) {
            let t = f.t * 0.19 + i as f32;
            let u = hash(i + 84);
            let v = 0.28 + 0.45 * hash(i + 65);
            // Curl of a smoothly varying scalar field sampled around the swarm.
            let field = |a: f32, b: f32| noise(a * 5. + t) * noise(b * 6. - t * 0.43);
            let x = f.x(u + 0.25 * (field(u, v + 0.035) - field(u, v - 0.035)));
            let y = f.y(v + 0.33 * (field(u - 0.035, v) - field(u + 0.035, v)));
            let glow = (t * 5.7).sin() * 0.45 + 0.55;
            put(
                l,
                x,
                y,
                if glow > 0.89 { '•' } else { '·' },
                tint(MINT, glow),
            );
        }
    }
}
