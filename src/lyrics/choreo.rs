use super::{
    lrc::{Lyrics, Word},
    moves::{Enter, Exit, Idle, mix},
};
use crate::{
    ascii::figlet::{Banner, menu_font},
    config::Style,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub const LEAD: f64 = 0.08;
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum Weight {
    Whisper,
    Normal,
    Hero,
}

pub struct Art {
    pub wide: Banner,
    pub small: Banner,
}
pub struct Beat {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub weight: Weight,
    pub enter: Enter,
    pub idle: Idle,
    pub exit: Exit,
    pub seed: u64,
    pub art: Option<Arc<Art>>,
    // End character index, start and end in song seconds.
    pub spans: Vec<(usize, f64, f64)>,
}
impl Beat {
    pub fn reveal(&self) -> f64 {
        self.start - LEAD
    }
    pub fn width(&self) -> usize {
        self.spans.last().map_or(0, |s| s.0)
    }
    pub fn current(&self, i: usize, t: f64) -> bool {
        self.spans
            .iter()
            .find(|s| s.0 > i)
            .is_some_and(|s| t >= s.1 && t < s.2)
    }
}
pub struct Phrase {
    pub beats: Vec<Beat>,
    pub start: f64,
    pub fade: f64,
    pub until: f64,
    pub hero: Option<usize>,
    pub seed: u64,
}
pub struct Score {
    pub phrases: Vec<Phrase>,
    pub style: Style,
    // Original line and word indices. Splitting long lines into beats must
    // never change which word the carousel accents.
    pub emphasis: Vec<Option<usize>>,
}
impl Score {
    pub fn visible(&self, t: f64) -> std::ops::Range<usize> {
        let stop = self.phrases.partition_point(|l| l.start - LEAD <= t);
        let mut start = stop.saturating_sub(2);
        while start < stop && self.phrases[start].until <= t {
            start += 1;
        }
        start..stop
    }
    pub fn hero_age(&self, t: f64) -> Option<f64> {
        self.visible(t).rev().find_map(|i| {
            let line = &self.phrases[i];
            let age = t - line.beats[line.hero?].start;
            (age >= 0.).then_some(age)
        })
    }
}
pub struct Program {
    scores: Vec<Score>,
    onsets: Vec<f64>,
}
impl Program {
    pub fn score(&self, style: Style) -> &Score {
        &self.scores[(style as usize).min(self.scores.len() - 1)]
    }
    pub fn intensity(&self, t: f64, style: Style) -> f32 {
        let count = self.onsets.partition_point(|&x| x <= t)
            - self.onsets.partition_point(|&x| x <= t - 4.);
        let boost = self
            .score(style)
            .hero_age(t)
            .map_or(0., |s| (1. - s as f32 * 1.7).max(0.) * 0.45);
        (count as f32 / 16. + boost).min(1.)
    }
}

fn key(text: &str) -> String {
    text.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}
const STOP: &str = "a an the to of and in i you my your it is are on for with this that as at be we he she or me by so was";
fn score(
    w: &Word,
    impact: &HashSet<String>,
    counts: &HashMap<String, usize>,
    held: bool,
    article: bool,
) -> i32 {
    let k = key(&w.text);
    let loud = w.text.ends_with('!')
        || (w.text.chars().any(char::is_uppercase) && !w.text.chars().any(char::is_lowercase));
    let strong = impact.contains(&k);
    // An article marks the stressed noun when word timing is estimated.
    let accent = !w.timed && article && strong;
    3 * i32::from(strong)
        + 2 * i32::from(loud)
        + i32::from(k.chars().count() > 5)
        + 2 * i32::from(held)
        + i32::from(counts.get(&k).copied().unwrap_or_default() > 1)
        - 3 * i32::from(STOP.split_whitespace().any(|a| a == k))
        + i32::from(accent)
}

fn split<'a>(
    mut words: &'a [Word],
    mut hero: Option<usize>,
    first: f64,
    end: f64,
    chorus: bool,
    lines: &mut Vec<Part<'a>>,
) {
    let mut start = first;
    while words.len() > 8 {
        let mid = (words.len() / 2).min(8);
        let cut = (2..=8)
            .filter(|&i| words[i - 1].text.ends_with([',', ';', '!', '?']))
            .min_by_key(|i| i.abs_diff(mid))
            .unwrap_or(mid);
        let boundary = words[cut].start;
        lines.push(Part {
            words: &words[..cut],
            start,
            end: boundary,
            hero: hero.filter(|&h| h < cut),
            chorus,
        });
        words = &words[cut..];
        start = boundary;
        hero = hero.and_then(|h| h.checked_sub(cut));
    }
    lines.push(Part {
        words,
        start,
        end,
        hero,
        chorus,
    });
}
struct Part<'a> {
    words: &'a [Word],
    start: f64,
    end: f64,
    hero: Option<usize>,
    chorus: bool,
}
fn chunk(words: &[Word], hero: Option<usize>) -> Vec<std::ops::Range<usize>> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let start = i;
        i += 1;
        while i < words.len()
            && i - start < 3
            && Some(start) != hero
            && Some(i) != hero
            && !words[i - 1].text.ends_with([',', ';'])
            && words[i].start - words[i - 1].end <= 0.35
        {
            i += 1;
        }
        groups.push(start..i);
    }
    groups
}

pub fn prepare(l: &Lyrics, track: &str, impact: &HashSet<String>) -> Program {
    let seed = track.bytes().fold(0xcbf29ce484222325u64, |s, b| {
        (s ^ b as u64).wrapping_mul(0x100000001b3)
    });
    let mut counts = HashMap::new();
    let mut repeats = HashMap::new();
    let mut onsets = Vec::new();
    let signatures: Vec<_> = l
        .lines
        .iter()
        .map(|line| {
            let mut signature = String::new();
            for w in &line.words {
                let k = key(&w.text);
                signature.push_str(&k);
                signature.push(' ');
                *counts.entry(k).or_insert(0) += 1;
                onsets.push(w.start);
            }
            *repeats.entry(signature.clone()).or_insert(0usize) += 1;
            signature
        })
        .collect();
    let font = menu_font().ok();
    let mut art = HashMap::new();
    let mut scores = Vec::new();
    for style in Style::ALL {
        let mut parts = Vec::new();
        let mut emphasis = vec![None; l.lines.len()];
        let (threshold, cooldown) = if style == Style::Wild {
            (3, 2.)
        } else {
            (4, 4.)
        };
        let mut prev_hero = f64::NEG_INFINITY;
        for (i, line) in l.lines.iter().enumerate() {
            let chorus = repeats[&signatures[i]] > 1;
            let words = &line.words;
            if words.is_empty() {
                continue;
            }
            let hero = if !l.synced || style == Style::Calm && !chorus {
                None
            } else {
                words
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.start - prev_hero >= cooldown)
                    .filter_map(|(j, w)| {
                        let held = if w.timed {
                            w.end - w.start > 0.6
                        } else {
                            j + 1 == words.len()
                                && (l.lines.get(i + 1).is_some_and(|n| n.start - line.end > 1.0)
                                    || w.end - w.start > 2.)
                        };
                        let article =
                            j > 0 && matches!(key(&words[j - 1].text).as_str(), "a" | "an" | "the");
                        let value = score(w, impact, &counts, held, article);
                        (value >= threshold).then_some((value, article, j))
                    })
                    .max()
                    .map(|(_, _, j)| j)
            };
            if let Some(h) = hero {
                prev_hero = words[h].start;
                if style != Style::Calm {
                    emphasis[i] = Some(h);
                }
            }
            split(words, hero, line.start, line.end, chorus, &mut parts);
        }
        let mut previous = None;
        let mut phrases = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let mut beats = Vec::new();
            let mut hero = None;
            let seed = mix(seed.wrapping_add(i as u64));
            for group in chunk(part.words, part.hero) {
                let is_hero = part.hero == Some(group.start);
                let words = &part.words[group];
                let mut text = String::new();
                let mut spans = Vec::new();
                for w in words {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&w.text);
                    spans.push((text.chars().count(), w.start, w.end));
                }
                let n = mix(seed ^ (beats.len() as u64 + 1));
                let weight = if is_hero {
                    hero = Some(beats.len());
                    text.make_ascii_uppercase();
                    Weight::Hero
                } else if !part.chorus
                    && words.iter().all(|w| {
                        let k = key(&w.text);
                        STOP.split_whitespace().any(|s| s == k)
                    })
                {
                    Weight::Whisper
                } else {
                    Weight::Normal
                };
                let mut enter = Enter::choose(style, n, previous);
                if is_hero {
                    enter = if style == Style::Calm
                        || !text.is_ascii()
                        || previous == Some(Enter::Slam)
                    {
                        Enter::Ink
                    } else {
                        Enter::Slam
                    };
                }
                if style == Style::Cinematic
                    && hero.is_none()
                    && part.hero.is_some()
                    && beats.is_empty()
                    && previous != Some(Enter::Typewriter)
                {
                    enter = Enter::Typewriter;
                }
                if style == Style::Cinematic && previous == Some(Enter::Slam) && !is_hero {
                    enter = Enter::Wave;
                }
                if previous == Some(enter) && enter == Enter::Ink {
                    enter = Enter::Wave;
                }
                if !l.synced {
                    enter = Enter::Ink;
                }
                previous = Some(enter);
                let exit = if !l.synced || (style != Style::Wild && n & 1 == 0) {
                    Exit::Drift
                } else {
                    Exit::Dissolve
                };
                let idle = Idle::choose(style, n);
                let banner = if is_hero && text.is_ascii() {
                    let label = text.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                    if !label.is_empty()
                        && label.len() <= 32
                        && label.chars().all(|c| c.is_ascii_alphanumeric())
                    {
                        art.entry(label.to_owned())
                            .or_insert_with(|| {
                                let f = font.as_ref()?;
                                Some(Arc::new(Art {
                                    wide: Banner::new(f, label, true).ok()?,
                                    small: Banner::new(f, label, false).ok()?,
                                }))
                            })
                            .clone()
                    } else {
                        None
                    }
                } else {
                    None
                };
                beats.push(Beat {
                    text,
                    start: words[0].start,
                    end: part.end,
                    weight,
                    enter,
                    idle,
                    exit,
                    seed: n,
                    art: banner,
                    spans,
                });
            }
            let last = beats.last().unwrap();
            let next = parts.get(i + 1).map_or(part.end, |p| p.start);
            let hold = (part.end.min(next) + 0.30).max(last.start + 1.2);
            let until =
                (hold + 0.72).min(parts.get(i + 2).map_or(f64::INFINITY, |p| p.start - LEAD));
            // On rapid lines reserve a short crossfade before the two-line
            // limit retires this one. Never fade before its last word arrives.
            let last_word = last.spans.last().unwrap().1;
            let fade = hold.min(until - 0.36).max(last_word);
            phrases.push(Phrase {
                beats,
                start: part.start,
                fade,
                until,
                hero,
                seed,
            });
        }
        scores.push(Score {
            phrases,
            style,
            emphasis,
        });
        if !l.synced {
            break;
        }
    }
    Program { scores, onsets }
}
pub fn title(title: &str, artist: &str) -> Program {
    let clean = |s: &str| {
        s.replace(['\n', '\r', '\t'], " ")
            .chars()
            .take(44)
            .collect::<String>()
    };
    let text = clean(title);
    let artist = clean(artist);
    let mut scores = Vec::new();
    let art = menu_font().ok().and_then(|f| {
        let t = text.to_ascii_uppercase();
        if t.len() > 23 || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
            return None;
        }
        Some(Arc::new(Art {
            wide: Banner::new(&f, &t, true).ok()?,
            small: Banner::new(&f, &t, false).ok()?,
        }))
    });
    for style in Style::ALL {
        let mut beats = vec![Beat {
            start: 0.08,
            end: 3.,
            spans: vec![(text.chars().count(), 0., 3.)],
            text: text.clone(),
            weight: Weight::Hero,
            enter: Enter::Ink,
            idle: Idle::Still,
            exit: Exit::Dissolve,
            seed: 0,
            art: art.clone(),
        }];
        if !artist.is_empty() {
            beats.push(Beat {
                start: 0.36,
                end: 3.,
                spans: vec![(artist.chars().count(), 0.36, 3.)],
                text: artist.clone(),
                weight: Weight::Normal,
                enter: Enter::Ink,
                idle: Idle::Still,
                exit: Exit::Dissolve,
                seed: 1,
                art: None,
            });
        }
        scores.push(Score {
            style,
            emphasis: Vec::new(),
            phrases: vec![Phrase {
                beats,
                start: 0.,
                fade: 3.,
                until: 3.9,
                hero: Some(0),
                seed: 0,
            }],
        });
    }
    Program {
        scores,
        onsets: vec![],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Settings,
        lyrics::lrc::{Source, parse},
    };

    fn plan(text: &str) -> Program {
        let lyrics = parse(text, 180., Source::Embedded).unwrap();
        prepare(
            &lyrics,
            "test",
            &Settings::default().impact_words.into_iter().collect(),
        )
    }

    #[test]
    fn beat_is_the_hero_with_or_without_word_stamps() {
        for line in [
            "[00:00.70]Feel the beat through your body",
            include_str!("../../assets/night-signal.lrc")
                .lines()
                .next()
                .unwrap(),
        ] {
            let program = plan(line);
            assert_eq!(program.score(Style::Cinematic).emphasis, [Some(2)]);
            assert_eq!(program.score(Style::Calm).emphasis, [None]);
            let line = &program.score(Style::Cinematic).phrases[0];
            assert_eq!(line.hero, Some(1));
            assert_eq!(
                line.beats
                    .iter()
                    .map(|b| b.text.as_str())
                    .collect::<Vec<_>>(),
                ["Feel the", "BEAT", "through your body"]
            );
            assert_eq!(line.beats[1].weight, Weight::Hero);
            assert!(line.beats[1].art.is_some());
            assert_eq!(
                line.beats.iter().map(|b| b.enter).collect::<Vec<_>>(),
                [Enter::Typewriter, Enter::Slam, Enter::Wave]
            );
            for b in &line.beats {
                assert!((b.start - b.reveal() - 0.08).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn carousel_keeps_original_word_index_after_split() {
        let p = plan("[00:01]we go past the cars, over the bridge into the LIGHT!");
        let s = p.score(Style::Cinematic);
        assert_eq!(s.phrases.len(), 2);
        assert_eq!(s.emphasis, [Some(10)]);
    }

    #[test]
    fn chorus_restriction_and_cooldowns() {
        let program = plan("[00:00]BEAT!\n[00:02]BOOM!\n[00:04]BEAT!\n[00:09]FIRE!");
        for (style, expected) in [
            (Style::Calm, vec![0, 2]),
            (Style::Cinematic, vec![0, 2, 3]),
            (Style::Wild, vec![0, 1, 2, 3]),
        ] {
            let heroes: Vec<_> = program
                .score(style)
                .phrases
                .iter()
                .enumerate()
                .filter_map(|(i, p)| p.hero.map(|_| i))
                .collect();
            assert_eq!(heroes, expected);
        }
        let program = plan("[00:00]run to me\n[00:01]");
        assert_eq!(program.score(Style::Cinematic).phrases[0].hero, None);
        assert_eq!(program.score(Style::Wild).phrases[0].hero, Some(0));
    }

    #[test]
    fn pauses_commas_and_long_lines() {
        let l = parse(
            "[00:01]one, two <00:02><00:03>three four five six seven eight nine",
            10.,
            Source::Embedded,
        )
        .unwrap();
        let words = &l.lines[0].words;
        assert_eq!(chunk(words, None), [0..1, 1..2, 2..5, 5..8, 8..9]);
        let p = prepare(&l, "long", &HashSet::new());
        let lines = &p.score(Style::Cinematic).phrases;
        assert_eq!(lines.len(), 2);
        assert!(lines[1].start > lines[0].start);
    }

    #[test]
    fn fast_lines_have_time_to_fade_before_the_next_pair() {
        let p = plan("[00:01]turn around\n[00:01.70]turn around\n[00:02.2]turn around");
        let first = &p.score(Style::Cinematic).phrases[0];
        assert!(first.until - first.fade >= 0.25);
        assert!(first.until <= 2.2);
    }

    #[test]
    fn song_seed_reproduces_moves_and_highlight() {
        let text = include_str!("../../assets/night-signal.lrc");
        let a = plan(text);
        let b = plan(text);
        let moves = |p: &Program, style| {
            p.score(style)
                .phrases
                .iter()
                .flat_map(|l| &l.beats)
                .map(|b| (b.seed, b.enter, b.idle, b.exit))
                .collect::<Vec<_>>()
        };
        for style in Style::ALL {
            let first = moves(&a, style);
            assert_eq!(first, moves(&b, style));
            assert!(first.windows(2).all(|pair| pair[0].1 != pair[1].1));
        }
        let beat = &a.score(Style::Cinematic).phrases[0].beats[0];
        assert!(beat.current(0, 1.) && !beat.current(5, 1.));
        let boundary = beat.spans[1].1;
        assert!((boundary - 1.14).abs() < 1e-9);
        assert!(!beat.current(0, boundary) && beat.current(5, boundary));
        assert!(a.intensity(1.5, Style::Cinematic) > a.intensity(1.4, Style::Cinematic));
    }
}
