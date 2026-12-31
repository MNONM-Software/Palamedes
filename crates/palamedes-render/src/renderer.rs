use crate::gpu::Gpu;
use crate::lights::LightRenderer;
use crate::meshes::MeshRenderer;
use crate::sprites::SpriteRenderer;
use crate::{Frame, RenderError, Size, Textures};

/// Draws frames on any target of the format it was created with.
pub(crate) struct Renderer {
    pub gpu: Gpu,
    pub sprites: SpriteRenderer,
    lights: LightRenderer,
    /// Only if the game has models or materials: a 2D game does not pay for it.
    meshes: Option<MeshRenderer>,
}

impl Renderer {
    pub fn new(
        gpu: Gpu,
        textures: &Textures,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let sprites = SpriteRenderer::new(&gpu, textures, format)?;
        let lights = LightRenderer::new(&gpu, sprites.view(), format);
        let Textures { models, materials, .. } = textures;
        let meshes = if models.is_empty() && materials.is_empty() {
            None
        } else {
            Some(MeshRenderer::new(&gpu, models, materials, format)?)
        };
        Ok(Self { gpu, sprites, lights, meshes })
    }

    /// The only place where frames are drawn. The caller submits the commands.
    pub fn draw(
        &mut self,
        frame: &Frame,
        target: &wgpu::TextureView,
        size: Size,
    ) -> Result<wgpu::CommandEncoder, RenderError> {
        let Self { gpu, sprites, lights, meshes } = self;
        sprites.upload(gpu, frame, size)?;
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("palamedes frame"),
        });
        let lit = 0..frame.sprites.len();
        let all = frame.sprites.len() + frame.unlit.len();
        let mut pass = match (&frame.scene, &frame.lighting) {
            (Some(_), Some(_)) => return Err(RenderError::LightingOverScene),
            (Some(scene), None) => {
                let meshes = meshes.as_mut().ok_or(RenderError::SceneWithoutModels)?;
                let mut pass = meshes.draw(gpu, &mut encoder, target, size, frame, scene)?;
                sprites.draw(&mut pass, lit.clone());
                pass
            }
            (None, Some(lighting)) => {
                lights.draw(gpu, &mut encoder, size, frame, lighting, |scene| {
                    sprites.draw_surface(scene, lit.clone());
                });
                lights.join(&mut encoder, target)
            }
            (None, None) => {
                let mut pass = Gpu::begin_pass(&mut encoder, target, frame.clear_color);
                sprites.draw(&mut pass, lit.clone());
                pass
            }
        };
        sprites.draw(&mut pass, lit.end..all);
        drop(pass);
        Ok(encoder)
    }
}
