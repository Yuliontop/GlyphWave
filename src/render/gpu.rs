use super::{atlas::Atlas, grid::Grid, pipeline::Pipeline};
use anyhow::{Context, Result, bail};
use std::sync::Arc;
use winit::{dpi::PhysicalSize, window::Window};

pub struct Gpu {
    pub window: Arc<Window>,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub grid: Grid,
    pipeline: Pipeline,
    fast_mode: wgpu::PresentMode,
    config: wgpu::SurfaceConfiguration,
}

impl Gpu {
    pub async fn new(window: Arc<Window>, px: u32, vsync: bool) -> Result<Self> {
        if cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() {
            match Self::open(window.clone(), px, vsync, wgpu::Backends::GL).await {
                Ok(gpu) => return Ok(gpu),
                Err(error) => tracing::warn!(%error,"Trying native GPU backends"),
            }
        }
        Self::open(window, px, vsync, wgpu::Backends::PRIMARY).await
    }
    async fn open(
        window: Arc<Window>,
        px: u32,
        vsync: bool,
        backends: wgpu::Backends,
    ) -> Result<Self> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        let instance = wgpu::Instance::new(desc.with_env());
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        tracing::info!(adapter = ?adapter.get_info().name,backend=?adapter.get_info().backend, "Graphics adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("No compatible surface format")?;
        let caps = surface.get_capabilities(&adapter);
        config.format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::has_srgb_suffix)
            .context("No sRGB surface format")?;
        use wgpu::PresentMode::*;
        let fast_mode = [Mailbox, Immediate, Fifo]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(Fifo);
        config.present_mode = if vsync { Fifo } else { fast_mode };
        tracing::info!(?fast_mode, "Unsynchronized presentation mode");
        let mut pipeline = Pipeline::new(&device, &queue, config.format, Atlas::new(px)?);
        let (cols, rows) = pipeline.resize(&device, &queue, config.width, config.height);
        let grid = Grid::new(cols, rows);
        surface.configure(&device, &config);
        Ok(Self {
            window,
            instance,
            surface,
            device,
            queue,
            config,
            grid,
            pipeline,
            fast_mode,
        })
    }
    pub fn cell(&self) -> [u32; 2] {
        self.pipeline.cell
    }
    pub fn change_atlas(&mut self, atlas: Atlas) {
        self.pipeline.change_atlas(&self.device, &self.queue, atlas);
        self.layout(self.config.width, self.config.height);
    }
    fn layout(&mut self, width: u32, height: u32) {
        let (cols, rows) = self
            .pipeline
            .resize(&self.device, &self.queue, width, height);
        if (cols, rows) != (self.grid.ui.cols, self.grid.ui.rows) {
            self.grid = Grid::new(cols, rows);
        }
    }
    pub fn cursor(&self, p: winit::dpi::PhysicalPosition<f64>) -> (f32, f32) {
        let [w, h] = self.pipeline.cell;
        // Match the centered integer origin used by cells.wgsl.
        (
            (p.x as f32 - (self.config.width % w / 2) as f32) / w as f32,
            (p.y as f32 - (self.config.height % h / 2) as f32) / h as f32,
        )
    }
    pub fn vsync(&self) -> bool {
        self.config.present_mode == wgpu::PresentMode::Fifo
    }
    pub fn set_vsync(&mut self, on: bool) {
        self.config.present_mode = if on {
            wgpu::PresentMode::Fifo
        } else {
            self.fast_mode
        };
        self.surface.configure(&self.device, &self.config);
    }
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.layout(size.width, size.height);
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }
    pub fn draw(&mut self, settings: &crate::config::Settings) -> Result<bool> {
        use wgpu::CurrentSurfaceTexture::*;
        let (frame, needs_resize) = match self.surface.get_current_texture() {
            Success(frame) => (frame, false),
            Suboptimal(frame) => (frame, true),
            status @ (Lost | Outdated) => {
                if matches!(status, Lost) {
                    self.surface = self.instance.create_surface(self.window.clone())?;
                }
                self.resize(self.window.inner_size());
                self.window.request_redraw();
                return Ok(false);
            }
            Timeout | Occluded => return Ok(false),
            Validation => bail!("Surface acquisition failed validation"),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0024,
                            g: 0.004,
                            b: 0.009,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.pipeline.draw(
                &self.queue,
                &mut pass,
                self.grid.composite(settings.halo),
                settings,
            );
        }
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        if needs_resize {
            self.resize(self.window.inner_size());
        }
        Ok(true)
    }
}
