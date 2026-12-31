use std::io::Cursor;

use crate::{Material, MaterialId, Model, ModelId, RenderError, Size};

/// An image in memory: RGBA, 8 bits per channel, rows from top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub size: Size,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn from_png(bytes: &[u8]) -> Result<Self, RenderError> {
        let decode_error = |e: png::DecodingError| RenderError::Decode(e.to_string());
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info().map_err(decode_error)?;
        let length = reader
            .output_buffer_size()
            .ok_or_else(|| RenderError::Decode("the image is too large".into()))?;
        let mut pixels = vec![0; length];
        let info = reader.next_frame(&mut pixels).map_err(decode_error)?;
        pixels.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => pixels,
            png::ColorType::GrayscaleAlpha => {
                pixels.as_chunks::<2>().0.iter().flat_map(|&[v, a]| [v, v, v, a]).collect()
            }
            other => return Err(RenderError::Decode(format!("unexpected color type {other:?}"))),
        };
        Ok(Self { size: Size { width: info.width, height: info.height }, pixels })
    }

    pub fn to_png(&self) -> Result<Vec<u8>, RenderError> {
        let encode_error = |e: png::EncodingError| RenderError::Encode(e.to_string());
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.size.width, self.size.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(encode_error)?;
        writer.write_image_data(&self.pixels).map_err(encode_error)?;
        writer.finish().map_err(encode_error)?;
        Ok(bytes)
    }
}

/// Identifies an image added to [`Textures`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureId(pub(crate) usize);

/// The images and the 3D models a game draws. They wait here until the GPU is ready, and are uploaded once.
#[derive(Clone, Debug, Default)]
pub struct Textures {
    pub(crate) images: Vec<Image>,
    /// One for each image. `None` is flat.
    pub(crate) reliefs: Vec<Option<Image>>,
    pub(crate) models: Vec<Model>,
    pub(crate) materials: Vec<Material>,
}

impl Textures {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, image: Image) -> TextureId {
        self.push(image, None)
    }

    /// `relief` says where each pixel of `image` faces, so that lights shine more on the side they
    /// are at. It is a normal map: red is right, green is up and blue is towards the viewer, from
    /// -1 to 1 as `128 + 127 * value`. Flat is `(128, 128, 255)`.
    pub fn add_with_relief(&mut self, image: Image, relief: Image) -> TextureId {
        self.push(image, Some(relief))
    }

    /// The images of a model do not take room from the ones of the sprites.
    pub fn add_model(&mut self, model: Model) -> ModelId {
        let bounds = model.bounds();
        self.models.push(model);
        ModelId { index: self.models.len() - 1, bounds }
    }

    /// For the pieces that the game makes while it runs ([`Shape`](crate::Shape)).
    pub fn add_material(&mut self, material: Material) -> MaterialId {
        self.materials.push(material);
        MaterialId(self.materials.len() - 1)
    }

    fn push(&mut self, image: Image, relief: Option<Image>) -> TextureId {
        self.images.push(image);
        self.reliefs.push(relief);
        TextureId(self.images.len() - 1)
    }
}
