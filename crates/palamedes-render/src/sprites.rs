//! Draws all the sprites of a frame with one command. Built on `gpu`, which knows nothing about
//! them.

use std::ops::Range;

use glam::Vec2Swizzles;

use crate::atlas::{Atlas, Region};
use crate::gpu::{Gpu, SURFACE_FORMAT, layers_entry};
use crate::{Color, Frame, Picked, RenderError, Size, Sprite, Tag, Textures, Vec2};

/// Center, atlas origin, size, cosine and sine of the rotation, and size of the image of a sprite, as
/// five `vec2f`, and the layer of the atlas. After them goes the color, in 4 bytes.
const INSTANCE_FLOATS: usize = 11;
const INSTANCE_BYTES: u64 = (INSTANCE_FLOATS as u64 + 1) * 4;
/// How the shader reads the atlas and its relief. With one layer it is a plain texture: on the web, an array
/// needs two, and a game with few images would pay for one that is empty.
const ONE_LAYER: &str = "
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var relief: texture_2d<f32>;
fn color_at(place: vec3i) -> vec4f { return textureLoad(atlas, place.xy, 0); }
fn relief_at(place: vec3i) -> vec4f { return textureLoad(relief, place.xy, 0); }
";
const MANY_LAYERS: &str = "
@group(0) @binding(1) var atlas: texture_2d_array<f32>;
@group(0) @binding(2) var relief: texture_2d_array<f32>;
fn color_at(place: vec3i) -> vec4f { return textureLoad(atlas, place.xy, place.z, 0); }
fn relief_at(place: vec3i) -> vec4f { return textureLoad(relief, place.xy, place.z, 0); }
";
/// A 4x4 matrix and the screen size.
const VIEW_BYTES: u64 = 80;

pub(crate) struct SpriteRenderer {
    pipeline: wgpu::RenderPipeline,
    /// Draws to the textures that the lights need.
    surface_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    view: wgpu::Buffer,
    regions: Vec<Region>,
    instances: wgpu::Buffer,
    /// Reused between frames, to avoid asking for memory in each one.
    bytes: Vec<u8>,
}

impl SpriteRenderer {
    pub fn new(
        gpu: &Gpu,
        textures: &Textures,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let device = &gpu.device;
        let Atlas { size, layers, colors, relief, regions } = Atlas::new(textures)?;
        let reads = if layers == 1 { ONE_LAYER } else { MANY_LAYERS };
        let source = [include_str!("sprites.wgsl"), reads].concat();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("palamedes sprites"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palamedes sprites"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                layers_entry(1, layers),
                layers_entry(2, layers),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("palamedes sprites"),
            bind_group_layouts: &[Some(&bind_layout)],
            ..Default::default()
        });
        let pipeline = |entry_point, targets: &[_]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("palamedes sprites"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: INSTANCE_BYTES,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2,
                            4 => Float32x3, 5 => Unorm8x4
                        ],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let target = |format| {
            Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })
        };
        let surface_pipeline =
            pipeline("surface", &[target(SURFACE_FORMAT), target(SURFACE_FORMAT)]);
        let pipeline = pipeline("fragment", &[target(format)]);

        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palamedes view"),
            size: VIEW_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas_view = gpu.upload(size, layers, colors);
        let relief_view = gpu.upload(size, layers, relief);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palamedes sprites"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&relief_view),
                },
            ],
        });
        let instances = instance_buffer(device, 256 * INSTANCE_BYTES);
        Ok(Self {
            pipeline,
            surface_pipeline,
            bind_group,
            view,
            regions,
            instances,
            bytes: Vec::new(),
        })
    }

    pub fn pick(&self, frame: &Frame, point: Vec2, viewport: Size) -> Option<Picked> {
        pick(&self.regions, frame, point, viewport)
    }

    pub fn find(&self, frame: &Frame, tag: Tag) -> Option<Picked> {
        let sprite = frame.top_first().find(|sprite| sprite.tag == Some(tag))?;
        picked(&self.regions, sprite)
    }

    /// The camera, for whoever draws in the same world.
    pub fn view(&self) -> &wgpu::Buffer {
        &self.view
    }

    /// Sends the camera and the sprites of a frame. Goes before drawing them.
    pub fn upload(&mut self, gpu: &Gpu, frame: &Frame, viewport: Size) -> Result<(), RenderError> {
        self.bytes.clear();
        for sprite in frame.sprites.iter().chain(&frame.unlit) {
            let index = sprite.texture.0;
            let region = self
                .regions
                .get(index)
                .ok_or(RenderError::UnknownTexture { index, loaded: self.regions.len() })?;
            let turn = Vec2::from_angle(sprite.rotation);
            let image = Vec2::new(region.size.width as f32, region.size.height as f32);
            let size = sprite.size.unwrap_or(image);
            let instance: [f32; INSTANCE_FLOATS] = [
                sprite.position.x,
                sprite.position.y,
                region.x as f32,
                region.y as f32,
                size.x,
                size.y,
                turn.x,
                turn.y,
                image.x,
                image.y,
                region.layer as f32,
            ];
            self.bytes.extend(instance.iter().flat_map(|value| value.to_ne_bytes()));
            let Color { r, g, b, a } = sprite.color;
            self.bytes.extend([r, g, b, a]);
        }
        let needed = self.bytes.len() as u64;
        if needed > self.instances.size() {
            // Doubling keeps a growing game from asking for a new buffer in every frame.
            self.instances = instance_buffer(&gpu.device, needed.next_power_of_two());
        }
        gpu.queue.write_buffer(&self.instances, 0, &self.bytes);

        let matrix = frame.camera.view_projection(viewport).to_cols_array();
        let size = [viewport.width as f32, viewport.height as f32, 0.0, 0.0];
        let view: Vec<u8> = matrix.iter().chain(&size).flat_map(|v| v.to_ne_bytes()).collect();
        gpu.queue.write_buffer(&self.view, 0, &view);

        Ok(())
    }

    /// Draws some of the uploaded sprites: first the ones of `Frame::sprites`, then the unlit ones.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, sprites: Range<usize>) {
        self.draw_with(&self.pipeline, pass, sprites);
    }

    /// Draws their colors and their relief to two textures of `SURFACE_FORMAT`.
    pub fn draw_surface(&self, pass: &mut wgpu::RenderPass<'_>, sprites: Range<usize>) {
        self.draw_with(&self.surface_pipeline, pass, sprites);
    }

    fn draw_with(
        &self,
        pipeline: &wgpu::RenderPipeline,
        pass: &mut wgpu::RenderPass<'_>,
        sprites: Range<usize>,
    ) {
        if sprites.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        // WebGL2 cannot start from an instance: the buffer has to start there.
        let (start, end) =
            (sprites.start as u64 * INSTANCE_BYTES, sprites.end as u64 * INSTANCE_BYTES);
        pass.set_vertex_buffer(0, self.instances.slice(start..end));
        pass.draw(0..4, 0..sprites.len() as u32);
    }
}

/// The top sprite with a tag at `point`, in physical pixels from the top left corner. Uses the
/// whole rectangle of the image, turned as it is drawn, also where it is transparent.
fn pick(regions: &[Region], frame: &Frame, point: Vec2, viewport: Size) -> Option<Picked> {
    let world = frame.camera.to_world(point, viewport);
    // The last one is drawn on top.
    frame.top_first().find_map(|sprite| {
        let picked = picked(regions, sprite)?;
        let half = image_size(regions, sprite)? / 2.0;
        // Undoes the rotation, to compare with the image as it was drawn.
        let distance = Vec2::from_angle(-sprite.rotation).rotate(world - sprite.position).abs();
        (distance.x <= half.x && distance.y <= half.y).then_some(picked)
    })
}

/// `None` if the sprite has no tag.
fn picked(regions: &[Region], sprite: &Sprite) -> Option<Picked> {
    let image = image_size(regions, sprite)?;
    let turn = Vec2::from_angle(sprite.rotation).abs();
    let size = Vec2::new(image.dot(turn), image.dot(turn.yx()));
    Some(Picked { tag: sprite.tag?, position: sprite.position, size })
}

/// Without the rotation.
fn image_size(regions: &[Region], sprite: &Sprite) -> Option<Vec2> {
    let Size { width, height } = regions.get(sprite.texture.0)?.size;
    Some(sprite.size.unwrap_or(Vec2::new(width as f32, height as f32)))
}

fn instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("palamedes sprite instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, TextureId};

    #[test]
    fn picks_the_top_sprite_that_has_a_tag() {
        let region = |width, height| Region { layer: 0, x: 0, y: 0, size: Size { width, height } };
        let regions = [region(32, 16), region(8, 8)];
        let (wide, small) = (TextureId(0), TextureId(1));
        let camera = Camera { center: Vec2::ZERO, min_visible_height: 360 };
        let frame = Frame {
            unlit: vec![Sprite::new(small, Vec2::new(100.0, 0.0)).tagged("flame", 3)],
            ..Frame::new(
                Color::rgb(0, 0, 0),
                camera,
                vec![
                    Sprite::new(wide, Vec2::ZERO).tagged("below", 1),
                    Sprite::new(small, Vec2::new(10.0, 0.0)).tagged("above", 2),
                    // Covers everything, but cannot be selected.
                    Sprite::new(wide, Vec2::ZERO),
                ],
            )
        };
        // Zoom 2: the origin is at 640, 360, and up is less.
        let viewport = Size { width: 1280, height: 720 };
        let name =
            |x, y| pick(&regions, &frame, Vec2::new(x, y), viewport).map(|picked| picked.tag.name);
        assert_eq!(name(640.0, 360.0), Some("below"));
        assert_eq!(name(660.0, 360.0), Some("above"));
        assert_eq!(name(610.0, 345.0), Some("below"));
        assert_eq!(name(840.0, 360.0), Some("flame"));
        assert_eq!(name(640.0, 340.0), None);
        assert_eq!(name(600.0, 360.0), None);
    }

    #[test]
    fn picks_a_turned_sprite_where_it_is_drawn() {
        let regions = [Region { layer: 0, x: 0, y: 0, size: Size { width: 32, height: 8 } }];
        let picked = |angle, x, y| {
            let sprite = Sprite::new(TextureId(0), Vec2::ZERO).tagged("bar", 1).rotated(angle);
            let camera = Camera { center: Vec2::ZERO, min_visible_height: 100 };
            let frame = Frame::new(Color::rgb(0, 0, 0), camera, vec![sprite]);
            // Zoom 1, with the origin at 50, 50.
            pick(&regions, &frame, Vec2::new(x, y), Size { width: 100, height: 100 })
        };
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(picked(0.0, 64.0, 50.0).is_some());
        assert!(picked(quarter, 64.0, 50.0).is_none());
        let size = picked(quarter, 50.0, 36.0).expect("turned").size;
        assert!((size - Vec2::new(8.0, 32.0)).length() < 0.001, "{size}");
        // To the left, and in the screen up is less. The other diagonal is empty.
        assert!(picked(quarter / 2.0, 60.0, 40.0).is_some());
        assert!(picked(quarter / 2.0, 60.0, 60.0).is_none());
    }
}
