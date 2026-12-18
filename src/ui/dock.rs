use super::{
    menu::Action,
    widgets::{CLEAR, DIM, MINT, WHITE, centered},
};
use crate::{
    media::{Command, Controls, Media, timestamp},
    render::{
        atlas::Icon,
        grid::{Cell, Color, GridLayer},
    },
    scenes::{Point, Rect},
};
use std::fmt::Write;
use winit::keyboard::KeyCode;

const PANEL: Color = [15, 24, 43, 255];
const MUTED: Color = [80, 94, 119, 255];
const LILAC: Color = [202, 177, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Back,
    Previous,
    Toggle,
    Next,
    Seek,
    Settings,
}
use Target::*;

impl Target {
    fn enabled(self, c: Controls) -> bool {
        match self {
            Previous => c.previous,
            Toggle => c.toggle,
            Next => c.next,
            Seek => c.seek.is_some(),
            _ => true,
        }
    }
    fn label(self, playing: bool) -> &'static str {
        match self {
            Previous => "Previous  [P]",
            Toggle if playing => "Pause  [Space]",
            Toggle => "Play  [Space]",
            Next => "Next  [N]",
            Seek => "Seek",
            Settings => "Settings  [S]",
            Back => "Menu",
        }
    }
    fn icon(self, playing: bool) -> Icon {
        match self {
            Previous => Icon::Previous,
            Next => Icon::Next,
            Toggle if playing => Icon::Pause,
            Toggle => Icon::Play,
            Settings => Icon::Settings,
            _ => unreachable!(),
        }
    }
}

struct Layout {
    buttons: [(Target, Rect); 4],
    bar: Rect,
    time: usize,
    title: usize,
    title_width: usize,
    back: Rect,
}
impl Layout {
    fn new(ui: &GridLayer) -> Self {
        let w = ui.cols;
        let y = ui.rows.saturating_sub(3);
        let (pad, size, gap) = if w >= 90 {
            (2, 6, 2)
        } else if w >= 36 {
            (0, 4, 1)
        } else {
            (0, 3, 0)
        };
        let button = |x| Rect {
            x,
            y,
            width: size,
            height: 3,
        };
        let gear = w.saturating_sub(pad + size);
        let start = pad + size * 3 + gap;
        let title_width = if w >= 55 { (w / 4).min(46) } else { 0 };
        let title = gear.saturating_sub(title_width + gap);
        let time = title.saturating_sub(if w >= 39 { 13 + gap } else { 0 });
        let bar = Rect {
            x: start,
            y,
            width: time.saturating_sub(gap + start),
            height: 3,
        };
        let mut back = super::back(w).0;
        if y < 4 {
            back.height = 0;
        }
        Self {
            buttons: [
                (Previous, button(pad)),
                (Toggle, button(pad + size)),
                (Next, button(pad + 2 * size)),
                (Settings, button(gear)),
            ],
            bar,
            time,
            title,
            title_width,
            back,
        }
    }
    fn hit(&self, p: Point) -> Option<Target> {
        if self.bar.contains(p) {
            return Some(Seek);
        }
        if self.back.contains(p) {
            return Some(Back);
        }
        self.buttons
            .iter()
            .find(|(_, r)| r.contains(p))
            .map(|(target, _)| *target)
    }
    fn fraction(&self, x: f32) -> f64 {
        ((x as f64 - self.bar.x as f64 - 0.5) / self.bar.width.saturating_sub(1).max(1) as f64)
            .clamp(0., 1.)
    }
    fn seek(&self, m: &Media, x: f32) -> Option<f64> {
        let (a, b) = m.controls().seek?;
        Some((self.fraction(x) * m.track()?.duration).clamp(a, b))
    }
}

#[derive(Default)]
pub struct Dock {
    scratch: String,
    drag: Option<f64>,
    pending_seek: Option<(std::time::Instant, f64)>,
    active: f64,
    toast: Option<(String, f64)>,
    pub auto_hide: bool,
}

impl Dock {
    pub fn cancel(&mut self) {
        self.drag = None;
    }
    pub fn wake(&mut self, t: f64) {
        self.active = t;
    }
    fn visible(&self, t: f64) -> bool {
        !self.auto_hide || self.drag.is_some() || t - self.active < 4.
    }
    pub fn notify(&mut self, t: f64, message: impl Into<String>) {
        self.toast = Some((message.into(), t + 1.65));
    }
    pub fn poll(&mut self, m: &mut Media, t: f64) {
        let (id, failed, offset) = (m.generation(), m.rejected(), m.offset());
        m.poll();
        if id != m.generation()
            || m.track().is_none()
            || self.pending_seek.is_some_and(|(sent, _)| m.handled(sent))
        {
            self.pending_seek = None;
        }
        if id != m.generation() {
            self.cancel();
            self.toast = None;
        } else if offset != m.offset() {
            let offset = m.offset();
            self.notify(
                t,
                if offset == 0 {
                    "Lyrics  ·  Original timing".into()
                } else {
                    let direction = if offset < 0 { "later" } else { "earlier" };
                    format!("Lyrics  ·  {} ms {direction}", offset.abs())
                },
            );
        }
        if failed != m.rejected() {
            self.notify(t, "Player declined the action");
        }
    }
    // Hold the released thumb until a report covers that specific command.
    fn preview(&self) -> Option<f64> {
        self.drag
            .or_else(|| self.pending_seek.map(|(_, target)| target))
    }
    pub fn song_time(&self, m: &Media) -> Option<f64> {
        self.preview()
            .map(|p| m.preview_time(p))
            .or_else(|| m.song_time())
    }
    pub fn motion(&mut self, ui: &GridLayer, m: &Media, p: Point, t: f64) -> bool {
        self.wake(t);
        let layout = Layout::new(ui);
        if self.drag.is_some() {
            self.drag = layout.seek(m, p.0);
            return true;
        }
        self.style_hit(ui, p, t)
            || self.scene_hit(ui, p, t)
            || layout
                .hit(p)
                .is_some_and(|target| target.enabled(m.controls()))
    }
    fn send(&mut self, m: &Media, cmd: Command, t: f64) {
        let Some(sent) = m.send(cmd) else {
            self.notify(t, "Control unavailable");
            return;
        };
        if let Command::SeekTo(target) = cmd {
            self.pending_seek = Some((sent, target));
        }
    }
    pub fn release(&mut self, m: &Media, t: f64) {
        if let Some(pos) = self.drag.take() {
            self.wake(t);
            if let Some((a, b)) = m.controls().seek {
                self.send(m, Command::SeekTo(pos.clamp(a, b)), t);
            }
        }
    }
    pub fn press(&mut self, ui: &GridLayer, m: &Media, p: Point, t: f64) -> Option<Action> {
        let visible = self.visible(t);
        self.wake(t);
        if !visible {
            return None;
        }
        let layout = Layout::new(ui);
        let target = layout.hit(p)?;
        if !target.enabled(m.controls()) {
            return None;
        }
        match target {
            Back => return Some(Action::Back),
            Settings => return Some(Action::Settings),
            Seek => self.drag = layout.seek(m, p.0),
            Toggle => self.send(m, Command::PlayPause, t),
            Next => self.send(m, Command::Next, t),
            Previous => self.send(m, Command::Previous, t),
        }
        None
    }
    pub fn key(&mut self, m: &Media, key: KeyCode, shift: bool, t: f64) {
        use KeyCode::*;
        self.wake(t);
        match key {
            Space => self.send(m, Command::PlayPause, t),
            KeyN => self.send(m, Command::Next, t),
            KeyP => self.send(m, Command::Previous, t),
            ArrowLeft | ArrowRight => {
                self.cancel();
                if let Some((a, b)) = m.controls().seek {
                    let step = if key == ArrowLeft { -5. } else { 5. };
                    let pos = self.preview().unwrap_or_else(|| m.position());
                    self.send(m, Command::SeekTo((pos + step).clamp(a, b)), t);
                } else {
                    self.notify(t, "Seek unavailable");
                }
            }
            BracketLeft | BracketRight => {
                let amount = if shift { 500 } else { 100 };
                let step = if key == BracketLeft { -amount } else { amount };
                if !m.adjust_offset(step) {
                    self.notify(t, "No active track");
                } else if (m.offset() + step).abs() > 2000 {
                    self.notify(t, "Lyric offset limit");
                }
            }
            _ => {}
        }
    }
    pub fn badge(&self, ui: &mut GridLayer, text: &str, t: f64) {
        if text.is_empty() || !self.visible(t) || ui.rows < 3 || ui.cols < 20 {
            return;
        }
        let layout = Layout::new(ui);
        let x = if layout.title_width >= text.len() {
            layout.title
        } else {
            layout.bar.x
        };
        if x + text.len() <= layout.buttons[3].1.x {
            ui.text(x, layout.bar.y, text, LILAC, PANEL);
        }
    }
    fn scene_rect(ui: &GridLayer) -> Rect {
        Rect {
            x: ui.cols.saturating_sub(24) / 2,
            y: 1,
            width: 21,
            height: if ui.cols >= 60 && ui.rows >= 10 { 3 } else { 0 },
        }
    }
    pub fn scene_hit(&self, ui: &GridLayer, point: Point, t: f64) -> bool {
        self.visible(t) && self.drag.is_none() && Self::scene_rect(ui).contains(point)
    }
    fn style_rect(ui: &GridLayer) -> Rect {
        Rect {
            x: ui.cols.saturating_sub(19),
            y: 1,
            width: 16,
            height: if ui.cols >= 42 && ui.rows >= 10 { 3 } else { 0 },
        }
    }
    pub fn style_hit(&self, ui: &GridLayer, point: Point, t: f64) -> bool {
        self.visible(t) && self.drag.is_none() && Self::style_rect(ui).contains(point)
    }
    pub fn draw(
        &mut self,
        ui: &mut GridLayer,
        m: &Media,
        cursor: Option<Point>,
        t: f64,
        style: crate::config::Style,
        scene: &str,
    ) {
        if ui.rows < 3 || ui.cols < 12 {
            return;
        }
        let l = Layout::new(ui);
        let controls = m.controls();
        let track = m.track();
        let y = l.bar.y + 1;
        let duration = track.map_or(0., |tr| tr.duration);
        let pos = self.preview().unwrap_or_else(|| m.position());
        if track.is_none() && ui.rows >= 10 {
            centered(
                ui,
                ui.rows / 2,
                if ui.cols >= 45 {
                    "   Play a song anywhere — I'll pick it up.   "
                } else if ui.cols >= 39 {
                    "Play a song anywhere — I'll pick it up."
                } else {
                    "  Play a song anywhere.  "
                },
                DIM,
            );
        }
        if !self.visible(t) {
            return;
        }
        let hover = if self.drag.is_some() {
            Some(Seek)
        } else {
            cursor.and_then(|p| l.hit(p))
        };
        if l.back.height > 0 {
            let (ink, bg) = if hover == Some(Back) {
                (PANEL, MINT)
            } else {
                (DIM, CLEAR)
            };
            ui.text(l.back.x, l.back.y + 1, super::back(ui.cols).1, ink, bg);
        }
        let r = Self::scene_rect(ui);
        if r.height > 0 {
            let (ink, bg) = if cursor.is_some_and(|p| self.scene_hit(ui, p, t)) {
                (PANEL, MINT)
            } else {
                (DIM, CLEAR)
            };
            self.scratch.clear();
            write!(self.scratch, "[ B ]  {scene:14}").unwrap();
            ui.text(r.x, r.y + 1, &self.scratch, ink, bg);
        }
        let r = Self::style_rect(ui);
        if r.height > 0 {
            let (ink, bg) = if cursor.is_some_and(|p| self.style_hit(ui, p, t)) {
                (PANEL, MINT)
            } else {
                (DIM, CLEAR)
            };
            self.scratch.clear();
            write!(self.scratch, "[ C ]  {:9}", style.label()).unwrap();
            ui.text(r.x, r.y + 1, &self.scratch, ink, bg);
        }
        ui.cells[l.bar.y * ui.cols..].fill(Cell::new(' ', WHITE, PANEL));
        for (target, r) in l.buttons {
            let enabled = target.enabled(controls);
            let color = if !enabled {
                MUTED
            } else if target == Toggle {
                MINT
            } else {
                WHITE
            };
            let (fg, bg) = if enabled && hover == Some(target) {
                (PANEL, color)
            } else {
                (color, PANEL)
            };
            for row in r.y..r.y + 3 {
                let i = row * ui.cols + r.x;
                ui.cells[i..i + r.width].fill(Cell::new(' ', fg, bg));
            }
            let i = y * ui.cols + r.x + (r.width - 2) / 2;
            let first = target.icon(m.playing()).first();
            ui.cells[i].glyph = first;
            ui.cells[i + 1].glyph = first + 1;
        }
        let fraction = if duration > 0. {
            (pos / duration).clamp(0., 1.)
        } else {
            0.
        };
        let knob = (fraction * l.bar.width.saturating_sub(1) as f64).round() as usize;
        for x in 0..l.bar.width {
            let (ch, color) = if duration <= 0. {
                ('─', MUTED)
            } else if x < knob {
                ('━', MINT)
            } else if x == knob {
                ('●', if self.drag.is_some() { WHITE } else { MINT })
            } else {
                ('─', MUTED)
            };
            ui.cells[y * ui.cols + l.bar.x + x] = Cell::new(
                ch,
                if controls.seek.is_some() {
                    color
                } else {
                    MUTED
                },
                PANEL,
            );
        }
        if l.time < l.title {
            let buf = &mut self.scratch;
            buf.clear();
            write!(buf, "{}", timestamp(pos)).unwrap();
            let split = buf.len();
            buf.push_str(" / ");
            if duration > 0. {
                write!(buf, "{}", timestamp(duration)).unwrap()
            } else {
                buf.push_str("--:--")
            }
            crate::media::clip(buf, 13);
            ui.text(l.time, y, buf, DIM, PANEL);
            ui.text(
                l.time,
                y,
                &buf[..split.min(buf.len())],
                if self.drag.is_some() { MINT } else { WHITE },
                PANEL,
            );
        }
        if let Some(tr) = track
            && l.title_width > 0
        {
            let title = if tr.title.is_empty() {
                "Unknown track"
            } else {
                &tr.title
            };
            let buf = &mut self.scratch;
            buf.clear();
            buf.extend(title.chars().take(l.title_width + 1).map(clean));
            if !tr.artist.is_empty() && buf.chars().count() + 7 <= l.title_width {
                ui.text(l.title, y, buf, WHITE, PANEL);
                let start = buf.chars().count();
                buf.clear();
                buf.push_str(" — ");
                buf.extend(tr.artist.chars().take(l.title_width - start).map(clean));
                crate::media::clip(buf, l.title_width - start);
                ui.text(l.title + start, y, buf, LILAC, PANEL);
            } else {
                crate::media::clip(buf, l.title_width);
                ui.text(l.title, y, buf, WHITE, PANEL);
            }
        }
        if l.bar.y == 0 {
            return;
        }
        if let Some((message, until)) = &self.toast
            && t < *until
            && hover != Some(Seek)
        {
            tip(ui, ui.cols / 2, l.bar.y.saturating_sub(2), message, MINT);
        } else if let Some(target) = hover.filter(|h| *h != Back) {
            let x = cursor.map_or(l.bar.x + knob, |p| p.0 as usize);
            let label = target.label(m.playing());
            let text = if !target.enabled(controls) {
                format!("{} unavailable", label.split("  ").next().unwrap_or(label))
            } else if target == Seek {
                let seconds = self.drag.or_else(|| l.seek(m, cursor?.0)).unwrap_or(pos);
                timestamp(seconds).to_string()
            } else {
                label.into()
            };
            tip(
                ui,
                x,
                l.bar.y - 1,
                &text,
                if target.enabled(controls) { MINT } else { DIM },
            );
        }
    }
}

fn clean(c: char) -> char {
    if c.is_control() { ' ' } else { c }
}
fn fit(s: &str, width: usize) -> String {
    let mut result: String = s.chars().take(width + 1).map(clean).collect();
    if result.chars().count() > width {
        result = result.chars().take(width.saturating_sub(3)).collect();
        result.push_str("...");
    }
    result
}
fn tip(ui: &mut GridLayer, x: usize, y: usize, s: &str, fg: Color) {
    let text = format!(" {} ", fit(s, ui.cols - 2));
    let width = text.chars().count();
    ui.text(
        x.saturating_sub(width / 2).min(ui.cols - width),
        y,
        &text,
        PANEL,
        fg,
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::grid::Grid;
    #[test]
    fn buttons_have_distinct_three_row_targets() {
        for (w, h) in [(60, 20), (89, 36), (90, 36), (150, 45), (400, 120)] {
            let l = Layout::new(&Grid::new(w, h).ui);
            assert!(l.bar.width >= 3);
            for (target, r) in l.buttons.into_iter().chain([(Seek, l.bar)]) {
                assert!(r.width >= 3 && r.height == 3);
                assert_eq!(r.y + r.height, h);
                for x in r.x..r.x + r.width {
                    for y in r.y..h {
                        assert_eq!(l.hit((x as f32, y as f32)), Some(target));
                    }
                }
            }
            assert_eq!(l.fraction(-50.), 0.);
            assert_eq!(l.fraction(l.bar.x as f32 + l.bar.width as f32 / 2.), 0.5);
            assert_eq!(l.fraction(w as f32), 1.);
        }
    }
    #[test]
    fn auto_hide_respects_activity_and_scrubbing() {
        let mut dock = Dock::default();
        assert!(dock.visible(90.));
        dock.auto_hide = true;
        dock.wake(7.);
        assert!(dock.visible(10.999));
        assert!(!dock.visible(11.));
        dock.drag = Some(1.);
        assert!(dock.visible(20.));
        dock.cancel();
        assert!(!dock.visible(20.));
    }
}
