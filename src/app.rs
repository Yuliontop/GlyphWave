use crate::render::gpu::Gpu;
use anyhow::Result;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

#[derive(Default)]
pub struct App {
    gpu: Option<Gpu>,
    pub error: Option<anyhow::Error>,
}

impl App {
    fn init(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let attrs = Window::default_attributes()
            .with_title("Glyphwave")
            .with_inner_size(PhysicalSize::new(1200, 720))
            .with_resizable(true);
        let window = Arc::new(events.create_window(attrs)?);
        self.gpu = Some(pollster::block_on(Gpu::new(window.clone()))?);
        window.request_redraw();
        Ok(())
    }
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
            WindowEvent::Resized(size) => {
                gpu.resize(size);
                gpu.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = gpu.draw() {
                    self.error = Some(error);
                    events.exit();
                }
            }
            _ => (),
        }
    }
}
