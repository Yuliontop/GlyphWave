use crate::{config::Style, render::grid::Color};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enter {
    Typewriter,
    Decode,
    Slam,
    Ink,
    Wave,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    Still,
    Breathe,
    Float,
    Shimmer,
    Jitter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Dissolve,
    Drift,
}

// Stateless SplitMix64 finalizer. Scrubbing to a time reproduces its particles.
pub fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
impl Enter {
    pub fn choose(style: Style, seed: u64, previous: Option<Self>) -> Self {
        let choices = match style {
            Style::Calm => &[Self::Ink, Self::Wave, Self::Typewriter][..],
            _ => &[Self::Typewriter, Self::Ink, Self::Wave, Self::Decode][..],
        };
        let i = seed as usize % choices.len();
        choices[(i + usize::from(Some(choices[i]) == previous)) % choices.len()]
    }
}
impl Idle {
    pub fn choose(style: Style, seed: u64) -> Self {
        let options = match style {
            Style::Calm => &[Self::Breathe, Self::Still][..],
            Style::Cinematic => &[Self::Still, Self::Float, Self::Breathe, Self::Shimmer][..],
            Style::Wild => &[Self::Jitter, Self::Breathe, Self::Shimmer][..],
        };
        options[(seed >> 12) as usize % options.len()]
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub style: Style,
    pub reduce_motion: bool,
    pub reduce_flashing: bool,
}
impl Options {
    pub fn entrance(self, kind: Enter) -> Enter {
        if self.reduce_motion { Enter::Ink } else { kind }
    }
    pub fn shake(self, age: f64) -> i32 {
        if self.style == Style::Calm || self.reduce_motion || !(0.0..0.2).contains(&age) {
            return 0;
        }
        let amp = if self.style == Style::Wild { 3. } else { 2. };
        (amp * (age * 91.).sin() * (1. - age / 0.2)).round() as i32
    }
    pub fn flash(self, age: f64) -> f32 {
        if self.reduce_motion || self.style == Style::Calm || !(0.0..0.04).contains(&age) {
            return 1.;
        }
        let strength = if self.reduce_flashing { 0.18 } else { 0.75 };
        1. + strength * (1. - age as f32 / 0.04)
    }
}
pub fn blend(a: Color, b: Color, u: f32) -> Color {
    let f = u.clamp(0., 1.);
    let mut result = a;
    for i in 0..3 {
        result[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * f).round() as u8;
    }
    result
}
pub fn light(mut c: Color, amount: f32) -> Color {
    for v in &mut c[..3] {
        *v = (*v as f32 * amount) as u8;
    }
    c
}
pub fn slam_scale(age: f64) -> f64 {
    1. + 0.30 * (-age / super::choreo::LEAD).clamp(0., 1.).powi(2)
}
#[derive(Debug, PartialEq)]
pub struct Letter {
    pub glyph: char,
    pub y: f32,
    pub power: f32,
}

pub struct Motion {
    pub enter: Enter,
    pub idle: Idle,
    pub exit: Exit,
    pub age: f64,
    pub fade: f32,
    pub seed: u64,
    pub width: usize,
    pub options: Options,
}
impl Motion {
    pub fn letter(&self, i: usize, glyph: char) -> Option<Letter> {
        if glyph == ' ' || self.fade >= 1. || self.age < -super::choreo::LEAD {
            return None;
        }
        let mut item = Letter {
            glyph,
            y: 0.,
            power: 1.,
        };
        let n = mix(self.seed ^ i as u64);
        let phase = self.age as f32;
        let pos = i as f32 / self.width.max(1) as f32;
        let p = (1. + phase / super::choreo::LEAD as f32).clamp(0., 1.);
        let enter = self.options.entrance(self.enter);
        if p < 1. {
            match enter {
                Enter::Typewriter => {
                    let cursor = (p * self.width as f32) as usize;
                    if i > cursor {
                        return None;
                    }
                    if i == cursor {
                        item.glyph = '▌';
                    }
                }
                Enter::Decode => {
                    let noise = b"#$01+*%&?";
                    if pos > p * 0.85 {
                        item.glyph =
                            noise[mix(n ^ ((p * 5.) as u64)) as usize % noise.len()] as char;
                    }
                    item.power = 0.5 + 0.5 * p;
                }
                Enter::Ink => item.power = (p * 1.75 - pos * 0.75).clamp(0., 1.),
                Enter::Wave => {
                    item.y = (1. - p) * (2. + (pos * 6.).sin());
                    item.power = p;
                }
                Enter::Slam => item.power = p,
            }
        }
        if !self.options.reduce_motion {
            if enter == Enter::Wave {
                item.y += 0.27 * (pos * 5. + phase * 2.).sin();
            }
            let angle = phase * 2.2 + (self.seed % 31) as f32;
            match self.idle {
                Idle::Still => {}
                Idle::Breathe => item.power *= 0.94 + 0.06 * angle.cos(),
                Idle::Float => item.y += 0.3 * angle.sin(),
                Idle::Shimmer => {
                    if i == mix(self.seed ^ (phase.max(0.) as u64)) as usize % self.width.max(1)
                        && phase.fract() < 0.12
                    {
                        item.power *= 1.12;
                    }
                }
                Idle::Jitter => item.y += 0.105 * (phase * 21. + pos * 3.).sin(),
            }
        }
        let f = self.fade;
        if f > 0. {
            let noise = (n % 1024) as f32 / 1024.;
            let exit = if self.options.reduce_motion {
                Exit::Dissolve
            } else {
                self.exit
            };
            match exit {
                Exit::Dissolve => {
                    if f > noise + 0.18 {
                        return None;
                    }
                    if f > noise * 0.8 {
                        item.glyph = if f < 0.4 {
                            '+'
                        } else if f < 0.7 {
                            '·'
                        } else {
                            '.'
                        };
                    }
                }
                Exit::Drift => item.y -= f * f * (1. + noise * 2.),
            }
            item.power *= (1. - f).powi(2);
        }
        (item.power > 0.03).then_some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flash_shake_and_slam_limits() {
        let mut o = Options {
            style: Style::Cinematic,
            reduce_motion: false,
            reduce_flashing: true,
        };
        assert_eq!(slam_scale(-0.08), 1.3);
        assert_eq!(slam_scale(0.), 1.);
        assert!(o.flash(0.) <= 1.30 && o.flash(0.05) == 1.);
        assert_eq!(o.shake(0.21), 0);
        o.reduce_motion = true;
        assert_eq!(o.flash(0.), 1.);
        assert_eq!(o.shake(0.012), 0);
        assert_eq!(o.entrance(Enter::Slam), Enter::Ink);
    }
}
