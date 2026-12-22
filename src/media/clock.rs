use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub struct PlaybackState {
    pub position: f64,
    pub at: Instant,
    pub playing: bool,
    pub rate: f64,
}

impl PlaybackState {
    pub fn position_at(self, at: Instant) -> f64 {
        if self.playing {
            self.position + at.saturating_duration_since(self.at).as_secs_f64() * self.rate
        } else {
            self.position
        }
    }
}

#[derive(Default)]
pub struct SyncClock {
    anchor: Option<PlaybackState>,
    residual: f64,
}

impl SyncClock {
    pub fn update(&mut self, state: PlaybackState, changed_track: bool) {
        let error = self.at(state.at) - state.position;
        self.residual = if !changed_track
            && state.playing
            && self.anchor.is_some_and(|a| a.playing)
            && error.abs() <= 0.400
        {
            error
        } else {
            0.
        };
        self.anchor = Some(state);
    }
    pub fn at(&self, now: Instant) -> f64 {
        let Some(a) = self.anchor else { return 0. };
        let age = now.saturating_duration_since(a.at).as_secs_f64();
        // A lagging sample must never pull the displayed time backwards.
        let window = if self.residual > 0. && a.rate > 0. {
            (self.residual * 1.25 / a.rate).max(0.25)
        } else {
            0.25
        };
        (a.position_at(now) + self.residual * (1. - age / window).max(0.)).max(0.)
    }
    pub fn now(&self) -> f64 {
        self.at(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn report() -> PlaybackState {
        PlaybackState {
            position: 5.,
            at: Instant::now(),
            playing: true,
            rate: 1.,
        }
    }
    #[test]
    fn snaps_seeks_and_new_tracks() {
        let mut c = SyncClock::default();
        let mut r = report();
        c.update(r, true);
        r.position = 4.599;
        c.update(r, false);
        assert_eq!(c.at(r.at), 4.599);
        r.position = 4.65;
        c.update(r, true);
        assert_eq!(c.at(r.at), 4.65);
    }
    #[test]
    fn eases_small_drift() {
        let mut c = SyncClock::default();
        let mut r = report();
        c.update(r, true);
        r.position = 5.2;
        c.update(r, false);
        for (ms, pos) in [(0, 5.), (125, 5.225), (250, 5.45), (1000, 6.2)] {
            assert!((c.at(r.at + Duration::from_millis(ms)) - pos).abs() < 1e-6);
        }
    }
    #[test]
    fn pause_and_resume() {
        let mut c = SyncClock::default();
        let mut r = report();
        c.update(r, true);
        r.playing = false;
        c.update(r, false);
        r.at += Duration::from_secs(20);
        assert_eq!(c.at(r.at), 5.);
        r.playing = true;
        c.update(r, false);
        assert_eq!(c.at(r.at + Duration::from_secs(1)), 6.);
    }
    #[test]
    fn rate_is_applied_to_elapsed_time() {
        let mut c = SyncClock::default();
        for rate in [0.5, 1., 1.25, 2.] {
            let r = PlaybackState { rate, ..report() };
            c.update(r, true);
            assert_eq!(c.at(r.at + Duration::from_secs(3)), 5. + 3. * rate);
        }
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[test]
    fn qa_clock_backwards() {
        let mut c = SyncClock::default();
        let t = Instant::now();
        let s = PlaybackState {
            at: t,
            position: 10.,
            playing: true,
            rate: 1.,
        };
        c.update(s, true);
        let now = t + std::time::Duration::from_secs(1);
        c.update(
            PlaybackState {
                at: now,
                position: 10.65,
                ..s
            },
            false,
        );
        let a = c.at(now);
        let b = c.at(now + std::time::Duration::from_millis(250));
        println!("clock {a} -> {b}");
        assert!(b >= a, "clock regressed from {a} to {b}");
    }
}
