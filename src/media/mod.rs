mod clock;
mod linux_mpris;
mod macos_remote;
mod mock;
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
struct TrackInfo {
    source: String,
    title: String,
    artist: String,
    album: String,
    duration: f64,
    embedded_lrc: Option<&'static str>,
}
#[derive(Clone)]
struct Report {
    track: TrackInfo,
    state: PlaybackState,
}

#[derive(Clone, Copy)]
enum Command {
    PlayPause,
    Next,
    Previous,
    SeekTo(f64),
}

enum Request {
    Control(Command),
    Offset(i32),
}
#[derive(Clone, Default)]
struct Feed {
    report: Option<Report>,
    offset: i32,
    unavailable: bool,
}

trait NowPlaying {
    fn subscribe(&mut self, _wake: Arc<Notify>) -> Result<()> {
        Ok(())
    }
    async fn snapshot(&mut self) -> Result<Option<Report>>;
    async fn command(&mut self, cmd: Command) -> Result<()>;
}

fn offset_path(track: &TrackInfo) -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("app", "", "Glyphwave")?;
    let key = format!(
        "{}|{}|{:.0}",
        track.artist.trim(),
        track.title.trim(),
        track.duration
    )
    .to_lowercase();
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
    mut commands: mpsc::Receiver<Request>,
) -> Result<()> {
    let wake = Arc::new(Notify::new());
    if let Err(error) = player.subscribe(wake.clone()) {
        tracing::warn!(%error,"Falling back to media polling");
    }
    let mut active = None;
    let mut offset = 0;
    let mut failures = 0;
    loop {
        let sample = tokio::time::timeout(Duration::from_millis(750), player.snapshot()).await;
        match sample {
            Ok(Ok(report)) => {
                failures = 0;
                let track = report.as_ref().map(|r| &r.track);
                if active.as_ref() != track {
                    active = track.cloned();
                    offset = track
                        .and_then(offset_path)
                        .and_then(|p| std::fs::read_to_string(p).ok())
                        .and_then(|s| s.trim().parse::<i32>().ok())
                        .unwrap_or(0)
                        .clamp(-2000, 2000);
                }
                if tx
                    .send(Feed {
                        report,
                        offset,
                        unavailable: false,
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
                    tx.send_replace(Feed {
                        unavailable: true,
                        ..Default::default()
                    });
                }
            }
        }
        let delay = if failures > 2 { 1500 } else { 300 };
        tokio::select! {
            _=tokio::time::sleep(Duration::from_millis(delay))=>{},
            _=wake.notified()=>{},
            request=commands.recv()=>match request{
                None=>break,
                Some(Request::Control(cmd))=>if let Err(error)=player.command(cmd).await{tracing::warn!(%error,"Playback command failed");},
                Some(Request::Offset(delta))=>if let Some(track)=&active{
                    offset=(offset+delta).clamp(-2000,2000);
                    if let Err(error)=save_offset(track,offset){tracing::warn!(%error,"Cannot save lyric offset");}
                },
            }
        }
    }
    Ok(())
}

pub struct Media {
    feed: watch::Receiver<Feed>,
    commands: mpsc::Sender<Request>,
    current: Feed,
    clock: SyncClock,
    mock: bool,
    trace: bool,
    global_ms: i32,
}
impl Media {
    pub fn start(mock: bool, trace: bool, global_ms: i32) -> Result<Self> {
        let (tx, feed) = watch::channel(Feed::default());
        let (commands, rx) = mpsc::channel(16);
        std::thread::Builder::new()
            .name("now-playing".into())
            .spawn(move || {
                let run = || -> Result<()> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()?;
                    if mock {
                        return rt.block_on(watch_player(mock::Mock::new(), tx.clone(), rx));
                    }
                    #[cfg(windows)]
                    return rt.block_on(windows_smtc::run(tx.clone(), rx));
                    #[cfg(not(windows))]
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
            current: Feed::default(),
            clock: SyncClock::default(),
            mock,
            trace,
            global_ms: global_ms.clamp(-2000, 2000),
        })
    }
    pub fn poll(&mut self) {
        if !self.feed.has_changed().unwrap_or(true) {
            return;
        }
        let next = self.feed.borrow_and_update().clone();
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
        self.current.report.as_ref().map(|_| {
            (self.clock.now() + f64::from(self.current.offset + self.global_ms) / 1000.).max(0.)
        })
    }
    pub fn key(&self, key: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode::*;
        let request = match key {
            BracketLeft => Request::Offset(-50),
            BracketRight => Request::Offset(50),
            Space if self.mock => Request::Control(Command::PlayPause),
            KeyN if self.mock => Request::Control(Command::Next),
            KeyP if self.mock => Request::Control(Command::Previous),
            ArrowLeft if self.mock => Request::Control(Command::SeekTo(self.clock.now() - 5.)),
            ArrowRight if self.mock => Request::Control(Command::SeekTo(self.clock.now() + 5.)),
            _ => return,
        };
        let _ = self.commands.try_send(request);
    }
    pub fn status(&self, width: usize) -> String {
        let Some(r) = &self.current.report else {
            return if self.current.unavailable {
                "○ Media session unavailable"
            } else if width >= 46 {
                "○ Nothing playing yet  ─  Start a song anywhere"
            } else {
                "○ Nothing playing yet"
            }
            .into();
        };
        let tr = &r.track;
        let state = if r.state.playing { "●" } else { "○ Paused" };
        let position = if tr.duration > 0. {
            self.clock.now().min(tr.duration)
        } else {
            self.clock.now()
        };
        let mut time = timestamp(position);
        if tr.duration > 0. && width > 45 {
            time.push_str(&format!(" / {}", timestamp(tr.duration)));
        }
        let title = if tr.title.is_empty() {
            "Unknown track"
        } else {
            tr.title.as_str()
        };
        let mut text = if width < 60 {
            format!("{state}  {time}  {title}")
        } else {
            format!("{state}  {time}  │  {}  ·  {title}", tr.source)
        };
        if !tr.artist.is_empty() && width >= 40 {
            text.push_str("  ─  ");
            text.push_str(&tr.artist);
        }
        text = text.replace(['\r', '\n', '\t'], " ");
        if width < 3 {
            return text.chars().take(width).collect();
        }
        if text.chars().count() > width {
            text = text.chars().take(width - 3).collect();
            text.push_str("...");
        }
        text
    }
}
fn timestamp(seconds: f64) -> String {
    let s = seconds as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            current: Feed::default(),
            clock: SyncClock::default(),
            mock: true,
            trace: false,
            global_ms: -300,
        };
        tx.send_replace(Feed {
            report: mock.snapshot().await.unwrap(),
            offset: 50,
            unavailable: false,
        });
        media.poll();
        assert_eq!(media.song_time(), Some(19.75));
        let text = media.status(80);
        assert!(text.contains("Paused") && text.contains("0:20") && text.contains("Night Signal"));
        assert!(media.status(28).chars().count() <= 28);
        mock.command(Command::Next).await.unwrap();
        tx.send_replace(Feed {
            report: mock.snapshot().await.unwrap(),
            ..Default::default()
        });
        media.poll();
        assert!(media.status(80).contains("Blue Hour"));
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
        let task = tokio::spawn(watch_player(mock::Mock::new(), tx, rx));
        feed.changed().await.unwrap();
        assert!(feed.borrow().report.as_ref().unwrap().state.playing);
        commands
            .send(Request::Control(Command::PlayPause))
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
}
