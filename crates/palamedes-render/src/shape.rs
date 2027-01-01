//! Triangles that a game makes while it runs, and what they are made of.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};

use crate::model::{self, Vertex, to_linear, to_srgb};
use crate::{Color, Image, RenderError};

/// How a surface looks: its color, its image, and how it shines.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// What every vertex of this material has. The place in it is not used.
    pub(crate) look: Vertex,
    /// As the ones of a vertex.
    pub(crate) images: [Option<Arc<Image>>; 3],
}

/// Identifies a material added to [`Textures`](crate::Textures).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialId(pub(crate) usize);

/// Flat pieces made by the game, as a street that turns or the wall of a yard. Give it to a
/// [`Group`](crate::Group): it is sent to the GPU once, and it goes away with the group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub(crate) vertices: Vec<ShapeVertex>,
    /// Three for each triangle.
    pub(crate) indices: Vec<u32>,
    /// The same, for what is painted over the rest.
    pub(crate) painted: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShapeVertex {
    pub material: MaterialId,
    pub position: Vec3,
    pub normal: Vec3,
    pub place: Vec2,
    pub tint: Color,
}

impl Material {
    /// Without an image.
    pub fn plain(color: Color) -> Self {
        let look = Vertex { color: [color.r, color.g, color.b], ..Vertex::PLAIN };
        Self { look, images: [const { None }; 3] }
    }

    /// Reads every material that the objects of a `.glb` use, by name. Images must be PNG.
    ///
    /// All the images of the file are read. If it also has models, a file with only the materials
    /// loads faster.
    pub fn from_glb(bytes: &[u8]) -> Result<BTreeMap<String, Self>, RenderError> {
        let (gltf, binary) = model::open(bytes)?;
        let images = model::images(&gltf, &binary)?;
        let mut materials = BTreeMap::new();
        for material in gltf.materials() {
            let name = material.name().ok_or_else(|| model::broken("a material has no name"))?;
            let look = Vertex::of(&material);
            let images =
                look.images.map(|index| index.and_then(|index| images.get(index)).cloned());
            if materials.insert(name.to_owned(), Self { look, images }).is_some() {
                return Err(model::broken(format!("two materials are called `{name}`")));
            }
        }
        Ok(materials)
    }

    /// Its color with a tint over it, multiplied as light, as the copies of a model do.
    pub(crate) fn tinted(&self, tint: Color) -> [u8; 3] {
        let [r, g, b] = self.look.color;
        [(r, tint.r), (g, tint.g), (b, tint.b)].map(|(own, tint)| {
            let light = |value: u8| to_linear(f32::from(value) / 255.0);
            (to_srgb(light(own) * light(tint)) * 255.0).round() as u8
        })
    }
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a flat piece without inner corners. Each corner has its position, and its place in the
    /// image: from 1 on, the image repeats. Seen from the front they go to the left, against the
    /// clock. `tint` multiplies the color of the material: white changes nothing.
    ///
    /// With fewer than three corners, or without surface, nothing is added.
    pub fn polygon(&mut self, material: MaterialId, tint: Color, corners: &[(Vec3, Vec2)]) {
        let corners = corners.iter().map(|&(position, place)| (position, place, tint));
        self.shaded(material, &corners.collect::<Vec<_>>());
    }

    /// The same, with a tint for each corner. Between them it changes little by little.
    pub fn shaded(&mut self, material: MaterialId, corners: &[(Vec3, Vec2, Color)]) {
        let own = self.add(material, corners);
        self.indices.extend(own);
    }

    /// A piece that is painted over what is below: a line of a street, a stain, or a path whose border
    /// gets lost in the grass. It lets see what is under it as much as the alpha of its image and of
    /// its tints say, and it can be at the same height.
    ///
    /// They are painted after everything else, in the order in which they were added. They take light
    /// and shadow, but they do not give it, and they do not hide each other. The transparent pixels of
    /// the image also need its color: from far away they are mixed with the ones beside them.
    pub fn paint(&mut self, material: MaterialId, corners: &[(Vec3, Vec2, Color)]) {
        let own = self.add(material, corners);
        self.painted.extend(own);
    }

    /// The indices of a piece, once it has its vertices.
    fn add(
        &mut self,
        material: MaterialId,
        corners: &[(Vec3, Vec2, Color)],
    ) -> impl Iterator<Item = u32> + use<> {
        let origin = corners.first().map_or(Vec3::ZERO, |corner| corner.0);
        let normal: Vec3 = corners
            .windows(2)
            .map(|pair| (pair[0].0 - origin).cross(pair[1].0 - origin))
            .sum::<Vec3>()
            .normalize_or_zero();
        let corners = if normal == Vec3::ZERO { &[] } else { corners };
        let first = self.vertices.len() as u32;
        self.vertices.extend(corners.iter().map(|&(position, place, tint)| ShapeVertex {
            material,
            position,
            normal,
            place,
            tint,
        }));
        (2..corners.len() as u32).flat_map(move |next| [first, first + next - 1, first + next])
    }

    pub fn triangles(&self) -> usize {
        (self.indices.len() + self.painted.len()) / 3
    }

    pub fn is_empty(&self) -> bool {
        self.triangles() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_looks_to_the_side_from_where_it_turns_left() {
        let mut shape = Shape::new();
        let at = |x: f32, z: f32| (Vec3::new(x, 0.0, z), Vec2::new(x, z));
        let floor = [at(0.0, 0.0), at(0.0, 4.0), at(3.0, 5.0), at(4.0, 4.0), at(4.0, 0.0)];
        shape.polygon(MaterialId(0), Color::WHITE, &floor);
        assert_eq!((shape.triangles(), shape.vertices.len()), (3, 5));
        assert!(shape.vertices.iter().all(|vertex| vertex.normal == Vec3::Y));
        // A line and a point have no surface.
        shape.polygon(MaterialId(0), Color::WHITE, &floor[..2]);
        shape.polygon(MaterialId(0), Color::WHITE, &[floor[0]; 3]);
        shape.polygon(MaterialId(0), Color::WHITE, &[]);
        assert_eq!(shape.triangles(), 3);
        // The next piece uses its own corners.
        shape.polygon(MaterialId(1), Color::WHITE, &floor[..3]);
        assert_eq!(shape.indices[9..], [5, 6, 7]);
    }

    #[test]
    fn a_tint_multiplies_as_light() {
        let gray = Material::plain(Color::rgb(188, 188, 188));
        assert_eq!(gray.tinted(Color::WHITE), [188; 3]);
        // Half of the light, two times.
        assert_eq!(gray.tinted(Color::rgb(188, 255, 0)), [138, 188, 0]);
    }
}
