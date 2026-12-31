use std::sync::Arc;

use crate::gpu::{Gpu, backends, request_adapter};
use crate::renderer::Renderer;
use crate::{Frame, Picked, RenderError, Size, Tag, Textures, Vec2};

/// Draws frames to a window.
pub struct WindowRenderer {
    instance: wgpu::Instance,
    /// Kept to recreate the surface if the system drops it.
    create_target: Box<dyn Fn() -> wgpu::SurfaceTarget<'static>>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    /// False while the window has no area, for example when minimized.
    visible: bool,
}

impl WindowRenderer {
    /// Asks for the GPU. On web this finishes several frames later, never immediately.
    pub async fn new<W>(
        window: Arc<W>,
        size: Size,
        textures: &Textures,
    ) -> Result<Self, RenderError>
    where
        W: 'static,
        Arc<W>: Into<wgpu::SurfaceTarget<'static>> + wgpu::wgt::WgpuHasDisplayHandle,
    {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()));
        descriptor.backends = backends();
        let instance = wgpu::Instance::new(descriptor);
        let create_target = Box::new(move || window.clone().into());
        let surface = instance
            .create_surface(create_target())
            .map_err(|e| RenderError::Surface(e.to_string()))?;
        let adapter = request_adapter(&instance, Some(&surface)).await?;
        let gpu = Gpu::new(&adapter).await?;

        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| {
                RenderError::Surface("the graphics driver does not support this window".into())
            })?;
        let formats = surface.get_capabilities(&adapter).formats;
        config.format = formats
            .iter()
            .copied()
            .find(|format| {
                matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)
            })
            .ok_or_else(|| {
                RenderError::Surface(format!(
                    "it needs an 8-bit non-sRGB format, but only offers {formats:?}"
                ))
            })?;

        let renderer = Renderer::new(gpu, textures, config.format)?;
        let mut renderer =
            Self { instance, create_target, surface, config, renderer, visible: true };
        renderer.config.width = renderer.config.width.min(renderer.renderer.gpu.max_side());
        renderer.config.height = renderer.config.height.min(renderer.renderer.gpu.max_side());
        renderer.surface.configure(&renderer.renderer.gpu.device, &renderer.config);
        renderer.resize(size);
        Ok(renderer)
    }

    /// Adapts to the window size. Does nothing if it did not change.
    pub fn resize(&mut self, size: Size) {
        self.visible = size.width > 0 && size.height > 0;
        let max = self.renderer.gpu.max_side();
        let (width, height) = (size.width.min(max), size.height.min(max));
        if self.visible && (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.renderer.gpu.device, &self.config);
        }
    }

    /// Waits for the screen to accept a new image. Returns `None` if the window cannot be drawn to
    /// for now, for example because it is minimized.
    pub fn begin(&mut self) -> Result<Option<WindowTarget>, RenderError> {
        use wgpu::CurrentSurfaceTexture as Current;

        // A second attempt is enough after repairing the surface.
        for _ in 0..2 {
            if !self.visible {
                break;
            }
            match self.surface.get_current_texture() {
                Current::Success(texture) => {
                    return Ok(Some(WindowTarget { texture, stale: false }));
                }
                Current::Suboptimal(texture) => {
                    return Ok(Some(WindowTarget { texture, stale: true }));
                }
                Current::Occluded | Current::Timeout => break,
                Current::Outdated => {}
                Current::Lost => {
                    self.surface = self
                        .instance
                        .create_surface((self.create_target)())
                        .map_err(|e| RenderError::Surface(e.to_string()))?;
                }
                Current::Validation => {
                    return Err(RenderError::Surface(
                        "the driver rejected its configuration".into(),
                    ));
                }
            }
            self.surface.configure(&self.renderer.gpu.device, &self.config);
        }
        Ok(None)
    }

    /// Sends `frame` to the GPU. Call [`Self::present`] to show it.
    pub fn draw(&mut self, target: &WindowTarget, frame: &Frame) -> Result<(), RenderError> {
        let view = target.texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self.renderer.draw(frame, &view, self.size())?;
        self.renderer.gpu.queue.submit([encoder.finish()]);
        Ok(())
    }

    /// Like [`Self::draw`], with something else on top.
    #[cfg(feature = "overlay")]
    pub fn draw_with(
        &mut self,
        target: &WindowTarget,
        frame: &Frame,
        overlay: impl FnOnce(crate::Overlay<'_>),
    ) -> Result<(), RenderError> {
        let view = target.texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = self.size();
        let mut encoder = self.renderer.draw(frame, &view, size)?;
        let gpu = &self.renderer.gpu;
        overlay(crate::Overlay {
            device: &gpu.device,
            queue: &gpu.queue,
            encoder: &mut encoder,
            target: &view,
            format: self.config.format,
            size,
        });
        gpu.queue.submit([encoder.finish()]);
        Ok(())
    }

    /// Draws `frame` again, apart from the window, to read it as an image. Ask for the result with
    /// [`Self::finish_capture`] in the next frames.
    #[cfg(feature = "overlay")]
    pub fn start_capture(&mut self, frame: &Frame) -> Result<crate::PendingCapture, RenderError> {
        let size = self.size();
        crate::PendingCapture::start(&mut self.renderer, frame, size, self.config.format)
    }

    /// `None` if the GPU has not finished. Does not wait, because a browser cannot.
    #[cfg(feature = "overlay")]
    pub fn finish_capture(
        &self,
        pending: &crate::PendingCapture,
    ) -> Option<Result<crate::Image, RenderError>> {
        if let Err(e) = self.renderer.gpu.device.poll(wgpu::PollType::Poll) {
            return Some(Err(RenderError::Readback(e.to_string())));
        }
        pending.finish()
    }

    #[cfg(feature = "overlay")]
    pub fn max_texture_side(&self) -> u32 {
        self.renderer.gpu.max_side()
    }

    /// Shows what was drawn. May wait for the GPU or the screen.
    pub fn present(&mut self, target: WindowTarget) {
        self.renderer.gpu.queue.present(target.texture);
        if target.stale {
            self.surface.configure(&self.renderer.gpu.device, &self.config);
        }
    }

    /// The top sprite with a tag at `point`, in physical pixels from the top left corner. Under the
    /// sprites, the closest copy of the scene.
    pub fn pick(&self, frame: &Frame, point: Vec2) -> Option<Picked> {
        let size = self.size();
        self.renderer.sprites.pick(frame, point, size).or_else(|| {
            let scene = frame.scene.as_ref()?;
            let (_, instance) = scene.picked(scene.camera.ray(point, size))?;
            frame.outline(instance, size)
        })
    }

    /// Where the object with this tag is. If it has several sprites, the top one.
    pub fn find(&self, frame: &Frame, tag: Tag) -> Option<Picked> {
        self.renderer
            .sprites
            .find(frame, tag)
            .or_else(|| frame.outline(frame.scene.as_ref()?.tagged(tag)?, self.size()))
    }

    /// The size frames are drawn at.
    pub fn size(&self) -> Size {
        Size { width: self.config.width, height: self.config.height }
    }
}

/// The next image of the window, ready to be drawn.
pub struct WindowTarget {
    texture: wgpu::SurfaceTexture,
    stale: bool,
}
