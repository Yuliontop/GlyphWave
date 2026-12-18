use crate::{
    config::Settings,
    render::{
        atlas::Atlas,
        gpu::Gpu,
        pacing::{Pacer, effective_limit},
        pattern,
    },
};
use anyhow::Result;
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use crate::{
    render::grid::{Cell, Grid},
    scenes::{self, Point, Scene, SceneCtx},
    ui::{
        self,
        menu::{Action, Menu, Screen},
    },
};
use winit::event::MouseButton;

#[derive(Default)]
struct Navigation {
    screen: Screen,
    back: Screen,
}

impl Navigation {
    fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Provider => {}
            Action::Listen => self.screen = Screen::Stage,
            Action::Settings => {
                self.back = self.screen;
                self.screen = Screen::Settings;
            }
            Action::Back => {
                self.screen = if self.screen == Screen::Settings {
                    self.back
                } else {
                    Screen::Menu
                }
            }
            Action::Quit => return true,
        }
        false
    }
}

struct Interface {
    menu: Menu,
    dock: ui::dock::Dock,
    lyrics: Option<crate::lyrics::Viewer>,
    stage: Box<dyn Scene>,
    media: Option<crate::media::Media>,
    nav: Navigation,
    field: Box<dyn Scene>,
    rng: rand_pcg::Pcg32,
    cursor: Option<Point>,
    previous: Option<Point>,
    last: f64,
}
impl Interface {
    fn new(media: Option<crate::media::Media>, settings: &Settings) -> Result<Self> {
        Ok(Self {
            menu: Menu::new()?,
            lyrics: media
                .as_ref()
                .map(|_| {
                    crate::lyrics::Viewer::new(
                        std::env::args_os().any(|arg| arg == "--offline" || arg == "--mock"),
                        settings,
                    )
                })
                .transpose()?,
            dock: Default::default(),
            stage: scenes::stage_field(),
            media,
            nav: Navigation::default(),
            field: scenes::create("field").expect("Field is built in"),
            rng: rand_pcg::Pcg32::new(42, 1),
            cursor: None,
            previous: None,
            last: 0.,
        })
    }
    fn hit(&mut self, grid: &Grid, point: Point) -> Option<Action> {
        match self.nav.screen {
            Screen::Menu => self.menu.point(&grid.ui, point),
            Screen::Settings
                if self.lyrics.as_ref().is_some_and(|l| !l.offline)
                    && ui::provider_rect(&grid.ui).contains(point) =>
            {
                Some(Action::Provider)
            }
            Screen::Settings => ui::back(grid.ui.cols)
                .0
                .contains(point)
                .then_some(Action::Back),
            Screen::Stage => None,
        }
    }
    fn key(&mut self, key: KeyCode) -> Option<Action> {
        match (self.nav.screen, key) {
            (Screen::Menu, _) => self.menu.key(key),
            (Screen::Stage, KeyCode::KeyS) => Some(Action::Settings),
            (Screen::Settings, KeyCode::KeyN) => Some(Action::Provider),
            (_, KeyCode::Escape) => Some(Action::Back),
            _ => None,
        }
    }
    fn activate(&mut self, events: &ActiveEventLoop, action: Action) {
        if action == Action::Provider
            && let Some(l) = &mut self.lyrics
        {
            l.toggle_provider();
        }
        self.dock.cancel();
        self.dock.wake(self.last);
        if self.nav.apply(action) {
            events.exit();
        }
        tracing::info!(?action,screen=?self.nav.screen,"Navigation");
        self.previous = None;
    }
    fn draw(&mut self, grid: &mut Grid, t: f64) {
        grid.lyrics.cells.fill(Cell::default());
        grid.ui.cells.fill(Cell::default());
        let dt = (t - self.last) as f32;
        let velocity = match (self.previous, self.cursor) {
            (Some((px, py)), Some((x, y))) if dt > 0. => ((x - px) / dt, (y - py) / dt),
            _ => (0., 0.),
        };
        self.previous = self.cursor;
        self.last = t;
        if self.nav.screen != Screen::Settings {
            let stage = self.nav.screen == Screen::Stage;
            let song_time = self.media.as_ref().and_then(|m| self.dock.song_time(m));
            let reduced = self
                .lyrics
                .as_ref()
                .is_some_and(|l| l.options.reduce_motion);
            let mut ctx = SceneCtx {
                t,
                dt,
                cols: grid.ui.cols as u16,
                rows: grid.ui.rows as u16,
                cursor: self.cursor,
                cursor_velocity: velocity,
                song_time,
                intensity: self.lyrics.as_ref().map_or(0., |l| l.intensity(song_time)),
                reduce_motion: reduced,
                rng: &mut self.rng,
            };
            if stage && let Some(media) = &self.media {
                if self.dock.waves {
                    pattern::waves(
                        &mut grid.background,
                        0,
                        grid.ui.rows,
                        t as f32 * if reduced { 0.165 } else { 0.55 },
                    );
                } else {
                    self.stage.update(&mut ctx);
                    self.stage.draw(&mut grid.background);
                }
                let carousel = self.lyrics.as_ref().is_some_and(|v| v.carousel_visible());
                let cols = grid.background.cols.max(1);
                let brightness = (60. + ctx.intensity * 15.) as u16;
                for row in grid.background.cells.chunks_mut(cols) {
                    for (x, cell) in row.iter_mut().enumerate() {
                        let level = if carousel {
                            let u = x as f32 / cols as f32;
                            let edge = ((u - 0.42).abs() * 2.0).clamp(0., 1.);
                            (14. + 47. * edge.powi(3)) as u16
                        } else {
                            brightness
                        };
                        for (channel, base) in cell.fg[..3].iter_mut().zip([7u16, 12, 25]) {
                            *channel = if carousel {
                                (base + u16::from(*channel).saturating_sub(base) * level / 100)
                                    as u8
                            } else {
                                (*channel as u16 * level / 100) as u8
                            };
                        }
                    }
                }
                if let Some(lyrics) = &mut self.lyrics {
                    lyrics.draw(
                        &mut grid.lyrics,
                        ctx.song_time,
                        t,
                        &self.stage.lyric_zones(),
                    );
                    self.dock
                        .draw(&mut grid.ui, media, self.cursor, t, lyrics.options.style);
                    self.dock.badge(&mut grid.ui, lyrics.badge(t), t);
                }
            } else {
                self.field.update(&mut ctx);
                self.field.draw(&mut grid.background);
                self.menu.draw(&mut grid.ui, t, self.media.as_ref());
            }
        } else {
            grid.background
                .cells
                .fill(Cell::new(' ', [0; 4], [7, 12, 25, 255]));
            ui::settings_panel(
                &mut grid.ui,
                self.cursor,
                self.lyrics
                    .as_ref()
                    .filter(|v| !v.offline)
                    .map(|v| v.netease_enabled),
            );
        }
    }
}

#[test]
fn back_follows_the_path_to_settings() {
    let mut nav = Navigation::default();
    for (action, expected) in [
        (Action::Settings, Screen::Settings),
        (Action::Back, Screen::Menu),
        (Action::Listen, Screen::Stage),
        (Action::Settings, Screen::Settings),
        (Action::Back, Screen::Stage),
        (Action::Back, Screen::Menu),
    ] {
        assert!(!nav.apply(action));
        assert_eq!(nav.screen, expected);
    }
    assert!(nav.apply(Action::Quit));
}

pub struct App {
    ui: Interface,
    pattern: bool,
    shift: bool,
    gpu: Option<Gpu>,
    pending: Option<std::sync::mpsc::Receiver<Result<Atlas>>>,
    settings: Settings,
    start: Instant,
    pacer: Pacer,
    hz: Option<f64>,
    focused: bool,
    hidden: bool,
    pub error: Option<anyhow::Error>,
}
impl App {
    pub fn new(settings: Settings, pattern: bool) -> Result<Self> {
        let media = if pattern {
            None
        } else {
            Some(crate::media::Media::start(
                std::env::args_os().any(|arg| arg == "--mock"),
                std::env::args_os().any(|arg| arg == "--trace-sync"),
                settings.lyric_offset_ms,
            )?)
        };
        let mut ui = Interface::new(media, &settings)?;
        ui.dock.auto_hide = settings.auto_hide_dock;
        Ok(Self {
            ui,
            pattern,
            shift: false,
            pending: None,
            gpu: None,
            settings,
            start: Instant::now(),
            pacer: Pacer::new(),
            hz: None,
            focused: true,
            hidden: false,
            error: None,
        })
    }
    fn init(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let attrs = Window::default_attributes()
            .with_title("Glyphwave")
            .with_inner_size(PhysicalSize::new(1200, 720))
            .with_resizable(true);
        let window = Arc::new(events.create_window(attrs)?);
        let gpu = pollster::block_on(Gpu::new(
            window.clone(),
            self.settings.font_size,
            self.settings.vsync,
        ))?;
        self.settings.vsync = gpu.vsync();
        self.hz = refresh(&window);
        self.gpu = Some(gpu);
        self.start = Instant::now();
        self.pacer = Pacer::new();
        window.request_redraw();
        Ok(())
    }
    fn render(&mut self) -> Result<()> {
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if self.hidden || gpu.window.is_minimized() == Some(true) {
            return Ok(());
        }
        if let Some(rx) = &self.pending
            && let Ok(atlas) = rx.try_recv()
        {
            let atlas = atlas?;
            if let Some(viewer) = &mut self.ui.lyrics {
                viewer.loaded = atlas.symbols.clone();
            }
            if gpu.cell() != atlas.cell {
                self.ui.cursor = None;
                self.ui.dock.cancel();
            }
            gpu.change_atlas(atlas);
            self.pending = None;
        }
        if let Some(media) = &mut self.ui.media {
            self.ui.dock.poll(media, self.start.elapsed().as_secs_f64());
            if let Some(lyrics) = &mut self.ui.lyrics {
                lyrics.poll(media);
                if self.pending.is_none()
                    && !lyrics.wanted.is_empty()
                    && lyrics.loaded != lyrics.wanted
                {
                    self.pending =
                        Some(build_atlas(self.settings.font_size, lyrics.wanted.clone()));
                }
            }
        }
        let limit = effective_limit(
            self.settings.fps,
            self.settings.vsync,
            self.hz,
            self.focused || self.ui.media.as_ref().is_some_and(|m| m.playing()),
        );
        self.pacer.advance(limit);
        let t = self.start.elapsed().as_secs_f64();
        if self.pattern {
            pattern::draw(&mut gpu.grid, t, &self.settings, self.pacer.fps);
        } else {
            self.ui.draw(&mut gpu.grid, t);
            if self.settings.show_fps {
                pattern::stats(&mut gpu.grid.ui, self.pacer.fps);
            }
        }
        if gpu.draw(self.settings.halo)? && self.pacer.presented() && self.settings.show_fps {
            tracing::info!(fps=format_args!("{:.2}",self.pacer.fps),cap=self.settings.fps,vsync=self.settings.vsync,hz=?self.hz,focused=self.focused,cols=gpu.grid.ui.cols,rows=gpu.grid.ui.rows,"Frame sample");
        }
        Ok(())
    }
}
fn build_atlas(px: u32, symbols: Arc<[char]>) -> std::sync::mpsc::Receiver<Result<Atlas>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Atlas::with_symbols(px, symbols));
    });
    rx
}
fn refresh(window: &Window) -> Option<f64> {
    window
        .current_monitor()?
        .refresh_rate_millihertz()
        .map(|v| v as f64 / 1000.)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.gpu.is_none()
            && let Err(error) = self.init(events)
        {
            self.error = Some(error);
            events.exit();
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(gpu) = &mut self.gpu else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.hz = refresh(&gpu.window)
            }
            WindowEvent::Resized(size) => {
                self.hidden = size.width == 0 || size.height == 0;
                gpu.resize(size);
                self.ui.cursor = None;
                self.ui.dock.cancel();
                self.pacer = Pacer::new();
                gpu.window.request_redraw();
            }
            WindowEvent::Occluded(hidden) => {
                self.hidden = hidden;
                self.pacer = Pacer::new();
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.ui.dock.cancel();
                }
                self.focused = focused;
                self.pacer = Pacer::new();
            }
            WindowEvent::ModifiersChanged(modifiers) => self.shift = modifiers.state().shift_key(),
            WindowEvent::CursorLeft { .. } => self.ui.cursor = None,
            WindowEvent::CursorMoved { position, .. } if !self.pattern => {
                let at = gpu.cursor(position);
                self.ui.cursor = Some(at);
                if self.ui.nav.screen == Screen::Menu {
                    self.ui
                        .field
                        .pointer_moved(at, self.start.elapsed().as_secs_f64());
                }
                let hover = if self.ui.nav.screen == Screen::Stage
                    && let Some(m) = &self.ui.media
                {
                    self.ui
                        .dock
                        .motion(&gpu.grid.ui, m, at, self.start.elapsed().as_secs_f64())
                } else {
                    self.ui.hit(&gpu.grid, at).is_some()
                };
                gpu.window.set_cursor(if hover {
                    winit::window::CursorIcon::Pointer
                } else {
                    winit::window::CursorIcon::Default
                });
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.ui.nav.screen == Screen::Stage && !self.pattern =>
            {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, dy) => dy,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if dy != 0.
                    && let Some(v) = &mut self.ui.lyrics
                {
                    v.scroll(-dy.signum() as i32, self.start.elapsed().as_secs_f64());
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if !self.pattern => {
                let t = self.start.elapsed().as_secs_f64();
                if state == ElementState::Released {
                    if let Some(m) = &self.ui.media {
                        self.ui.dock.release(m, t);
                    }
                } else if let Some(at) = self.ui.cursor {
                    let action = if self.ui.nav.screen == Screen::Stage
                        && let Some(m) = &self.ui.media
                    {
                        if self.ui.dock.style_hit(&gpu.grid.ui, at, t) {
                            self.ui.dock.wake(t);
                            if let Some(message) = self
                                .ui
                                .lyrics
                                .as_mut()
                                .and_then(|v| v.control(KeyCode::KeyC))
                            {
                                self.ui.dock.notify(t, message);
                            }
                            None
                        } else {
                            self.ui.dock.press(&gpu.grid.ui, m, at, t)
                        }
                    } else {
                        self.ui.hit(&gpu.grid, at)
                    };
                    if let Some(action) = action {
                        self.ui.activate(events, action);
                        gpu.window.set_cursor(winit::window::CursorIcon::Default);
                    } else if self.ui.nav.screen == Screen::Menu {
                        self.ui.field.click(at, self.start.elapsed().as_secs_f64());
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                use KeyCode::*;
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                if !self.pattern
                    && !self.shift
                    && let Some(action) = self.ui.key(key)
                {
                    self.ui.activate(events, action);
                    return;
                }
                if self.ui.nav.screen == Screen::Stage
                    && let Some(m) = &self.ui.media
                {
                    let t = self.start.elapsed().as_secs_f64();
                    self.ui.dock.key(m, key, self.shift, t);
                    if matches!(key, ArrowUp | ArrowDown)
                        && let Some(v) = &mut self.ui.lyrics
                    {
                        v.scroll(if key == ArrowUp { -1 } else { 1 }, t);
                    }
                    if let Some(message) = self
                        .ui
                        .lyrics
                        .as_mut()
                        .and_then(|viewer| viewer.control(key))
                    {
                        self.ui.dock.notify(t, message);
                    }
                    if matches!(key, KeyF | F11) {
                        let fullscreen = gpu
                            .window
                            .fullscreen()
                            .is_none()
                            .then_some(winit::window::Fullscreen::Borderless(None));
                        gpu.window.set_fullscreen(fullscreen);
                    }
                }
                let fps_key = self.pattern || self.shift;
                match key {
                    Digit1 if fps_key => self.settings.fps = 30,
                    Digit2 if fps_key => self.settings.fps = 60,
                    Digit3 if fps_key => self.settings.fps = 120,
                    Digit4 => self.settings.fps = 240,
                    Digit5 => self.settings.fps = 360,
                    Digit6 => self.settings.fps = 0,
                    Equal | Minus if self.pending.is_none() => {
                        let px = if key == Equal {
                            self.settings.font_size + 1
                        } else {
                            self.settings.font_size - 1
                        }
                        .clamp(8, 64);
                        let symbols = self
                            .ui
                            .lyrics
                            .as_ref()
                            .map(|l| l.wanted.clone())
                            .unwrap_or_default();
                        self.pending = Some(build_atlas(px, symbols));
                        self.settings.font_size = px;
                    }
                    KeyV => {
                        gpu.set_vsync(!gpu.vsync());
                        self.settings.vsync = gpu.vsync();
                    }
                    F3 => self.settings.show_fps = !self.settings.show_fps,
                    _ => return,
                }
                self.pacer = Pacer::new();
                gpu.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.render() {
                    self.error = Some(error);
                    events.exit();
                }
            }
            _ => (),
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(gpu) = &self.gpu else { return };
        if self.hidden || gpu.window.is_minimized() == Some(true) {
            events.set_control_flow(ControlFlow::Wait);
            return;
        }
        let flow = self.pacer.wait();
        events.set_control_flow(flow);
        if flow == ControlFlow::Poll {
            gpu.window.request_redraw();
        }
    }
}
