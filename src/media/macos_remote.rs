//! MediaRemote's Perl adapter reports the system Now Playing app. Keep
//! previously seen apps available to pin, but never control a different app.
use super::*;
use media_remote::{Controller, NowPlayingInfo, NowPlayingPerl, Subscription};
use std::time::SystemTime;

struct Mac {
    remote: Arc<NowPlayingPerl>,
    pin: String,
    seen: Vec<(String, String)>,
    active: Option<(String, TrackInfo)>,
    art: Arc<Artwork>,
    encoding: bool,
    seek_blocked: bool,
    anchor: Option<(Option<SystemTime>, Option<f64>, PlaybackState)>,
}

fn identity(i: &NowPlayingInfo) -> (String, String) {
    let id = i.bundle_id.clone().unwrap_or_default();
    let label = i
        .bundle_name
        .clone()
        .unwrap_or_else(|| id.rsplit('.').next().unwrap_or("Player").to_owned());
    (id, label)
}
fn timeline(
    i: &NowPlayingInfo,
    last: &mut Option<(Option<SystemTime>, Option<f64>, PlaybackState)>,
) -> PlaybackState {
    let playing = i.is_playing.unwrap_or(false);
    let rate = i
        .playback_rate
        .filter(|v| v.is_finite() && *v > 0.)
        .unwrap_or(1.);
    let mut position = i.elapsed_time.unwrap_or_default().max(0.);
    // A stream event is an anchor, not a fresh position on every UI poll.
    if let Some((stamp, elapsed, state)) = *last
        && stamp == i.info_update_time
        && elapsed == i.elapsed_time
        && state.playing == playing
        && state.rate == rate
    {
        let at = Instant::now();
        return PlaybackState {
            position: state.position_at(at),
            at,
            ..state
        };
    }
    if playing
        && i.elapsed_time.is_some()
        && let Some(stamp) = i.info_update_time
    {
        let age = SystemTime::now()
            .duration_since(stamp)
            .unwrap_or_default()
            .as_secs_f64();
        // The binding truncates the adapter's timestamp to whole seconds.
        if age >= 1. {
            position += (age - 0.5) * rate;
        }
    }
    let state = PlaybackState {
        position,
        rate,
        playing,
        at: Instant::now(),
    };
    *last = Some((i.info_update_time, i.elapsed_time, state));
    state
}
impl NowPlaying for Mac {
    fn subscribe(&mut self, wake: Arc<Notify>) -> Result<()> {
        self.remote.subscribe(move |_| wake.notify_one());
        Ok(())
    }
    fn pin(&mut self, id: String) {
        self.pin = id
    }
    fn sources(&self) -> Vec<(String, String)> {
        self.seen.clone()
    }
    async fn snapshot(&mut self) -> Result<Option<Report>> {
        let guard = self.remote.get_info();
        let Some(info) = guard
            .as_ref()
            .filter(|v| v.title.as_ref().is_some_and(|t| !t.is_empty()))
        else {
            self.active = None;
            return Ok(None);
        };
        let (id, source) = identity(info);
        if !id.is_empty() && !self.seen.iter().any(|(key, _)| key == &id) {
            self.seen.push((id.clone(), source.clone()));
        }
        if !self.pin.is_empty() && self.pin != id {
            self.active = None;
            return Ok(None);
        }
        let duration = info.duration.unwrap_or_default().max(0.);
        let track = TrackInfo {
            source,
            title: info.title.clone().unwrap_or_default(),
            artist: info.artist.clone().unwrap_or_default(),
            album: info.album.clone().unwrap_or_default(),
            duration,
            embedded_lrc: None,
        };
        if self
            .active
            .as_ref()
            .is_none_or(|(key, t)| *key != id || *t != track)
        {
            self.art = Default::default();
            self.anchor = None;
            self.encoding = false;
            self.seek_blocked = false;
            self.active = Some((id, track.clone()));
        }
        if self
            .art
            .requested
            .load(std::sync::atomic::Ordering::Relaxed)
            && !self.encoding
            && let Some(image) = &info.album_cover
        {
            self.encoding = true;
            let image = image.clone();
            let art = self.art.clone();
            tokio::task::spawn_blocking(move || {
                let mut bytes = std::io::Cursor::new(Vec::new());
                if image
                    .thumbnail(1600, 1600)
                    .write_to(&mut bytes, image::ImageFormat::Png)
                    .is_ok()
                {
                    let _ = art.bytes.set(bytes.into_inner().into());
                }
            });
        }
        let controls = Controls {
            toggle: true,
            next: true,
            previous: true,
            seek: (!self.seek_blocked && duration > 0. && info.elapsed_time.is_some())
                .then_some((0., duration)),
        };
        Ok(Some(Report {
            art: self.art.clone(),
            track,
            state: timeline(info, &mut self.anchor),
            controls,
        }))
    }
    async fn command(&mut self, cmd: Command) -> Result<()> {
        let (id, track) = self.active.clone().context("No current app")?;
        let previous = self.anchor.map(|(stamp, time, _)| (stamp, time));
        let target = self.active.clone();
        let start = Instant::now();
        if matches!(cmd, Command::SeekTo(_)) {
            self.seek_blocked = true;
        }
        let remote = self.remote.clone();
        let ok = tokio::task::spawn_blocking(move || {
            let same = remote
                .get_info()
                .as_ref()
                .is_some_and(|v| identity(v).0 == id && v.title.as_ref() == Some(&track.title));
            if !same {
                return false;
            }
            match cmd {
                Command::PlayPause => remote.toggle(),
                Command::Previous => remote.previous(),
                Command::Next => remote.next(),
                Command::SeekTo(t) => {
                    remote.set_elapsed_time(t);
                    true
                }
            }
        })
        .await?;
        anyhow::ensure!(ok, "MediaRemote rejected command");
        if let Command::SeekTo(t) = cmd {
            let (id, track) = target.context("Session changed")?;
            loop {
                {
                    let guard = self.remote.get_info();
                    let info = guard.as_ref().context("Player stopped")?;
                    anyhow::ensure!(
                        identity(info).0 == id && info.title.as_ref() == Some(&track.title),
                        "Session changed"
                    );
                    let rate = if info.is_playing == Some(true) {
                        info.playback_rate.unwrap_or(1.)
                    } else {
                        0.
                    };
                    if previous != Some((info.info_update_time, info.elapsed_time))
                        && info.elapsed_time.is_some_and(|pos| {
                            pos >= t - 0.75
                                && pos <= t + 0.75 + start.elapsed().as_secs_f64() * rate
                        })
                    {
                        self.seek_blocked = false;
                        break;
                    }
                }
                anyhow::ensure!(
                    start.elapsed() < Duration::from_millis(1400),
                    "No seek confirmation"
                );
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
        }
        Ok(())
    }
}
pub async fn run(tx: watch::Sender<Feed>, rx: Inbox, pin: String) -> Result<()> {
    let remote = Arc::new(NowPlayingPerl::new());
    watch_player(
        Mac {
            remote,
            pin,
            seen: vec![],
            active: None,
            art: Default::default(),
            encoding: false,
            seek_blocked: false,
            anchor: None,
        },
        tx,
        rx,
    )
    .await
}

#[test]
fn anchor_advances_once_then_snaps_to_paused_seek() {
    let mut sample = NowPlayingInfo {
        is_playing: Some(true),
        title: Some("Test".into()),
        artist: None,
        album: None,
        album_cover: None,
        elapsed_time: Some(12.),
        duration: Some(90.),
        playback_rate: Some(1.5),
        info_update_time: None,
        bundle_id: Some("com.apple.Music".into()),
        bundle_name: None,
        bundle_icon: None,
    };
    let mut last = None;
    assert_eq!(identity(&sample).1, "Music");
    assert_eq!(timeline(&sample, &mut last).position, 12.);
    last.as_mut().unwrap().2.at -= Duration::from_secs(2);
    assert!(timeline(&sample, &mut last).position >= 15.);
    sample.elapsed_time = Some(4.);
    sample.is_playing = Some(false);
    assert_eq!(timeline(&sample, &mut last).position, 4.);
}
