use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // Created and dropped on the same dedicated current-thread runtime.
        unsafe { RoUninitialize() }
    }
}

pub async fn run(tx: watch::Sender<Feed>, rx: mpsc::Receiver<Request>) -> Result<()> {
    // This thread is owned by the media worker and has no prior COM apartment.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let _apartment = Apartment;
    let manager = Manager::RequestAsync()?.await?;
    watch_player(
        Windows {
            source: std::env::args_os()
                .skip_while(|arg| arg != "--source")
                .nth(1)
                .map(|s| s.to_string_lossy().into_owned()),
            manager,
            subscriptions: None,
            active: None,
            timeline: None,
        },
        tx,
        rx,
    )
    .await
}

struct Windows {
    manager: Manager,
    source: Option<String>,
    subscriptions: Option<(i64, i64)>,
    active: Option<Session>,
    timeline: Option<Published>,
}

// Some controls acknowledge a seek before publishing a new timeline.
// Only extrapolate across identical OS samples for this particular track.
struct Published {
    stamp: i128,
    raw: i64,
    track: TrackInfo,
    state: PlaybackState,
    predicting: bool,
}
impl Published {
    fn reconcile(&mut self, last: &Self) {
        if self.stamp != last.stamp
            || self.raw != last.raw
            || self.track.source != last.track.source
        {
            return;
        }
        if self.track.title != last.track.title || self.track.artist != last.track.artist {
            // New metadata can arrive while the previous timeline is still cached.
            self.state.position = 0.;
            self.predicting = true;
        } else if last.predicting {
            self.state.position = last.state.position_at(self.state.at);
            self.predicting = true;
        }
    }
    fn seek(&mut self, position: f64) {
        self.state.position = position;
        self.state.at = Instant::now();
        self.predicting = true;
    }
}
impl Drop for Windows {
    fn drop(&mut self) {
        if let Some((sessions, current)) = self.subscriptions {
            let _ = self.manager.RemoveSessionsChanged(sessions);
            let _ = self.manager.RemoveCurrentSessionChanged(current);
        }
    }
}

fn status(s: &Session) -> Option<Status> {
    s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()
}

fn source_name(id: &str) -> String {
    let simple = id
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(id)
        .trim_end_matches(".exe");
    let lower = simple.to_lowercase();
    for (token, name) in [
        ("powershell", "PowerShell"),
        ("spotify", "Spotify"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("applemusic", "Apple Music"),
        ("zunemusic", "Media Player"),
    ] {
        if lower.contains(token) {
            return name.into();
        }
    }
    simple.split(['!', '_']).next().unwrap_or(simple).to_owned()
}
impl Windows {
    fn choose(&self) -> Result<Option<Session>> {
        let matches = |s: &Session| {
            self.source.as_ref().is_none_or(|id| {
                s.SourceAppUserModelId()
                    .is_ok_and(|value| value.to_string_lossy().eq_ignore_ascii_case(id))
            })
        };
        let current = self.manager.GetCurrentSession().ok().filter(matches);
        if current.as_ref().and_then(status) == Some(Status::Playing) {
            return Ok(current);
        }
        let sessions = self.manager.GetSessions()?;
        let mut paused = current.filter(|s| status(s) == Some(Status::Paused));
        for i in 0..sessions.Size()? {
            let Ok(s) = sessions.GetAt(i) else { continue };
            if !matches(&s) {
                continue;
            }
            match status(&s) {
                Some(Status::Playing) => return Ok(Some(s)),
                Some(Status::Paused) if paused.is_none() => paused = Some(s),
                _ => {}
            }
        }
        Ok(paused)
    }
}

impl NowPlaying for Windows {
    fn subscribe(&mut self, wake: Arc<Notify>) -> Result<()> {
        let changed = wake.clone();
        let sessions = self
            .manager
            .SessionsChanged(&TypedEventHandler::new(move |_, _| {
                changed.notify_one();
                Ok(())
            }))?;
        let current =
            self.manager
                .CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                    wake.notify_one();
                    Ok(())
                }))?;
        self.subscriptions = Some((sessions, current));
        Ok(())
    }
    async fn snapshot(&mut self) -> Result<Option<Report>> {
        let session = self.choose()?;
        let Some(s) = &session else {
            self.active = None;
            self.timeline = None;
            return Ok(None);
        };
        let props = s.TryGetMediaPropertiesAsync()?.await?;
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let rate = info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.);
        let rate = if rate.is_finite() && rate > 0. {
            rate
        } else {
            1.
        };
        let timeline = s.GetTimelineProperties()?;
        let duration = timeline.EndTime()?.ticks().max(0) as f64 / 1e7;
        let buttons = info.Controls()?;
        let min = timeline.MinSeekTime()?.ticks().max(0) as f64 / 1e7;
        let max = timeline.MaxSeekTime()?.ticks() as f64 / 1e7;
        let max = if max > 0. {
            max.min(duration)
        } else {
            duration
        };
        let controls = Controls {
            previous: buttons.IsPreviousEnabled()?,
            next: buttons.IsNextEnabled()?,
            toggle: buttons.IsPlayPauseToggleEnabled()?
                || if playing {
                    buttons.IsPauseEnabled()?
                } else {
                    buttons.IsPlayEnabled()?
                },
            seek: (buttons.IsPlaybackPositionEnabled()? && max > min).then_some((min, max)),
        };
        let raw = timeline.Position()?.ticks();
        let mut position = raw.max(0) as f64 / 1e7;
        let stamp = timeline.LastUpdatedTime()?;
        let at = Instant::now();
        // The OS returns the position at LastUpdatedTime, not necessarily at read time.
        if playing && stamp.unix_secs() > 0 {
            let age = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64()
                - stamp.unix_nanos() as f64 / 1e9;
            if (0.0..86400.).contains(&age) {
                position += age * rate;
            }
        }
        if duration > 0. {
            position = position.min(duration);
        }
        let track = TrackInfo {
            source: source_name(&s.SourceAppUserModelId()?.to_string_lossy()),
            title: props.Title()?.to_string_lossy(),
            artist: props.Artist()?.to_string_lossy(),
            album: props.AlbumTitle()?.to_string_lossy(),
            duration,
            embedded_lrc: None,
        };
        let mut sample = Published {
            stamp: stamp.unix_nanos(),
            raw,
            track: track.clone(),
            state: PlaybackState {
                position,
                at,
                playing,
                rate,
            },
            predicting: false,
        };
        if let Some(last) = &self.timeline {
            sample.reconcile(last);
        }
        let state = sample.state;
        self.timeline = Some(sample);
        self.active = session;
        Ok(Some(Report {
            track,
            controls,
            state,
        }))
    }
    async fn command(&mut self, cmd: Command) -> Result<()> {
        let s = self.active.as_ref().context("No active session")?;
        let accepted = match cmd {
            Command::PlayPause => {
                let info = s.GetPlaybackInfo()?;
                if info.Controls()?.IsPlayPauseToggleEnabled()? {
                    s.TryTogglePlayPauseAsync()?.await?
                } else if info.PlaybackStatus()? == Status::Playing {
                    s.TryPauseAsync()?.await?
                } else {
                    s.TryPlayAsync()?.await?
                }
            }
            Command::Next => s.TrySkipNextAsync()?.await?,
            Command::Previous => s.TrySkipPreviousAsync()?.await?,
            Command::SeekTo(pos) => {
                s.TryChangePlaybackPositionAsync((pos.max(0.) * 1e7) as i64)?
                    .await?
            }
        };
        anyhow::ensure!(accepted, "Player declined command");
        if let Command::SeekTo(pos) = cmd
            && let Some(last) = &mut self.timeline
        {
            last.seek(pos);
        }
        Ok(())
    }
}
#[test]
fn accepted_seek_holds_only_until_a_fresh_timeline() {
    let sample = || Published {
        stamp: 123,
        raw: 0,
        track: TrackInfo {
            source: "test".into(),
            title: "one".into(),
            artist: String::new(),
            album: String::new(),
            duration: 180.,
            embedded_lrc: None,
        },
        state: PlaybackState {
            at: Instant::now(),
            position: 3.,
            playing: true,
            rate: 1.,
        },
        predicting: false,
    };
    let mut prev = sample();
    prev.seek(42.);
    let mut delayed = sample();
    delayed.state.at = prev.state.at + Duration::from_secs(1);
    delayed.reconcile(&prev);
    assert_eq!(delayed.state.position, 43.);
    let mut fresh = sample();
    fresh.stamp += 1;
    fresh.reconcile(&delayed);
    assert_eq!(fresh.state.position, 3.);
    let mut changed = sample();
    changed.track.title = "two".into();
    changed.reconcile(&delayed);
    assert_eq!(changed.state.position, 0.);
}
