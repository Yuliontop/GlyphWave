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

pub struct App {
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
    pub fn new(settings: Settings) -> Self {
        Self {
            pending: None,
            gpu: None,
            settings,
            start: Instant::now(),
            pacer: Pacer::new(),
            hz: None,
            focused: true,
            hidden: false,
            error: None,
        }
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
            gpu.change_atlas(atlas?);
            self.pending = None;
        }
        let limit = effective_limit(
            self.settings.fps,
            self.settings.vsync,
            self.hz,
            self.focused,
        );
        self.pacer.advance(limit);
        pattern::draw(
            &mut gpu.grid,
            self.start.elapsed().as_secs_f64(),
            &self.settings,
            self.pacer.fps,
        );
        if gpu.draw(self.settings.halo)? && self.pacer.presented() && self.settings.show_fps {
            tracing::info!(fps=format_args!("{:.2}",self.pacer.fps),cap=self.settings.fps,vsync=self.settings.vsync,hz=?self.hz,focused=self.focused,cols=gpu.grid.ui.cols,rows=gpu.grid.ui.rows,"Frame sample");
        }
        Ok(())
    }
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
                self.pacer = Pacer::new();
                gpu.window.request_redraw();
            }
            WindowEvent::Occluded(hidden) => {
                self.hidden = hidden;
                self.pacer = Pacer::new();
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.pacer = Pacer::new();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                use KeyCode::*;
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                match key {
                    Digit1 => self.settings.fps = 30,
                    Digit2 => self.settings.fps = 60,
                    Digit3 => self.settings.fps = 120,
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
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.pending = Some(rx);
                        self.settings.font_size = px;
                        std::thread::spawn(move || {
                            let _ = tx.send(Atlas::new(px));
                        });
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
