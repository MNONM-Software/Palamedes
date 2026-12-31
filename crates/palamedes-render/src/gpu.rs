//! Device access, passes and uploads. Knows nothing about sprites or windows.

use wgpu::util::DeviceExt;

use crate::{Color, RenderError, Size};

/// Of the textures that are drawn to and then read. Every WebGL2 browser can draw to it.
pub(crate) const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(crate) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// WebGL2 is the only web target, so that every browser runs the same path.
pub(crate) fn backends() -> wgpu::Backends {
    if cfg!(target_arch = "wasm32") { wgpu::Backends::GL } else { wgpu::Backends::all() }
}

pub(crate) async fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> Result<wgpu::Adapter, RenderError> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| RenderError::NoAdapter(e.to_string()))
}

impl Gpu {
    pub async fn new(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        // WebGL2 features everywhere, but with the texture size this machine supports: the WebGL2
        // default of 2048 is smaller than many windows.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("palamedes device"),
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|e| RenderError::NoDevice(e.to_string()))?;
        Ok(Self { device, queue })
    }

    pub fn max_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// Starts the pass that clears `target`. Whoever calls it adds what to draw.
    pub fn begin_pass<'a>(
        encoder: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clear_color: Color,
    ) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("palamedes main pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_value(clear_color)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        })
    }

    /// Copies an image to the GPU, or several of the same size as the layers of one texture. `pixels` has
    /// them one after the other. More than one layer have to be read as an array.
    pub fn upload(&self, size: Size, layers: u32, mut pixels: Vec<u8>) -> wgpu::TextureView {
        let (count, dimension) = match layers {
            1 => (1, wgpu::TextureViewDimension::D2),
            _ => (layer_count(layers), wgpu::TextureViewDimension::D2Array),
        };
        pixels.resize(pixels.len() / layers as usize * count as usize, 0);
        self.device
            .create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("palamedes texture"),
                    size: wgpu::Extent3d { depth_or_array_layers: count, ..extent(size) },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::wgt::TextureDataOrder::LayerMajor,
                &pixels,
            )
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                ..Default::default()
            })
    }
}

/// How many layers to ask for. On the web, `wgpu` takes one layer for a plain image, and any multiple of
/// six for a cube, and then what is read is black. An extra one avoids it.
pub(crate) fn layer_count(needed: u32) -> u32 {
    let count = needed.max(2);
    if count.is_multiple_of(6) { count + 1 } else { count }
}

/// A texture that a fragment shader reads pixel by pixel.
pub(crate) fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    layers_entry(binding, 1)
}

/// The same, for what `Gpu::upload` makes with `layers`.
pub(crate) fn layers_entry(binding: u32, layers: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: if layers == 1 {
                wgpu::TextureViewDimension::D2
            } else {
                wgpu::TextureViewDimension::D2Array
            },
            multisampled: false,
        },
        count: None,
    }
}

/// Targets are never `*Srgb`, so the sRGB bytes pass through unchanged on every platform.
pub(crate) fn clear_value(color: Color) -> wgpu::Color {
    let channel = |value: u8| f64::from(value) / 255.0;
    wgpu::Color {
        r: channel(color.r),
        g: channel(color.g),
        b: channel(color.b),
        a: channel(color.a),
    }
}

pub(crate) fn extent(size: Size) -> wgpu::Extent3d {
    wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 }
}
