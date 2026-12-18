mod accents;
mod cache;
mod carousel;
mod choreo;
mod genius;
mod lrc;
mod lrclib;
mod moves;
mod netease;
mod stage;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
struct Query {
    title: String,
    artist: String,
    album: String,
    duration: f64,
}
#[derive(Serialize, Deserialize, Debug)]
enum Payload {
    Synced(String),
    Plain(String, f64),
    Instrumental,
}
trait LyricsProvider {
    async fn fetch(&mut self, q: &Query) -> Result<Option<Payload>>;
}
use crate::{
    media::{Media, TrackInfo},
    render::grid::{Cell, GridLayer},
    ui::widgets::{DIM, MINT, WHITE, centered},
};
use lrc::{Lyrics, Source};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

enum View {
    Idle,
    Loading,
    Ready(Lyrics),
    Missing,
    Instrumental,
}
impl View {
    fn from_payload(value: Option<&Payload>, duration: f64) -> Self {
        let lyrics = match value {
            Some(Payload::Instrumental) => return Self::Instrumental,
            Some(Payload::Synced(text)) => lrc::parse(text, duration, Source::Lrclib),
            Some(Payload::Plain(text, length)) => lrc::plain(text, *length),
            None => None,
        };
        lyrics.map_or(Self::Missing, Self::Ready)
    }
}

fn query(track: &TrackInfo) -> Option<Query> {
    let mut title = track.title.trim();
    let mut artist = track.artist.trim().trim_end_matches(" - Topic").trim_end();
    for delimiter in [" - ", " – ", " — ", " | ", " : ", " • ", " // "] {
        if let Some((by, name)) = title.split_once(delimiter) {
            let primary = by.split([',', '&']).next().unwrap_or(by).trim();
            if artist.is_empty()
                || lrclib::normalized(by.trim()) == lrclib::normalized(artist)
                || lrclib::normalized(primary) == lrclib::normalized(artist)
            {
                title = name.trim();
                if artist.is_empty() {
                    artist = primary;
                }
                break;
            }
        }
    }
    // Accept artist prefixes with an unspaced dash on video uploads.
    if !artist.is_empty()
        && let Some(prefix) = title.get(..artist.len())
        && prefix.eq_ignore_ascii_case(artist)
    {
        let rest = title[artist.len()..].trim_start();
        if let Some(name) = rest.strip_prefix(['-', '–', '—', ':', '|']) {
            title = name.trim();
        }
    }
    if artist.is_empty() || title.is_empty() || title.len() > 512 || artist.len() > 512 {
        return None;
    }
    Some(Query {
        title: title.into(),
        artist: artist.into(),
        album: track.album.trim().into(),
        duration: track.duration,
    })
}

// Playback metadata may gain a "Topic" suffix or a video title prefix.
// Keep the adjustment attached to the same recording as the lyric sheet.
pub(crate) fn recording_key(track: &TrackInfo) -> Option<String> {
    let key = lrclib::key(&query(track)?);
    key.split('|')
        .take(2)
        .all(|part| !part.is_empty())
        .then_some(key)
}

async fn lookup(
    q: &Query,
    key: String,
    cache: Option<&cache::Cache>,
    api: Option<&mut impl LyricsProvider>,
    secondary: bool,
) -> View {
    let mut view = if let Some(hit) = cache.and_then(|c| c.read(&key)) {
        View::from_payload(hit.as_ref(), q.duration)
    } else {
        let Some(api) = api else { return View::Missing };
        let Ok(payload) = api.fetch(q).await else {
            tracing::warn!(secondary, "Lyrics service unavailable");
            return View::Missing;
        };
        let view = View::from_payload(payload.as_ref(), q.duration);
        if let Some(cache) = cache
            && let Err(error) = cache.put(key, payload)
        {
            tracing::warn!(%error,"Cannot cache lyrics");
        }
        view
    };
    if secondary && let View::Ready(ref mut l) = view {
        l.source = Source::Netease;
    }
    view
}

async fn load(
    track: &TrackInfo,
    cache: Option<&cache::Cache>,
    api: Option<&mut impl LyricsProvider>,
    backup: Option<&mut impl LyricsProvider>,
) -> View {
    if let Some(text) = track.embedded_lrc {
        return lrc::parse(text, track.duration, Source::Embedded)
            .map_or(View::Missing, View::Ready);
    }
    let Some(q) = query(track) else {
        return View::Missing;
    };
    let key = lrclib::key(&q);
    let primary = lookup(&q, key.clone(), cache, api, false).await;
    if matches!(&primary,View::Ready(l) if l.synced) || matches!(primary, View::Instrumental) {
        return primary;
    }
    let second = lookup(&q, format!("netease|{key}"), cache, backup, true).await;
    match second {
        View::Ready(l) if l.synced || matches!(primary, View::Missing) => View::Ready(l),
        _ => primary,
    }
}

type Job = (u64, Option<TrackInfo>, bool);
struct Answer {
    id: u64,
    view: Arc<View>,
    extra: Arc<[char]>,
    program: Option<Arc<choreo::Program>>,
}
fn symbols(view: &View, track: &TrackInfo) -> Arc<[char]> {
    use crate::render::atlas::{EXTRA_LIMIT, glyph};
    let mut chars = std::collections::BTreeSet::new();
    if let View::Ready(lyrics) = view {
        for c in lyrics
            .lines
            .iter()
            .flat_map(|l| &l.words)
            .flat_map(|w| w.text.chars())
            .map(display)
        {
            if !c.is_ascii() && glyph(c) == glyph('?') {
                chars.insert(c);
                if chars.len() == EXTRA_LIMIT {
                    break;
                }
            }
        }
    } else if matches!(view, View::Instrumental | View::Missing) {
        for c in track
            .title
            .chars()
            .take(44)
            .chain(track.artist.chars().take(44))
            .map(display)
        {
            if !c.is_ascii() && glyph(c) == glyph('?') {
                chars.insert(c);
            }
        }
    }
    chars.into_iter().collect()
}
async fn worker(
    mut rx: watch::Receiver<Job>,
    tx: watch::Sender<Answer>,
    offline: bool,
    netease_enabled: bool,
    impact: std::collections::HashSet<String>,
) {
    let cache = cache::Cache::system();
    let mut enabled = netease_enabled;
    let mut backup = if netease_enabled && !offline {
        netease::Netease::new().ok()
    } else {
        None
    };
    let mut api = if offline {
        None
    } else {
        lrclib::Lrclib::new().ok()
    };
    while rx.changed().await.is_ok() {
        let (generation, track, requested) = rx.borrow_and_update().clone();
        if enabled != requested {
            enabled = requested;
            if let Err(error) = crate::config::Settings::save_provider(enabled) {
                tracing::warn!(%error,"Provider preference only changed for this session");
            }
            if enabled && !offline && backup.is_none() {
                backup = netease::Netease::new().ok();
            }
        }
        let Some(track) = track else {
            continue;
        };
        tokio::select! {
            biased;
            changed=rx.changed()=>{
                if changed.is_err(){break;}
                rx.mark_changed();
            }
            view=async {
                if !offline {tokio::time::sleep(Duration::from_millis(250)).await;}
                load(&track,cache.as_ref(),api.as_mut(),backup.as_mut().filter(|_|enabled)).await
            }=>{
                if let View::Ready(l)=&view{
                    tracing::info!(source=?l.source,language=?l.language,synced=l.synced,lines=l.lines.len(),word_timing=l.lines.iter().flat_map(|line|&line.words).any(|word|word.timed),"Lyrics ready");
                }
                let extra=symbols(&view,&track);
                let key=format!("{}|{}|{:.0}",track.artist,track.title,track.duration);
                let program=match &view{
                    View::Ready(l)=>Some(choreo::prepare(l,&key,&impact)),
                    View::Instrumental | View::Missing if !track.title.trim().is_empty()=>Some(choreo::title(&track.title,&track.artist)),
                    _=>None,
                }.map(Arc::new);
                if tx.send(Answer{id:generation,view:Arc::new(view),extra,program}).is_err(){break;}
            }
        }
    }
}

pub struct Viewer {
    pub netease_enabled: bool,
    pub offline: bool,
    request: u64,
    carousel: carousel::Carousel,
    program: Option<Arc<choreo::Program>>,
    stage: stage::Stage,
    intro: Option<f64>,
    pub options: moves::Options,
    timing_view: bool,
    jobs: watch::Sender<Job>,
    ready: watch::Receiver<Answer>,
    generation: u64,
    view: Arc<View>,
    pub loaded: Arc<[char]>,
    pub wanted: Arc<[char]>,
}
impl Viewer {
    pub fn new(offline: bool, settings: &crate::config::Settings) -> Result<Self> {
        let (jobs, rx) = watch::channel((0, None, settings.netease_enabled));
        let (tx, ready) = watch::channel(Answer {
            id: 0,
            view: Arc::new(View::Idle),
            extra: Arc::default(),
            program: None,
        });
        let netease_enabled = settings.netease_enabled;
        let impact = settings
            .impact_words
            .iter()
            .map(|s| s.to_lowercase())
            .collect();
        std::thread::Builder::new()
            .name("lyrics".into())
            .spawn(move || {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt.block_on(worker(rx, tx, offline, netease_enabled, impact)),
                    Err(error) => tracing::warn!(%error,"Lyrics worker unavailable"),
                }
            })?;
        Ok(Self {
            netease_enabled,
            offline,
            request: 0,
            carousel: carousel::Carousel::default(),
            program: None,
            stage: stage::Stage::default(),
            intro: None,
            timing_view: false,
            options: moves::Options {
                style: settings.lyric_style,
                reduce_flashing: settings.reduce_flashing,
                reduce_motion: settings.reduce_motion,
            },
            jobs,
            ready,
            generation: 0,
            view: Arc::new(View::Idle),
            loaded: Arc::default(),
            wanted: Arc::default(),
        })
    }
    pub fn toggle_provider(&mut self) {
        if !self.offline {
            self.netease_enabled = !self.netease_enabled;
            self.generation = u64::MAX;
        }
    }
    pub fn poll(&mut self, m: &Media) {
        if m.generation() != self.generation {
            self.generation = m.generation();
            self.program = None;
            self.carousel = carousel::Carousel::default();
            self.intro = None;
            self.stage = stage::Stage::default();
            self.view = Arc::new(if m.track().is_some() {
                View::Loading
            } else {
                View::Idle
            });
            self.request = self.request.wrapping_add(1);
            self.jobs
                .send_replace((self.request, m.track().cloned(), self.netease_enabled));
        }
        if self.ready.has_changed().unwrap_or(false) {
            let answer = self.ready.borrow_and_update();
            if answer.id == self.request {
                self.view = answer.view.clone();
                self.wanted = answer.extra.clone();
                self.program = answer.program.clone();
            }
        } else if self.jobs.is_closed() && matches!(*self.view, View::Loading) {
            self.view = Arc::new(View::Missing);
        }
    }
    pub fn badge(&self, t: f64) -> &'static str {
        match &*self.view {
            View::Loading => {
                ["| lyrics", "/ lyrics", "- lyrics", "\\ lyrics"][(t * 7.) as usize % 4]
            }
            View::Ready(lyrics) if !lyrics.synced => "unsynced  ↑ ↓",
            View::Instrumental => "instrumental",
            _ => "",
        }
    }
    pub fn control(&mut self, key: winit::keyboard::KeyCode) -> Option<String> {
        use winit::keyboard::KeyCode::*;
        let option = &mut self.options;
        Some(match key {
            KeyC => {
                option.style = option.style.next();
                format!("Style  ·  {}", option.style.label())
            }
            KeyM => {
                option.reduce_motion = !option.reduce_motion;
                format!(
                    "Reduce motion  ·  {}",
                    if option.reduce_motion { "On" } else { "Off" }
                )
            }
            KeyR => {
                option.reduce_flashing = !option.reduce_flashing;
                format!(
                    "Reduce flashing  ·  {}",
                    if option.reduce_flashing { "On" } else { "Off" }
                )
            }
            F2 => {
                self.timing_view = !self.timing_view;
                if self.timing_view {
                    "Timing view".into()
                } else {
                    "Lyric Stage".into()
                }
            }
            _ => return None,
        })
    }
    pub fn scroll(&mut self, delta: i32, clock: f64) {
        if matches!(&*self.view,View::Ready(l) if !l.synced) {
            self.carousel.step(delta, clock);
        }
    }
    pub fn carousel_visible(&self) -> bool {
        matches!(&*self.view,View::Ready(l) if !self.timing_view || !l.synced)
    }
    pub fn intensity(&self, t: Option<f64>) -> f32 {
        if matches!(*self.view, View::Instrumental) {
            return 0.5;
        }
        match (t, &self.program) {
            (Some(t), Some(p)) if matches!(*self.view, View::Ready(_)) => {
                p.intensity(t, self.options.style)
            }
            _ => 0.,
        }
    }
    pub fn draw(
        &mut self,
        layer: &mut GridLayer,
        time: Option<f64>,
        clock: f64,
        zones: &[crate::scenes::Rect],
    ) {
        let Some(mut t) = time else { return };
        if layer.rows < 10 || layer.cols < 10 {
            return;
        }
        if let View::Ready(l) = &*self.view {
            if self.timing_view && l.synced {
                if let Some(line) = l.at(t) {
                    draw_line(layer, line, t, &self.loaded);
                }
            } else {
                let emphasis = self
                    .program
                    .as_ref()
                    .map_or(&[][..], |p| p.score(self.options.style).emphasis.as_slice());
                self.carousel.draw(
                    layer,
                    l,
                    if l.synced { t } else { clock },
                    self.options,
                    &self.loaded,
                    emphasis,
                );
            }
            return;
        }
        if matches!(*self.view, View::Missing | View::Instrumental) {
            t = clock - *self.intro.get_or_insert(clock);
            if t > 4. || self.program.is_none() {
                if matches!(*self.view, View::Missing) {
                    centered(
                        layer,
                        layer.rows / 2,
                        "  No lyrics found for this one.  ",
                        DIM,
                    );
                }
                return;
            }
        }
        if let Some(program) = &self.program {
            let score = program.score(self.options.style);
            let options = moves::Options {
                style: score.style,
                ..self.options
            };
            self.stage
                .draw(layer, score, t, zones, options, &self.loaded);
        }
    }
}

fn display(c: char) -> char {
    match c {
        '’' | '‘' => '\'',
        '“' | '”' => '"',
        '–' => '—',
        '…' => '·',
        c if c.is_control() => ' ',
        c => c,
    }
}

fn draw_line(layer: &mut GridLayer, line: &lrc::Line, t: f64, extra: &[char]) {
    if layer.cols < 10 || layer.rows < 10 {
        return;
    }
    let width = layer.cols - 6;
    let mut rows = Vec::new();
    let (mut start, mut length) = (0, 0);
    for (i, word) in line.words.iter().enumerate() {
        let len = word.text.chars().count().min(width);
        if length + len > width {
            rows.push((&line.words[start..i], length - 1));
            start = i;
            length = 0;
        }
        length += len + 1;
    }
    if length > 0 {
        rows.push((&line.words[start..], length - 1));
    }
    let active = rows
        .iter()
        .rposition(|(row, _)| row[0].start <= t)
        .unwrap_or(0);
    let count = rows.len().min((layer.rows - 6) / 2).min(3);
    let first = active.saturating_sub(count / 2).min(rows.len() - count);
    for (index, (words, len)) in rows[first..first + count].iter().enumerate() {
        let y = layer.rows / 2 + index * 2 + 1 - count;
        let mut x = (layer.cols - len) / 2;
        let base = y * layer.cols;
        let dark = [7, 12, 25, 255];
        layer.cells[base + x - 2..base + x + len + 2].fill(Cell::new(' ', WHITE, dark));
        for word in *words {
            let active = line.words.iter().all(|w| w.timed) && t >= word.start && t < word.end;
            let (fg, bg) = if active { (dark, MINT) } else { (WHITE, dark) };
            for ch in word.text.chars().take(width) {
                let c = display(ch);
                let mut cell = Cell::new(c, fg, bg);
                if !c.is_ascii()
                    && let Ok(idx) = extra.binary_search(&c)
                {
                    cell.glyph = crate::render::atlas::OVERFLOW + idx as u16;
                }
                layer.cells[base + x] = cell;
                x += 1;
            }
            x += 1;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::grid::Grid;

    fn track() -> TrackInfo {
        TrackInfo {
            source: "test".into(),
            title: "Signal (Official Audio)".into(),
            artist: "Studio - Topic".into(),
            album: String::new(),
            duration: 180.,
            embedded_lrc: None,
        }
    }

    #[test]
    fn highlight_follows_seek_boundaries_and_clears_on_gaps() {
        let l = lrc::parse(
            "[00:00]<00:00>one <00:02>two\n[00:04]\n[00:09]back",
            180.,
            Source::Embedded,
        )
        .unwrap();
        for (t, x) in [(2., 4), (0., 0), (3.99, 4), (1., 0)] {
            let mut layer = Grid::new(61, 20).lyrics;
            draw_line(&mut layer, l.at(t).unwrap(), t, &[]);
            let i = 61 * 10 + 27;
            assert_eq!(layer.cells[i + x].bg, MINT);
            assert_ne!(layer.cells[i + 4 - x].bg, MINT);
        }
        assert!(l.at(4.).is_none());
    }

    #[test]
    fn overflow_glyphs_and_small_layout() {
        let lyrics = lrc::parse("[00:00]Écho 雪の夜 안녕", 30., Source::Embedded).unwrap();
        let view = View::Ready(lyrics);
        let extra = symbols(&view, &track());
        assert!(extra.contains(&'雪') && extra.contains(&'É'));
        let mut instrumental = track();
        instrumental.title = "雪の夜".into();
        assert!(symbols(&View::Instrumental, &instrumental).contains(&'雪'));
        let atlas = crate::render::atlas::Atlas::with_symbols(14, extra.clone()).unwrap();
        let View::Ready(l) = view else { unreachable!() };
        for width in 10..65 {
            let mut layer = Grid::new(width, 12).lyrics;
            draw_line(&mut layer, &l.lines[0], 3., &atlas.symbols);
            assert!(
                layer
                    .cells
                    .iter()
                    .any(|c| c.glyph >= crate::render::atlas::OVERFLOW)
            );
        }
    }
    struct Fake {
        calls: usize,
        offline: bool,
    }
    impl LyricsProvider for Fake {
        async fn fetch(&mut self, q: &Query) -> Result<Option<Payload>> {
            self.calls += 1;
            assert_eq!(q.artist, "Studio");
            if self.offline {
                anyhow::bail!("disconnected")
            }
            Ok(Some(Payload::Synced("[00:00]signal".into())))
        }
    }
    #[tokio::test]
    async fn offline_failures_do_not_poison_cache() {
        let track = track();
        let cache = cache::Cache(
            std::env::temp_dir().join(format!("glyphwave-test-positive-{}", std::process::id())),
        );
        let mut api = Fake {
            calls: 0,
            offline: true,
        };
        assert!(matches!(
            load(&track, Some(&cache), Some(&mut api), None::<&mut Fake>).await,
            View::Missing
        ));
        api.offline = false;
        assert!(matches!(
            load(&track, Some(&cache), Some(&mut api), None::<&mut Fake>).await,
            View::Ready(_)
        ));
        assert!(matches!(
            load(&track, Some(&cache), None::<&mut Fake>, None::<&mut Fake>).await,
            View::Ready(_)
        ));
        assert_eq!(api.calls, 2);
        std::fs::remove_file(cache.path(&lrclib::key(&query(&track).unwrap()))).unwrap();
        std::fs::remove_dir(cache.0).unwrap();
    }
    #[test]
    fn artist_prefixes_are_removed_only_for_the_matching_artist() {
        let mut t = track();
        for title in [
            "Studio—Signal",
            "Studio, Friend - Signal",
            "Studio – Signal (Official Music Video)",
        ] {
            t.title = title.into();
            assert_eq!(recording_key(&t).unwrap(), "studio|signal|180");
        }
        t.title = "Another - Signal".into();
        assert_eq!(query(&t).unwrap().title, "Another - Signal");
    }

    #[tokio::test]
    async fn secondary_provider_respects_primary_hits_and_cache() {
        let t = track();
        let key = recording_key(&t).unwrap();
        let cache =
            cache::Cache(std::env::temp_dir().join(format!("gw-backup-{}", std::process::id())));
        let mut fake = Fake {
            calls: 0,
            offline: false,
        };
        let mut primary = Fake {
            calls: 0,
            offline: false,
        };
        let first = load(&t, None, Some(&mut primary), Some(&mut fake)).await;
        assert!(matches!(first,View::Ready(l) if l.source==Source::Lrclib));
        assert_eq!(fake.calls, 0);
        cache
            .put(key.clone(), Some(Payload::Plain("a\nb".into(), 180.)))
            .unwrap();
        fake.offline = true;
        let result = load(&t, Some(&cache), Some(&mut primary), Some(&mut fake)).await;
        assert!(matches!(result,View::Ready(l) if !l.synced));
        fake.offline = false;
        let result = load(&t, Some(&cache), Some(&mut primary), Some(&mut fake)).await;
        assert!(matches!(result,View::Ready(l) if l.source==Source::Netease && l.synced));
        cache.put(key.clone(), None).unwrap();
        let offline = load(&t, Some(&cache), None::<&mut Fake>, None::<&mut Fake>).await;
        assert!(matches!(offline,View::Ready(l) if l.source==Source::Netease));
        assert_eq!(fake.calls, 2);
        assert_eq!(primary.calls, 1);
        std::fs::remove_file(cache.path(&key)).unwrap();
        std::fs::remove_file(cache.path(&format!("netease|{key}"))).unwrap();
        std::fs::remove_dir(cache.0).unwrap();
    }

    #[test]
    fn plain_and_instrumental_are_distinct() {
        let plain = View::from_payload(Some(&Payload::Plain("one\ntwo".into(), 120.)), 120.);
        assert!(matches!(plain,View::Ready(l) if !l.synced));
        assert!(matches!(
            View::from_payload(Some(&Payload::Instrumental), 120.),
            View::Instrumental
        ));
    }
}
