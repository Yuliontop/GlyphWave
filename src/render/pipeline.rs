use super::{atlas::Atlas, grid::Cell};
use wgpu::{util::DeviceExt, *};

pub struct Pipeline {
    pipeline: RenderPipeline,
    bindings: BindGroup,
    dims: Buffer,
    instances: Buffer,
    pub(super) cell: [u32; 2],
}

fn instance_buffer(device: &Device, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("Cells"),
        size,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Pipeline {
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat, atlas: Atlas) -> Self {
        let shader = device.create_shader_module(include_wgsl!("shaders/cells.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Character grid"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: size_of::<Cell>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0=>Uint32,1=>Unorm8x4,2=>Unorm8x4],
                })],
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let dims = device.create_buffer(&BufferDescriptor {
            label: Some("Grid dimensions"),
            size: 32,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = Self::bind(device, queue, &pipeline, &dims, &atlas);
        Self {
            pipeline,
            bindings,
            dims,
            instances: instance_buffer(device, size_of::<Cell>() as u64),
            cell: atlas.cell,
        }
    }
    pub fn change_atlas(&mut self, device: &Device, queue: &Queue, atlas: Atlas) {
        self.cell = atlas.cell;
        self.bindings = Self::bind(device, queue, &self.pipeline, &self.dims, &atlas);
    }
    fn bind(
        device: &Device,
        queue: &Queue,
        pipeline: &RenderPipeline,
        dims: &Buffer,
        atlas: &Atlas,
    ) -> BindGroup {
        let texture = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Glyph coverage"),
                size: Extent3d {
                    width: atlas.size[0],
                    height: atlas.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            Default::default(),
            &atlas.pixels,
        );
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: dims.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
            ],
        })
    }
    pub fn resize(&mut self, device: &Device, queue: &Queue, w: u32, h: u32) -> (usize, usize) {
        let [cw, ch] = self.cell;
        let (cols, rows) = (w / cw, h / ch);
        let bytes = cols as u64 * rows as u64 * size_of::<Cell>() as u64;
        if bytes > self.instances.size() {
            self.instances = instance_buffer(device, bytes.next_power_of_two());
        }
        queue.write_buffer(&self.dims, 0, bytemuck::cast_slice(&[w, h, cw, ch]));
        (cols as usize, rows as usize)
    }
    pub fn draw(
        &self,
        queue: &Queue,
        pass: &mut RenderPass,
        cells: &[Cell],
        settings: &crate::config::Settings,
    ) {
        if cells.is_empty() {
            return;
        }
        let [r, g, b] = settings.theme.tint(settings.accent);
        let flags = u32::from(settings.glow)
            | (u32::from(settings.scanlines) << 1)
            | (u32::from(settings.theme != crate::config::Theme::FullColor) << 2)
            | (u32::from(settings.theme == crate::config::Theme::Custom) << 3);
        queue.write_buffer(
            &self.dims,
            16,
            bytemuck::cast_slice(&[r as u32, g as u32, b as u32, flags]),
        );
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(cells));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..4, 0..cells.len() as u32);
    }
}
