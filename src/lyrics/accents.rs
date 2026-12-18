//! Per-word treatments for the carousel. All phases use the playback clock,
//! so a paused frame or a seek back to the same cue gives the same result.
use super::moves::{Options, blend, ease};
use crate::{config::Style, render::grid::Color};

// Only repeated fragments followed by the same sound qualify. A single
// ordinary compound or a run of unrelated initials should stay readable.
pub fn stutter_count(text: &str) -> u8 {
    let dash = ['-', '‐', '‑', '–', '—'];
    if !text.contains(dash) {
        return 0;
    }
    let clean = text
        .trim_matches(|c: char| !c.is_alphabetic())
        .to_lowercase();
    let mut parts = clean.split(dash).peekable();
    let Some(head) = parts.next() else {
        return 0;
    };
    let length = head.chars().count();
    if !(1..=3).contains(&length) || !head.chars().all(char::is_alphabetic) {
        return 0;
    }
    let mut count = 1u8;
    while let Some(next) = parts.next() {
        if next == head {
            count = count.saturating_add(1);
        } else if parts.peek().is_none()
            && next.starts_with(head)
            && next.chars().all(char::is_alphabetic)
        {
            return if count >= 2 || length == 1 {
                count.saturating_add(1)
            } else {
                0
            };
        } else {
            return 0;
        }
    }
    if count >= 3 || count == 2 && length == 1 {
        count
    } else {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accent {
    Plain,
    Stutter(f32),
    Emphasis { reveal: f32, swell: f32, wild: bool },
}

impl Accent {
    pub fn at(
        opts: Options,
        hero: bool,
        repeats: u8,
        timed: bool,
        age: f64,
        duration: f64,
    ) -> Self {
        if opts.style == Style::Calm || opts.reduce_motion || duration <= 0. {
            return Self::Plain;
        }
        let wild = opts.style == Style::Wild;
        let age = age as f32;
        let duration = duration as f32;
        if wild && repeats >= 2 {
            let span = duration.min(0.86);
            if !(0.0..span).contains(&age) {
                return Self::Plain;
            }
            let p = age / span;
            // The default uses one soft separation of the color channels.
            // With reduced flashing off, pulse with the written repetitions.
            let amount = if opts.reduce_flashing {
                0.78 * ease(p / 0.22) * ease((1. - p) / 0.54)
            } else {
                let cycles = (repeats as f32).min(4.).min((span / 0.17).floor().max(1.));
                (std::f32::consts::PI * p * cycles).sin().abs()
            };
            return Self::Stutter(amount);
        }
        if !hero || age > duration + 0.20 {
            return Self::Plain;
        }
        let type_on = timed && duration >= 0.34;
        if age < 0. && !type_on {
            return Self::Plain;
        }
        // Finish typing in the first part of a held word. Short syllables
        // and line-only sheets stay intact and use just the size accent.
        let reveal = if type_on {
            age / (duration * 0.40).min(0.46)
        } else {
            1.
        };
        let attack = (duration * 0.50).clamp(0.08, 0.35);
        let rise = ease(age / attack);
        let release = ease((duration + 0.2 - age) / 0.38);
        let sustain = 1. - 0.34 * ease((age - attack) / 0.45);
        Self::Emphasis {
            reveal,
            swell: rise * release * sustain,
            wild,
        }
    }

    // The opaque carousel's spare byte packs magnification (128..255)
    // or a local chromatic split (0..127). 255 leaves the glyph untouched.
    pub fn letter(self, i: usize, len: usize, ink: Color, focus: f32) -> Option<(Color, u8)> {
        match self {
            Self::Plain => Some((ink, 255)),
            Self::Stutter(amount) => {
                let amount = amount * focus;
                let color = blend(ink, [255, 213, 248, 255], amount * 0.6);
                Some((color, 127 - (127. * amount).round() as u8))
            }
            Self::Emphasis {
                reveal,
                swell,
                wild,
            } => {
                let pos = i as f32 / (len.saturating_sub(1).max(1) as f32);
                let arrival = ease((reveal - 0.72 * pos) / 0.28);
                if arrival <= 0.001 {
                    return None;
                }
                let (left, right) = if wild {
                    ([255, 129, 227, 255], [255, 205, 138, 255])
                } else {
                    ([103, 255, 211, 255], [148, 201, 255, 255])
                };
                let weight = focus * swell * arrival;
                let color = blend(ink, blend(left, right, pos), weight);
                let scale = if wild { 1. } else { 0.87 };
                Some((
                    blend([7, 12, 25, 255], color, arrival),
                    255 - (127. * weight * scale).round() as u8,
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_written_stutters_without_glitching_compounds() {
        for s in [
            "I-i-i-",
            "Y-y-you",
            "“Y‑Y‑you!”",
            "ba-ba-baby",
            "w-why",
            "I-I-I",
        ] {
            assert!(stutter_count(s) >= 2, "{s}");
        }
        for s in [
            "I",
            "well-known",
            "one-way",
            "bye-bye",
            "re-record",
            "co-op",
            "A-B-C",
            "y-y-no",
            "---",
            "I--I",
        ] {
            assert_eq!(stutter_count(s), 0, "{s}");
        }
    }
    #[test]
    fn effects_are_local_and_time_bounded() {
        let mut opts = Options {
            style: Style::Wild,
            reduce_motion: false,
            reduce_flashing: true,
        };
        let sample = |opts, age| Accent::at(opts, false, 3, true, age, 1.);
        assert_eq!(sample(opts, -0.001), Accent::Plain);
        assert_eq!(sample(opts, 0.9), Accent::Plain);
        assert!(matches!(sample(opts,0.3),Accent::Stutter(a) if a>0. && a<0.8));
        opts.reduce_motion = true;
        assert_eq!(sample(opts, 0.3), Accent::Plain);
        opts.reduce_motion = false;
        for style in [Style::Calm, Style::Cinematic] {
            opts.style = style;
            assert_eq!(sample(opts, 0.3), Accent::Plain);
        }
    }
}
