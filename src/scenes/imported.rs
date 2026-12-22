mod source;
use super::{
    SceneCtx,
    ambient::{BRIGHT, MINT, hash, ink, tint},
};
use crate::{
    ascii::convert::{Tile, Tone, convert},
    config::Style,
    render::{
        atlas::glyph,
        grid::{Cell, GridLayer},
    },
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use source::Source;
pub use source::{Entry, Input, catalog};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Instant,
};

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub tone: Tone,
    pub shimmer: i16,
    pub breath: i16,
    pub depth: i16,
    pub weather: u8,
    pub amount: i16,
    pub sparkle: i16,
    pub wind: i16,
    pub glitch: i16,
}
impl Recipe {
    pub fn album() -> Self {
        Self {
            tone: Tone {
                framing: 2,
                ..Default::default()
            },
            shimmer: 25,
            breath: 70,
            depth: 65,
            sparkle: 15,
            ..Default::default()
        }
    }
}
#[derive(PartialEq, Eq, Clone)]
struct Key {
    id: String,
    w: usize,
    h: usize,
    tone: Tone,
    tint: [u8; 3],
}
struct Film {
    frames: Vec<Vec<Tile>>,
    ends: Vec<u64>,
}
impl Film {
    fn frame(&self, ms: u64, reduced_motion: bool, reduced_flashing: bool) -> &[Tile] {
        let time = if reduced_motion || reduced_flashing {
            0
        } else {
            ms % self.ends.last().unwrap()
        };
        &self.frames[self.ends.partition_point(|&v| v <= time)]
    }
}
enum Job {
    Render(u64, Key, Input),
    Save(Entry, bool),
    Relocate(String, bool),
    Purge(String),
    Clear,
}
pub enum Event {
    Saved(Entry),
    Moved(String, Option<String>),
    Failed(String),
}
enum Reply {
    Render(u64, Result<Film>),
    Action(Result<Event>),
}

#[derive(Default)]
struct Worker {
    cached: Option<(String, Source)>,
}
impl Worker {
    fn render(&mut self, key: &Key, input: &Input, current: impl Fn() -> bool) -> Result<Film> {
        let start = Instant::now();
        if !matches!(&self.cached,Some((id,_)) if *id==key.id) {
            self.cached = None;
            self.cached = Some((key.id.clone(), Source::load(&key.id, input)?));
        }
        let source = &self.cached.as_ref().unwrap().1;
        ensure!(
            source.frames.len() * key.w * key.h * size_of::<Tile>() <= 80 * 1024 * 1024,
            "Too many frames for this grid. Increase font size."
        );
        let mut frames = Vec::new();
        let mut ends = Vec::new();
        let mut time = 0;
        for (img, delay) in source.frames.iter().zip(&source.delays) {
            ensure!(current(), "Preview replaced");
            frames.push(convert(img, key.w, key.h, key.tone, key.tint));
            time += u64::from(*delay);
            ends.push(time);
        }
        tracing::info!(
            frames = frames.len(),
            cols = key.w,
            rows = key.h,
            ms = start.elapsed().as_millis(),
            "Image ready"
        );
        Ok(Film { frames, ends })
    }
    fn apply(&mut self, job: Job) -> Result<Event> {
        match job {
            Job::Save(entry, new) => {
                let (_, src) = self
                    .cached
                    .as_ref()
                    .filter(|p| p.0 == entry.id)
                    .context("Preview unavailable")?;
                src.save(&entry, new)?;
                Ok(Event::Saved(entry))
            }
            Job::Relocate(id, archive) => {
                let new_id = source::relocate(&id, archive)?;
                self.cached = None;
                Ok(Event::Moved(id, Some(new_id)))
            }
            Job::Purge(id) => {
                source::purge(&id)?;
                self.cached = None;
                Ok(Event::Moved(id, None))
            }
            _ => unreachable!(),
        }
    }
}

pub struct Player {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Reply>,
    version: Arc<AtomicU64>,
    key: Option<Key>,
    film: Option<Film>,
    start: f64,
    pub error: Option<String>,
    clock: f32,
    gaze: (f32, f32),
}
impl Default for Player {
    fn default() -> Self {
        let (tx, jobs) = mpsc::channel();
        let (send, rx) = mpsc::channel();
        let version = Arc::new(AtomicU64::new(0));
        let latest = version.clone();
        std::thread::spawn(move || {
            let mut worker = Worker::default();
            for job in jobs {
                let reply = match job {
                    Job::Render(v, key, input) => {
                        let current = || latest.load(Ordering::Relaxed) == v;
                        if !current() {
                            continue;
                        }
                        let result = worker.render(&key, &input, current);
                        if !current() {
                            continue;
                        }
                        Reply::Render(v, result)
                    }
                    Job::Clear => {
                        worker.cached = None;
                        continue;
                    }
                    action => Reply::Action(worker.apply(action)),
                };
                if send.send(reply).is_err() {
                    break;
                }
            }
        });
        Self {
            tx,
            rx,
            version,
            key: None,
            film: None,
            error: None,
            start: 0.,
            clock: 0.,
            gaze: (0., 0.),
        }
    }
}
impl Player {
    pub fn clear(&mut self) {
        if self.key.take().is_some() {
            self.version.fetch_add(1, Ordering::Relaxed);
            self.error = None;
            self.film = None;
            let _ = self.tx.send(Job::Clear);
        }
    }
    pub fn ready(&self, id: &str) -> bool {
        if self.key.as_ref().is_none_or(|k| k.id != id) {
            return false;
        }
        self.film.is_some() && self.error.is_none()
    }
    pub fn count(&self) -> usize {
        self.film.as_ref().map_or(0, |f| f.frames.len())
    }
    pub fn poll(&mut self, t: f64) -> Option<Event> {
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Render(v, res) if v == self.version.load(Ordering::Relaxed) => match res {
                    Ok(film) => {
                        if self.film.is_none() {
                            self.start = t
                        }
                        self.film = Some(film);
                    }
                    Err(e) => {
                        self.film = None;
                        self.error = Some(e.to_string());
                    }
                },
                Reply::Action(result) => {
                    return Some(result.unwrap_or_else(|e| Event::Failed(e.to_string())));
                }
                _ => {}
            }
        }
        None
    }
    pub fn save(&self, entry: Entry, new: bool) {
        let _ = self.tx.send(Job::Save(entry, new));
    }
    pub fn relocate(&self, id: String, archive: bool) {
        let _ = self.tx.send(Job::Relocate(id, archive));
    }
    pub fn purge(&self, id: String) {
        let _ = self.tx.send(Job::Purge(id));
    }
    pub fn draw(
        &mut self,
        out: &mut GridLayer,
        ctx: &SceneCtx<'_>,
        id: &str,
        input: &Input,
        r: Recipe,
        settings: &crate::config::Settings,
    ) -> bool {
        let tint = if r.tone.mono {
            settings.theme.tint(settings.accent)
        } else {
            [255; 3]
        };
        let speed = settings.motion.speed();
        let (w, h) = (out.cols, out.rows);
        if w * h == 0 {
            return false;
        }
        if self.key.as_ref().is_none_or(|k| {
            k.id != id || k.w != w || k.h != h || k.tone != r.tone || k.tint != tint
        }) {
            if self
                .key
                .as_ref()
                .is_none_or(|k| k.id != id || k.w != w || k.h != h)
            {
                self.film = None
            }
            self.error = None;
            let key = Key {
                id: id.into(),
                w,
                h,
                tone: r.tone,
                tint,
            };
            let v = self.version.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = self.tx.send(Job::Render(v, key.clone(), input.clone()));
            self.key = Some(key);
        }
        let Some(film) = &self.film else { return false };
        let frame = film.frame(
            ((ctx.t - self.start) * 1000.) as u64,
            ctx.reduce_motion,
            ctx.reduce_flashing,
        );
        let power = match ctx.style {
            Style::Calm => 0.32,
            Style::Cinematic => 0.78,
            Style::Wild => 1.,
        };
        let step = ctx.dt.clamp(0., 0.1) * speed * power;
        if !ctx.reduce_motion {
            self.clock += step;
        }
        let (gx, gy) = ctx.cursor.map_or((0., 0.), |(x, y)| {
            (2. * x / w as f32 - 1., 2. * y / h as f32 - 1.)
        });
        let ease = 1. - (-step * 9.).exp();
        self.gaze.0 += (gx - self.gaze.0) * ease;
        self.gaze.1 += (gy - self.gaze.1) * ease;
        let motion = Motion {
            time: self.clock,
            power,
            gaze: self.gaze,
            soft: ctx.reduce_flashing,
            energy: ctx.intensity,
        };
        if ctx.reduce_motion
            || r == (Recipe {
                tone: r.tone,
                ..Default::default()
            })
        {
            for (cell, tile) in out.cells.iter_mut().zip(frame) {
                *cell = tile.cell
            }
        } else {
            motion.paint(out, frame, r)
        }
        true
    }
}
struct Motion {
    time: f32,
    power: f32,
    gaze: (f32, f32),
    soft: bool,
    energy: f32,
}
impl Motion {
    fn paint(&self, out: &mut GridLayer, tiles: &[Tile], r: Recipe) {
        let (w, h) = (out.cols, out.rows);
        let t = self.time;
        let strength = |n: i16| n.clamp(0, 100) as f32 * 0.01 * self.power;
        let light = 1. + 0.05 * strength(r.breath) * (1.3 * t).sin();
        let pulse = !self.soft && r.glitch > 0 && self.energy > 0.72 && (t * 2.).fract() < 0.14;
        for y in 0..h {
            let sway = (t * 1.6 + y as f32 * 0.18).sin()
                * 2.
                * strength(r.wind)
                * (1. - y as f32 / h as f32);
            let shift = if pulse && hash(y as i32 + (t * 2.) as i32) < 0.19 {
                strength(r.glitch) * 5.
            } else {
                0.
            };
            for x in 0..w {
                let i = y * w + x;
                let tile = &tiles[i];
                let z = tile.depth as f32 / 255. * strength(r.depth);
                let dx = 2. * z * self.gaze.0 + shift + if !tile.smooth { sway } else { 0. };
                let sx = (x as i32 + dx.round() as i32).clamp(0, w as i32 - 1) as usize;
                let sy =
                    (y as i32 + (z * self.gaze.1).round() as i32).clamp(0, h as i32 - 1) as usize;
                let c = &tiles[sy * w + sx];
                let mut cell = c.cell;
                if r.shimmer > 0
                    && c.smooth
                    && c.depth > 10
                    && hash(i as i32 + (t * 1.4) as i32 * 571) < 0.073 * strength(r.shimmer)
                {
                    if r.tone.ramp == 2 {
                        // Switching block density creates conspicuous holes on bright skies.
                        cell.fg = ink(cell.fg, BRIGHT, 0.16)
                    } else {
                        cell.glyph = c.neighbor
                    }
                }
                if r.breath > 0 {
                    for ch in &mut cell.fg[..3] {
                        *ch = (*ch as f32 * light) as u8
                    }
                }
                if !self.soft
                    && c.highlight
                    && r.sparkle > 0
                    && hash(i as i32 + (t * 4.) as i32 * 101) < 0.035 * strength(r.sparkle)
                {
                    if r.tone.ramp == 2 {
                        cell.fg = BRIGHT
                    } else {
                        cell = Cell::new('✦', BRIGHT, cell.bg)
                    }
                }
                out.cells[i] = cell;
            }
        }
        if r.weather > 0 && r.amount > 0 {
            let count = ((w * h) as f32 * strength(r.amount) * 0.039).ceil() as i32;
            for n in 0..count {
                let a = hash(n * 13 + 7);
                let b = hash(n * 31 + 9);
                let phase = t * (1. + a) + b * 37.;
                let wave = phase.sin();
                let (dx, dy, ch, color) = match r.weather {
                    1 => (
                        0.,
                        0.,
                        if wave > 0.85 { '*' } else { '·' },
                        tint(BRIGHT, 0.65 + 0.33 * wave),
                    ),
                    2 if n % 14 == 0 => (-phase * 14., phase * 4., '/', BRIGHT),
                    2 => continue,
                    3 => (wave * 2., phase * 1.7, '•', BRIGHT),
                    4 => (-phase * 2., phase * 9., '/', [90, 167, 224, 255]),
                    5 => (t * (2. + b), wave * 0.5, '~', BRIGHT),
                    6 => (
                        phase.cos() * 3.,
                        wave * 2.,
                        '·',
                        ink(MINT, [255, 221, 121, 255], 0.5 + wave * 0.5),
                    ),
                    _ => continue,
                };
                let x = (w as f32 * a + dx).rem_euclid(w as f32) as usize;
                let y = (h as f32 * b + dy).rem_euclid(h as f32) as usize % h;
                for j in 0..match r.weather {
                    2 => 6,
                    5 => 9,
                    _ => 1,
                } {
                    let row = if r.weather == 2 {
                        y.saturating_sub((j + 1) / 3)
                    } else {
                        y
                    };
                    let i = row * w + (x + j) % w;
                    if tiles[i].sky {
                        let cell = &mut out.cells[i];
                        if r.weather == 5 {
                            if cell.glyph <= 1 {
                                cell.glyph = glyph('·')
                            }
                            cell.fg = ink(cell.fg, color, 0.22)
                        } else if r.tone.ramp == 2 && cell.glyph > 1 {
                            cell.fg = ink(cell.fg, color, 0.65)
                        } else {
                            cell.glyph = glyph(if j == 0 { ch } else { '·' });
                            cell.fg = tint(color, 1. - j as f32 * 0.14)
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn timed_frames_freeze_and_loop() {
    let f = Film {
        frames: vec![vec![Tile::default()], vec![Tile::default(); 2]],
        ends: vec![40, 210],
    };
    assert_eq!(f.frame(39, false, false).len(), 1);
    assert_eq!(f.frame(40, false, false).len(), 2);
    for fps in [30, 240] {
        for tick in 0..fps * 2 {
            for (motion, flashing) in [(true, false), (false, true), (true, true)] {
                assert_eq!(f.frame(tick * 1000 / fps, motion, flashing).len(), 1);
            }
        }
    }
    assert_eq!(f.frame(210, false, false).len(), 1);
}
