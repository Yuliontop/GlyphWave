use std::time::{Duration, Instant};
use winit::event_loop::ControlFlow;

pub fn effective_limit(cap: u32, vsync: bool, hz: Option<f64>, focused: bool) -> Option<f64> {
    let mut fps = if cap == 0 { f64::INFINITY } else { cap as f64 };
    if vsync && let Some(rate) = hz.filter(|n| *n > 0.) {
        fps = fps.min(rate);
    }
    if !focused {
        fps = fps.min(10.);
    }
    fps.is_finite().then_some(fps)
}

pub struct Pacer {
    next: Instant,
    sample: Option<Instant>,
    frames: u32,
    pub fps: f64,
}
impl Pacer {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            next: now,
            sample: None,
            frames: 0,
            fps: 0.,
        }
    }
    // Retain the original cadence through small scheduling delays. Drop
    // missed intervals after a stall instead of presenting a burst.
    pub fn advance(&mut self, limit: Option<f64>) {
        let now = Instant::now();
        self.next = match limit {
            None => now,
            Some(fps) => {
                let period = Duration::from_secs_f64(1. / fps);
                let next = self.next + period;
                if next + period <= now {
                    now + period
                } else {
                    next
                }
            }
        };
    }
    pub fn wait(&self) -> ControlFlow {
        let left = self.next.saturating_duration_since(Instant::now());
        let margin = Duration::from_micros(160);
        if left > margin {
            ControlFlow::WaitUntil(self.next - margin)
        } else {
            if !left.is_zero() {
                spin_sleep::sleep(left);
            }
            ControlFlow::Poll
        }
    }
    pub fn presented(&mut self) -> bool {
        let now = Instant::now();
        let Some(start) = self.sample else {
            self.sample = Some(now);
            return false;
        };
        self.frames += 1;
        let seconds = (now - start).as_secs_f64();
        if seconds < 1. {
            return false;
        }
        self.fps = self.frames as f64 / seconds;
        self.frames = 0;
        self.sample = Some(now);
        true
    }
}

#[test]
fn caps_respect_refresh_and_focus() {
    assert_eq!(effective_limit(240, true, Some(59.94), true), Some(59.94));
    assert_eq!(effective_limit(30, true, Some(165.), true), Some(30.));
    assert_eq!(effective_limit(240, false, Some(60.), true), Some(240.));
    assert_eq!(effective_limit(0, false, Some(60.), true), None);
    assert_eq!(effective_limit(0, true, Some(120.), true), Some(120.));
    assert_eq!(effective_limit(0, false, None, false), Some(10.));
}
