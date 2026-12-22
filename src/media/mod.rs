mod clock;
#[cfg(target_os = "linux")]
mod linux_mpris;
#[cfg(target_os = "macos")]
mod macos_remote;
mod mock;

#[cfg(test)]
pub(crate) async fn demo_track() -> TrackInfo {
    mock::Mock::new().snapshot().await.unwrap().unwrap().track
}
#[cfg(feature = "spotify")]
mod spotify_api;
#[cfg(windows)]
mod windows_smtc;

use anyhow::{Context, Result};
use clock::{PlaybackState, SyncClock};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Notify, mpsc, watch};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TrackInfo {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub embedded_lrc: Option<&'static str>,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Controls {
    pub previous: bool,
    pub toggle: bool,
    pub next: bool,
    pub seek: Option<(f64, f64)>,
}
impl Controls {
    fn allows(self, cmd: Command) -> bool {
        match cmd {
            Command::PlayPause => self.toggle,
            Command::Next => self.next,
            Command::Previous => self.previous,
            Command::SeekTo(p) => self.seek.is_some_and(|(a, b)| (a..=b).contains(&p)),
        }
    }
}
#[derive(Default)]
struct Artwork {
    requested: std::sync::atomic::AtomicBool,
    bytes: std::sync::OnceLock<Arc<[u8]>>,
    #[cfg(any(target_os = "linux", feature = "spotify"))]
    fetch: std::sync::Mutex<Fetch>,
    #[cfg(feature = "spotify")]
    location: Option<String>,
}
#[cfg(any(target_os = "linux", feature = "spotify"))]
#[derive(Default)]
struct Fetch {
    busy: bool,
    attempts: u8,
    retry: Option<Instant>,
}
#[cfg(any(target_os = "linux", feature = "spotify"))]
impl Artwork {
    fn load_url(self: &Arc<Self>, location: &str, offline: bool) {
        use std::sync::atomic::Ordering;
        if !self.requested.load(Ordering::Relaxed)
            || self.bytes.get().is_some()
            || (offline && !location.starts_with("file:"))
        {
            return;
        }
        let mut state = self.fetch.lock().unwrap();
        if state.busy || state.retry.is_some_and(|t| t > Instant::now()) {
            return;
        }
        state.busy = true;
        let target = self.clone();
        let location = location.to_owned();
        tokio::spawn(async move {
            let result = Self::read(&location, offline).await;
            let mut state = target.fetch.lock().unwrap();
            state.busy = false;
            match result {
                Ok(bytes) if !bytes.is_empty() => {
                    let _ = target.bytes.set(bytes.into());
                }
                _ => {
                    state.attempts = (state.attempts + 1).min(6);
                    state.retry = Some(Instant::now() + Duration::from_secs(1 << state.attempts));
                    target.requested.store(false, Ordering::Relaxed);
                }
            }
        });
    }
    async fn read(location: &str, offline: bool) -> Result<Vec<u8>> {
        const LIMIT: usize = 12 * 1024 * 1024;
        let url = reqwest::Url::parse(location)?;
        #[cfg(target_os = "linux")]
        if url.scheme() == "file" {
            let path = url.to_file_path().ok().context("Nonlocal cover")?;
            return tokio::task::spawn_blocking(move || {
                use std::io::Read;
                let meta = std::fs::metadata(&path)?;
                anyhow::ensure!(
                    meta.is_file() && meta.len() <= LIMIT as u64,
                    "Invalid cover"
                );
                let mut data = Vec::new();
                std::fs::File::open(path)?
                    .take(LIMIT as u64 + 1)
                    .read_to_end(&mut data)?;
                anyhow::ensure!(data.len() <= LIMIT, "Large cover");
                Ok(data)
            })
            .await?;
        }
        anyhow::ensure!(!offline && url.scheme() == "https", "Remote cover disabled");
        let mut res = reqwest::Client::builder()
            .user_agent(concat!(
                "GlyphWave/",
                env!("CARGO_PKG_VERSION"),
                " (album artwork)"
            ))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()?
            .get(url)
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = vec![];
        while let Some(chunk) = res.chunk().await? {
            anyhow::ensure!(bytes.len() + chunk.len() <= LIMIT, "Large cover");
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}
#[derive(Clone)]
struct Report {
    art: Arc<Artwork>,
    track: TrackInfo,
    state: PlaybackState,
    controls: Controls,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    PlayPause,
    Next,
    Previous,
    SeekTo(f64),
}

struct Request(u64, Operation);
enum Operation {
    #[cfg(feature = "spotify")]
    Spotify(String),
    Control(Command, Instant),
    Offset(i32),
}
struct Inbox {
    commands: mpsc::Receiver<Request>,
    pins: watch::Receiver<(u64, String)>,
}
#[derive(Clone, Default)]
struct Feed {
    pin_revision: u64,
    #[cfg(feature = "spotify")]
    spotify: &'static str,
    handled: Option<Instant>,
    generation: u64,
    rejected: u64,
    report: Option<Report>,
    offset: i32,
    unavailable: bool,
    sources: Vec<(String, String)>,
}

trait NowPlaying {
    fn sources(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn pin(&mut self, _source: String) {}
    fn subscribe(&mut self, _wake: Arc<Notify>) -> Result<()> {
        Ok(())
    }
    async fn snapshot(&mut self) -> Result<Option<Report>>;
    async fn command(&mut self, cmd: Command) -> Result<()>;
}

fn offset_path(track: &TrackInfo) -> Option<std::path::PathBuf> {
    match crate::lyrics::recording_key(track) {
        Some(key) => offset_file(&key),
        None => legacy_offset_path(track),
    }
}
fn legacy_offset_path(track: &TrackInfo) -> Option<std::path::PathBuf> {
    offset_file(
        &format!(
            "{}|{}|{:.0}",
            track.artist.trim(),
            track.title.trim(),
            track.duration
        )
        .to_lowercase(),
    )
}
fn offset_file(key: &str) -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("app", "", "Glyphwave")?;
    let hash = key.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Some(
        dirs.cache_dir()
            .join("offsets")
            .join(format!("{hash:016x}.ms")),
    )
}
fn save_offset(track: &TrackInfo, value: i32) -> Result<()> {
    let path = offset_path(track).context("No cache directory")?;
    std::fs::create_dir_all(path.parent().context("Invalid cache path")?)?;
    std::fs::write(path, value.to_string())?;
    Ok(())
}

async fn watch_player(
    mut player: impl NowPlaying,
    tx: watch::Sender<Feed>,
    mut inbox: Inbox,
) -> Result<()> {
    let wake = Arc::new(Notify::new());
    if let Err(error) = player.subscribe(wake.clone()) {
        tracing::warn!(%error,"Falling back to media polling");
    }
    let mut active = None;
    let mut offset = 0;
    let mut failures = 0;
    let mut generation = 0;
    let mut pin_revision = 0;
    let mut rejected = 0;
    let mut handled = None;
    let mut controls = Controls::default();
    #[cfg(feature = "spotify")]
    let mut link: Option<spotify_api::Link> = None;
    loop {
        #[cfg(feature = "spotify")]
        let (spotify, remote) = link
            .as_ref()
            .map(spotify_api::Link::update)
            .unwrap_or_default();
        let sample = async {
            #[cfg(feature = "spotify")]
            if let Some(report) = remote.as_ref() {
                return Ok(Ok(Some(report.clone())));
            }
            tokio::time::timeout(Duration::from_millis(750), player.snapshot()).await
        }
        .await;
        match sample {
            Ok(Ok(report)) => {
                failures = 0;
                controls = report.as_ref().map(|r| r.controls).unwrap_or_default();
                let track = report.as_ref().map(|r| &r.track);
                if active.as_ref() != track {
                    generation += 1;
                    active = track.cloned();
                    offset = track
                        .and_then(|track| {
                            let read = |path| std::fs::read_to_string(path).ok();
                            offset_path(track)
                                .and_then(read)
                                .or_else(|| legacy_offset_path(track).and_then(read))
                        })
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0)
                        .clamp(-2000, 2000);
                }
                if tx
                    .send(Feed {
                        pin_revision,
                        #[cfg(feature = "spotify")]
                        spotify,
                        report,
                        handled,
                        generation,
                        rejected,
                        offset,
                        unavailable: false,
                        sources: player.sources(),
                    })
                    .is_err()
                {
                    break;
                }
            }
            error => {
                failures += 1;
                if failures == 1 {
                    if let Ok(Err(error)) = error {
                        tracing::warn!(%error,"Session read failed");
                    } else {
                        tracing::warn!("Session read timed out");
                    }
                }
                if failures >= 3 {
                    if active.take().is_some() {
                        generation += 1;
                    }
                    controls = Controls::default();
                    tx.send_replace(Feed {
                        #[cfg(feature = "spotify")]
                        spotify,
                        generation,
                        rejected,
                        unavailable: true,
                        ..Default::default()
                    });
                }
            }
        }
        let delay = if failures > 2 { 1500 } else { 300 };
        tokio::select! {
            biased;
            changed=inbox.pins.changed()=>{
                if changed.is_err(){break}
                let (revision,source)=inbox.pins.borrow_and_update().clone();
                pin_revision=revision;
                #[cfg(feature="spotify")]
                {link=None;}
                generation+=1;
                active=None;
                controls=Controls::default();
                offset=0;
                player.pin(source);
            },
            request=inbox.commands.recv()=>{

                let Some(Request(id,op))=request else {break};
                if let Operation::Control(_,sent)=&op {handled=Some(*sent);}
                if matches!(op,Operation::Control(..)|Operation::Offset(_)) && (id!=generation || failures>0) {rejected+=1;continue;}
                match op {
                    #[cfg(feature="spotify")]
                    Operation::Spotify(_) if id!=generation=>{rejected+=1;continue;}
                    #[cfg(feature="spotify")]
                    Operation::Spotify(id)=>{
                        link=None;
                        if !id.is_empty() && !std::env::args_os().any(|a|a=="--offline"||a=="--mock"){
                            link=Some(spotify_api::Link::start(id,wake.clone()));
                        }
                    }
                    Operation::Control(cmd,sent)=>{
                        if !controls.allows(cmd) {rejected+=1;continue;}
                        let deadline=tokio::time::Instant::from_std(sent+Duration::from_secs(2));
                        if tokio::time::Instant::now()>=deadline {rejected+=1; continue;}
                        let execute=async{
                            #[cfg(feature="spotify")]
                            if let (Some(api),Some(report))=(&link,&remote){
                                return api.send(&report.track,cmd,deadline).await
                            }
                            player.command(cmd).await
                        };
                        match tokio::time::timeout_at(deadline,execute).await {
                            Ok(Ok(()))=>tracing::debug!(?cmd,"Playback command accepted"),
                            result=>{rejected+=1;tracing::warn!(?cmd,?result,"Playback command failed");}
                        }
                    }
                    Operation::Offset(delta)=>if let Some(track)=&active{
                        offset=(offset+delta).clamp(-2000,2000);
                        if let Err(error)=save_offset(track,offset){tracing::warn!(%error,"Cannot save lyric offset");}
                    },
                }
            },
            _=wake.notified()=>{},
            _=tokio::time::sleep(Duration::from_millis(delay))=>{},
        }
    }
    Ok(())
}

pub struct Media {
    feed: watch::Receiver<Feed>,
    commands: mpsc::Sender<Request>,
    pins: watch::Sender<(u64, String)>,
    current: Feed,
    clock: SyncClock,
    trace: bool,
    global_ms: i32,
}
impl Media {
    #[cfg(feature = "spotify")]
    pub fn spotify(&self, change: Option<String>) -> &'static str {
        if self.switching() {
            return "Switching source";
        }
        if let Some(id) = change {
            if self
                .commands
                .try_send(Request(self.generation(), Operation::Spotify(id)))
                .is_err()
            {
                return "Unavailable";
            }
            return "Updating...";
        }
        self.current.spotify
    }
    pub fn sources(&self) -> &[(String, String)] {
        &self.current.sources
    }
    pub fn configure(&mut self, s: &crate::config::Settings, source_changed: bool) {
        self.global_ms = s.lyric_offset_ms;
        if source_changed {
            self.pins.send_modify(|(revision, source)| {
                *revision += 1;
                source.clone_from(&s.source)
            });
            self.current.report = None;
            self.current.offset = 0;
        }
    }
    pub fn worker_closed(&self) -> bool {
        self.commands.is_closed()
    }
    pub fn switching(&self) -> bool {
        self.current.pin_revision != self.pins.borrow().0
    }
    pub fn start(mock: bool, trace: bool, global_ms: i32, source: String) -> Result<Self> {
        let (tx, feed) = watch::channel(Feed::default());
        let (commands, queue) = mpsc::channel(16);
        let (pins, selection) = watch::channel((0, source.clone()));
        let rx = Inbox {
            commands: queue,
            pins: selection,
        };
        std::thread::Builder::new()
            .name("now-playing".into())
            .spawn(move || {
                let run = || -> Result<()> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    if mock {
                        return rt.block_on(watch_player(mock::Mock::new(), tx.clone(), rx));
                    }
                    #[cfg(windows)]
                    return rt.block_on(windows_smtc::run(tx.clone(), rx, source));
                    #[cfg(target_os = "linux")]
                    return rt.block_on(linux_mpris::run(tx.clone(), rx, source));
                    #[cfg(target_os = "macos")]
                    return rt.block_on(macos_remote::run(tx.clone(), rx, source));
                    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
                    anyhow::bail!("Native media backend unavailable on this platform")
                };
                if let Err(error) = run() {
                    tracing::warn!(%error,"Media worker unavailable");
                    tx.send_replace(Feed {
                        unavailable: true,
                        ..Default::default()
                    });
                }
            })?;
        Ok(Self {
            feed,
            commands,
            pins,
            current: Feed::default(),
            clock: SyncClock::default(),
            trace,
            global_ms: global_ms.clamp(-2000, 2000),
        })
    }
    pub fn poll(&mut self) {
        if !self.feed.has_changed().unwrap_or(true) {
            return;
        }
        let next = self.feed.borrow_and_update().clone();
        if next.pin_revision != self.pins.borrow().0 {
            self.current.unavailable = next.unavailable;
            return;
        }
        if let Some(r) = &next.report {
            let changed = self
                .current
                .report
                .as_ref()
                .is_none_or(|old| old.track != r.track);
            self.clock.update(r.state, changed);
            if self.trace {
                tracing::info!(title=%r.track.title,playing=r.state.playing,position_ms=(self.clock.now()*1000.).round() as u64,offset_ms=next.offset,"Sync sample");
            }
        }
        self.current = next;
    }
    pub fn playing(&self) -> bool {
        self.current
            .report
            .as_ref()
            .is_some_and(|r| r.state.playing)
    }
    pub fn song_time(&self) -> Option<f64> {
        self.current
            .report
            .as_ref()
            .map(|_| self.preview_time(self.clock.now()))
    }
    pub fn track(&self) -> Option<&TrackInfo> {
        self.current.report.as_ref().map(|r| &r.track)
    }
    pub fn cover(&self) -> Option<(u64, Arc<[u8]>)> {
        let art = &self.current.report.as_ref()?.art;
        art.requested
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Some((self.generation(), art.bytes.get()?.clone()))
    }
    pub fn generation(&self) -> u64 {
        self.current.generation
    }
    pub fn rejected(&self) -> u64 {
        self.current.rejected
    }
    pub fn offset(&self) -> i32 {
        self.current.offset
    }
    pub fn position(&self) -> f64 {
        let pos = self.clock.now();
        match self.track() {
            Some(tr) if tr.duration > 0. => pos.min(tr.duration),
            Some(_) => pos,
            None => 0.,
        }
    }
    pub fn preview_time(&self, position: f64) -> f64 {
        (position + f64::from(self.current.offset + self.global_ms) / 1000.).max(0.)
    }
    pub fn controls(&self) -> Controls {
        if self.switching() {
            return Controls::default();
        }
        self.current
            .report
            .as_ref()
            .map(|r| r.controls)
            .unwrap_or_default()
    }
    pub fn send(&self, cmd: Command) -> Option<Instant> {
        if !self.controls().allows(cmd) {
            return None;
        }
        let sent = Instant::now();
        self.commands
            .try_send(Request(self.generation(), Operation::Control(cmd, sent)))
            .ok()?;
        Some(sent)
    }
    pub fn handled(&self, sent: Instant) -> bool {
        self.current.handled.is_some_and(|stamp| stamp >= sent)
    }
    pub fn adjust_offset(&self, delta: i32) -> bool {
        self.track().is_some()
            && self
                .commands
                .try_send(Request(self.generation(), Operation::Offset(delta)))
                .is_ok()
    }
    pub fn status(&self, width: usize, text: &mut String) {
        use std::fmt::Write;
        text.clear();
        let Some(r) = &self.current.report else {
            text.push_str(if self.current.unavailable {
                "○ Media session unavailable"
            } else if width >= 46 {
                "○ Nothing playing yet  ─  Start a song anywhere"
            } else {
                "○ Nothing playing yet"
            });
            clip(text, width);
            return;
        };
        let tr = &r.track;
        let state = if r.state.playing { "●" } else { "○ Paused" };
        let position = if tr.duration > 0. {
            self.clock.now().min(tr.duration)
        } else {
            self.clock.now()
        };
        write!(text, "{state}  {}", timestamp(position)).unwrap();
        if tr.duration > 0. && width > 45 {
            write!(text, " / {}", timestamp(tr.duration)).unwrap();
        }
        let title = if tr.title.is_empty() {
            "Unknown track"
        } else {
            tr.title.as_str()
        };
        if width >= 60 {
            write!(text, "  │  {}  ·", tr.source).unwrap();
        }
        text.push_str("  ");
        text.push_str(title);
        if !tr.artist.is_empty() && width >= 40 {
            text.push_str("  ─  ");
            text.push_str(&tr.artist);
        }
        if text.contains(['\r', '\n', '\t']) {
            *text = text.replace(['\r', '\n', '\t'], " ");
        }
        clip(text, width)
    }
}
pub fn clip(text: &mut String, width: usize) {
    if text.len() <= width || text.chars().nth(width).is_none() {
        return;
    }
    let keep = if width < 3 { width } else { width - 3 };
    text.truncate(text.char_indices().nth(keep).unwrap().0);
    if width >= 3 {
        text.push_str("...")
    }
}
pub fn timestamp(seconds: f64) -> impl std::fmt::Display {
    let s = seconds as u64;
    std::fmt::from_fn(move |f| write!(f, "{}:{:02}", s / 60, s % 60))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipping_reuses_storage_and_respects_unicode() {
        let mut line = String::from("星🌊abcdef");
        let original = line.as_ptr();
        clip(&mut line, 5);
        assert_eq!(line, "星🌊...");
        clip(&mut line, 1);
        assert_eq!(line, "星");
        clip(&mut line, 0);
        assert!(line.is_empty());
        assert_eq!(original, line.as_ptr());
    }
    #[tokio::test]
    async fn lyric_delay_leaves_position_alone_and_survives_title_cleanup() {
        let mut player = mock::Mock::new();
        player.command(Command::PlayPause).await.unwrap();
        player.command(Command::SeekTo(12.4)).await.unwrap();
        let mut report = player.snapshot().await.unwrap().unwrap();
        let original = offset_path(&report.track);
        report.track.title.push_str(" (Official Audio)");
        report.track.artist.push_str(" - Topic");
        assert_eq!(offset_path(&report.track), original);
        let (tx, feed) = watch::channel(Feed::default());
        let (commands, _rx) = mpsc::channel(2);
        let mut media = Media {
            feed,
            commands,
            pins: watch::channel((0, String::new())).0,
            current: Feed::default(),
            clock: SyncClock::default(),
            trace: false,
            global_ms: 0,
        };
        tx.send_replace(Feed {
            report: Some(report),
            offset: -1000,
            ..Default::default()
        });
        media.poll();
        assert_eq!(media.position(), 12.4);
        assert_eq!(media.song_time(), Some(11.4));
        assert_eq!(media.preview_time(73.), 72.);
    }

    #[tokio::test]
    async fn track_changes_and_offsets_reach_the_display_clock() {
        let mut mock = mock::Mock::new();
        mock.command(Command::PlayPause).await.unwrap();
        mock.command(Command::SeekTo(20.)).await.unwrap();
        let (tx, feed) = watch::channel(Feed::default());
        let (commands, _rx) = mpsc::channel(2);
        let mut media = Media {
            feed,
            commands,
            pins: watch::channel((0, String::new())).0,
            current: Feed::default(),
            clock: SyncClock::default(),
            trace: false,
            global_ms: -300,
        };
        tx.send_replace(Feed {
            report: mock.snapshot().await.unwrap(),
            offset: 50,
            ..Default::default()
        });
        media.poll();
        assert_eq!(media.song_time(), Some(19.75));
        let mut text = String::new();
        media.status(80, &mut text);
        assert!(text.contains("Paused") && text.contains("0:20") && text.contains("Night Signal"));
        media.status(28, &mut text);
        assert!(text.chars().count() <= 28);
        mock.command(Command::Next).await.unwrap();
        tx.send_replace(Feed {
            report: mock.snapshot().await.unwrap(),
            ..Default::default()
        });
        media.poll();
        media.status(80, &mut text);
        assert!(text.contains("Blue Hour"));
        assert_eq!(media.song_time(), Some(0.));
        tx.send_replace(Feed::default());
        media.poll();
        assert_eq!(media.song_time(), None);
        assert!(!media.playing());
    }
    #[tokio::test]
    async fn worker_forwards_commands_and_exits_when_client_drops() {
        let (tx, mut feed) = watch::channel(Feed::default());
        let (commands, rx) = mpsc::channel(2);
        let (_pins, pins) = watch::channel((0, String::new()));
        let task = tokio::spawn(watch_player(
            mock::Mock::new(),
            tx,
            Inbox { commands: rx, pins },
        ));
        feed.changed().await.unwrap();
        assert!(feed.borrow().report.as_ref().unwrap().state.playing);
        commands
            .send(Request(
                1,
                Operation::Control(Command::PlayPause, Instant::now()),
            ))
            .await
            .unwrap();
        tokio::time::timeout(
            Duration::from_secs(2),
            feed.wait_for(|f| f.report.as_ref().is_some_and(|r| !r.state.playing)),
        )
        .await
        .unwrap()
        .unwrap();
        drop(commands);
        task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn scrub_previews_then_sends_once_and_rejects_unsupported_controls() {
        use crate::{render::grid::Grid, ui::dock::Dock};
        use winit::keyboard::KeyCode;
        let mut player = mock::Mock::new();
        player.command(Command::PlayPause).await.unwrap();
        player.command(Command::SeekTo(5.)).await.unwrap();
        let mut report = player.snapshot().await.unwrap().unwrap();
        let (tx, feed) = watch::channel(Feed::default());
        let (commands, mut rx) = mpsc::channel(8);
        let mut media = Media {
            feed,
            commands,
            pins: watch::channel((0, String::new())).0,
            current: Feed::default(),
            clock: SyncClock::default(),
            trace: false,
            global_ms: 200,
        };
        let mut dock = Dock::default();
        let ui = Grid::new(150, 45).ui;
        tx.send_replace(Feed {
            report: Some(report.clone()),
            generation: 1,
            ..Default::default()
        });
        dock.poll(&mut media, 0.);
        dock.press(&ui, &media, (30., 43.), 0.);
        dock.motion(&ui, &media, (54., 12.), 1.);
        assert_eq!(dock.song_time(&media), Some(90.2));
        assert_eq!(media.position(), 5.);
        assert!(rx.try_recv().is_err());
        dock.release(&media, 2.);
        dock.release(&media, 3.);
        let Request(1, Operation::Control(Command::SeekTo(90.), sent)) = rx.try_recv().unwrap()
        else {
            panic!("expected seek")
        };
        // Stale samples in flight must not flick the slider back on release.
        assert_eq!(dock.song_time(&media), Some(90.2));
        tx.send_replace(Feed {
            report: Some(report.clone()),
            generation: 1,
            ..Default::default()
        });
        dock.poll(&mut media, 3.);
        assert_eq!(dock.song_time(&media), Some(90.2));
        report.state.position = 89.;
        tx.send_replace(Feed {
            report: Some(report.clone()),
            generation: 1,
            handled: Some(sent),
            ..Default::default()
        });
        dock.poll(&mut media, 3.1);
        assert_eq!(dock.song_time(&media), Some(89.2));
        assert!(rx.try_recv().is_err());
        dock.press(&ui, &media, (60., 43.), 4.);
        report.controls = Controls::default();
        tx.send_replace(Feed {
            report: Some(report),
            generation: 2,
            ..Default::default()
        });
        dock.poll(&mut media, 5.);
        dock.release(&media, 6.);
        for key in [
            KeyCode::KeyP,
            KeyCode::Space,
            KeyCode::KeyN,
            KeyCode::ArrowRight,
        ] {
            dock.key(&media, key, false, 6.);
        }
        for x in [5., 11., 17., 55.] {
            dock.press(&ui, &media, (x, 43.), 7.);
            dock.release(&media, 8.);
        }
        assert!(rx.try_recv().is_err());
        dock.key(&media, KeyCode::BracketRight, false, 9.);
        assert!(matches!(
            rx.try_recv(),
            Ok(Request(2, Operation::Offset(100)))
        ));
        dock.key(&media, KeyCode::BracketLeft, true, 9.1);
        assert!(matches!(
            rx.try_recv(),
            Ok(Request(2, Operation::Offset(-500)))
        ));
        dock.key(&media, KeyCode::BracketRight, true, 9.2);
        assert!(matches!(
            rx.try_recv(),
            Ok(Request(2, Operation::Offset(500)))
        ));
        for w in 1..160 {
            for h in [1, 3, 5, 10, 20] {
                let mut layer = Grid::new(w, h).ui;
                dock.draw(
                    &mut layer,
                    &media,
                    Some((5., h as f32 - 1.)),
                    10.,
                    crate::config::Style::Cinematic,
                    "Midnight Ridge",
                );
            }
        }
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[tokio::test]
    async fn pin_precedes_backlog_and_rejects_stale_controls() {
        let (tx, mut feed) = watch::channel(Feed::default());
        let (commands, queue) = mpsc::channel(16);
        let (pins, selection) = watch::channel((0, String::new()));
        let task = tokio::spawn(watch_player(
            mock::Mock::new(),
            tx,
            Inbox {
                commands: queue,
                pins: selection,
            },
        ));
        feed.changed().await.unwrap();
        let original = feed.borrow_and_update().generation;
        for _ in 0..16 {
            assert!(
                commands
                    .try_send(Request(
                        original,
                        Operation::Control(Command::Next, Instant::now())
                    ))
                    .is_ok()
            );
        }
        pins.send_replace((1, "first".into()));
        pins.send_replace((2, "latest".into()));
        let updated = tokio::time::timeout(
            Duration::from_secs(2),
            feed.wait_for(|f| f.pin_revision == 2 && f.rejected == 16),
        )
        .await
        .unwrap()
        .unwrap()
        .clone();
        assert_eq!(updated.report.as_ref().unwrap().track.title, "Night Signal");
        assert!(
            commands
                .try_send(Request(
                    updated.generation,
                    Operation::Control(Command::Next, Instant::now())
                ))
                .is_ok()
        );
        let next = tokio::time::timeout(
            Duration::from_secs(2),
            feed.wait_for(|f| f.generation > updated.generation),
        )
        .await
        .unwrap()
        .unwrap()
        .clone();
        assert_eq!(next.report.unwrap().track.title, "Blue Hour");
        drop(commands);
        task.await.unwrap().unwrap();
    }
    #[test]
    fn qa_saturated_pin() {
        let (_tx, feed) = watch::channel(Feed::default());
        let (commands, mut rx) = mpsc::channel(16);
        for _ in 0..16 {
            commands
                .try_send(Request(0, Operation::Offset(100)))
                .ok()
                .unwrap();
        }
        let (pins, mut selection) = watch::channel((0, String::new()));
        let mut m = Media {
            feed,
            commands,
            pins,
            current: Feed::default(),
            clock: SyncClock::default(),
            trace: false,
            global_ms: 0,
        };
        let s = crate::config::Settings {
            source: "chosen".into(),
            ..Default::default()
        };
        m.configure(&s, true);
        for _ in 0..16 {
            assert!(matches!(
                rx.try_recv(),
                Ok(Request(_, Operation::Offset(_)))
            ))
        }
        m.configure(&s, false);
        assert!(m.switching());
        assert_eq!(*selection.borrow_and_update(), (1, "chosen".to_string()));
        assert!(m.send(Command::PlayPause).is_none());
    }
}
