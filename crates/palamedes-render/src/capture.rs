use std::sync::mpsc;

use crate::gpu::{Gpu, backends, extent, request_adapter};
use crate::renderer::Renderer;
use crate::{Frame, Image, RenderError, Size, Textures};

const BYTES_PER_PIXEL: u32 = 4;

/// Draws `frame` without a window. Works without a graphics card if a software driver is
/// installed. PC only: a browser cannot wait for the GPU without freezing.
pub async fn capture(textures: &Textures, frame: &Frame, size: Size) -> Result<Image, RenderError> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends();
    let instance = wgpu::Instance::new(descriptor);
    let adapter = request_adapter(&instance, None).await?;
    let gpu = Gpu::new(&adapter).await?;

    let Size { width, height } = size;
    let max = gpu.max_side();
    if !(1..=max).contains(&width) || !(1..=max).contains(&height) {
        return Err(RenderError::InvalidSize { width, height, max });
    }

    let mut renderer = Renderer::new(gpu, textures, wgpu::TextureFormat::Rgba8Unorm)?;
    let pending =
        PendingCapture::start(&mut renderer, frame, size, wgpu::TextureFormat::Rgba8Unorm)?;
    renderer
        .gpu
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| RenderError::Readback(e.to_string()))?;
    pending
        .finish()
        .unwrap_or_else(|| Err(RenderError::Readback("the GPU did not finish the copy".into())))
}

/// An image that the GPU is still copying to memory.
pub struct PendingCapture {
    buffer: wgpu::Buffer,
    ready: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    size: Size,
    format: wgpu::TextureFormat,
}

impl PendingCapture {
    /// `format` is the one the renderer was created with.
    pub(crate) fn start(
        renderer: &mut Renderer,
        frame: &Frame,
        size: Size,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let texture = renderer.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("palamedes capture"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded_row_bytes = padded_row_bytes(size);
        let buffer = renderer.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palamedes capture readback"),
            size: u64::from(padded_row_bytes) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = renderer.draw(frame, &view, size)?;
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row_bytes),
                    rows_per_image: None,
                },
            },
            extent(size),
        );
        renderer.gpu.queue.submit([encoder.finish()]);

        let (sender, ready) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver only disappears if nobody wants the capture any more.
            let _ = sender.send(result);
        });
        Ok(Self { buffer, ready, size, format })
    }

    /// `None` if the GPU has not finished.
    pub(crate) fn finish(&self) -> Option<Result<Image, RenderError>> {
        match self.ready.try_recv() {
            Ok(result) => Some(
                result.map_err(|e| RenderError::Readback(e.to_string())).and_then(|()| self.read()),
            ),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(e) => Some(Err(RenderError::Readback(e.to_string()))),
        }
    }

    fn read(&self) -> Result<Image, RenderError> {
        let mapped =
            self.buffer.get_mapped_range(..).map_err(|e| RenderError::Readback(e.to_string()))?;
        let mut pixels: Vec<u8> = mapped
            .chunks_exact(padded_row_bytes(self.size) as usize)
            .flat_map(|row| &row[..(self.size.width * BYTES_PER_PIXEL) as usize])
            .copied()
            .collect();
        // Most windows keep blue first.
        if self.format == wgpu::TextureFormat::Bgra8Unorm {
            for pixel in pixels.as_chunks_mut::<{ BYTES_PER_PIXEL as usize }>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(Image { size: self.size, pixels })
    }
}

/// The GPU copies rows aligned to 256 bytes, so each one may end with padding.
fn padded_row_bytes(size: Size) -> u32 {
    (size.width * BYTES_PER_PIXEL).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}
