use super::{GridLayer, ambient::*};
pub fn draw(f: &Frame, l: &mut GridLayer) {
    let street = f.y(0.82);
    let phase = f.t.rem_euclid(17.);
    let storm = if f.soft || f.power < 0.2 {
        0.
    } else {
        (1. - (phase - 9.).abs() / 0.48).max(0.) * 0.25
    };
    for x in 0..f.w {
        for y in 0..street {
            if (x + y) % 3 == 0 {
                let sky = 0.09 + 0.24 * y as f32 / street as f32 + storm;
                put(l, x, y, '.', tint(LILAC, sky));
            }
        }
    }
    for d in 0..2 {
        let mut x = -f.x(0.035);
        let mut i = 23 + d * 60;
        while x < f.w {
            let w = f.x(0.048 + hash(i) * 0.054).max(4);
            let top = street - f.y(0.13 + 0.38 * hash(i + 152) - 0.1 * d as f32);
            let wall = if d == 0 {
                [33, 56, 98, 255]
            } else {
                [22, 35, 62, 255]
            };
            if hash(i * 4) > 0.62 {
                for y in 1..=f.y(0.08) {
                    put(l, x + w / 2, top - y, '│', DIM)
                }
                put(l, x + w / 2, top - f.y(0.08), '·', AMBER)
            }
            for u in 0..w {
                put(l, x + u, top, '─', DIM);
                for y in top + 1..street {
                    let seed = i * 207 + u * 19 + y;
                    let (ch, c) =
                        if u % 2 == 1 && u < w - 1 && (y - top) % 2 == 1 && hash(seed) > 0.35 {
                            let color = if hash(seed * 17) < 0.26 { AMBER } else { MID };
                            let a = noise(seed as f32 + f.t * 0.16);
                            ('▖', ink(wall, color, ((a - 0.32) * 2.).clamp(0., 0.83)))
                        } else {
                            ('░', wall)
                        };
                    put(l, x + u, y, ch, c);
                }
            }
            x += w + 1;
            i += 1;
        }
    }
    for x in 0..f.w {
        put(l, x, street, '─', DIM);
        for y in street + 1..f.h {
            let b = noise(x as f32 * 0.21 + y as f32 * 0.46 + f.t * 0.32);
            if b > 0.43 {
                put(
                    l,
                    x,
                    y,
                    '-',
                    tint(if x % 17 < 4 { AMBER } else { MID }, b * 0.46),
                )
            }
        }
    }
    let drops = f.x((0.46 + f.power * 1.4) * (1. + 0.66 * f.energy));
    for i in 1..drops {
        let z = hash(i + 242);
        let p = (hash(i) + f.t * (0.24 + z * 0.61)).fract();
        let mut x = (hash(i + 77) * 1.16 - 0.15 * p) * f.w as f32;
        let y = p * street as f32;
        if let Some((a, b)) = f.cursor {
            let dx = x - a;
            let r = (dx * dx + 4. * (y - b).powi(2)).sqrt();
            x += dx.signum() * (10. - r).max(0.) * 0.95;
        }
        let c = ink(DIM, BRIGHT, z * 0.66);
        if p > 0.966 {
            put(l, x as i32, street, '.', c);
            put(l, x as i32 + 2, street - 1, '\'', tint(c, 0.6));
        } else {
            put(
                l,
                x as i32,
                y as i32,
                if z > 0.64 {
                    '/'
                } else if z > 0.25 {
                    '|'
                } else {
                    '\''
                },
                c,
            );
            if z > 0.75 {
                put(l, x as i32 + 1, y as i32 - 1, '\'', tint(c, 0.44))
            }
        }
    }
}
