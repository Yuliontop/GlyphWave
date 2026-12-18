use super::{
    choreo::{Beat, Phrase, Score, Weight},
    moves::{self, Enter, Motion, Options},
};
use crate::{
    config::Style,
    render::{
        atlas::OVERFLOW,
        grid::{Cell, Color, GridLayer},
    },
    scenes::Rect,
    ui::widgets::centered,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
    Text(usize),
    Poster(usize),
    Small,
}
#[derive(Clone, Copy, Debug)]
struct Piece {
    rect: Rect,
    face: Face,
}
struct Layout {
    area: Rect,
    pieces: Vec<Piece>,
}

fn right(r: Rect) -> usize {
    r.x + r.width
}
fn bottom(r: Rect) -> usize {
    r.y + r.height
}
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let width = right(a).min(right(b)).saturating_sub(x);
    let height = bottom(a).min(bottom(b)).saturating_sub(y);
    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

// A whole stanza is reserved up front. Only the previous stanza can still
// be alive, so four maximal empty rectangles describe all the free space.
fn space(stage: Rect, previous: Option<Rect>, zones: &[Rect]) -> Vec<Rect> {
    let mut regions = if let Some(p) = previous {
        let x = right(p) + 1;
        let y = bottom(p) + 1;
        vec![
            Rect {
                height: p.y.saturating_sub(stage.y + 1),
                ..stage
            },
            Rect {
                y,
                height: bottom(stage).saturating_sub(y),
                ..stage
            },
            Rect {
                width: p.x.saturating_sub(stage.x + 1),
                ..stage
            },
            Rect {
                x,
                width: right(stage).saturating_sub(x),
                ..stage
            },
        ]
    } else {
        vec![stage]
    };
    regions.retain(|r| r.width >= 4 && r.height > 0);
    regions.sort_by_key(|r| std::cmp::Reverse(r.width * r.height));
    let mut preferred: Vec<_> = regions
        .iter()
        .flat_map(|&r| zones.iter().filter_map(move |&z| intersection(r, z)))
        .collect();
    preferred.extend(regions);
    preferred
}

fn fit(line: &Phrase, r: Rect, poster: Face, scale: usize, style: Style) -> Option<Layout> {
    let mut pieces = Vec::new();
    let mut rows = Vec::new();
    let gap = if scale == 2 && r.height >= 12 { 2 } else { 1 };
    let mut height = 0;
    let mut width = 0;
    let mut i = 0;
    while i < line.beats.len() {
        let from = i;
        let mut row = 0;
        let mut high = 0;
        while i < line.beats.len() {
            let b = &line.beats[i];
            let hero = b.weight == Weight::Hero;
            let face = if hero { poster } else { Face::Text(scale) };
            let (w, h) = match face {
                Face::Poster(s) => {
                    let art = b.art.as_ref()?;
                    (art.wide.width * s, art.wide.lines.len() * s)
                }
                Face::Small => {
                    let art = b.art.as_ref()?;
                    (art.small.width, art.small.lines.len())
                }
                Face::Text(1) if b.width() > r.width && poster == Face::Text(1) => {
                    (r.width, b.width().div_ceil(r.width))
                }
                Face::Text(s) => (b.width() * s, s),
            };
            if w > r.width || h > r.height {
                return None;
            }
            let separate = !matches!(poster, Face::Text(1));
            if i > from && ((hero && separate) || row + scale + w > r.width) {
                break;
            }
            if i > from {
                row += scale;
            }
            pieces.push(Piece {
                rect: Rect {
                    x: row,
                    y: height,
                    width: w,
                    height: h,
                },
                face,
            });
            high = high.max(h);
            row += w;
            i += 1;
            if hero && separate {
                break;
            }
        }
        width = width.max(row);
        rows.push((from..i, row));
        height += high;
        if i < line.beats.len() {
            height += gap;
        }
        if height > r.height {
            return None;
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let hero = line.hero.filter(|_| !matches!(poster, Face::Text(1)));
    let slack = r.width - width;
    let x = r.x
        + if hero.is_some() || style == Style::Calm {
            slack / 2
        } else {
            slack * (20 + (line.seed % 61) as usize) / 100
        };
    let v = if hero.is_some() {
        50
    } else if style == Style::Calm {
        62
    } else {
        24 + ((line.seed >> 8) % 53) as usize
    };
    let y = r.y + (r.height - height) * v / 100;
    for (span, w) in rows {
        let indent = match hero {
            Some(h) if span.end <= h => 0,
            Some(h) if span.start > h => width - w,
            _ => (width - w) / 2,
        };
        for p in &mut pieces[span] {
            p.rect.x += x + indent;
            p.rect.y += y;
        }
    }
    Some(Layout {
        area: Rect {
            x,
            y,
            width,
            height,
        },
        pieces,
    })
}

fn place(line: &Phrase, style: Style, free: &[Rect]) -> Option<Layout> {
    let has_art = line.hero.is_some_and(|h| line.beats[h].art.is_some());
    let sizes = &[
        (Face::Poster(2), 2),
        (Face::Poster(1), 2),
        (Face::Poster(1), 1),
        (Face::Small, 1),
        (Face::Text(2), 2),
        (Face::Text(2), 1),
        (Face::Text(1), 1),
    ];
    for &(hero, scale) in sizes {
        if !has_art && !matches!(hero, Face::Text(_)) {
            continue;
        }
        for &r in free {
            if let Some(layout) = fit(line, r, hero, scale, style) {
                return Some(layout);
            }
        }
    }
    None
}

#[derive(Default)]
pub struct Stage {
    pub scene: Option<crate::scenes::Kind>,
    dims: (usize, usize),
    style: Option<Style>,
    layouts: Vec<Option<Layout>>,
    zones: Vec<Rect>,
}
impl Stage {
    fn layout(&mut self, layer: &GridLayer, score: &Score, zones: &[Rect], stop: usize) {
        if self.dims != (layer.cols, layer.rows)
            || self.style != Some(score.style)
            || self.zones != zones
        {
            self.dims = (layer.cols, layer.rows);
            self.style = Some(score.style);
            self.layouts.clear();
            self.zones = zones.to_vec();
        }
        let pad = if layer.cols >= 60 { 3 } else { 1 };
        let area = Rect {
            x: pad,
            y: 4,
            width: layer.cols.saturating_sub(pad * 2),
            height: layer.rows.saturating_sub(8),
        };
        // Compute in song order even when the first frame is a seek into the chorus.
        while self.layouts.len() < stop {
            let i = self.layouts.len();
            let line = &score.phrases[i];
            let previous = self
                .layouts
                .last()
                .and_then(|v| v.as_ref())
                .filter(|_| score.phrases[i - 1].until > line.start - super::choreo::LEAD)
                .map(|l| l.area);
            let free = space(area, previous, zones);
            // Leave a row and a gutter for a transition in short windows.
            let needs_room = score
                .phrases
                .get(i + 1)
                .is_some_and(|next| next.start - super::choreo::LEAD < line.until);
            let layout = place(line, score.style, &free)
                .map(|l| {
                    if needs_room && l.area.y < area.y + 2 && bottom(l.area) + 2 > bottom(area) {
                        let reserved = Rect {
                            height: area.height.saturating_sub(2),
                            ..area
                        };
                        let smaller = space(reserved, previous, zones);
                        place(line, score.style, &smaller).unwrap_or(l)
                    } else {
                        l
                    }
                })
                .or_else(|| place(line, score.style, &[area]));
            self.layouts.push(layout);
        }
    }

    pub fn draw(
        &mut self,
        layer: &mut GridLayer,
        score: &Score,
        t: f64,
        zones: &[Rect],
        options: Options,
        extra: &[char],
    ) {
        if layer.cols < 10 || layer.rows < 10 {
            return;
        }
        let visible = score.visible(t);
        if visible.is_empty() {
            if let Some(next) = score.phrases.get(visible.end) {
                let remaining = next.start - t;
                if remaining <= 3.
                    && (visible.end == 0 || next.start - score.phrases[visible.end - 1].fade >= 4.)
                {
                    let dots = if remaining > 2. {
                        "· · ·"
                    } else if remaining > 1. {
                        "· ·"
                    } else {
                        "·"
                    };
                    centered(layer, layer.rows / 2, dots, [126, 167, 193, 255]);
                }
            }
            return;
        }
        self.layout(layer, score, zones, visible.end);
        let newest = visible.end - 1;
        let mut busy = None;
        for index in visible.rev() {
            let line = &score.phrases[index];
            let Some(layout) = &self.layouts[index] else {
                if index == newest {
                    // If even single-cell type cannot fit, dedicate the entire
                    // window to the current chunk without revealing future words.
                    if let Some(b) = line.beats.iter().rev().find(|b| b.reveal() <= t) {
                        let w = layer.cols - 2;
                        let h = b.width().div_ceil(w).min(layer.rows - 8);
                        for (i, c) in b.text.chars().take(w * h).enumerate() {
                            let len = (b.width() - i / w * w).min(w);
                            let x = (layer.cols - len) / 2 + i % w;
                            let y = (layer.rows - h) / 2 + i / w;
                            if b.spans
                                .iter()
                                .find(|span| i < span.0)
                                .is_some_and(|span| t < span.1)
                            {
                                break;
                            }
                            let ink = if b.current(i, t) {
                                palette(score.style, index).0
                            } else {
                                [230, 247, 255, 255]
                            };
                            layer.cells[y * layer.cols + x] = text_cell(c, ink, 0, extra);
                        }
                    }
                    break;
                }
                continue;
            };
            if busy.is_some_and(|r| intersection(r, layout.area).is_some()) {
                continue;
            }
            busy = Some(layout.area);
            let fading =
                ((t - line.fade) / (line.until - line.fade).max(0.01)).clamp(0., 1.) as f32;
            let age = t - score.phrases[newest].start;
            let outgoing = if index < newest {
                1. - 0.32 * moves::ease((age / 0.45) as f32)
            } else {
                1.
            };
            let palette = palette(score.style, index);
            for (beat, piece) in line.beats.iter().zip(&layout.pieces) {
                if t < beat.reveal() {
                    continue;
                }
                // Scene choreography belongs to the title card. Keep the reading
                // column stable during synced and manual lyrics.
                use crate::scenes::Kind::*;
                use moves::Exit;
                let (enter, exit) = match (self.scene, options.style) {
                    (_, Style::Calm) => (Enter::Ink, Exit::Dissolve),
                    (Some(Ember), _) => (Enter::Bloom, Exit::Drift),
                    (Some(Rain), _) => (Enter::Rain, Exit::Sink),
                    (Some(Tide | Waves), _) => (Enter::Wave, Exit::Sink),
                    (Some(Drift), _) => (Enter::Assemble, Exit::Shatter),
                    (Some(Aurora | Field), _) => (Enter::Ink, Exit::Wipe),
                    (Some(Watcher), _) => (Enter::Bloom, Exit::Dissolve),
                    (Some(Pond), _) => (Enter::Bloom, Exit::Drift),
                    (Some(Ridge), _) => (Enter::Assemble, Exit::Wipe),
                    (None, _) => (beat.enter, beat.exit),
                };
                let motion = Motion {
                    enter,
                    idle: beat.idle,
                    exit,
                    age: t - beat.start,
                    duration: 0.26,
                    fade: fading,
                    seed: beat.seed,
                    width: beat.width(),
                    options,
                };
                let mut brush = Brush {
                    layer,
                    extra,
                    rect: piece.rect,
                    motion,
                    colors: palette,
                    gain: outgoing,
                };
                match piece.face {
                    Face::Text(s) => brush.text(beat, t, s),
                    other => brush.poster(beat, other, t),
                }
            }
        }
    }
}

fn palette(style: Style, index: usize) -> (Color, Color) {
    match style {
        Style::Calm => ([164, 242, 231, 255], [134, 204, 236, 255]),
        Style::Cinematic => ([93, 255, 206, 255], [192, 153, 255, 255]),
        Style::Wild => [
            ([255, 112, 170, 255], [255, 213, 100, 255]),
            ([71, 246, 255, 255], [161, 118, 255, 255]),
            ([216, 255, 94, 255], [65, 255, 193, 255]),
        ][index % 3],
    }
}
struct Brush<'a> {
    layer: &'a mut GridLayer,
    extra: &'a [char],
    rect: Rect,
    motion: Motion,
    colors: (Color, Color),
    gain: f32,
}
fn faded(ink: Color, power: f32) -> Color {
    let mut color = moves::light(ink, power.max(1.));
    color[3] = (255. * power) as u8;
    color
}

fn text_cell(ch: char, color: Color, flags: u8, extra: &[char]) -> Cell {
    let c = super::display(ch);
    let mut cell = Cell::new(c, color, [7, 12, 25, color[3].min(246)]);
    if flags & 4 != 0 && c.is_ascii_graphic() {
        cell.glyph = crate::render::atlas::large_glyph(c);
        cell.flags = 8;
    } else if !c.is_ascii()
        && let Ok(i) = extra.binary_search(&c)
    {
        cell.glyph = OVERFLOW + i as u16;
    }
    cell.flags |= flags;
    cell
}
impl Brush<'_> {
    fn write(&mut self, x: i32, y: i32, ch: char, color: Color, flags: u8) {
        if x < 0 || x >= self.layer.cols as i32 || y < 4 || y >= self.layer.rows as i32 - 4 {
            return;
        }
        let idx = y as usize * self.layer.cols + x as usize;
        if self.layer.cells[idx].glyph != 0 {
            return;
        }
        self.layer.cells[idx] = text_cell(ch, color, flags, self.extra);
    }
    fn text(&mut self, beat: &Beat, t: f64, scale: usize) {
        let r = self.rect;
        let mut chars = beat.text.chars().enumerate();
        let mut first = 0;
        for &(end, onset, release) in &beat.spans {
            if t < onset && beat.weight != Weight::Hero {
                break;
            }
            if first != 0 {
                chars.next(); // separator between words
                first += 1;
            }
            let preferred = match self.motion.options.style {
                Style::Calm => 0.32,
                Style::Cinematic => 0.25,
                Style::Wild => 0.17,
            };
            let duration = ((release - onset) as f32 * 0.78).clamp(0.095, preferred);
            let motion = Motion {
                width: end - first,
                age: t - onset,
                duration,
                ..self.motion
            };
            let base = if beat.weight == Weight::Hero {
                self.colors.1
            } else if beat.weight == Weight::Whisper {
                [160, 189, 218, 255]
            } else {
                [212, 229, 249, 255]
            };
            let emphasis = 1. - moves::ease(((t - release) / 0.20) as f32);
            let ink = moves::blend(base, self.colors.0, emphasis);
            let past = moves::ease(((t - beat.end) / 0.3) as f32);
            let ink = moves::blend(ink, [176, 196, 225, 255], past * 0.65);
            for (i, c) in chars.by_ref().take(motion.width) {
                let Some(letter) = motion.letter(i - first, c) else {
                    continue;
                };
                let color = faded(ink, self.gain * letter.power);
                // Four bits encode a continuous upward drift of up to 14/64
                // of a row. The shader interpolates adjacent source pixels.
                let (mx, my) = self.offset(&letter);
                let lift = (letter.lift * 64.)
                    .round()
                    .clamp(0., if scale == 2 { 14. } else { 8. }) as u8;
                for dy in 0..scale {
                    for dx in 0..scale {
                        let quadrant = if scale == 2 { 4 + dx + dy * 2 } else { 0 };
                        self.write(
                            (r.x + (i * scale) % r.width + dx) as i32 + mx,
                            (r.y + (i * scale) / r.width + dy) as i32 + my,
                            letter.glyph,
                            color,
                            quadrant as u8 | (lift << 4),
                        );
                    }
                }
            }
            first = end;
        }
    }
    fn offset(&self, letter: &moves::Letter) -> (i32, i32) {
        let dx = (letter.x * self.layer.cols as f32).round() as i32;
        let dy = letter.y * self.layer.rows as f32;
        (dx, dy.round() as i32)
    }
    fn poster(&mut self, beat: &Beat, face: Face, t: f64) {
        let r = self.rect;
        let art = beat.art.as_ref().expect("poster layout requires a banner");
        let (banner, mult) = match face {
            Face::Small => (&art.small, 1),
            Face::Poster(s) => (&art.wide, s),
            Face::Text(_) => unreachable!(),
        };
        let age = self.motion.age;
        let options = self.motion.options;
        let slam = options.entrance(self.motion.enter) == Enter::Slam;
        let zoom = if slam && options.style == Style::Wild {
            moves::slam_scale(age)
        } else {
            1.
        };
        let flash = if slam && options.style == Style::Wild {
            options.flash(age)
        } else {
            1.
        };
        let release = beat.spans[0].2;
        let power = self.gain * flash * (1. - 0.10 * moves::ease(((t - release) / 0.25) as f32));
        let w = (r.width as f64 * zoom).round() as usize;
        let h = (r.height as f64 * zoom).round() as usize;
        let left = r.x as i32 - (w - r.width) as i32 / 2;
        let top = r.y as i32 - (h - r.height) as i32 / 2;
        let mut motion = Motion {
            width: w * h,
            ..self.motion
        };
        motion.idle = moves::Idle::Still;
        for y in 0..h {
            let sy = y * banner.lines.len() / h;
            let v = y as f32 / h as f32;
            // FIGlet banners contain spaces and three-byte Unicode blocks.
            let mut chars = banner.lines[sy].chars();
            let mut col = 0;
            let mut glyph = chars.next().unwrap_or(' ');
            for x in 0..w {
                let sx = x * banner.width / w;
                while col < sx {
                    glyph = chars.next().unwrap_or(' ');
                    col += 1;
                }
                if glyph == ' ' {
                    continue;
                }
                let u = x as f32 / w as f32;
                let ink = moves::blend(self.colors.0, self.colors.1, u * 0.82 + v * 0.18);
                let mut ink = moves::blend(ink, [244, 255, 255, 255], (0.32 - v).max(0.));
                if slam && options.style == Style::Cinematic && age < 0.60 {
                    let band = (age as f32 * 2.7 - u - v * 0.16 + 0.20).abs();
                    let strength = if options.reduce_flashing { 0.14 } else { 0.26 };
                    ink = moves::blend(
                        ink,
                        [237, 255, 255, 255],
                        strength * moves::ease(1. - band / 0.36),
                    );
                }
                if mult == 2 && y % 2 == 1 {
                    ink = moves::light(ink, 0.94);
                }
                let index = match motion.enter {
                    Enter::Bloom => {
                        let d = (u - 0.5).hypot(v - 0.5);
                        ((0.5 + 0.707 * d) * motion.width as f32) as usize
                    }
                    _ => y * w + x,
                };
                let Some(letter) = motion.letter(index, glyph) else {
                    continue;
                };
                let (mx, my) = self.offset(&letter);
                let xx = left + x as i32 + mx;
                let yy = top + y as i32 + my;
                self.write(xx, yy, letter.glyph, faded(ink, power * letter.power), 0);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Settings,
        lyrics::{choreo, lrc},
        render::grid::Grid,
    };

    fn demo() -> choreo::Program {
        let l = lrc::parse(
            include_str!("../../assets/night-signal.lrc"),
            180.,
            lrc::Source::Embedded,
        )
        .unwrap();
        choreo::prepare(
            &l,
            "demo",
            &Settings::default().impact_words.into_iter().collect(),
        )
    }
    fn options(style: Style) -> Options {
        Options {
            style,
            reduce_motion: false,
            reduce_flashing: true,
        }
    }
    #[test]
    fn scene_title_moves_settle_and_respect_safe_rows() {
        let program = choreo::title("Skylight", "Test artist");
        let score = program.score(Style::Cinematic);
        for scene in crate::scenes::Kind::ALL {
            let mut stage = Stage {
                scene: Some(scene),
                ..Default::default()
            };
            let render = |stage: &mut Stage, t, reduce_motion| {
                let mut layer = Grid::new(150, 45).lyrics;
                stage.draw(
                    &mut layer,
                    score,
                    t,
                    &[],
                    Options {
                        reduce_motion,
                        ..options(score.style)
                    },
                    &[],
                );
                assert!(
                    layer.cells[..600]
                        .iter()
                        .chain(&layer.cells[41 * 150..])
                        .all(|c| c.glyph == 0)
                );
                layer.cells
            };
            let held = render(&mut stage, 1., false);
            assert!(held.iter().any(|c| c.glyph != 0));
            for t in [0.15, 0.43, 3.4] {
                assert_ne!(held, render(&mut stage, t, false));
                render(&mut stage, t, true);
            }
            assert_eq!(held, render(&mut stage, 1., false));
            assert!(render(&mut stage, 4., false).iter().all(|c| c.glyph == 0))
        }
    }
    #[test]
    fn phrases_reveal_one_word_at_a_time_and_ease_in() {
        let p = demo();
        let score = p.score(Style::Cinematic);
        let mut stage = Stage::default();
        let mut layer = Grid::new(150, 45).lyrics;
        stage.layout(&layer, score, &[], 1);
        let r = stage.layouts[0].as_ref().unwrap().pieces[0].rect;
        let mut sample = |time, ch| {
            layer.cells.fill(Cell::default());
            stage.draw(&mut layer, score, time, &[], options(score.style), &[]);
            layer.cells[r.y * layer.cols + r.x + ch * r.height]
        };
        // The second word starts at 1.14 s, even though both share a chunk.
        assert_eq!(sample(1.10, 5).glyph, 0, "second word arrived too early");
        let brightness = [0.70, 0.75, 0.80, 0.85, 0.95].map(|t| {
            let fg = sample(t, 0).fg;
            u16::from(fg[1]) * u16::from(fg[3]) / 255
        });
        assert!(
            brightness.windows(2).all(|w| w[0] <= w[1]),
            "{brightness:?}"
        );
        assert!(
            brightness[1] > 0 && brightness[1] < brightness[2] && brightness[2] < brightness[4],
            "{brightness:?}"
        );
        assert!(sample(1.31, 5).fg[1] > 190);
    }

    #[test]
    fn whole_song_respects_order_margins_and_dock() {
        let program = demo();
        for (cols, rows) in [(60, 20), (150, 45), (240, 67)] {
            let mut layer = Grid::new(cols, rows).lyrics;
            let mut stage = Stage::default();
            for style in Style::ALL {
                let score = program.score(style);
                stage.layout(&layer, score, &[], score.phrases.len());
                for (i, layout) in stage.layouts.iter().enumerate() {
                    let l = layout.as_ref().unwrap();
                    assert_eq!(l.pieces.len(), score.phrases[i].beats.len());
                    assert!(l.area.y >= 4 && bottom(l.area) <= rows - 4 && right(l.area) <= cols);
                    for pair in l.pieces.windows(2) {
                        let (a, b) = (pair[0].rect, pair[1].rect);
                        assert!(bottom(a) < b.y || (a.y == b.y && right(a) < b.x));
                    }
                    if i > 0 && score.phrases[i - 1].until > score.phrases[i].start - choreo::LEAD {
                        let prev = stage.layouts[i - 1].as_ref().unwrap();
                        let (a, b) = (prev.area, l.area);
                        assert!(
                            bottom(a) < b.y || bottom(b) < a.y || right(a) < b.x || right(b) < a.x,
                            "{cols} {style:?} {i} {a:?} {b:?}"
                        );
                    }
                }
                for frame in 0..(180 * 30) {
                    let t = frame as f64 / 30.;
                    assert!(score.visible(t).len() <= 2);
                    if cols == 150 {
                        layer.cells.fill(Cell::default());
                        stage.draw(&mut layer, score, t, &[], options(style), &[]);
                        assert!(
                            layer.cells[..4 * cols]
                                .iter()
                                .chain(&layer.cells[(rows - 4) * cols..])
                                .all(|c| c.glyph == 0)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn seek_back_rebuilds_identical_frame_and_gap_counts_down() {
        let p = demo();
        let score = p.score(Style::Cinematic);
        let mut layer = Grid::new(150, 45).lyrics;
        let mut stage = Stage::default();
        let mut frame = |t| {
            layer.cells.fill(Cell::default());
            stage.draw(&mut layer, score, t, &[], options(score.style), &[]);
            layer.cells.clone()
        };
        let first = frame(3.4);
        assert!(first.iter().any(|c| c.glyph != 0));
        assert!(frame(46.).iter().all(|c| c.glyph == 0));
        assert_eq!(
            frame(47.)
                .iter()
                .filter(|c| c.glyph == crate::render::atlas::glyph('·'))
                .count(),
            3
        );
        frame(176.);
        assert_eq!(frame(3.4), first);
    }

    #[test]
    fn long_unspaced_text_wraps_and_keeps_its_glyphs() {
        let program = choreo::title("雪の夜雪の夜雪の夜雪の夜雪の夜雪の夜雪の夜", "");
        let mut layer = Grid::new(12, 14).lyrics;
        let style = Style::Cinematic;
        Stage::default().draw(
            &mut layer,
            program.score(style),
            1.,
            &[],
            options(style),
            &['の', '夜', '雪'],
        );
        assert_eq!(
            layer.cells.iter().filter(|c| c.glyph >= OVERFLOW).count(),
            21
        );
    }

    #[test]
    fn preferred_zone_and_text_fallback() {
        let p = demo();
        let score = p.score(Style::Cinematic);
        let mut stage = Stage::default();
        let zone = Rect {
            x: 10,
            y: 6,
            width: 110,
            height: 25,
        };
        stage.layout(&Grid::new(200, 60).lyrics, score, &[zone], 1);
        let first = stage.layouts[0].as_ref().unwrap();
        assert_eq!(intersection(first.area, zone), Some(first.area));
        assert_eq!(first.pieces[1].face, Face::Poster(2));
        stage.layout(&Grid::new(40, 12).lyrics, score, &[], 1);
        assert!(matches!(
            stage.layouts[0].as_ref().unwrap().pieces[1].face,
            Face::Text(_)
        ));
    }
}
