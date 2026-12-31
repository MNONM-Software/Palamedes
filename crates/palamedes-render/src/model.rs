//! 3D models in memory, and how they are read from a `.glb`.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Mat3, Mat4, Vec2, Vec3};

use crate::{Image, RenderError};

/// What the materials of a model start with to take the color of each copy.
const TINTED: &str = "tint";

/// A triangle mesh with its images, standing on its origin. One unit is one meter, Y is up.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub(crate) vertices: Vec<Vertex>,
    /// Three for each triangle.
    pub(crate) indices: Vec<u32>,
    pub(crate) images: Vec<Arc<Image>>,
    pub(crate) far: Option<(Box<Model>, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// Where it is in its image. From 1 on, the image repeats.
    pub place: Vec2,
    /// sRGB. It multiplies the image.
    pub color: [u8; 3],
    /// In `Model::images`.
    pub image: Option<usize>,
    /// Whether it takes the color of each copy.
    pub tinted: bool,
    /// From 0 to 255.
    pub gloss: u8,
    pub metal: u8,
    /// The light that it gives, in sRGB.
    pub emission: [u8; 3],
}

impl Vertex {
    pub const PLAIN: Self = Self {
        position: Vec3::ZERO,
        normal: Vec3::Y,
        place: Vec2::ZERO,
        color: [255; 3],
        image: None,
        tinted: false,
        gloss: 0,
        metal: 0,
        emission: [0; 3],
    };

    /// What all the vertices of a material have. The image is its place in the file.
    pub fn of(material: &gltf::Material<'_>) -> Self {
        let look = material.pbr_metallic_roughness();
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let [r, g, b, _] = look.base_color_factor();
        Self {
            color: [r, g, b].map(|value| channel(to_srgb(value))),
            image: look.base_color_texture().map(|image| image.texture().source().index()),
            tinted: material.name().is_some_and(|name| name.starts_with(TINTED)),
            gloss: channel(1.0 - look.roughness_factor()),
            metal: channel(look.metallic_factor()),
            emission: material.emissive_factor().map(|value| channel(to_srgb(value))),
            ..Self::PLAIN
        }
    }
}

impl Model {
    /// Reads every object of a `.glb`, by name. Objects that share an image share its memory, so
    /// one file with many models weighs less than many files.
    ///
    /// Each object keeps its turn and its size, but not its place: they can be side by side in the
    /// file. Its children are part of it. A material whose name starts with `tint` takes the color
    /// of each copy ([`Instance::tint`](crate::Instance)). Images must be PNG.
    pub fn from_glb(bytes: &[u8]) -> Result<BTreeMap<String, Self>, RenderError> {
        let (gltf, binary) = open(bytes)?;
        let images = images(&gltf, &binary)?;
        let scene = gltf.default_scene().or_else(|| gltf.scenes().next());
        let mut models = BTreeMap::new();
        for node in scene.into_iter().flat_map(|scene| scene.nodes()) {
            let name = node.name().ok_or_else(|| broken("an object has no name"))?.to_owned();
            let (_, turn, scale) = node.transform().decomposed();
            let place = Mat4::from_scale_rotation_translation(
                scale.into(),
                glam::Quat::from_array(turn),
                Vec3::ZERO,
            );
            let mut model =
                Self { vertices: vec![], indices: vec![], images: images.clone(), far: None };
            model.add_node(&node, place, &binary)?;
            // Cameras and lamps have no triangles.
            if model.indices.is_empty() {
                continue;
            }
            model.keep_used_images();
            if models.insert(name.clone(), model).is_some() {
                return Err(broken(format!("two objects are called `{name}`")));
            }
        }
        Ok(models)
    }

    /// Draws `far` instead from this distance on, in meters. It should have few triangles.
    #[must_use]
    pub fn with_far(self, far: Self, distance: f32) -> Self {
        Self { far: Some((Box::new(far), distance)), ..self }
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// The lowest and the highest corner of the box that contains it.
    pub(crate) fn bounds(&self) -> [Vec3; 2] {
        let mut places = self.vertices.iter().map(|vertex| vertex.position);
        let first = places.next().unwrap_or(Vec3::ZERO);
        places.fold([first; 2], |[low, high], place| [low.min(place), high.max(place)])
    }

    fn add_node(
        &mut self,
        node: &gltf::Node<'_>,
        place: Mat4,
        binary: &[u8],
    ) -> Result<(), RenderError> {
        for primitive in node.mesh().into_iter().flat_map(|mesh| mesh.primitives()) {
            self.add_primitive(&primitive, place, binary)?;
        }
        for child in node.children() {
            let inside = Mat4::from_cols_array_2d(&child.transform().matrix());
            self.add_node(&child, place * inside, binary)?;
        }
        Ok(())
    }

    fn add_primitive(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        place: Mat4,
        binary: &[u8],
    ) -> Result<(), RenderError> {
        if primitive.mode() != gltf::mesh::Mode::Triangles {
            return Err(broken("it has lines or points, and only triangles can be drawn"));
        }
        let material = primitive.material();
        let texture = material.pbr_metallic_roughness().base_color_texture();
        let looks = Vertex::of(&material);

        let reader = primitive.reader(|_| Some(binary));
        let positions = reader.read_positions().ok_or_else(|| broken("a mesh has no positions"))?;
        let mut normals = reader
            .read_normals()
            .ok_or_else(|| broken("a mesh has no normals: turn them on when exporting"))?;
        let set = texture.as_ref().map_or(0, |texture| texture.tex_coord());
        let mut places = reader.read_tex_coords(set).map(|places| places.into_f32());
        if places.is_none() && texture.is_some() {
            return Err(broken("a mesh with an image does not say where it goes (UV)"));
        }
        let turn = Mat3::from_mat4(place).inverse().transpose();
        let first = self.vertices.len() as u32;
        for position in positions {
            self.vertices.push(Vertex {
                position: place.transform_point3(position.into()),
                normal: (turn * Vec3::from(normals.next().unwrap_or([0.0, 1.0, 0.0])))
                    .normalize_or(Vec3::Y),
                place: places.as_mut().and_then(Iterator::next).unwrap_or_default().into(),
                ..looks
            });
        }
        let count = self.vertices.len() as u32 - first;
        let start = self.indices.len();
        match reader.read_indices() {
            Some(indices) => self.indices.extend(indices.into_u32().map(|index| first + index)),
            None => self.indices.extend(first..first + count),
        }
        let added = &self.indices[start..];
        if added.len() % 3 != 0 || added.iter().any(|&index| index >= first + count) {
            return Err(broken("a triangle uses a vertex that does not exist"));
        }
        Ok(())
    }

    fn keep_used_images(&mut self) {
        let mut kept = Vec::new();
        for vertex in &mut self.vertices {
            let Some(image) = vertex.image else { continue };
            let place = kept.iter().position(|&other| other == image).unwrap_or_else(|| {
                kept.push(image);
                kept.len() - 1
            });
            vertex.image = Some(place);
        }
        self.images = kept.into_iter().map(|image| self.images[image].clone()).collect();
    }
}

/// A `.glb`, and the data that it has inside.
pub(crate) fn open(bytes: &[u8]) -> Result<(gltf::Gltf, Vec<u8>), RenderError> {
    let mut gltf = gltf::Gltf::from_slice(bytes).map_err(|e| broken(e.to_string()))?;
    let binary = gltf.blob.take().ok_or_else(|| broken("it has no data inside"))?;
    Ok((gltf, binary))
}

pub(crate) fn images(gltf: &gltf::Gltf, binary: &[u8]) -> Result<Vec<Arc<Image>>, RenderError> {
    let mut images = Vec::new();
    for image in gltf.images() {
        let gltf::image::Source::View { view, mime_type } = image.source() else {
            return Err(broken("an image is in another file"));
        };
        if mime_type != "image/png" {
            return Err(broken(format!("an image is `{mime_type}`, not PNG")));
        }
        let end = view.offset() + view.length();
        let png = binary.get(view.offset()..end).ok_or_else(|| broken("an image is cut"))?;
        images.push(Arc::new(Image::from_png(png)?));
    }
    Ok(images)
}

pub(crate) fn broken(cause: impl Into<String>) -> RenderError {
    RenderError::Model(cause.into())
}

pub(crate) fn to_srgb(linear: f32) -> f32 {
    if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 }
}

pub(crate) fn to_linear(srgb: f32) -> f32 {
    if srgb <= 0.040_45 { srgb / 12.92 } else { ((srgb + 0.055) / 1.055).powf(2.4) }
}

/// Identifies a model added to [`Textures`](crate::Textures), and knows how much room it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelId {
    pub(crate) index: usize,
    pub(crate) bounds: [Vec3; 2],
}

impl ModelId {
    /// Its width, height and depth, in meters.
    pub fn size(self) -> Vec3 {
        self.bounds[1] - self.bounds[0]
    }
}
