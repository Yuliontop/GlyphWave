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

pub async fn run(tx: watch::Sender<Feed>, rx: Inbox, source: String) -> Result<()> {
    // This thread is owned by the media worker and has no prior COM apartment.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let _apartment = Apartment;
    let manager = Manager::RequestAsync()?.await?;
    tokio::task::LocalSet::new()
        .run_until(watch_player(
            Windows {
                source: (!source.is_empty()).then_some(source),
                manager,
                subscriptions: None,
                active: None,
                timeline: None,
                cover: Default::default(),
                fetching: None,
                attempts: 0,
                labels: Default::default(),
            },
            tx,
            rx,
        ))
        .await
}

async fn read_cover(
    reference: windows::Storage::Streams::IRandomAccessStreamReference,
) -> Result<Arc<[u8]>> {
    use windows::Storage::Streams::DataReader;
    let stream = reference.OpenReadAsync()?.await?;
    let size = stream.Size()?;
    anyhow::ensure!(
        (1..=12 * 1024 * 1024).contains(&size),
        "Invalid media thumbnail size"
    );
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    anyhow::ensure!(
        reader.LoadAsync(size as u32)?.await? == size as u32,
        "Incomplete media thumbnail"
    );
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes.into())
}

struct Windows {
    labels: std::cell::RefCell<std::collections::HashMap<String, String>>,
    manager: Manager,
    source: Option<String>,
    subscriptions: Option<(i64, i64)>,
    active: Option<Session>,
    timeline: Option<Published>,
    cover: Arc<Artwork>,
    fetching: Option<tokio::task::JoinHandle<()>>,
    attempts: u8,
}

// Some players acknowledge a seek before publishing a usable timeline.
struct Published {
    stamp: i128,
    raw: i64,
    track: TrackInfo,
    state: PlaybackState,
    predicting: bool,
    range: Option<(f64, f64)>,
}
impl Published {
    fn resolve_timeline(
        &mut self,
        last: Option<&Self>,
        min: f64,
        max: f64,
        enabled: bool,
    ) -> Option<(f64, f64)> {
        // Inspect the original fields before filling missing bounds. A player can
        // publish a new timestamp on every poll even when the timeline is empty.
        let same = last.filter(|prev| {
            !self.track.title.is_empty()
                && self.track.title == prev.track.title
                && self.track.artist == prev.track.artist
                && self.track.album == prev.track.album
                && self.track.source == prev.track.source
        });
        let missing = self.track.duration <= 0.;
        if missing
            && max <= 0.
            && self.raw <= 0
            && let Some(prev) = same.filter(|p| p.track.duration > 0.)
        {
            // last.seek() already anchored the accepted target (including a
            // deliberate seek to zero). Advance it only while playing.
            self.state.position = prev.state.position_at(self.state.at);
        } else if let Some(prev) = last {
            self.reconcile(prev);
        }
        if missing {
            self.track.duration = same.map_or(0., |prev| prev.track.duration);
            if self.track.duration <= 0. && max > min {
                self.track.duration = max;
            }
        }
        let end = self.track.duration;
        let (lo, hi) = if missing
            && max <= 0.
            && let Some((lo, hi)) = same.and_then(|p| p.range)
        {
            (lo.max(min), hi.min(end))
        } else {
            (min, if max > 0. { max.min(end) } else { end })
        };
        self.range = (hi > lo).then_some((lo, hi));
        self.range.filter(|_| enabled)
    }
    fn reconcile(&mut self, last: &Self) {
        if self.stamp != last.stamp
            || self.raw != last.raw
            || self.track.source != last.track.source
        {
            return;
        }
        let artist_changed = self.track.artist != last.track.artist;
        let enriched = artist_changed
            && last.track.artist.is_empty()
            && !self.track.title.is_empty()
            && self.track.title == last.track.title;
        if self.track.title != last.track.title || (artist_changed && !enriched) {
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
    // Some desktop browsers publish an opaque application ID. Resolve it
    // through the local AppsFolder, retaining the exact ID for pinning.
    if id
        .split(';')
        .next()
        .is_some_and(|v| v.len() >= 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        && id.bytes().all(|v| v.is_ascii_alphanumeric() || v == b';')
        && let Some(label) = app_label(id)
    {
        return label;
    }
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
fn app_label(id: &str) -> Option<String> {
    use windows::{
        Win32::{
            System::Com::CoTaskMemFree,
            UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY},
        },
        core::HSTRING,
    };
    let path = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
    // The session thread owns a COM apartment. The shell allocates the
    // display name with CoTaskMemAlloc; copy it before releasing the buffer.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&path, None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let label = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        label.filter(|s| !s.trim().is_empty())
    }
}
impl Windows {
    fn label(&self, id: &str) -> String {
        self.labels
            .borrow_mut()
            .entry(id.into())
            .or_insert_with(|| source_name(id))
            .clone()
    }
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
        let mut changing = None;
        let mut paused = current.filter(|s| status(s) == Some(Status::Paused));
        for i in 0..sessions.Size()? {
            let Ok(s) = sessions.GetAt(i) else { continue };
            if !matches(&s) {
                continue;
            }
            match status(&s) {
                Some(Status::Playing) => return Ok(Some(s)),
                // Buffering during a seek can put the active player into Changing.
                // Keep its timeline unless another session is actually playing.
                Some(Status::Changing) if self.active.as_ref() == Some(&s) => changing = Some(s),
                Some(Status::Paused) if paused.is_none() => paused = Some(s),
                _ => {}
            }
        }
        Ok(changing.or(paused))
    }
}

impl NowPlaying for Windows {
    fn pin(&mut self, id: String) {
        self.source = (!id.is_empty()).then_some(id);
        self.active = None;
        self.timeline = None;
    }
    fn sources(&self) -> Vec<(String, String)> {
        let Ok(sessions) = self.manager.GetSessions() else {
            return vec![];
        };
        let mut result = Vec::new();
        for i in 0..sessions.Size().unwrap_or(0) {
            if let Ok(id) = sessions.GetAt(i).and_then(|s| s.SourceAppUserModelId()) {
                let id = id.to_string_lossy();
                result.push((id.clone(), self.label(&id)));
            }
        }
        result.sort();
        result.dedup();
        result
    }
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
        let track = TrackInfo {
            source: self.label(&s.SourceAppUserModelId()?.to_string_lossy()),
            title: props.Title()?.to_string_lossy(),
            artist: props.Artist()?.to_string_lossy(),
            album: props.AlbumTitle()?.to_string_lossy(),
            duration,
            embedded_lrc: None,
        };
        let mut sample = Published {
            stamp: stamp.unix_nanos(),
            raw,
            track,
            state: PlaybackState {
                position,
                at,
                playing,
                rate,
            },
            predicting: false,
            range: None,
        };
        let last = self
            .timeline
            .as_ref()
            .filter(|_| self.active.as_ref() == Some(s));
        let seek = sample.resolve_timeline(last, min, max, buttons.IsPlaybackPositionEnabled()?);
        let controls = Controls {
            previous: buttons.IsPreviousEnabled()?,
            next: buttons.IsNextEnabled()?,
            toggle: buttons.IsPlayPauseToggleEnabled()?
                || if playing {
                    buttons.IsPauseEnabled()?
                } else {
                    buttons.IsPlayEnabled()?
                },
            seek,
        };
        if sample.track.duration > 0. {
            sample.state.position = sample.state.position.min(sample.track.duration);
        }
        let track = sample.track.clone();
        let state = sample.state;
        if self.timeline.as_ref().is_none_or(|p| p.track != track) {
            if let Some(handle) = self.fetching.take() {
                handle.abort()
            }
            self.cover = Default::default();
            self.attempts = 0;
        }
        // The WinRT stream stays in the media apartment. A slow thumbnail
        // must never hold up a position update, seek or pause.
        if self
            .cover
            .requested
            .load(std::sync::atomic::Ordering::Relaxed)
            && self.cover.bytes.get().is_none()
            && self.attempts < 3
            && self.fetching.as_ref().is_none_or(|h| h.is_finished())
            && let Ok(reference) = props.Thumbnail()
        {
            self.attempts += 1;
            let target = self.cover.clone();
            self.fetching = Some(tokio::task::spawn_local(async move {
                if let Ok(Ok(bytes)) =
                    tokio::time::timeout(Duration::from_secs(3), read_cover(reference)).await
                {
                    let _ = target.bytes.set(bytes);
                }
            }));
        }
        self.timeline = Some(sample);
        self.active = session;
        Ok(Some(Report {
            art: self.cover.clone(),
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
#[cfg(test)]
fn sample() -> Published {
    Published {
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
        range: None,
    }
}
#[test]
fn accepted_seek_holds_only_until_a_fresh_timeline() {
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
#[test]
fn rewind_with_missing_end_keeps_duration_and_new_position() {
    let mut last = sample();
    last.state.position = 155.;
    last.resolve_timeline(None, 0., 180., true);
    for enabled in [true, false, true] {
        let mut now = sample();
        now.track.duration = 0.;
        now.state.position = 30.;
        now.stamp += 1;
        now.raw = 300_000_000;
        let seek = now.resolve_timeline(Some(&last), 0., 0., enabled);

        assert_eq!(now.track, last.track);
        assert_eq!(now.state.position, 30.);
        assert_eq!(seek, enabled.then_some((0., 180.)));
        last = now;
    }
}
#[test]
fn seek_limits_are_respected_and_a_new_track_starts_clean() {
    let mut last = sample();
    last.resolve_timeline(None, 5., 140., true);
    let mut now = sample();
    now.track.duration = 0.;
    assert_eq!(
        now.resolve_timeline(Some(&last), 0., 0., true),
        Some((5., 140.))
    );
    assert_eq!(
        now.resolve_timeline(Some(&last), 10., 120., true),
        Some((10., 120.))
    );
    now.track.duration = 200.;
    assert_eq!(
        now.resolve_timeline(Some(&last), 0., 200., true),
        Some((0., 200.))
    );
    now.track.title = "another".into();
    now.track.duration = 0.;
    assert_eq!(now.resolve_timeline(Some(&last), 0., 0., true), None);
    assert_eq!(now.track.duration, 0.);
    assert_eq!(now.resolve_timeline(None, 0., 135., true), Some((0., 135.)));
    assert_eq!(now.track.duration, 135.);
}
#[test]
fn empty_updates_after_slider_release_do_not_undo_the_seek() {
    for playing in [false, true] {
        let mut last = sample();
        last.state.playing = playing;
        last.resolve_timeline(None, 0., 180., true);
        for target in [120., 30., 0.] {
            last.seek(target);
            let start = last.state.at;
            for idx in 1..=5 {
                let mut now = sample();
                now.track.duration = 0.;
                now.stamp = last.stamp + 1;
                now.state.position = 0.;
                now.state.playing = playing;
                now.state.at = start + Duration::from_millis(300 * idx);
                let seek = now.resolve_timeline(Some(&last), 0., 0., true);

                assert_eq!(seek, Some((0., 180.)));
                let elapsed = if playing { idx as f64 * 0.3 } else { 0. };
                assert!(
                    (now.state.position - target - elapsed).abs() < 1e-6,
                    "target={target}, actual={}",
                    now.state.position
                );
                last = now;
            }
        }
    }
}
#[test]
fn real_start_and_track_change_override_previous_seek() {
    let mut last = sample();
    last.seek(120.);
    for changed in [false, true] {
        let mut now = sample();
        now.state.position = 0.;
        now.stamp += 1;
        if changed {
            now.track.title = "two".into();
            now.track.duration = 0.;
        }
        now.resolve_timeline(Some(&last), 0., 0., true);

        assert_eq!(now.state.position, 0.);
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[test]
    fn qa_metadata_correction() {
        let mut last = sample();
        last.state.position = 87.;
        last.raw = 870_000_000;
        let mut now = sample();
        now.state.position = 87.;
        now.raw = last.raw;
        now.track.artist = "Studio".into();
        now.resolve_timeline(Some(&last), 0., 180., true);
        println!("late artist at 87 seconds -> {}", now.state.position);
        assert_eq!(now.state.position, 87.);
    }
}
