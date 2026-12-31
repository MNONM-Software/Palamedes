use std::fmt;

use crate::Size;

/// Something that stopped the renderer. The message says how to fix it.
pub enum RenderError {
    /// No graphics driver can be used.
    NoAdapter(String),
    /// The driver exists but refused to give us a device.
    NoDevice(String),
    /// The window cannot be drawn to.
    Surface(String),
    /// The requested capture size is not valid.
    InvalidSize { width: u32, height: u32, max: u32 },
    /// The drawn image could not be read back from the GPU.
    Readback(String),
    /// The bytes are not a PNG we can read.
    Decode(String),
    /// The bytes are not a font we can read.
    Font(String),
    /// The letters would be too small or too large.
    InvalidFontSize { size: f32, max: f32 },
    /// An image cannot be used as a texture.
    InvalidTexture { width: u32, height: u32, bytes: usize, max: u32 },
    /// A relief does not have the size of its image.
    InvalidRelief { image: Size, relief: Size, bytes: usize },
    /// The images do not fit together in the layers of one texture.
    AtlasFull { images: usize, max: u32, layers: u32 },
    /// A sprite uses a texture that was not given to the renderer.
    UnknownTexture { index: usize, loaded: usize },
    /// The bytes are not a 3D model we can read.
    Model(String),
    /// An image cannot be used on a 3D model.
    InvalidModelImage { width: u32, height: u32, max: u32 },
    /// The 3D models use too many different images.
    TooManyModelImages { images: usize, max: usize },
    /// A scene uses a model that was not given to the renderer.
    UnknownModel { index: usize, loaded: usize },
    /// A shape uses a material that was not given to the renderer.
    UnknownMaterial { index: usize, loaded: usize },
    /// A frame has a 3D scene, and there are neither models nor materials.
    SceneWithoutModels,
    /// A frame has a 3D scene and 2D lights.
    LightingOverScene,
    /// The image could not be encoded as PNG.
    Encode(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(cause) => write!(
                f,
                "No usable graphics driver: {cause}. On PC, install a Vulkan driver \
                 (`mesa-vulkan-drivers` on Ubuntu, it also works without a graphics card). \
                 On web, use a browser with WebGL2 enabled"
            ),
            Self::NoDevice(cause) => {
                write!(f, "The graphics driver rejected the device: {cause}. Update the driver")
            }
            Self::Surface(cause) => write!(f, "Cannot draw to the window: {cause}"),
            Self::InvalidSize { width, height, max } => write!(
                f,
                "Cannot capture at {width}x{height}: each side must be between 1 and {max}"
            ),
            Self::Readback(cause) => write!(f, "Cannot read the image from the GPU: {cause}"),
            Self::Decode(cause) => {
                write!(f, "Cannot read the PNG: {cause}. Export the image again as PNG")
            }
            Self::Font(cause) => {
                write!(f, "Cannot read the font: {cause}. Use a TTF or OTF file, not WOFF")
            }
            Self::InvalidFontSize { size, max } => {
                write!(f, "Cannot use a font with size {size}: it must be between 1 and {max}")
            }
            Self::InvalidTexture { width, height, bytes, max } => write!(
                f,
                "Cannot use a {width}x{height} image with {bytes} bytes as a texture: each side \
                 must be between 1 and {max}, with 4 bytes per pixel"
            ),
            Self::InvalidRelief { image, relief, bytes } => write!(
                f,
                "A {}x{} image has a relief of {}x{} with {bytes} bytes: export the relief again \
                 with the size of its image and 4 bytes per pixel",
                image.width, image.height, relief.width, relief.height
            ),
            Self::AtlasFull { images, max, layers } => write!(
                f,
                "The {images} images do not fit in {layers} layers of {max}x{max}. Remove or shrink some \
                 of them. Each letter of a font is an image: load fewer fonts, sizes or colors"
            ),
            Self::UnknownTexture { index, loaded } => write!(
                f,
                "A sprite uses texture {index}, but only {loaded} were loaded. Add the image to \
                 the same `Textures` given to the engine"
            ),
            Self::Model(cause) => write!(
                f,
                "Cannot read the 3D model: {cause}. Export it again as `.glb`, with normals, UV and \
                 PNG images"
            ),
            Self::InvalidModelImage { width, height, max } => write!(
                f,
                "A 3D model has a {width}x{height} image: both sides must be the same power of two, \
                 up to {max}"
            ),
            Self::TooManyModelImages { images, max } => write!(
                f,
                "The 3D models use {images} different images, and the most is {max}. Share images \
                 between models"
            ),
            Self::UnknownModel { index, loaded } => write!(
                f,
                "A scene uses model {index}, but only {loaded} were loaded. Add the model to the \
                 same `Textures` given to the engine"
            ),
            Self::UnknownMaterial { index, loaded } => write!(
                f,
                "A shape uses material {index}, but only {loaded} were loaded. Add the material to \
                 the same `Textures` given to the engine"
            ),
            Self::SceneWithoutModels => write!(
                f,
                "A frame has a `scene`, but no model was loaded. Add at least one with \
                 `Textures::add_model`, or a material with `Textures::add_material`"
            ),
            Self::LightingOverScene => write!(
                f,
                "A frame has `scene` and `lighting`, and the lights are only for 2D. Use \
                 `Scene::sun`, and leave `lighting` as `None`"
            ),
            Self::Encode(cause) => write!(f, "Cannot encode the image as PNG: {cause}"),
        }
    }
}

/// Same text as `Display`: it is what Rust prints when `main` returns an error.
impl fmt::Debug for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for RenderError {}
