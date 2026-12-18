use super::{GridLayer, ambient::*};
pub fn draw(f: &Frame, l: &mut GridLayer) {
    let cx = 0.5 + f.gaze.0 * 0.105;
    let cy = 0.47 + f.gaze.1 * 0.1;
    for x in 0..f.w {
        let u = x as f32 / f.w as f32;
        let axis =
            0.52 + 0.19 * (u * 6. + 0.29 + f.t * 0.065).cos() + 0.14 * noise(u * 8. + f.t * 0.09);
        let hue = ink(LILAC, MINT, u);
        for y in 0..f.h {
            let v = y as f32 / f.h as f32;
            let haze = (1. - (v - axis).abs() * 3.3).max(0.);
            if haze == 0. {
                continue;
            }
            let b = haze * noise(u * 11. + v * 9. + f.t * 0.08) * hash(x * 273 + y);
            if b > 0.09 {
                put(
                    l,
                    x,
                    y,
                    if b > 0.45 { ':' } else { '.' },
                    tint(hue, b * 0.66),
                )
            }
        }
    }
    let count = (f.w * f.h) as f32 * (0.033 + 0.044 * f.power);
    for i in 1..count as i32 {
        let p = (hash(i) + f.t * (0.031 + 0.027 * hash(i + 233))).fract();
        let zoom = 0.08 / (1.05 - p);
        let dx = (hash(i + 173) - 0.5) * 3.;
        let dy = (hash(i + 514) - 0.5) * 3.;
        let x = f.x(cx + dx * zoom);
        let y = f.y(cy + dy * zoom);
        let c = ink(MID, if hash(i * 3) < 0.23 { LILAC } else { BRIGHT }, p);
        let b = (p * 1.15).min(1.) * ((1. - p) * 17.).min(1.);
        let ch = if p > 0.87 {
            '✦'
        } else if p > 0.69 {
            '*'
        } else if p > 0.45 {
            '·'
        } else {
            '.'
        };
        if f.power > 0.69 && p > 0.72 {
            let dx = dx.signum() as i32;
            let dy = dy.round() as i32;
            put(
                l,
                x - dx,
                y - dy,
                if dy == 0 {
                    '-'
                } else if dx == dy {
                    '\\'
                } else {
                    '/'
                },
                tint(c, b * 0.47),
            );
        }
        put(l, x, y, ch, tint(c, b))
    }
}
