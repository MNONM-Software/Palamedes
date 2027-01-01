//! Draws frames, either to a window or to an image in memory.
//!
//! Both targets go through the same drawing code, so a capture shows what the player sees.
//! No `wgpu` type is needed to use this crate.
//!
//! World axes: X to the right, Y up. In 2D, one world unit is one pixel of the art. In 3D it is one
//! meter, and Z goes towards the viewer.

mod atlas;
mod camera;
mod capture;
mod error;
mod font;
mod frame;
mod gpu;
mod image;
mod lights;
mod meshes;
mod model;
#[cfg(feature = "overlay")]
mod overlay;
mod puffs;
mod renderer;
mod scene;
mod shape;
mod sprites;
mod visible;
mod window;

pub use camera::Camera;
#[cfg(feature = "overlay")]
pub use capture::PendingCapture;
pub use capture::capture;
pub use error::RenderError;
pub use font::Font;
pub use frame::{Color, Frame, Light, Lighting, Picked, Size, Sprite, Tag};
pub use glam::{Vec2, Vec3};
pub use image::{Image, TextureId, Textures};
pub use model::{Model, ModelId};
#[cfg(feature = "overlay")]
pub use overlay::Overlay;
pub use scene::{
    Camera3d, Clouds, Corners, Group, Haze, Hit, Instance, Lamp, Look, Puff, Quality, Ray, Scene,
    Sun, Water,
};
pub use shape::{GroundCorner, Material, MaterialId, Shape, Soil};
pub use window::{WindowRenderer, WindowTarget};
