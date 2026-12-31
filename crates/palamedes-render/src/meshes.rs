//! Draws the 3D scene of a frame. Built on `gpu`, next to `sprites`: they do not know each other.
//!
//! In three passes: how far the sun reaches (the shadows), the scene in linear light with four
//! samples per pixel, and its conversion to the sRGB of the screen. With `Look::corners` there are
//! three more before the scene, with half of the pixels: where each surface is and where it looks,
//! how open to the sky it is, and the same without noise. The lamps are drawn before, from above, to
//! a small square around what the camera looks at. With `Look::glow`, what shines is taken after the
//! scene to a small image, and spread.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Weak};

use glam::camera::rh;
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::gpu::{Gpu, clear_value, extent, texture_entry};
use crate::model::Vertex;
use crate::model::{to_linear, to_srgb};
use crate::scene::GroupData;
use crate::{
    Frame, Image, Instance, Lamp, Look, Material, Model, ModelId, RenderError, Scene, Shape, Size,
};

/// Every image of a model ends with this size, because they share one texture with many layers.
const LAYER_SIDE: u32 = 512;
const MAX_IMAGE_SIDE: u32 = 2048;
/// What every WebGL2 browser supports, less the ones that `layer_count` may add.
const MAX_LAYERS: usize = 250;
const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Of what the passes of the corners leave.
const NEAR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADOW_SIDE: u32 = 2048;
/// How far from the target there are shadows, for each meter between it and the eye.
const SHADOW_REACH: f32 = 1.2;
const VERTEX_BYTES: u64 = 36;
const LAMP_BYTES: u64 = 40;
const LAMP_SIDE: u32 = 1024;
/// The same number is in the shader.
const GLOW_HEIGHT: u32 = 270;
const INSTANCE_BYTES: u64 = 24;
/// Two matrices and fifteen vectors.
const VIEW_BYTES: u64 = 2 * 64 + 15 * 16;

/// Where the triangles of a model are in the buffer of indices.
struct Mesh {
    near: Range<u32>,
    far: Option<(Range<u32>, f32)>,
}

impl Mesh {
    fn at(&self, distance: f32) -> Range<u32> {
        match &self.far {
            Some((far, from)) if distance >= *from => far.clone(),
            _ => self.near.clone(),
        }
    }
}

/// What a group left in the GPU. An empty buffer has no place there.
#[derive(Clone, Debug, PartialEq)]
struct GroupBuffers {
    copies: Option<wgpu::Buffer>,
    shape: Option<ShapeBuffers>,
}

#[derive(Clone, Debug, PartialEq)]
struct ShapeBuffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

/// One command: some copies of one model.
struct Draw {
    /// The group, or `None` for what moves.
    group: Option<usize>,
    indices: Range<u32>,
    instances: Range<usize>,
}

/// The textures that have the size of the window.
struct Targets {
    size: Size,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// `color`, with its samples joined.
    joined: wgpu::TextureView,
    finish: wgpu::BindGroup,
    corners: Option<CornerTargets>,
    /// What shines, and the same spread to the sides. Both change of place while it is spread.
    glow: Option<[(wgpu::TextureView, wgpu::BindGroup); 2]>,
}

/// With half of the pixels of the window. Each one is a texture and the way to read it.
struct CornerTargets {
    depth: wgpu::TextureView,
    near: (wgpu::TextureView, wgpu::BindGroup),
    noisy: (wgpu::TextureView, wgpu::BindGroup),
    soft: (wgpu::TextureView, wgpu::BindGroup),
}

pub(crate) struct MeshRenderer {
    meshes: Vec<Mesh>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    view: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    surface_group: wgpu::BindGroup,
    /// Of the image that a pass leaves to the next one.
    before_layout: wgpu::BindGroupLayout,
    /// For a scene without corners.
    nothing_before: wgpu::BindGroup,
    near_pipeline: wgpu::RenderPipeline,
    corners_pipeline: wgpu::RenderPipeline,
    soften_pipeline: wgpu::RenderPipeline,
    /// Takes what shines, and spreads it to the sides and then up and down.
    glow_pipelines: [wgpu::RenderPipeline; 3],
    lamp_pipeline: wgpu::RenderPipeline,
    lamps: wgpu::Buffer,
    lamp_target: wgpu::TextureView,
    shadow: wgpu::TextureView,
    shadow_pipeline: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    finish_pipeline: wgpu::RenderPipeline,
    targets: Option<Targets>,
    /// By the address of the group. The `Weak` keeps it from being used by another one.
    groups: HashMap<usize, (Weak<GroupData>, GroupBuffers)>,
    /// With the layer of the image of each one.
    materials: Vec<(Material, u8)>,
    /// One copy that changes nothing: a shape is drawn as if it was a model.
    itself: wgpu::Buffer,
    moving: wgpu::Buffer,
}

impl MeshRenderer {
    pub fn new(
        gpu: &Gpu,
        models: &[Model],
        materials: &[Material],
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let device = &gpu.device;
        let mut packed = Packed::default();
        let mut meshes = Vec::new();
        for model in models {
            let near = packed.add(model)?;
            let far = match &model.far {
                Some((far, distance)) => Some((packed.add(far)?, *distance)),
                None => None,
            };
            meshes.push(Mesh { near, far });
        }
        let materials = materials
            .iter()
            .map(|material| {
                let layer = match &material.image {
                    Some(image) => packed.layer(image)?,
                    None => 0,
                };
                Ok((material.clone(), layer))
            })
            .collect::<Result<_, RenderError>>()?;
        let buffer = |contents: &[u8], usage| {
            let label = Some("palamedes models");
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents, usage })
        };
        let vertices = buffer(&packed.vertices, wgpu::BufferUsages::VERTEX);
        let indices = buffer(&packed.indices, wgpu::BufferUsages::INDEX);
        let itself = Instance::new(ModelId { index: 0, bounds: [Vec3::ZERO; 2] }, Vec3::ZERO);
        let itself = buffer(&instance_bytes([&itself]), wgpu::BufferUsages::VERTEX);
        let layers = upload_layers(gpu, &packed.images);

        let shadow = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("palamedes shadows"),
                size: extent(Size { width: SHADOW_SIDE, height: SHADOW_SIDE }),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palamedes scene view"),
            size: VIEW_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let layout = |entries: &[_]| {
            let label = Some("palamedes scene");
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label, entries })
        };
        let view_layout = layout(&[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }]);
        let read = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let surface_layout = layout(&[
            read(
                0,
                texture(
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::D2Array,
                ),
            ),
            read(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            read(2, texture(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2)),
            read(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            read(
                4,
                texture(
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::D2,
                ),
            ),
        ]);
        let before_layout = layout(&[texture_entry(0)]);
        let white = Image { size: Size { width: 1, height: 1 }, pixels: vec![255; 4] };
        let nothing = gpu.upload(&white).create_view(&Default::default());
        let nothing_before = read_group(device, &before_layout, &nothing);

        let view_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palamedes scene view"),
            layout: &view_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let repeat = wgpu::AddressMode::Repeat;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("palamedes models"),
            address_mode_u: repeat,
            address_mode_v: repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // Without this, a street seen from the side is a blur.
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("palamedes shadows"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let lamp_target = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("palamedes lamps"),
                size: extent(Size { width: LAMP_SIDE, height: LAMP_SIDE }),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: NEAR_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let surface_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palamedes scene"),
            layout: &surface_layout,
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(&layers)),
                entry(1, wgpu::BindingResource::Sampler(&sampler)),
                entry(2, wgpu::BindingResource::TextureView(&shadow)),
                entry(3, wgpu::BindingResource::Sampler(&shadow_sampler)),
                entry(4, wgpu::BindingResource::TextureView(&lamp_target)),
            ],
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("meshes.wgsl"));
        let pipeline = |vertex,
                        fragment: Option<(&str, wgpu::TextureFormat)>,
                        layouts: &[_],
                        buffers: &[_],
                        depth,
                        samples| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("palamedes scene"),
                bind_group_layouts: layouts,
                ..Default::default()
            });
            let targets = fragment.map(|(_, format)| [Some(format.into())]);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("palamedes scene"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                // Both sides are drawn: leaves, clothes and fences are thin.
                primitive: Default::default(),
                depth_stencil: depth,
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: fragment.zip(targets.as_ref()).map(|((entry_point, _), targets)| {
                    wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry_point),
                        compilation_options: Default::default(),
                        targets,
                    }
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let copies = [
            Some(wgpu::VertexBufferLayout {
                array_stride: VERTEX_BYTES,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint8x4,
                    8 => Unorm8x4
                ],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: INSTANCE_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32, 7 => Unorm8x4],
            }),
        ];
        let depth = |bias| {
            Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias,
            })
        };
        let shadow_bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        let shadow_pipeline =
            pipeline("shadow_vertex", None, &[Some(&view_layout)], &copies, depth(shadow_bias), 1);
        let scene_pipeline = pipeline(
            "vertex",
            Some(("fragment", SCENE_FORMAT)),
            &[Some(&view_layout), Some(&surface_layout), Some(&before_layout)],
            &copies,
            depth(Default::default()),
            SAMPLES,
        );
        let near_pipeline = pipeline(
            "vertex",
            Some(("near_fragment", NEAR_FORMAT)),
            &[Some(&view_layout)],
            &copies,
            depth(Default::default()),
            1,
        );
        let over_screen = |fragment, format| {
            let layouts = [Some(&view_layout), None, Some(&before_layout), Some(&before_layout)];
            pipeline("finish_vertex", Some((fragment, format)), &layouts, &[], None, 1)
        };
        let glow_pipelines = ["shine_fragment", "aside_fragment", "upward_fragment"]
            .map(|fragment| over_screen(fragment, SCENE_FORMAT));
        let lamp_pipeline = lamp_pipeline(device, &shader, &view_layout);
        let corners_pipeline = over_screen("corners_fragment", NEAR_FORMAT);
        let soften_pipeline = over_screen("soften_fragment", NEAR_FORMAT);
        let finish_pipeline = over_screen("finish_fragment", format);

        Ok(Self {
            meshes,
            vertices,
            indices,
            view,
            view_group,
            surface_group,
            before_layout,
            nothing_before,
            near_pipeline,
            corners_pipeline,
            soften_pipeline,
            glow_pipelines,
            lamp_pipeline,
            lamps: instance_buffer(device, 64 * LAMP_BYTES),
            lamp_target,
            shadow,
            shadow_pipeline,
            pipeline: scene_pipeline,
            finish_pipeline,
            targets: None,
            groups: HashMap::new(),
            materials,
            itself,
            moving: instance_buffer(device, 64 * INSTANCE_BYTES),
        })
    }

    /// Draws everything, and leaves open the pass of `target`, to draw over it.
    pub fn draw<'a>(
        &mut self,
        gpu: &Gpu,
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: Size,
        frame: &Frame,
        scene: &Scene,
    ) -> Result<wgpu::RenderPass<'a>, RenderError> {
        self.upload_groups(gpu, scene)?;
        let moving = self.sort_moving(scene)?;
        let bytes = instance_bytes(moving.iter().map(|(_, instance)| *instance));
        if bytes.len() as u64 > self.moving.size() {
            self.moving = instance_buffer(&gpu.device, (bytes.len() as u64).next_power_of_two());
        }
        gpu.queue.write_buffer(&self.moving, 0, &bytes);

        let view_projection = scene.camera.view_projection(size, scene.view_distance);
        let (shadow, reach) = shadow_view(scene);
        let view = view_bytes(frame, scene, size, view_projection, shadow, reach);
        gpu.queue.write_buffer(&self.view, 0, &view);

        let targets = match self.targets.take() {
            Some(targets)
                if targets.size == size
                    && targets.corners.is_some() == scene.look.corners.is_some()
                    && targets.glow.is_some() == (scene.look.glow > 0.0) =>
            {
                targets
            }
            _ => self.create_targets(&gpu.device, size, &scene.look),
        };

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("palamedes shadows"),
                depth_stencil_attachment: Some(depth_attachment(
                    &self.shadow,
                    wgpu::StoreOp::Store,
                )),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.view_group, &[]);
            self.draw_copies(&mut pass, scene, &moving, shadow);
        }
        if !scene.lamps.is_empty() {
            let bytes = lamp_bytes(&scene.lamps);
            if bytes.len() as u64 > self.lamps.size() {
                let size = (bytes.len() as u64).next_power_of_two();
                self.lamps = instance_buffer(&gpu.device, size);
            }
            gpu.queue.write_buffer(&self.lamps, 0, &bytes);
            let mut pass = begin_near_pass(encoder, &self.lamp_target, None, wgpu::Color::BLACK);
            pass.set_pipeline(&self.lamp_pipeline);
            pass.set_bind_group(0, &self.view_group, &[]);
            pass.set_vertex_buffer(0, self.lamps.slice(..));
            pass.draw(0..4, 0..scene.lamps.len() as u32);
        }
        if let Some(corners) = &targets.corners {
            {
                let depth = depth_attachment(&corners.depth, wgpu::StoreOp::Discard);
                let mut pass =
                    begin_near_pass(encoder, &corners.near.0, Some(depth), wgpu::Color::WHITE);
                pass.set_pipeline(&self.near_pipeline);
                pass.set_bind_group(0, &self.view_group, &[]);
                self.draw_copies(&mut pass, scene, &moving, view_projection);
            }
            for (pipeline, from, to) in [
                (&self.corners_pipeline, &corners.near, &corners.noisy),
                (&self.soften_pipeline, &corners.noisy, &corners.soft),
            ] {
                let mut pass = begin_near_pass(encoder, &to.0, None, wgpu::Color::WHITE);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.view_group, &[]);
                pass.set_bind_group(2, &from.1, &[]);
                pass.set_bind_group(3, &self.nothing_before, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("palamedes scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    depth_slice: None,
                    resolve_target: Some(&targets.joined),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(linear_clear(frame.clear_color)),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(depth_attachment(
                    &targets.depth,
                    wgpu::StoreOp::Discard,
                )),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.view_group, &[]);
            pass.set_bind_group(1, &self.surface_group, &[]);
            let before = targets.corners.as_ref().map(|corners| &corners.soft.1);
            pass.set_bind_group(2, before.unwrap_or(&self.nothing_before), &[]);
            self.draw_copies(&mut pass, scene, &moving, view_projection);
        }
        if let Some([first, second]) = &targets.glow {
            let steps = [(&targets.finish, first), (&first.1, second), (&second.1, first)];
            for (pipeline, (from, to)) in self.glow_pipelines.iter().zip(steps) {
                let mut pass = begin_near_pass(encoder, &to.0, None, wgpu::Color::BLACK);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.view_group, &[]);
                pass.set_bind_group(2, from, &[]);
                pass.set_bind_group(3, &self.nothing_before, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let mut pass = Gpu::begin_pass(encoder, target, frame.clear_color);
        pass.set_pipeline(&self.finish_pipeline);
        pass.set_bind_group(0, &self.view_group, &[]);
        pass.set_bind_group(2, &targets.finish, &[]);
        let glow = targets.glow.as_ref().map(|[first, _]| &first.1);
        pass.set_bind_group(3, glow.unwrap_or(&self.nothing_before), &[]);
        pass.draw(0..3, 0..1);
        self.targets = Some(targets);
        Ok(pass)
    }

    /// Sends the groups that were not there, and forgets the ones that nobody keeps.
    fn upload_groups(&mut self, gpu: &Gpu, scene: &Scene) -> Result<(), RenderError> {
        self.groups.retain(|_, (group, _)| group.strong_count() > 0);
        for group in &scene.groups {
            let key = Arc::as_ptr(&group.0) as usize;
            if self.groups.contains_key(&key) {
                continue;
            }
            for (model, _) in &group.0.models {
                self.mesh(*model)?;
            }
            let buffer = |contents: &[u8], usage| {
                let label = Some("palamedes group");
                let new = wgpu::util::BufferInitDescriptor { label, contents, usage };
                gpu.device.create_buffer_init(&new)
            };
            let GroupData { instances, shape, .. } = &*group.0;
            let copies = (!instances.is_empty())
                .then(|| buffer(&instance_bytes(instances), wgpu::BufferUsages::VERTEX));
            let shape = if shape.is_empty() {
                None
            } else {
                let indices: Vec<u8> =
                    shape.indices.iter().flat_map(|index| index.to_ne_bytes()).collect();
                Some(ShapeBuffers {
                    vertices: buffer(&self.shape_bytes(shape)?, wgpu::BufferUsages::VERTEX),
                    indices: buffer(&indices, wgpu::BufferUsages::INDEX),
                    count: shape.indices.len() as u32,
                })
            };
            self.groups.insert(key, (Arc::downgrade(&group.0), GroupBuffers { copies, shape }));
        }
        Ok(())
    }

    fn shape_bytes(&self, shape: &Shape) -> Result<Vec<u8>, RenderError> {
        let mut bytes = Vec::with_capacity(shape.vertices.len() * VERTEX_BYTES as usize);
        for vertex in &shape.vertices {
            let (index, loaded) = (vertex.material.0, self.materials.len());
            let (material, layer) =
                self.materials.get(index).ok_or(RenderError::UnknownMaterial { index, loaded })?;
            let vertex = Vertex {
                position: vertex.position,
                normal: vertex.normal,
                place: vertex.place,
                color: material.tinted(vertex.tint),
                tinted: false,
                ..material.look
            };
            add_vertex(&mut bytes, &vertex, *layer);
        }
        Ok(bytes)
    }

    /// What moves, with the triangles that each copy uses, next to the others that use the same.
    fn sort_moving<'a>(
        &self,
        scene: &'a Scene,
    ) -> Result<Vec<(Range<u32>, &'a Instance)>, RenderError> {
        let mut sorted = Vec::with_capacity(scene.moving.len());
        for instance in &scene.moving {
            let (center, radius) = instance.ball();
            let away = scene.camera.eye.distance(center) - radius;
            sorted.push((self.mesh(instance.model.index)?.at(away), instance));
        }
        sorted.sort_by_key(|(indices, _)| indices.start);
        Ok(sorted)
    }

    fn mesh(&self, index: usize) -> Result<&Mesh, RenderError> {
        let loaded = self.meshes.len();
        self.meshes.get(index).ok_or(RenderError::UnknownModel { index, loaded })
    }

    /// Draws what is inside of `clip`, the same with the eye and with the sun.
    fn draw_copies(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        scene: &Scene,
        moving: &[(Range<u32>, &Instance)],
        clip: Mat4,
    ) {
        let sides = sides(clip);
        let mut draws = Vec::new();
        let mut shapes = Vec::new();
        for (place, group) in scene.groups.iter().enumerate() {
            let group = &group.0;
            if !is_inside(&sides, group.center, group.radius) {
                continue;
            }
            shapes.extend(self.buffers(scene, place).and_then(|buffers| buffers.shape.as_ref()));
            // The same in the shadows, so that what is seen and its shadow have the same shape.
            let away = scene.camera.eye.distance(group.center) - group.radius;
            draws.extend(group.models.iter().map(|(model, instances)| Draw {
                group: Some(place),
                indices: self.meshes[*model].at(away),
                instances: instances.clone(),
            }));
        }
        let mut start = 0;
        for same in moving.chunk_by(|(a, _), (b, _)| a == b) {
            let instances = start..start + same.len();
            start = instances.end;
            draws.push(Draw { group: None, indices: same[0].0.clone(), instances });
        }

        for ShapeBuffers { vertices, indices, count } in shapes {
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_vertex_buffer(1, self.itself.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
        // Without models their buffers are empty, and they cannot be used.
        if draws.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for Draw { group, indices, instances } in draws {
            let buffer = match group {
                Some(place) => {
                    let copies = self.buffers(scene, place).and_then(|all| all.copies.as_ref());
                    let Some(copies) = copies else { continue };
                    copies
                }
                None => &self.moving,
            };
            // WebGL2 cannot start from an instance: the buffer has to start there.
            let bytes =
                instances.start as u64 * INSTANCE_BYTES..instances.end as u64 * INSTANCE_BYTES;
            pass.set_vertex_buffer(1, buffer.slice(bytes));
            pass.draw_indexed(indices, 0, 0..instances.len() as u32);
        }
    }

    fn buffers(&self, scene: &Scene, group: usize) -> Option<&GroupBuffers> {
        let key = Arc::as_ptr(&scene.groups[group].0) as usize;
        self.groups.get(&key).map(|(_, buffers)| buffers)
    }

    fn create_targets(&self, device: &wgpu::Device, size: Size, look: &Look) -> Targets {
        let texture = |size, format, sample_count, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("palamedes scene"),
                    size: extent(size),
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let none = wgpu::TextureUsages::empty();
        let read = |size, format| {
            let view = texture(size, format, 1, wgpu::TextureUsages::TEXTURE_BINDING);
            let group = read_group(device, &self.before_layout, &view);
            (view, group)
        };
        let half = Size { width: size.width.div_ceil(2), height: size.height.div_ceil(2) };
        let (joined, finish) = read(size, SCENE_FORMAT);
        Targets {
            size,
            color: texture(size, SCENE_FORMAT, SAMPLES, none),
            depth: texture(size, DEPTH_FORMAT, SAMPLES, none),
            joined,
            finish,
            glow: (look.glow > 0.0).then(|| {
                let width = size.width * GLOW_HEIGHT / size.height.max(1);
                let small = Size { width: width.max(1), height: GLOW_HEIGHT };
                [read(small, SCENE_FORMAT), read(small, SCENE_FORMAT)]
            }),
            corners: look.corners.is_some().then(|| CornerTargets {
                depth: texture(half, DEPTH_FORMAT, 1, none),
                near: read(half, NEAR_FORMAT),
                noisy: read(half, NEAR_FORMAT),
                soft: read(half, NEAR_FORMAT),
            }),
        }
    }
}

/// Every model together, ready to be sent.
#[derive(Default)]
struct Packed {
    vertices: Vec<u8>,
    count: u32,
    indices: Vec<u8>,
    /// Without repeating. The layer 0 is white, so the first one is in the layer 1.
    images: Vec<Arc<Image>>,
}

impl Packed {
    /// The one of an image, that is added if it was not there.
    fn layer(&mut self, image: &Arc<Image>) -> Result<u8, RenderError> {
        let Size { width, height } = image.size;
        if width != height || !width.is_power_of_two() || width > MAX_IMAGE_SIDE {
            return Err(RenderError::InvalidModelImage { width, height, max: MAX_IMAGE_SIDE });
        }
        let same = |other: &Arc<Image>| Arc::ptr_eq(other, image) || other == image;
        let place = self.images.iter().position(same).unwrap_or_else(|| {
            self.images.push(image.clone());
            self.images.len() - 1
        });
        let images = self.images.len();
        if images > MAX_LAYERS {
            return Err(RenderError::TooManyModelImages { images, max: MAX_LAYERS });
        }
        Ok(place as u8 + 1)
    }

    fn add(&mut self, model: &Model) -> Result<Range<u32>, RenderError> {
        let layers =
            model.images.iter().map(|image| self.layer(image)).collect::<Result<Vec<_>, _>>()?;
        for vertex in &model.vertices {
            let layer = vertex.image.map_or(0, |image| layers[image]);
            add_vertex(&mut self.vertices, vertex, layer);
        }
        let start = (self.indices.len() / 4) as u32;
        // WebGL2 cannot add the first vertex by itself.
        let indices = model.indices.iter().map(|index| index + self.count);
        self.indices.extend(indices.flat_map(u32::to_ne_bytes));
        self.count += model.vertices.len() as u32;
        Ok(start..start + model.indices.len() as u32)
    }
}

fn add_vertex(bytes: &mut Vec<u8>, vertex: &Vertex, layer: u8) {
    let floats = |bytes: &mut Vec<u8>, values: &[f32]| {
        bytes.extend(values.iter().flat_map(|value| value.to_ne_bytes()));
    };
    floats(bytes, &vertex.position.to_array());
    let normal = vertex.normal.to_array().map(|value| (value * 127.0).round() as i8 as u8);
    bytes.extend(normal.into_iter().chain([0]));
    floats(bytes, &vertex.place.to_array());
    bytes.extend(vertex.color.into_iter().chain([u8::from(vertex.tinted) * 255]));
    bytes.extend([layer, vertex.gloss, vertex.metal, 0]);
    bytes.extend(vertex.emission.into_iter().chain([0]));
}

/// With the white one. On the web, `wgpu` takes one layer for a plain image, and any multiple of six
/// for a cube, and then the models are black. An extra one avoids it.
fn layer_count(images: usize) -> usize {
    let count = (images + 1).max(2);
    if count.is_multiple_of(6) { count + 1 } else { count }
}

/// Sends the images, each one with its smaller versions, that are used from far away.
fn upload_layers(gpu: &Gpu, images: &[Arc<Image>]) -> wgpu::TextureView {
    let count = layer_count(images.len());
    let white = Image { size: Size { width: 1, height: 1 }, pixels: vec![255; 4] };
    let mut bytes = Vec::new();
    for layer in 0..count {
        let image = layer.checked_sub(1).and_then(|place| images.get(place));
        let mut image = resized(image.map_or(&white, |image| image), LAYER_SIDE);
        loop {
            bytes.extend(&image.pixels);
            if image.size.width == 1 {
                break;
            }
            image = halved(&image);
        }
    }
    let size = wgpu::Extent3d {
        width: LAYER_SIDE,
        height: LAYER_SIDE,
        depth_or_array_layers: count as u32,
    };
    gpu.device
        .create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("palamedes models"),
                size,
                mip_level_count: LAYER_SIDE.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SCENE_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::wgt::TextureDataOrder::LayerMajor,
            &bytes,
        )
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
}

/// Both sides are powers of two.
fn resized(image: &Image, side: u32) -> Image {
    let mut image = image.clone();
    while image.size.width > side {
        image = halved(&image);
    }
    let times = side / image.size.width;
    if times == 1 {
        return image;
    }
    let rows = image.pixels.chunks_exact(image.size.width as usize * 4);
    let pixels = rows
        .flat_map(|row| {
            let wide: Vec<u8> = row
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|pixel| pixel.repeat(times as usize))
                .collect();
            wide.repeat(times as usize)
        })
        .collect();
    Image { size: Size { width: side, height: side }, pixels }
}

/// Each pixel is the average of four, as light: averaging the sRGB numbers makes it darker.
fn halved(image: &Image) -> Image {
    let linear: Vec<f32> = (0..=255).map(|value| to_linear(value as f32 / 255.0)).collect();
    let side = image.size.width as usize;
    let half = side / 2;
    let mut pixels = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            let first = (y * 2 * side + x * 2) * 4;
            for channel in 0..4 {
                let four =
                    [0, 4, side * 4, side * 4 + 4].map(|next| image.pixels[first + next + channel]);
                let value = if channel == 3 {
                    four.iter().map(|&value| f32::from(value)).sum::<f32>() / 4.0
                } else {
                    let light = four.iter().map(|&value| linear[usize::from(value)]).sum::<f32>();
                    to_srgb(light / 4.0) * 255.0
                };
                pixels.push(value.round() as u8);
            }
        }
    }
    Image { size: Size { width: half as u32, height: half as u32 }, pixels }
}

fn instance_bytes<'a>(instances: impl IntoIterator<Item = &'a Instance>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for Instance { position, turn, scale, tint, lit, .. } in instances {
        for value in [position.x, position.y, position.z, *turn, *scale] {
            bytes.extend(value.to_ne_bytes());
        }
        bytes.extend([tint.r, tint.g, tint.b, (lit.clamp(0.0, 1.0) * 255.0).round() as u8]);
    }
    bytes
}

fn lamp_bytes(lamps: &[Lamp]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(lamps.len() * LAMP_BYTES as usize);
    for Lamp { position, reach, color, walls, turn } in lamps {
        for value in [position.x, position.y, position.z, *reach] {
            bytes.extend(value.to_ne_bytes());
        }
        bytes.extend([color.r, color.g, color.b, 255]);
        // Without walls, farther than any light.
        bytes.extend(walls.unwrap_or([1e6; 4]).into_iter().flat_map(f32::to_ne_bytes));
        bytes.extend(turn.to_ne_bytes());
    }
    bytes
}

fn instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("palamedes moving"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// What the sun sees around the target, and how many meters to each side.
fn shadow_view(scene: &Scene) -> (Mat4, f32) {
    let camera = &scene.camera;
    let away = camera.eye.distance(camera.target);
    let reach = (away * SHADOW_REACH).clamp(10.0, scene.view_distance.max(10.0));
    let to_sun = scene.sun.direction.normalize_or(Vec3::Y);
    let up = if to_sun.y.abs() > 0.99 { Vec3::NEG_Z } else { Vec3::Y };
    let turn = rh::view::look_to_mat4(Vec3::ZERO, -to_sun, up);
    // In whole pixels of the shadow: otherwise its edges tremble when the camera moves.
    let pixel = 2.0 * reach / SHADOW_SIDE as f32;
    let target = turn.transform_point3(camera.target);
    let center = (target / pixel).round() * pixel;
    // What is tall and out of the square can also give shadow.
    let depth = reach * 2.0 + 200.0;
    let square = rh::proj::directx::orthographic(
        center.x - reach,
        center.x + reach,
        center.y - reach,
        center.y + reach,
        -center.z - depth,
        -center.z + depth,
    );
    (square * turn, reach)
}

fn view_bytes(
    frame: &Frame,
    scene: &Scene,
    size: Size,
    view: Mat4,
    shadow: Mat4,
    reach: f32,
) -> Vec<u8> {
    let light = |color: crate::Color| {
        Vec3::new(f32::from(color.r), f32::from(color.g), f32::from(color.b))
            .map(|v| to_linear(v / 255.0))
    };
    let Scene { camera, sun, view_distance, look, .. } = scene;
    let [right, up, forward] = camera.axes();
    let half = (camera.field_of_view / 2.0).tan();
    let aspect = size.width.max(1) as f32 / size.height.max(1) as f32;
    let corners = look.corners.map_or(Vec4::ZERO, |corners| {
        let pixels = size.height as f32 / 4.0 / half;
        Vec4::new(corners.strength.max(0.0), corners.reach.max(0.01), pixels, 0.0)
    });
    let haze = look.haze;
    let wind = look.clouds.map_or(glam::Vec2::ZERO, |clouds| clouds.offset);
    let vectors = [
        camera.eye.extend(*view_distance),
        // With the size of a pixel of the shadow, in meters.
        sun.direction.normalize_or(Vec3::Y).extend(2.0 * reach / SHADOW_SIDE as f32),
        (light(sun.color) * sun.intensity).extend(0.0),
        light(sun.ambient).extend(0.0),
        light(sun.ground).extend(0.0),
        light(frame.clear_color).extend(0.0),
        forward.extend(0.0),
        (right * half * aspect).extend(0.0),
        (up * half).extend(0.0),
        Vec4::new(look.exposure, look.contrast, look.saturation, look.vignette),
        corners,
        haze.map_or(Vec4::ZERO, |haze| light(haze.color).extend(1.0 / haze.distance.max(0.01))),
        Vec4::new(
            haze.map_or(1.0, |haze| haze.height.max(0.01)),
            look.glow,
            if scene.lamps.is_empty() { 0.0 } else { reach },
            0.0,
        ),
        look.clouds.map_or(Vec4::ZERO, |clouds| {
            Vec4::new(clouds.cover, clouds.shade, 1.0 / clouds.size.max(0.01), 0.0)
        }),
        Vec4::new(wind.x, wind.y, camera.target.x, camera.target.z),
    ];
    let matrices = [view.to_cols_array(), shadow.to_cols_array()];
    let values = matrices.as_flattened().iter().copied();
    values.chain(vectors.iter().flat_map(|v| v.to_array())).flat_map(f32::to_ne_bytes).collect()
}

/// The six planes around what `clip` shows. What is inside is on the positive side of all of them.
fn sides(clip: Mat4) -> [Vec4; 6] {
    let [x, y, z, w] = [0, 1, 2, 3].map(|row| clip.row(row));
    [w + x, w - x, w + y, w - y, z, w - z].map(|side| side / side.truncate().length())
}

fn is_inside(sides: &[Vec4; 6], center: Vec3, radius: f32) -> bool {
    sides.iter().all(|side| side.dot(center.extend(1.0)) >= -radius)
}

/// To read what a pass left.
fn read_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("palamedes scene"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

/// Each lamp adds its light to the ones that are there.
fn lamp_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    view_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("palamedes lamps"),
        layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("palamedes lamps"),
            bind_group_layouts: &[Some(view_layout)],
            ..Default::default()
        })),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("lamp_vertex"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: LAMP_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x4, 1 => Unorm8x4, 2 => Float32x4, 3 => Float32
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
            module: shader,
            entry_point: Some("lamp_fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: NEAR_FORMAT,
                blend: Some(wgpu::BlendState { color: add, alpha: add }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// To an image that another pass reads. For the corners, white is as far as possible.
fn begin_near_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    depth: Option<wgpu::RenderPassDepthStencilAttachment<'_>>,
    clear: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("palamedes scene helper"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: depth,
        ..Default::default()
    })
}

fn depth_attachment(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store }),
        stencil_ops: None,
    }
}

/// The scene is drawn as light, and `clear_value` gives the sRGB numbers.
/// Without alpha: in the scene it says what shines by itself, and the background does not.
fn linear_clear(color: crate::Color) -> wgpu::Color {
    let wgpu::Color { r, g, b, .. } = clear_value(color);
    let light = |value: f64| f64::from(to_linear(value as f32));
    wgpu::Color { r: light(r), g: light(g), b: light(b), a: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera3d, Color, ModelId, Sun};

    #[test]
    fn the_web_never_takes_the_images_for_a_cube() {
        for images in 0..=MAX_LAYERS {
            let count = layer_count(images);
            assert!(count > images && count > 1 && count % 6 != 0 && count <= 256, "{images}");
        }
    }

    #[test]
    fn a_smaller_image_keeps_its_light() {
        let [black, white] = [[0, 0, 0, 255], [255; 4]];
        let board = Image {
            size: Size { width: 2, height: 2 },
            pixels: [black, white, white, black].concat(),
        };
        // Half of the light is 188 in sRGB, not 128.
        assert_eq!(halved(&board).pixels, [188, 188, 188, 255]);
        let large = resized(&board, 8);
        assert_eq!((large.size.width, large.pixels.len()), (8, 256));
        assert_eq!(large.pixels[..20], [black, black, black, black, white].concat());
        assert_eq!(resized(&large, 2), board);
    }

    fn scene() -> Scene {
        Scene {
            camera: Camera3d::around(Vec3::ZERO, 100.0, 0.0, 0.8),
            sun: Sun {
                direction: Vec3::new(1.0, 2.0, 0.5),
                color: Color::rgb(255, 255, 255),
                intensity: 1.0,
                ambient: Color::rgb(0, 0, 0),
                ground: Color::rgb(0, 0, 0),
            },
            groups: vec![],
            moving: vec![],
            lamps: vec![],
            view_distance: 500.0,
            look: Default::default(),
        }
    }

    #[test]
    fn only_what_can_be_seen_is_inside() {
        let scene = scene();
        let sides = sides(scene.camera.view_projection(Size { width: 160, height: 90 }, 500.0));
        assert!(is_inside(&sides, Vec3::ZERO, 1.0));
        assert!(!is_inside(&sides, Vec3::new(200.0, 0.0, 0.0), 1.0));
        assert!(is_inside(&sides, Vec3::new(200.0, 0.0, 0.0), 180.0));
        assert!(!is_inside(&sides, scene.camera.eye + Vec3::Z * 20.0, 5.0), "behind");
        assert!(!is_inside(&sides, Vec3::new(0.0, 0.0, -900.0), 5.0), "too far");
    }

    #[test]
    fn the_shadow_moves_in_whole_pixels() {
        let mut scene = scene();
        let (first, reach) = shadow_view(&scene);
        scene.camera.eye.x += 0.37;
        scene.camera.target.x += 0.37;
        let (second, _) = shadow_view(&scene);
        let point = Vec3::new(3.0, 1.0, 2.0);
        let moved = first.project_point3(point) - second.project_point3(point);
        let pixels = moved * SHADOW_SIDE as f32 / 2.0;
        assert!(reach > 100.0 && pixels.x.abs() > 0.5, "{pixels}");
        assert!((pixels.x - pixels.x.round()).abs() < 0.01, "{pixels}");
        assert!((pixels.y - pixels.y.round()).abs() < 0.01, "{pixels}");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn groups_are_sent_once_and_forgotten_when_nobody_keeps_them() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(crate::gpu::request_adapter(&instance, None)).expect("adapter");
        let gpu = pollster::block_on(Gpu::new(&adapter)).expect("device");
        let model = Model { vertices: vec![], indices: vec![], images: vec![], far: None };
        let mut renderer = MeshRenderer {
            meshes: vec![Mesh { near: 0..0, far: Some((3..6, 50.0)) }],
            ..MeshRenderer::new(&gpu, &[model], &[], crate::gpu::SURFACE_FORMAT).expect("renderer")
        };
        let copy = Instance::new(ModelId { index: 0, bounds: [Vec3::ZERO; 2] }, Vec3::ZERO);
        let group = |count| crate::Group::new(vec![copy; count]);
        let kept = group(1);
        let mut scene = Scene { groups: vec![kept.clone(), group(2)], ..scene() };
        renderer.upload_groups(&gpu, &scene).expect("groups");
        let key = Arc::as_ptr(&kept.0) as usize;
        let sent = renderer.groups[&key].1.clone();
        assert_eq!(renderer.groups.len(), 2);

        scene.groups = vec![kept.clone(), group(3)];
        renderer.upload_groups(&gpu, &scene).expect("groups");
        assert_eq!(renderer.groups.len(), 2);
        assert_eq!(renderer.groups[&key].1, sent, "it was sent again");

        // From 50 meters on, the simple version.
        scene.moving = vec![copy, Instance { position: scene.camera.eye, ..copy }];
        let sorted = renderer.sort_moving(&scene).expect("moving");
        assert_eq!([&sorted[0].0, &sorted[1].0], [&(0..0), &(3..6)]);
    }
}
