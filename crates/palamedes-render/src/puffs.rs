//! Smoke, fire and dust: soft balls that let see what is behind, and always look at the eye.
//!
//! They are drawn after everything else, the farthest ones first. Without any, this does nothing.

use std::ops::Range;

use crate::visible::Sight;
use crate::{Puff, Scene};

pub(crate) const PUFF_BYTES: usize = 28;
/// From here on, what it shines also spills around it.
const SHINING: f32 = 0.5;

/// Some puffs, one after the other, that use the same pipeline.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Run {
    pub is_shining: bool,
    pub puffs: Range<usize>,
}

/// The puffs that are seen, ready to be sent, and how to draw them.
pub(crate) fn choose(scene: &Scene, sight: &Sight) -> (Vec<u8>, Vec<Run>) {
    let [_, _, forward] = scene.camera.axes();
    let away = |puff: &Puff| (puff.position - scene.camera.eye).dot(forward);
    let is_seen = |puff: &&Puff| {
        puff.size > 0.0 && puff.color.a > 0 && sight.sees(puff.position, puff.size / 2.0)
    };
    let mut seen: Vec<_> = scene.puffs.iter().filter(is_seen).collect();
    seen.sort_by(|a, b| away(b).total_cmp(&away(a)));

    let mut bytes = Vec::with_capacity(seen.len() * PUFF_BYTES);
    let mut runs: Vec<Run> = Vec::new();
    for (index, puff) in seen.into_iter().enumerate() {
        let Puff { position, size, color, lit, shape } = puff;
        for value in [position.x, position.y, position.z, *size] {
            bytes.extend(value.to_ne_bytes());
        }
        bytes.extend([color.r, color.g, color.b, color.a]);
        bytes.extend(lit.clamp(0.0, 1.0).to_ne_bytes());
        bytes.extend(shape.to_ne_bytes());
        let is_shining = *lit >= SHINING;
        match runs.last_mut() {
            Some(run) if run.is_shining == is_shining => run.puffs.end = index + 1,
            _ => runs.push(Run { is_shining, puffs: index..index + 1 }),
        }
    }
    (bytes, runs)
}

/// For the ones that do not shine, and for the ones that do.
pub(crate) fn pipelines(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    depth: wgpu::TextureFormat,
    samples: u32,
) -> [wgpu::RenderPipeline; 2] {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("palamedes puffs"),
        bind_group_layouts: layouts,
        ..Default::default()
    });
    // The alpha of the scene says what shines: smoke covers it, and fire adds to it.
    [wgpu::BlendFactor::Zero, wgpu::BlendFactor::One].map(|shine| {
        let over = |src_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("palamedes puffs"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("puff_vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: PUFF_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Unorm8x4, 2 => Float32x2
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("puff_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: over(wgpu::BlendFactor::One),
                        alpha: over(shine),
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    })
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::{Camera3d, Color, Size, Sun};

    #[test]
    fn the_farthest_ones_go_first_and_what_is_not_seen_does_not_go() {
        let black = Color::rgb(0, 0, 0);
        let puff = |z: f32, lit: f32| Puff {
            position: Vec3::new(0.0, 0.0, z),
            size: 2.0,
            color: Color::WHITE,
            lit,
            shape: 0.0,
        };
        // The eye is at +Z.
        let puffs = vec![
            puff(5.0, 1.0),
            puff(-20.0, 0.0),
            puff(0.0, 0.0),
            puff(300.0, 0.0),
            Puff { size: 0.0, ..puff(1.0, 0.0) },
            Puff { color: Color::WHITE.with_alpha(0), ..puff(1.0, 0.0) },
            puff(-9.0, 0.8),
        ];
        let scene = Scene {
            camera: Camera3d::around(Vec3::ZERO, 100.0, 0.0, 0.0),
            sun: Sun {
                direction: Vec3::Y,
                color: black,
                intensity: 1.0,
                ambient: black,
                ground: black,
            },
            groups: vec![],
            moving: vec![],
            lamps: vec![],
            puffs,
            view_distance: 1000.0,
            look: Default::default(),
            quality: Default::default(),
        };
        let clip = scene.camera.view_projection(Size { width: 160, height: 90 }, 1000.0);
        let (bytes, runs) = choose(&scene, &Sight::of_eye(clip, &scene));
        let places = bytes.as_chunks::<PUFF_BYTES>().0.iter().map(|puff| {
            let z = puff[8..12].try_into().expect("four bytes");
            f32::from_ne_bytes(z)
        });
        assert_eq!(places.collect::<Vec<_>>(), [-20.0, -9.0, 0.0, 5.0]);
        let runs: Vec<_> = runs.into_iter().map(|run| (run.is_shining, run.puffs)).collect();
        assert_eq!(runs, [(false, 0..1), (true, 1..2), (false, 2..3), (true, 3..4)]);
    }
}
