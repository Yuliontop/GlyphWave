use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Embedded,
    Lrclib,
    Netease,
}
#[derive(Debug)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub synced: bool,
    pub source: Source,
    pub language: Option<String>,
}
#[derive(Debug)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub words: Vec<Word>,
    pub translation: Option<String>,
}
#[derive(Debug)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub timed: bool,
}

impl Lyrics {
    pub fn add_translations(&mut self, text: &str, duration: f64) {
        let Some(sheet) = parse(text, duration, Source::Netease) else {
            return;
        };
        for translated in sheet.lines {
            let i = self.lines.partition_point(|l| l.start < translated.start);
            let best = [i.checked_sub(1), Some(i)]
                .into_iter()
                .flatten()
                .filter(|&j| j < self.lines.len())
                .min_by(|&a, &b| {
                    (self.lines[a].start - translated.start)
                        .abs()
                        .total_cmp(&(self.lines[b].start - translated.start).abs())
                });
            if let Some(j) = best
                && (self.lines[j].start - translated.start).abs() <= 0.30
            {
                self.lines[j].translation = Some(
                    translated
                        .words
                        .into_iter()
                        .map(|w| w.text)
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        }
    }
    pub fn at(&self, t: f64) -> Option<&Line> {
        let i = self.lines.partition_point(|l| l.start <= t);
        self.lines.get(i.checked_sub(1)?).filter(|l| t < l.end)
    }
}

fn timestamp(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let (sec, frac) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    if sec.len() > 2 || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seconds = sec.parse::<u8>().ok()?;
    if seconds >= 60 {
        return None;
    }
    Some(
        f64::from(m.parse::<u16>().ok()?) * 60.
            + f64::from(seconds)
            + f64::from(frac.parse::<u16>().unwrap_or(0)) / 10_f64.powi(frac.len() as i32),
    )
}

fn weight(word: &str) -> f64 {
    let mut vowel = false;
    let mut groups = 0;
    for c in word.chars() {
        let next = "aeiouy".contains(c.to_ascii_lowercase());
        if next && !vowel {
            groups += 1;
        }
        vowel = next;
    }
    let count = if groups == 0 {
        word.graphemes(true)
            .filter(|s| {
                s.chars()
                    .any(|c| matches!(c,'\u{3040}'..='\u{9fff}'|'\u{ac00}'..='\u{d7af}'))
            })
            .count()
    } else {
        groups
    };
    count.max(1) as f64 + 0.5
}

fn distribute(out: &mut Vec<Word>, text: &str, start: f64, end: f64, stamped: bool) {
    if end <= start {
        return;
    }
    let total: f64 = text.split_whitespace().map(weight).sum();
    let mut words = text.split_whitespace().peekable();
    let mut at = start;
    let mut first = true;
    while let Some(text) = words.next() {
        let until = if words.peek().is_none() {
            end
        } else {
            // Avoid rushing the middle of fast lines to leave a large tail.
            // Explicit word anchors still bound their own intervals.
            let share = if stamped { 0.85 } else { 0.96 };
            at + (end - start) * share * weight(text) / total
        };
        out.push(Word {
            text: text.into(),
            start: at,
            end: until,
            timed: first && stamped,
        });
        at = until;
        first = false;
    }
}

// An explicit stamp anchors the following word. Unstamped text between
// anchors shares only that interval. A final empty stamp ends the last word.
fn words(text: &str, start: f64, end: f64, shift: f64) -> Vec<Word> {
    let mut out = Vec::new();
    let (mut at, mut cut, mut stamped) = (start, 0, false);
    for (idx, _) in text.match_indices('<') {
        let Some((tag, _)) = text[idx + 1..].split_once('>') else {
            break;
        };
        let Some(time) = timestamp(tag) else { continue };
        let next = (time + shift).clamp(at, end);
        distribute(&mut out, &text[cut..idx], at, next, stamped);
        at = next;
        cut = idx + tag.len() + 2;
        stamped = true;
    }
    distribute(&mut out, &text[cut..], at, end, stamped);
    if !out
        .iter()
        .any(|w| w.text.chars().any(|c| !matches!(c, '♪' | '♫' | '♬' | '♩')))
    {
        out.clear();
    }
    out
}

pub fn parse(input: &str, duration: f64, source: Source) -> Option<Lyrics> {
    let mut events = Vec::new();
    let mut offset = 0.;
    let mut language = None;
    let mut expanded = 0usize;
    for row in input.trim_start_matches('\u{feff}').lines() {
        let mut text = row.trim();
        let mut starts = Vec::new();
        while let Some((tag, rest)) = text.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(t) = timestamp(tag) {
                starts.push(t);
            } else if let Some((k, v)) = tag.split_once(':') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "offset" => {
                        if let Ok(ms) = v.trim().parse::<i32>() {
                            offset = -f64::from(ms) / 1000.;
                        }
                    }
                    "lang" | "language" | "la" => language = Some(v.trim().to_owned()),
                    _ => {}
                }
            } else {
                break;
            }
            text = rest.trim_start();
        }
        if let Some(&base) = starts.first() {
            for t in starts {
                expanded = expanded.saturating_add(text.len());
                if events.len() >= 20_000 || expanded > 2_000_000 {
                    return None;
                }
                events.push((t, text, t - base));
            }
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut lines = Vec::new();
    let mut i = 0;
    while i < events.len() {
        let first = i;
        let t = events[i].0;
        while i < events.len() && events[i].0 == t {
            i += 1;
        }
        let start = (t + offset).max(0.);
        let mut end = events
            .get(i)
            .map_or(start + 8., |next| next.0 + offset)
            .min(start + 8.);
        if duration > 0. {
            end = end.min(duration);
        }
        if end <= start {
            continue;
        }
        // Duets and bilingual files may share a cue. Keep distinct voices
        // together and apply enhanced word timestamps relative to each voice.
        let mut seen = std::collections::HashSet::new();
        let words: Vec<_> = events[first..i]
            .iter()
            .filter(|(_, text, _)| !text.is_empty() && seen.insert(*text))
            .flat_map(|&(_, text, delta)| words(text, start, end, offset + delta))
            .collect();
        if !words.is_empty() {
            lines.push(Line {
                start,
                end,
                words,
                translation: None,
            });
        }
    }
    (!lines.is_empty()).then_some(Lyrics {
        lines,
        synced: true,
        source,
        language,
    })
}

pub fn plain(input: &str, duration: f64) -> Option<Lyrics> {
    let rows: Vec<_> = input
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if duration <= 0. || rows.is_empty() {
        return None;
    }
    let step = duration / rows.len() as f64;
    let mut lines = Vec::new();
    for (i, text) in rows.iter().enumerate() {
        let start = i as f64 * step;
        let end = start + step;
        let words = words(text, start, end, 0.);
        if !words.is_empty() {
            lines.push(Line {
                start,
                end,
                words,
                translation: None,
            });
        }
    }
    (!lines.is_empty()).then_some(Lyrics {
        lines,
        synced: false,
        source: Source::Lrclib,
        language: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(text: &str) -> Lyrics {
        parse(text, 200., Source::Embedded).unwrap()
    }
    #[test]
    fn multiple_out_of_order_crlf_and_gaps() {
        let l = read(
            "\u{feff}[ar:Demo]\r\n[00:11.500][00:01.50]Echo\r\n[00:04.20]\r\n[00:05]♪\r\n[00:07]Again\r\n",
        );
        assert_eq!(l.lines.len(), 3);
        assert_eq!(l.at(1.5).unwrap().end, 4.2);
        assert!(l.at(4.2).is_none() && l.at(5.).is_none());
        assert_eq!(l.at(11.5).unwrap().words[0].text, "Echo");
        assert!(l.at(19.5).is_none());
    }
    #[test]
    fn metadata_and_signed_offsets_apply_once() {
        let l = read("[lang:ja]\n[00:02.00]雪の夜\n[offset:+125]");
        assert_eq!(l.language.as_deref(), Some("ja"));
        assert_eq!(l.at(1.875).unwrap().words[0].text, "雪の夜");
        assert_eq!(read("[offset:-250]\n[00:01]迟到").lines[0].start, 1.25);
    }
    #[test]
    fn enhanced_repeated_anchors_and_terminal_stamp() {
        let l = read("[offset:-100]\n[00:01][00:11]<00:01.20>One <00:02.25>two<00:03.00>");
        let w = &l.lines[1].words;
        assert_eq!(w.len(), 2);
        assert!(w.iter().all(|w| w.timed));
        assert!((w[0].start - 11.3).abs() < 1e-6 && (w[1].start - 12.35).abs() < 1e-6);
        assert_eq!(w[1].end, 13.1);
    }
    #[test]
    fn estimates_weight_syllables_and_hold_tail() {
        let l = read("[00:00]I banana go\n[00:04]stop");
        let w = &l.lines[0].words;
        assert!(w.iter().all(|w| !w.timed));
        assert!(w[1].end - w[1].start > w[0].end);
        assert!(w[2].end - w[2].start > 0.6);
        assert_eq!(w[2].end, 4.);
    }
    #[test]
    fn line_only_timing_spreads_words_up_to_the_next_cue() {
        let l = read("[00:13.24]we can run to town\n[00:15.03]next");
        let words = &l.lines[0].words;
        assert_eq!(words[0].start, 13.24);
        assert!(words[4].start > 14.60);
        assert_eq!(words[4].end, l.lines[1].start);
    }
    #[test]
    fn plain_spacing_and_invalid_input() {
        let p = plain("one\n\n two words", 80.).unwrap();
        assert!(!p.synced);
        assert_eq!(p.at(40.).unwrap().words[0].text, "two");
        assert!(p.at(80.).is_none());
        for bad in ["[01:99]bad", "[xx:NaN]bad", "[00:01.0]♪", "not lrc", ""] {
            assert!(parse(bad, 180., Source::Lrclib).is_none());
        }
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[test]
    fn qa_duet() {
        let parsed = parse(
            "[00:03]first\n[00:03]second\n[00:05]last",
            10.,
            Source::Embedded,
        )
        .unwrap();
        println!("duet lines={}", parsed.lines.len());
        let words: Vec<_> = parsed
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .map(|word| word.text.as_str())
            .collect();
        assert_eq!(words, ["first", "second", "last"]);
    }
}
