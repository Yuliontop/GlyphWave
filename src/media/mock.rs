use super::*;
const SONGS: [(&str, f64, &str); 2] = [
    (
        "Night Signal",
        180.,
        include_str!("../../assets/night-signal.lrc"),
    ),
    (
        "Blue Hour",
        156.,
        include_str!("../../assets/blue-hour.lrc"),
    ),
];

pub struct Mock {
    index: usize,
    art: Arc<Artwork>,
    playback: PlaybackState,
}
impl Mock {
    pub fn new() -> Self {
        Self {
            index: 0,
            art: Default::default(),
            playback: PlaybackState {
                position: 0.,
                at: Instant::now(),
                playing: true,
                rate: 1.,
            },
        }
    }
    fn skip(&mut self, forward: bool) {
        let n = SONGS.len();
        self.index = (self.index + if forward { 1 } else { n - 1 }) % n;
        self.playback.position = 0.;
    }
}
impl NowPlaying for Mock {
    async fn snapshot(&mut self) -> Result<Option<Report>> {
        let now = Instant::now();
        let pos = self.playback.position_at(now);
        if pos >= SONGS[self.index].1 {
            self.skip(true);
            self.playback.at = now;
        }
        let (name, duration, lrc) = SONGS[self.index];
        if self.index == 0 {
            self.art.bytes.get_or_init(|| {
                Arc::from(include_bytes!("../../assets/night-signal.png").as_slice())
            });
        }
        Ok(Some(Report {
            art: if self.index == 0 {
                self.art.clone()
            } else {
                Default::default()
            },
            controls: Controls {
                previous: true,
                next: true,
                toggle: true,
                seek: Some((0., duration)),
            },
            track: TrackInfo {
                source: "Mock".into(),
                title: name.into(),
                artist: "GlyphWave".into(),
                album: "Test tracks".into(),
                duration,
                embedded_lrc: Some(lrc),
            },
            state: PlaybackState {
                position: self.playback.position_at(now),
                at: now,
                ..self.playback
            },
        }))
    }
    async fn command(&mut self, cmd: Command) -> Result<()> {
        let now = Instant::now();
        self.playback.position = self.playback.position_at(now);
        self.playback.at = now;
        match cmd {
            Command::PlayPause => self.playback.playing = !self.playback.playing,
            Command::Next => self.skip(true),
            Command::Previous => self.skip(false),
            Command::SeekTo(seconds) => {
                self.playback.position = seconds.clamp(0., SONGS[self.index].1)
            }
        }
        Ok(())
    }
}

#[tokio::test]
async fn mock_controls_and_metadata() {
    let mut player = Mock::new();
    player.command(Command::PlayPause).await.unwrap();
    player.command(Command::SeekTo(24.)).await.unwrap();
    let first = player.snapshot().await.unwrap().unwrap();
    assert_eq!(first.state.position, 24.);
    assert!(!first.state.playing);
    assert!(first.track.embedded_lrc.unwrap().contains("[00:"));
    player.command(Command::Next).await.unwrap();
    let next = player.snapshot().await.unwrap().unwrap();
    assert_ne!(first.track, next.track);
    assert_eq!(next.state.position, 0.);
    player.command(Command::Previous).await.unwrap();
    player.command(Command::PlayPause).await.unwrap();
    let last = player.snapshot().await.unwrap().unwrap();
    assert_eq!(first.track, last.track);
    assert!(last.state.playing);
}
