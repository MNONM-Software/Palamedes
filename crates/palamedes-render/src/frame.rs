use glam::Vec2;

use crate::{Camera, Instance, Scene, TextureId};

/// A color as written in an image editor: sRGB, 8 bits per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// The same color, more or less transparent: 0 is not seen.
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

/// A size in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// One image placed in the world, at the size it was drawn unless it says another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub texture: TextureId,
    /// Where the center of the image goes.
    pub position: Vec2,
    /// In radians, to the left, around the center. With 0 it looks as it was drawn.
    pub rotation: f32,
    /// How large it is, in world units. Without it, the size of the image.
    pub size: Option<Vec2>,
    /// The colors of the image are multiplied by this one. White leaves them as they are, and with
    /// less `a` it is seen through.
    pub color: Color,
    /// What it represents. Sprites without a tag cannot be selected in development mode.
    pub tag: Option<Tag>,
}

impl Sprite {
    pub const fn new(texture: TextureId, position: Vec2) -> Self {
        Self { texture, position, rotation: 0.0, size: None, color: Color::WHITE, tag: None }
    }

    /// Turns it around its center, in radians and to the left. An image drawn facing right ends up
    /// facing `Vec2::from_angle(angle)`.
    pub const fn rotated(self, angle: f32) -> Self {
        Self { rotation: angle, ..self }
    }

    /// Stretches it, without mixing its pixels. An image of one pixel makes a rectangle of any size.
    pub const fn sized(self, size: Vec2) -> Self {
        Self { size: Some(size), ..self }
    }

    /// Paints it. A white image ends up with this color.
    pub const fn colored(self, color: Color) -> Self {
        Self { color, ..self }
    }

    /// Says which object of the game this sprite belongs to.
    pub const fn tagged(self, name: &'static str, id: u32) -> Self {
        Self { tag: Some(Tag { name, id }), ..self }
    }
}

/// The name of an object of the game. The engine only repeats it: it does not know what it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tag {
    pub name: &'static str,
    pub id: u32,
}

/// What is under a point of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picked {
    pub tag: Tag,
    /// The center of the sprite, in world units. Of a copy in 3D, the center of what it covers on
    /// the screen, in the units of [`Frame::camera`].
    pub position: Vec2,
    /// The size of the rectangle that contains the sprite, turned as it is, in world units.
    pub size: Vec2,
}

/// Everything needed to draw one image.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub clear_color: Color,
    /// Of the sprites. A scene has its own.
    pub camera: Camera,
    /// What is in 3D, under every sprite.
    pub scene: Option<Scene>,
    /// Drawn in order: the last one ends on top.
    pub sprites: Vec<Sprite>,
    /// How dark it is and what shines. Without it, every sprite shows its own colors. It is only for
    /// 2D: with a scene it is an error.
    pub lighting: Option<Lighting>,
    /// Drawn over everything else, with their own colors also in the dark: texts, flames.
    pub unlit: Vec<Sprite>,
}

impl Frame {
    /// Without lights.
    pub const fn new(clear_color: Color, camera: Camera, sprites: Vec<Sprite>) -> Self {
        Self { clear_color, camera, scene: None, sprites, lighting: None, unlit: vec![] }
    }

    /// What a copy of the scene covers on the screen, as if it was a sprite.
    pub(crate) fn outline(&self, instance: &Instance, viewport: Size) -> Option<Picked> {
        let corners = instance.on_screen(&self.scene.as_ref()?.camera, viewport)?;
        let [low, high] = corners.map(|corner| self.camera.to_world(corner, viewport));
        let (position, size) = ((low + high) / 2.0, (high - low).abs());
        Some(Picked { tag: instance.tag?, position, size })
    }

    /// From the top one to the lowest one.
    pub(crate) fn top_first(&self) -> impl Iterator<Item = &Sprite> {
        self.unlit.iter().rev().chain(self.sprites.iter().rev())
    }
}

/// The light of a frame. Every color is multiplied by the light it receives.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    /// What reaches everywhere. White shows the colors as they are, and black hides them.
    pub ambient: Color,
    pub lights: Vec<Light>,
    /// How much of what is very bright spills around it. With 0, nothing. What is in
    /// [`Frame::unlit`] does not spill.
    pub bloom: f32,
    /// How dark the corners of the screen get, from 0 to 1. It is under [`Frame::unlit`].
    pub vignette: f32,
}

impl Lighting {
    /// Without bloom or vignette.
    pub const fn new(ambient: Color, lights: Vec<Light>) -> Self {
        Self { ambient, lights, bloom: 0.0, vignette: 0.0 }
    }
}

/// Something that shines around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub position: Vec2,
    /// Over the floor, in world units. The lower it is, the more the relief stands out.
    pub height: f32,
    /// Where it ends. It gets weaker towards there.
    pub radius: f32,
    pub color: Color,
    /// With 1, what is right below receives `color`. The lights that reach a place add up, to twice
    /// the brightness of its own colors at most.
    pub intensity: f32,
}
