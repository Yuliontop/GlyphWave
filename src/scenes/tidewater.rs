use super::{GridLayer, ambient::*};
pub fn draw(f: &Frame, l: &mut GridLayer) {
    stars(f, l, 0.56);
    let u = 0.765 + 0.013 * f.gaze.0;
    moon(f, l, u, 0.315, 0.125, false);
    let sea = f.y(0.55);
    for x in 0..f.w {
        let a = x as f32 / f.w as f32;
        let hill = (0.16 - a.min(1. - a) * 0.58).max(0.) * noise(a * 17. + 68.);
        for y in sea - f.y(hill)..sea {
            put(l, x, y, '▒', DIM)
        }
        put(l, x, sea, '─', tint(MID, 0.65));
    }
    for y in sea + 1..f.h {
        let z = (y - sea) as f32 / (f.h - sea) as f32;
        let offset = f.t * (0.57 + z * 0.7) + y as f32 * 4.3;
        for x in 0..f.w {
            let a = x as f32 / f.w as f32;
            let crest = (a * 32. - offset).sin() * 0.18 + noise(a * 38. + offset) * 0.7;
            let glare = (1. - (a - u - 0.014 * offset.cos()).abs() / (0.049 + 0.13 * z)).max(0.);
            let swell = if let Some((mx, my)) = f.cursor {
                let d = (mx - x as f32).hypot(2. * (my - y as f32));
                (1. - d / 18.).max(0.) * (d * 0.6 - f.t * 2.).cos()
            } else {
                0.
            };
            let lift = crest + 0.37 * glare + 0.4 * swell;
            if lift < 0.25 {
                continue;
            }
            let color = ink(ink(DIM, MINT, z * 0.55), BRIGHT, glare);
            let ch = if lift > 0.92 && f.power > 0.72 && hash(x + y * 139) > 0.77 {
                '✦'
            } else if glare > 0.42 && lift > 0.60 {
                '='
            } else if lift > 0.59 {
                '~'
            } else if lift > 0.39 {
                '-'
            } else {
                '.'
            };
            put(l, x, y, ch, tint(color, lift + 0.23))
        }
    }
    let p = (f.t / 19. + 0.42).fract();
    for i in 0..3 {
        let x = f.x(p + 0.035 * i as f32);
        let y = f.y(0.22 + 0.035 * (i as f32 + f.t * 0.6).sin());
        put(l, x, y, 'v', tint(BRIGHT, 0.8));
    }
}
