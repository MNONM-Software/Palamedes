//! Draws frames, either to a window or to an image in memory.
//!
//! Both targets go through the same drawing code, so a capture shows what the player sees.
//! No `wgpu` type is needed to use this crate.
//!
//! World axes: X to the right, Y up. In 2D, one world unit is one pixel of the art.

mod atlas;
mod camera;
mod capture;
mod error;
mod font;
mod frame;
mod gpu;
mod image;
mod lights;
#[cfg(feature = "overlay")]
mod overlay;
mod renderer;
mod sprites;
mod window;

pub use camera::Camera;
#[cfg(feature = "overlay")]
pub use capture::PendingCapture;
pub use capture::capture;
pub use error::RenderError;
pub use font::Font;
pub use frame::{Color, Frame, Light, Lighting, Picked, Size, Sprite, Tag};
pub use glam::Vec2;
pub use image::{Image, TextureId, Textures};
#[cfg(feature = "overlay")]
pub use overlay::Overlay;
pub use window::{WindowRenderer, WindowTarget};
