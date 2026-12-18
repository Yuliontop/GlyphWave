use super::{
    accents::{Accent, stutter_count},
    lrc::{Line, Lyrics, Word},
    moves::{Options, blend, ease},
};
use crate::{
    config::Style,
    render::{
        atlas::{OVERFLOW, large_glyph, triple_glyph},
        grid::{Cell, Color, GridLayer},
    },
};

const PAPER: Color = [7, 12, 25, 255];
const WHITE: Color = [235, 246, 255, 255];
const WAITING: Color = [141, 162, 190, 255];

// Use the parser's syllable-weighted intervals between real timestamps.
// A stamped word responds promptly. Estimated words take most of their
// interval to brighten, finishing just ahead of the next line.
fn light_progress(w: &Word, last: bool, t: f64) -> f32 {
    let span = (w.end - w.start).max(f64::EPSILON);
    let fade = if w.timed {
        (span * 0.65).min(0.18)
    } else if last {
        span - (span * 0.24).min(0.18)
    } else {
        span * 0.78
    };
    ((t - w.start) / fade).clamp(0., 1.) as f32
}

// Overlap the fades across the word so the light moves continuously
// without hiding letters or shifting a wrapped word's second row.
fn letter_light(progress: f32, i: usize, letters: usize, reduce_motion: bool) -> f32 {
    if progress == 0. || progress == 1. || reduce_motion || letters <= 1 {
        return ease(progress);
    }
    let position = i as f32 / (letters - 1) as f32;
    ease((progress - 0.4 * position) / 0.6)
}

struct Row {
    x: usize,
    y: usize,
    start: usize,
    len: usize,
    word: usize,
    letters: usize,
    repeats: u8,
}
struct Block {
    rows: Vec<Row>,
    center: f32,
    timed: bool,
}
#[derive(Default)]
pub struct Carousel {
    presentation: (i8, bool, bool),
    dims: (usize, usize),
    blocks: Vec<Block>,
    scale: usize,
    left: usize,
    manual: usize,
    from: f32,
    changed: Option<f64>,
}

fn wrap(line: &Line, width: usize, scale: usize, top: usize) -> Block {
    let mut rows = Vec::new();
    let (mut x, mut y) = (0, top);
    for (word, w) in line.words.iter().enumerate() {
        let len = w.text.chars().count();
        let repeats = stutter_count(&w.text);
        if x > 0 && x + len > width {
            x = 0;
            y += scale + 1;
        }
        let mut start = 0;
        while start < len {
            let take = (len - start).min(width - x);
            rows.push(Row {
                x,
                y,
                start,
                len: take,
                word,
                letters: len,
                repeats,
            });
            start += take;
            x += take + 1;
            if start < len {
                x = 0;
                y += scale + 1;
            }
        }
    }
    Block {
        rows,
        center: (y + top + scale) as f32 * 0.5,
        timed: line.words.iter().all(|w| w.timed),
    }
}

impl Carousel {
    pub fn configure(&mut self, presentation: (i8, bool, bool)) {
        if self.presentation != presentation {
            self.dims = (0, 0);
            self.presentation = presentation
        }
    }
    fn layout(&mut self, l: &Lyrics, cols: usize, rows: usize) {
        if self.dims == (cols, rows) {
            return;
        }
        self.dims = (cols, rows);
        self.blocks.clear();
        self.scale = if cols >= 132 && rows >= 39 {
            3
        } else if cols >= 52 && rows >= 19 {
            2
        } else {
            1
        };
        if self.presentation.0 > 0 {
            self.scale = (self.presentation.0 as usize).min(if cols < 45 || rows < 17 {
                1
            } else if cols < 80 || rows < 25 {
                2
            } else {
                3
            });
        }
        let margin = if cols < 52 {
            2
        } else if cols < 90 {
            cols / 10
        } else {
            cols / 8
        };
        self.left = margin.max(cols.saturating_sub(52 * self.scale) / 2);
        let width = (cols - self.left - margin) / self.scale;
        let gap = if rows >= 35 {
            (rows / 11).max(3)
        } else if rows >= 22 {
            2
        } else {
            1
        };
        let mut top = 0;
        for line in &l.lines {
            let block = wrap(line, width, self.scale, top);
            let extra = self.presentation.2 && line.translation.is_some();
            top = block.rows.last().map_or(top, |r| r.y)
                + self.scale
                + if extra { gap.max(3) } else { gap };
            self.blocks.push(block);
        }
        self.changed = None;
    }

    pub fn step(&mut self, delta: i32, clock: f64) {
        if self.blocks.is_empty() {
            return;
        }
        self.from = self.manual_position(clock);
        self.manual = self
            .manual
            .saturating_add_signed(delta as isize)
            .min(self.blocks.len() - 1);
        self.changed = Some(clock);
    }
    fn manual_position(&self, clock: f64) -> f32 {
        let target = self.blocks[self.manual].center;
        self.changed.map_or(target, |at| {
            self.from + (target - self.from) * ease(((clock - at) / 0.32) as f32)
        })
    }
    pub fn draw(
        &mut self,
        layer: &mut GridLayer,
        l: &Lyrics,
        t: f64,
        options: Options,
        extra: &[char],
        emphasis: &[Option<usize>],
    ) {
        let (cols, rows) = (layer.cols, layer.rows);
        if cols < 10 || rows < 10 || l.lines.is_empty() {
            return;
        }
        self.layout(l, cols, rows);
        let active = if l.synced {
            l.lines
                .partition_point(|line| line.start <= t)
                .saturating_sub(1)
        } else {
            self.manual
        };
        let line = &l.lines[active];
        let prev = active.saturating_sub(1);
        let speed: f64 = match options.style {
            Style::Calm => 0.62,
            Style::Cinematic => 0.48,
            Style::Wild => 0.36,
        };
        let span = speed.min((line.end - line.start) * 0.65).max(0.01);
        let progress = if active == 0 || options.reduce_motion || !l.synced {
            1.
        } else {
            ease(((t - line.start) / span) as f32)
        };
        let mut origin = self.blocks[prev].center
            + (self.blocks[active].center - self.blocks[prev].center) * progress;
        if !l.synced && !options.reduce_motion {
            origin = self.manual_position(t);
        }
        let anchor = (rows as f32 * 0.46).round();
        let visible = (rows - 8) as f32;
        let accent = match options.style {
            Style::Calm => [164, 220, 246, 255],
            Style::Cinematic => [102, 250, 212, 255],
            Style::Wild => [240, 159, 238, 255],
        };
        let first = self.blocks.partition_point(|b| {
            b.rows
                .last()
                .is_some_and(|r| r.y as f32 + anchor - origin + (self.scale as f32) < 3.)
        });
        for (idx, b) in self.blocks.iter().enumerate().skip(first) {
            if b.rows
                .first()
                .is_some_and(|r| r.y as f32 + anchor - origin >= (rows - 4) as f32)
            {
                break;
            }
            let line = &l.lines[idx];
            let focus = if !l.synced {
                f32::from(idx == active)
            } else if idx == active {
                let enter = ease(((t - line.start) / 0.16) as f32);
                let exit = 1. - ease(((t - line.end) / 0.28) as f32);
                enter * exit
            } else if idx == prev {
                1. - ease(((t - line.end) / 0.28) as f32)
            } else {
                0.
            };
            for r in &b.rows {
                let y = r.y as f32 + anchor - origin;
                if y + self.scale as f32 <= 3. || y >= (rows - 4) as f32 {
                    continue;
                }
                let center = y + self.scale as f32 * 0.5;
                let distance = ((center - anchor).abs() / (visible * 0.58)).min(1.);
                let edge =
                    ease(((center - 3.).min(rows as f32 - 3. - center)) / (visible * 0.17).max(1.));
                let dim = blend([144, 162, 191, 255], [55, 67, 96, 255], distance);
                let dim = if self.presentation.1 {
                    blend(dim, WHITE, 0.29)
                } else {
                    dim
                };
                let w = &line.words[r.word];
                let progress = if l.synced {
                    light_progress(w, r.word + 1 == line.words.len(), t)
                } else {
                    1.
                };
                let lit = if l.synced {
                    let tail = ease(((t - w.end) / 0.26) as f32);
                    blend(accent, WHITE, tail)
                } else {
                    WHITE
                };
                let shade = |color| blend(PAPER, blend(dim, color, focus), edge);
                let (waiting, lit) = (
                    shade(if self.presentation.1 {
                        [190, 205, 227, 255]
                    } else {
                        WAITING
                    }),
                    shade(lit),
                );
                let effect = if l.synced {
                    Accent::at(
                        options,
                        emphasis.get(idx).copied().flatten() == Some(r.word),
                        r.repeats,
                        b.timed,
                        t - w.start,
                        w.end - w.start,
                    )
                } else {
                    Accent::Plain
                };
                let mut x = self.left + r.x * self.scale;
                let mut pen = Pen {
                    layer,
                    extra,
                    y,
                    scale: self.scale,
                };
                if x == self.left && r.word == 0 && focus > 0. && self.left >= 4 {
                    pen.put(
                        x - self.scale - 2,
                        '▌',
                        blend(PAPER, accent, focus * edge),
                        false,
                        255,
                    );
                }
                for (j, c) in w.text.chars().skip(r.start).take(r.len).enumerate() {
                    let i = r.start + j;
                    let light = letter_light(progress, i, r.letters, options.reduce_motion);
                    let ink = blend(waiting, lit, light);
                    // A stutter is brief even on a long estimated word. Keep
                    // the split visible while the base ink brightens.
                    let strength = match effect {
                        Accent::Emphasis { .. } => focus * edge * light,
                        _ => focus * edge,
                    };
                    if let Some((color, fx)) = effect.letter(i, r.letters, ink, strength) {
                        pen.put(x, super::display(c), color, true, fx);
                    } else {
                        // Reserve the same space in the preview and on the active
                        // line, so the word never disappears as it enters focus.
                        pen.put(x, '.', blend(PAPER, ink, 0.45), false, 255);
                    }
                    x += self.scale;
                }
            }
            if self.presentation.2
                && focus > 0.
                && let Some(text) = &line.translation
                && let Some(last) = b.rows.last()
            {
                let y = (last.y + self.scale + 1) as f32 + anchor - origin;
                let mut pen = Pen {
                    layer,
                    extra,
                    y,
                    scale: 1,
                };
                for (j, c) in text
                    .chars()
                    .take(cols.saturating_sub(self.left + 2))
                    .enumerate()
                {
                    pen.put(
                        self.left + j,
                        super::display(c),
                        blend(PAPER, [172, 197, 229, 255], focus),
                        false,
                        255,
                    );
                }
            }
        }
    }
}
struct Pen<'a> {
    layer: &'a mut GridLayer,
    extra: &'a [char],
    y: f32,
    scale: usize,
}
impl Pen<'_> {
    fn put(&mut self, x: usize, c: char, color: Color, bold: bool, fx: u8) {
        let mut cell = Cell::new(c, color, PAPER);
        // The grid packs this byte alongside the ink when compositing.
        cell.bg[3] = fx;
        let large = self.scale > 1 && c.is_ascii_graphic();
        if large {
            cell.glyph = if self.scale == 3 {
                triple_glyph(c)
            } else {
                large_glyph(c)
            };
        } else if !c.is_ascii()
            && let Ok(i) = self.extra.binary_search(&c)
        {
            cell.glyph = OVERFLOW + i as u16;
        }
        let top = self.y.floor();
        cell.scroll = 1 + ((self.y - top) * 254.).round() as u8;
        for dy in 0..=self.scale {
            let row = top as i32 + dy as i32;
            if row < 4 || row >= self.layer.rows as i32 - 4 {
                continue;
            }
            for dx in 0..self.scale {
                cell.flags = (dx + 4 * dy + 16 * self.scale) as u8
                    | (u8::from(large) << 6)
                    | (u8::from(bold && large) << 7);
                self.layer.cells[row as usize * self.layer.cols + x + dx] = cell;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        lyrics::lrc::{self, Source},
        render::grid::Grid,
    };
    fn options() -> Options {
        Options {
            style: Style::Cinematic,
            reduce_flashing: true,
            reduce_motion: false,
        }
    }
    fn sheet(text: &str) -> Lyrics {
        lrc::parse(text, 180., Source::Embedded).unwrap()
    }
    #[tokio::test]
    async fn mock_song_matches_at_30_and_240_fps_for_a_minute() {
        let track = crate::media::demo_track().await;
        let lyrics = lrc::parse(
            track.embedded_lrc.unwrap(),
            track.duration,
            Source::Embedded,
        )
        .unwrap();
        let mut slow = Carousel::default();
        let mut fast = Carousel::default();
        let mut a = Grid::new(96, 32).lyrics;
        let mut b = Grid::new(96, 32).lyrics;
        let mut visible = 0;
        for tick in 0..=60 * 240 {
            b.cells.fill(Cell::default());
            fast.draw(&mut b, &lyrics, tick as f64 / 240., options(), &[], &[]);
            if tick % 8 == 0 {
                a.cells.fill(Cell::default());
                slow.draw(
                    &mut a,
                    &lyrics,
                    (tick / 8) as f64 / 30.,
                    options(),
                    &[],
                    &[],
                );
                assert!(a.cells == b.cells, "carousel diverged at tick {tick}");
                visible += usize::from(a.cells.iter().any(|cell| cell.glyph != 0));
            }
        }
        assert!(visible > 900);
    }
    fn frame(c: &mut Carousel, l: &Lyrics, t: f64) -> GridLayer {
        let mut layer = Grid::new(112, 42).lyrics;
        c.draw(&mut layer, l, t, options(), &[], &[]);
        layer
    }
    fn color(layer: &GridLayer, ch: char) -> Color {
        layer
            .cells
            .iter()
            .find(|c| c.glyph == large_glyph(ch))
            .unwrap()
            .fg
    }
    #[test]
    fn line_light_moves_from_word_to_word_and_finishes_before_next_cue() {
        let l = sheet("[01:02]a b c d e f g\n[01:09]next");
        let mut c = Carousel::default();
        let words = &l.lines[0].words;
        let accent = [102, 250, 212, 255];
        for (i, w) in words.iter().enumerate() {
            let mid = w.start + (w.end - w.start) * 0.4;
            let sample = frame(&mut c, &l, mid);
            let current = color(&sample, w.text.chars().next().unwrap());
            assert!(current[1] > WAITING[1] && current[1] < accent[1]);
            if i > 0 {
                assert_eq!(color(&sample, (b'a' + i as u8 - 1) as char), WHITE);
            }
            if i + 1 < words.len() {
                assert_eq!(color(&sample, (b'a' + i as u8 + 1) as char), WAITING);
            }
        }
        let last = frame(&mut c, &l, 68.90);
        assert_eq!(color(&last, 'g'), accent);
        assert_ne!(color(&frame(&mut c, &l, 68.50), 'g'), accent);
        assert_ne!(last.cells, frame(&mut c, &l, 69.4).cells);
        assert_eq!(last.cells, frame(&mut c, &l, 68.90).cells);
    }
    #[test]
    fn mixed_timing_honors_anchors_and_sweeps_across_letters() {
        let l = sheet("[00:00]find a <00:03>way<00:04>");
        let mut c = Carousel::default();
        let before = frame(&mut c, &l, 2.99);
        assert_eq!(color(&before, 'w'), WAITING);
        assert_eq!(color(&before, 'f'), WHITE);
        let during = frame(&mut c, &l, 3.09);
        assert!(color(&during, 'w')[1] > color(&during, 'y')[1]);
        assert_eq!(color(&frame(&mut c, &l, 3.2), 'y'), [102, 250, 212, 255]);
        assert_eq!(letter_light(0.5, 0, 3, true), letter_light(0.5, 2, 3, true));
    }
    #[test]
    fn short_or_single_word_lines_reach_full_light_inside_their_interval() {
        for text in ["[00:00]hold\n[00:07]next", "[00:00]go now\n[00:00.25]next"] {
            let l = sheet(text);
            let w = l.lines[0].words.last().unwrap();
            assert_eq!(light_progress(w, true, w.start), 0.);
            assert!(light_progress(w, true, (w.end + w.start) * 0.5) < 1.);
            assert_eq!(light_progress(w, true, w.end - 0.01), 1.);
        }
    }
    #[test]
    fn enhanced_line_keeps_all_words_visible_while_moving_the_accent() {
        let mut c = Carousel::default();
        let l = sheet("[00:00]<00:00>one <00:01>two <00:02>three");
        let a = frame(&mut c, &l, 0.5);
        let b = frame(&mut c, &l, 1.5);
        assert!(
            a.cells
                .iter()
                .zip(&b.cells)
                .all(|(a, b)| a.glyph == b.glyph)
        );
        assert_eq!(color(&a, 'o'), color(&b, 't'));
        assert_ne!(color(&a, 't'), color(&b, 't'));
        assert_eq!(color(&b, 'o'), WHITE);
    }
    #[test]
    fn carousel_eases_on_song_clock_and_rebuilds_after_seek_and_resize() {
        let l = sheet(include_str!("../../assets/night-signal.lrc"));
        let mut c = Carousel::default();
        let sample = frame(&mut c, &l, 5.81);
        let lift = |g: &GridLayer| g.cells.iter().find(|c| c.scroll != 0).unwrap().scroll;
        assert!(lift(&sample) > 1);
        assert_ne!(lift(&sample), lift(&frame(&mut c, &l, 5.82)));
        let mut sizes = vec![(60, 20), (150, 45), (76, 47), (240, 67), (10, 10)];
        for (cols, rows) in sizes.drain(..) {
            let mut layer = Grid::new(cols, rows).lyrics;
            for t in [0., 4.2, 5.77, 42.1, 86., 132., 179.] {
                c.draw(&mut layer, &l, t, options(), &[], &[]);
                assert!(
                    layer.cells[..4 * cols]
                        .iter()
                        .chain(&layer.cells[(rows - 4) * cols..])
                        .all(|v| v.glyph == 0)
                );
            }
        }
        assert_eq!(frame(&mut c, &l, 5.81).cells, sample.cells);
    }
    #[test]
    fn styled_demo_keeps_geometry_and_seeks_to_the_same_letters() {
        use crate::{config::Settings, lyrics::choreo};
        let l = sheet(include_str!("../../assets/blue-hour.lrc"));
        let impact = Settings::default().impact_words.into_iter().collect();
        let program = choreo::prepare(&l, "blue-hour", &impact);
        let mut c = Carousel::default();
        let mut render = |t, style, reduce_motion| {
            let mut layer = Grid::new(150, 45).lyrics;
            let opts = Options {
                style,
                reduce_motion,
                ..options()
            };
            c.draw(&mut layer, &l, t, opts, &[], &program.score(style).emphasis);
            layer
        };
        let affected = |frame: &GridLayer| {
            frame
                .cells
                .iter()
                .filter(|cell| cell.scroll != 0 && cell.bg[3] != 255)
                .count()
        };
        let dots = |frame: &GridLayer| {
            frame
                .cells
                .iter()
                .filter(|cell| cell.glyph == triple_glyph('.'))
                .count()
        };
        let calm = render(7.46, Style::Calm, false);
        assert_eq!((affected(&calm), dots(&calm)), (0, 0));
        let before = render(6.7, Style::Cinematic, false);
        let typing = render(7.1, Style::Cinematic, false);
        let full = render(7.46, Style::Cinematic, false);
        assert!(dots(&before) > dots(&typing) && dots(&typing) > dots(&full));
        assert_eq!(affected(&full), 4 * 12);
        assert!(
            full.cells
                .iter()
                .zip(&calm.cells)
                .all(|(a, b)| (a.glyph, a.scroll) == (b.glyph, b.scroll))
        );
        let glitch = render(9.45, Style::Wild, false);
        assert_eq!(affected(&glitch), 7 * 12);
        assert!(
            glitch
                .cells
                .iter()
                .filter(|cell| cell.scroll != 0)
                .all(|cell| cell.bg[3] == 255 || cell.bg[3] < 128)
        );
        assert_eq!(affected(&render(10.2, Style::Wild, false)), 0);
        let still = render(9.45, Style::Wild, true);
        assert_eq!((affected(&still), dots(&still)), (0, 0));
        assert_eq!(typing.cells, render(7.1, Style::Cinematic, false).cells);
    }
    #[test]
    fn estimated_stutter_starts_with_its_word_even_during_a_long_fade() {
        let l = sheet("[00:00]and Y-y-you\n[00:07]next");
        let mut c = Carousel::default();
        let opts = Options {
            style: Style::Wild,
            ..options()
        };
        let mut split = |t| {
            let mut layer = Grid::new(112, 42).lyrics;
            c.draw(&mut layer, &l, t, opts, &[], &[]);
            layer
                .cells
                .iter()
                .any(|c| c.glyph == large_glyph('u') && c.bg[3] < 127)
        };
        let start = l.lines[0].words[1].start;
        assert!(!split(start - 0.01));
        assert!(split(start + 0.3));
        assert!(!split(start + 1.));
    }
    #[test]
    fn line_cues_only_enlarge_the_emphasized_word() {
        for text in ["[00:00]Feel the beat", "[00:00]Feel the <00:03>beat"] {
            let l = sheet(text);
            let mut c = Carousel::default();
            let mut layer = Grid::new(112, 42).lyrics;
            c.draw(&mut layer, &l, 0.35, options(), &[], &[Some(2)]);
            assert_eq!(color(&layer, 'b'), WAITING);
            let t = l.lines[0].words[2].end - 0.25;
            c.draw(&mut layer, &l, t, options(), &[], &[Some(2)]);
            let plain = frame(&mut c, &l, t);
            assert!(
                layer
                    .cells
                    .iter()
                    .zip(&plain.cells)
                    .all(|(a, b)| a.glyph == b.glyph)
            );
            assert!(
                layer
                    .cells
                    .iter()
                    .any(|c| c.glyph == large_glyph('b') && c.bg[3] < 255)
            );
        }
    }
    #[test]
    fn manual_scroll_and_reduce_motion() {
        let l = lrc::plain("first\nsecond\nthird", 99.).unwrap();
        let mut c = Carousel::default();
        let a = frame(&mut c, &l, 0.);
        assert_eq!(a.cells, frame(&mut c, &l, 80.).cells);
        c.step(1, 80.);
        assert_ne!(a.cells, frame(&mut c, &l, 80.4).cells);
        let mut layer = Grid::new(112, 42).lyrics;
        c.draw(
            &mut layer,
            &l,
            80.,
            Options {
                reduce_motion: true,
                ..options()
            },
            &[],
            &[],
        );
        assert_eq!(layer.cells, frame(&mut c, &l, 80.4).cells);
    }
}
