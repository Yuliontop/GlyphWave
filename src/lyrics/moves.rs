use crate::{config::Style, render::grid::Color};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enter {
    Assemble,
    Rain,
    Bloom,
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
    Shatter,
    Sink,
    Wipe,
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
            Style::Calm | Style::Cinematic => &[Self::Ink, Self::Wave, Self::Typewriter][..],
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
            Style::Cinematic => &[Self::Still, Self::Float, Self::Breathe][..],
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
    pub fn flash(self, age: f64) -> f32 {
        if self.reduce_motion || self.style == Style::Calm || !(0.0..0.04).contains(&age) {
            return 1.;
        }
        let strength = if self.reduce_flashing { 0.18 } else { 0.75 };
        1. + strength * (1. - age as f32 / 0.04)
    }
}
pub fn ease(p: f32) -> f32 {
    let p = p.clamp(0., 1.);
    p * p * (3. - 2. * p)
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
    pub x: f32,
    pub glyph: char,
    pub y: f32,
    pub lift: f32,
    pub power: f32,
}

#[derive(Clone, Copy)]
pub struct Motion {
    pub enter: Enter,
    pub idle: Idle,
    pub exit: Exit,
    pub age: f64,
    pub duration: f32,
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
        let n = mix(self.seed ^ i as u64);
        let phase = self.age as f32;
        let pos = i as f32 / self.width.max(1) as f32;
        let enter = self.options.entrance(self.enter);
        let wild = self.options.style == Style::Wild && !self.options.reduce_motion;
        // Layout still anticipates the next cue. Only large accents have a
        // visible lead-in. Supporting words follow their own vocal onsets.
        let p = if enter == Enter::Slam {
            (phase + super::choreo::LEAD as f32)
                / if wild {
                    super::choreo::LEAD as f32
                } else {
                    0.16
                }
        } else {
            phase / self.duration
        };
        if p <= 0. {
            return None;
        }
        let stagger = match enter {
            Enter::Typewriter => 0.48,
            Enter::Ink => 0.26,
            Enter::Wave => 0.34,
            Enter::Decode => 0.22,
            Enter::Assemble | Enter::Rain => 0.23,
            Enter::Bloom => 0.,
            Enter::Slam => 0.,
        };
        let arrival = if enter == Enter::Bloom {
            ease((p - (pos - 0.5).abs() * 1.3) / 0.35)
        } else {
            ease((p - pos * stagger) / (1. - stagger))
        };
        let mut item = Letter {
            glyph,
            x: 0.,
            y: 0.,
            lift: 0.,
            power: arrival,
        };
        if p < 1. && wild {
            if enter == Enter::Decode && arrival < 0.62 {
                let noise = b"#$01+*%&?";
                item.glyph = noise[mix(n ^ ((p * 4.) as u64)) as usize % noise.len()] as char;
            } else if enter == Enter::Typewriter && arrival < 0.28 {
                item.glyph = '▌';
            }
        }
        if !self.options.reduce_motion {
            let angle = phase * 2.2 + (self.seed % 31) as f32;
            let mut lift = 0.08;
            if enter == Enter::Wave {
                lift += 0.064 * (pos * 3. + phase * 2.).sin();
            }
            match self.idle {
                Idle::Still => {}
                Idle::Breathe => item.power *= 0.97 + 0.03 * angle.cos(),
                Idle::Float => lift += 0.045 * angle.sin(),
                Idle::Shimmer => {
                    if i == mix(self.seed ^ (phase.max(0.) as u64)) as usize % self.width.max(1) {
                        item.power *=
                            1. + 0.09 * (phase.fract() * std::f32::consts::PI).sin().powi(2);
                    }
                }
                Idle::Jitter => lift += 0.08 * (phase * 21. + pos * 3.).sin(),
            }
            item.lift = lift * arrival;
            let distance = (1. - arrival).powi(2);
            if enter == Enter::Assemble {
                let angle = (n % 6283) as f32 * 0.001;
                item.x = angle.cos() * distance;
                item.y += angle.sin() * distance;
            } else if enter == Enter::Rain {
                item.y += -distance + 0.04 * (arrival * std::f32::consts::PI).sin();
            }
        }
        let f = self.fade;
        if f > 0. {
            let noise = (n % 1024) as f32 / 1024.;
            if !self.options.reduce_motion {
                match self.exit {
                    Exit::Dissolve => {
                        if wild && f > 0.42 + noise * 0.45 {
                            item.glyph = '·';
                        }
                        item.power *= 1. - ease((f - noise * 0.24) / 0.76);
                    }
                    Exit::Shatter => {
                        let direction = noise * std::f32::consts::TAU;
                        item.x = direction.cos() * f * f * 0.32;
                        item.y += direction.sin() * f * f * 0.42;
                        item.power *= 1. - ease(f);
                    }
                    Exit::Wipe => item.power *= 1. - ease((f - pos * 0.75) * 4.),
                    Exit::Sink => {
                        item.y += ease(f) * (0.18 + 0.19 * noise);
                        item.power *= 1. - ease(f);
                    }
                    Exit::Drift => {
                        item.y -= ease(f) * (0.12 + noise * 0.15);
                        item.power *= 1. - ease(f);
                    }
                }
            } else {
                item.power *= 1. - ease(f);
            }
        }
        (item.power > 0.008).then_some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flash_and_slam_limits() {
        let mut o = Options {
            style: Style::Cinematic,
            reduce_motion: false,
            reduce_flashing: true,
        };
        assert_eq!(slam_scale(-0.08), 1.3);
        assert_eq!(slam_scale(0.), 1.);
        assert!(o.flash(0.) <= 1.30 && o.flash(0.05) == 1.);
        o.reduce_motion = true;
        assert_eq!(o.flash(0.), 1.);
        assert_eq!(o.entrance(Enter::Slam), Enter::Ink);
    }
}
