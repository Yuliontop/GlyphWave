use super::{GridLayer, ambient::*};
pub fn draw(f: &Frame, l: &mut GridLayer) {
    stars(f, l, 0.71);
    for x in 0..f.w {
        let u = x as f32 / f.w as f32 + f.gaze.0 * 0.046;
        for j in 0..2 {
            let phase = j as f32 * 4.1 + f.t * 0.37;
            let v = 0.29
                + 0.19 * j as f32
                + 0.14 * (u * 6. + phase).sin()
                + 0.12 * (noise(u * 9. - phase) - 0.5)
                + 0.045 * f.gaze.1;
            let end = f.y(v);
            let len = f.y(0.18 + 0.22 * noise(u * 11. + phase)).max(2);
            let b =
                (0.37 + 0.60 * noise(u * 58. + phase)) * (0.71 + 0.29 * (u * 11. - phase).cos());
            let color = if j == 0 {
                ink(LILAC, MID, u)
            } else {
                ink(MINT, LILAC, (u * 4. + phase).sin() * 0.55 + 0.35)
            };
            for k in 0..len {
                let a = k as f32 / len as f32;
                let light = (1. - a) * b * (1.02 + 0.77 * f.power);
                let ch = if light > 0.64 {
                    '║'
                } else if light > 0.32 {
                    '│'
                } else if light > 0.12 {
                    ':'
                } else {
                    '.'
                };
                if light > 0.04 {
                    put(l, x, end - k, ch, tint(color, light))
                }
            }
        }
        let y = f.y(0.82 + 0.075 * (u * 9. + 1.).sin());
        for k in y..f.h {
            let c = if k == y {
                BRIGHT
            } else {
                tint(MID, 0.22 + 0.18 * hash(x + k * 31))
            };
            put(l, x, k, if k == y { '_' } else { '░' }, c);
        }
    }
    for i in 1..f.w / 2 {
        let u = hash(i + 46);
        let x = f.x(u);
        let y = f.y(0.82 + 0.075 * ((u + f.gaze.0 * 0.046) * 9. + 1.).sin());
        let h = f.y(0.054 + 0.19 * hash(i + 37));
        pine(l, x, y, h, ink([24, 48, 74, 255], MID, 0.42 * hash(i + 77)));
    }
}
