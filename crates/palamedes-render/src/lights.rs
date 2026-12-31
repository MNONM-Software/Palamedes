//! Adds up the lights of a frame in a texture, and multiplies the colors by it. Knows nothing about
//! sprites: it receives their colors and their relief already drawn.

use crate::gpu::{Gpu, SURFACE_FORMAT, clear_value, extent, texture_entry};
use crate::{Color, Frame, Lighting, Size, Vec2};

/// Center, radius and height, and color with its intensity.
const LIGHT_FLOATS: usize = 8;
const LIGHT_BYTES: u64 = LIGHT_FLOATS as u64 * 4;
/// World units per pixel of the texture of the bloom. The same as in `lights.wgsl`.
const BLOOM_PIXEL: f32 = 2.0;
/// The corner of the screen, the zoom, the bloom and the vignette, and what fills 16 bytes.
const FINISH_BYTES: u64 = 8 * 4;
/// Faces the viewer.
const FLAT: Color = Color::rgb(128, 128, 255);

pub(crate) struct LightRenderer {
    glow_pipeline: wgpu::RenderPipeline,
    join_pipeline: wgpu::RenderPipeline,
    /// What is bright, and then blurred to each side.
    bloom_pipelines: [wgpu::RenderPipeline; 3],
    finish: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    pair_layout: wgpu::BindGroupLayout,
    lights: wgpu::Buffer,
    /// Created with the first frame that has lights.
    canvas: Option<Canvas>,
}

/// The textures, of the size of the screen except the ones of the bloom.
struct Canvas {
    size: Size,
    bloom_size: Size,
    color: wgpu::TextureView,
    relief: wgpu::TextureView,
    light: wgpu::TextureView,
    /// The first one ends with the result.
    bloom: [wgpu::TextureView; 2],
    /// What each step of the bloom reads.
    bloom_groups: [wgpu::BindGroup; 3],
    /// What adding up the lights reads. Only the first texture is used.
    glow_group: wgpu::BindGroup,
    join_group: wgpu::BindGroup,
}

impl LightRenderer {
    /// `view` is the uniform buffer with the camera.
    pub fn new(gpu: &Gpu, view: &wgpu::Buffer, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("lights.wgsl"));
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palamedes lights view"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX),
                uniform_entry(1, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let pair_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palamedes lights textures"),
            entries: &[texture_entry(0), texture_entry(1), texture_entry(2)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("palamedes lights"),
            bind_group_layouts: &[Some(&view_layout), Some(&pair_layout)],
            ..Default::default()
        });
        let pipeline = |vertex, fragment, buffers: &[_], topology, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("palamedes lights"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let glow_pipeline = pipeline(
            "glow_vertex",
            "glow_fragment",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: LIGHT_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            SURFACE_FORMAT,
            Some(wgpu::BlendState { color: add, alpha: add }),
        );
        let join_pipeline = pipeline(
            "join_vertex",
            "join_fragment",
            &[],
            wgpu::PrimitiveTopology::TriangleList,
            format,
            None,
        );
        let step = |fragment| {
            let topology = wgpu::PrimitiveTopology::TriangleList;
            pipeline("join_vertex", fragment, &[], topology, SURFACE_FORMAT, None)
        };
        let bloom_pipelines =
            ["bright_fragment", "blur_across_fragment", "blur_along_fragment"].map(step);
        let finish = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palamedes finish"),
            size: FINISH_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palamedes lights view"),
            layout: &view_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: finish.as_entire_binding() },
            ],
        });
        let lights = light_buffer(device, 64 * LIGHT_BYTES);
        Self {
            glow_pipeline,
            join_pipeline,
            bloom_pipelines,
            finish,
            view_group,
            pair_layout,
            lights,
            canvas: None,
        }
    }

    /// Draws the scene with `draw_scene`, to the textures of color and relief, and adds up its
    /// lights. Nothing is shown until [`Self::join`].
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        size: Size,
        frame: &Frame,
        lighting: &Lighting,
        draw_scene: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) {
        let count = self.upload(gpu, lighting);
        let has_bloom = self.upload_finish(gpu, size, frame, lighting);
        let seen = (frame.camera.visible_size(size) / BLOOM_PIXEL).ceil();
        let bloom_size = Size { width: seen.x as u32, height: seen.y as u32 };
        let canvas = match self.canvas.take() {
            Some(canvas) if canvas.size == size && canvas.bloom_size == bloom_size => canvas,
            _ => self.new_canvas(gpu, size, bloom_size),
        };
        let canvas = self.canvas.insert(canvas);

        let mut scene = begin(
            encoder,
            "palamedes scene",
            &[(&canvas.color, clear_value(frame.clear_color)), (&canvas.relief, clear_value(FLAT))],
        );
        draw_scene(&mut scene);
        drop(scene);

        let ambient = clear_value(lighting.ambient);
        let half =
            wgpu::Color { r: ambient.r / 2.0, g: ambient.g / 2.0, b: ambient.b / 2.0, a: 1.0 };
        let mut glow = begin(encoder, "palamedes lights", &[(&canvas.light, half)]);
        if count > 0 {
            glow.set_pipeline(&self.glow_pipeline);
            glow.set_bind_group(0, &self.view_group, &[]);
            glow.set_bind_group(1, &canvas.glow_group, &[]);
            glow.set_vertex_buffer(0, self.lights.slice(..u64::from(count) * LIGHT_BYTES));
            glow.draw(0..4, 0..count);
        }
        drop(glow);

        if has_bloom {
            let targets = [&canvas.bloom[0], &canvas.bloom[1], &canvas.bloom[0]];
            let steps = self.bloom_pipelines.iter().zip(&canvas.bloom_groups).zip(targets);
            for ((pipeline, group), target) in steps {
                let mut pass = begin(encoder, "palamedes bloom", &[(target, wgpu::Color::BLACK)]);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.view_group, &[]);
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }

    /// Leaves the lit scene in `target`. Returns the pass, to draw on top.
    pub fn join<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) -> wgpu::RenderPass<'a> {
        let mut pass = begin(encoder, "palamedes join", &[(target, wgpu::Color::BLACK)]);
        if let Some(canvas) = &self.canvas {
            pass.set_pipeline(&self.join_pipeline);
            pass.set_bind_group(0, &self.view_group, &[]);
            pass.set_bind_group(1, &canvas.join_group, &[]);
            pass.draw(0..3, 0..1);
        }
        pass
    }

    /// Returns whether there is bloom.
    fn upload_finish(&self, gpu: &Gpu, size: Size, frame: &Frame, lighting: &Lighting) -> bool {
        let corner = frame.camera.to_world(Vec2::new(0.0, size.height as f32), size);
        // `max` also takes out what is not a number.
        let bloom = lighting.bloom.max(0.0);
        let vignette = lighting.vignette.max(0.0).clamp(0.0, 1.0);
        let zoom = frame.camera.zoom(size) as f32;
        let values = [corner.x, corner.y, zoom, bloom, vignette, 0.0, 0.0, 0.0];
        let bytes: Vec<u8> = values.into_iter().flat_map(f32::to_ne_bytes).collect();
        gpu.queue.write_buffer(&self.finish, 0, &bytes);
        bloom > 0.0
    }

    /// Returns how many lights can be seen.
    fn upload(&mut self, gpu: &Gpu, lighting: &Lighting) -> u32 {
        // Written so that a value that is not a number leaves the light out.
        let bright = lighting.lights.iter().filter(|l| l.radius > 0.0 && l.intensity > 0.0);
        let bytes: Vec<u8> = bright
            .flat_map(|light| {
                let channel = |value: u8| f32::from(value) / 255.0 * light.intensity;
                let Color { r, g, b, .. } = light.color;
                let values: [f32; LIGHT_FLOATS] = [
                    light.position.x,
                    light.position.y,
                    light.radius,
                    light.height,
                    channel(r),
                    channel(g),
                    channel(b),
                    0.0,
                ];
                values
            })
            .flat_map(f32::to_ne_bytes)
            .collect();
        let needed = bytes.len() as u64;
        if needed > self.lights.size() {
            self.lights = light_buffer(&gpu.device, needed.next_power_of_two());
        }
        gpu.queue.write_buffer(&self.lights, 0, &bytes);
        (needed / LIGHT_BYTES) as u32
    }

    fn new_canvas(&self, gpu: &Gpu, size: Size, bloom_size: Size) -> Canvas {
        let view = |label, size| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SURFACE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let group = |views: [&wgpu::TextureView; 3]| {
            let entries = [0, 1, 2].map(|index| wgpu::BindGroupEntry {
                binding: index as u32,
                resource: wgpu::BindingResource::TextureView(views[index]),
            });
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("palamedes lights textures"),
                layout: &self.pair_layout,
                entries: &entries,
            })
        };
        let (color, relief) = (view("palamedes color", size), view("palamedes relief", size));
        let light = view("palamedes light", size);
        let bloom = [(); 2].map(|()| view("palamedes bloom", bloom_size));
        // A step cannot read what it writes, not even without using it.
        let bloom_groups = [
            group([&color, &light, &relief]),
            group([&bloom[0], &light, &relief]),
            group([&bloom[1], &light, &relief]),
        ];
        Canvas {
            size,
            bloom_size,
            glow_group: group([&relief, &color, &color]),
            join_group: group([&color, &light, &bloom[0]]),
            bloom,
            bloom_groups,
            color,
            relief,
            light,
        }
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Starts a pass that clears each target with its color.
fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    targets: &[(&wgpu::TextureView, wgpu::Color)],
) -> wgpu::RenderPass<'a> {
    let attachments: Vec<_> = targets
        .iter()
        .map(|&(view, color)| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        ..Default::default()
    })
}

fn light_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("palamedes lights"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
