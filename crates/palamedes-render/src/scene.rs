//! What a 3D frame shows. Nothing here talks to the GPU.
//!
//! One unit is one meter. X goes to the right, Y up, and Z towards the viewer: the floor is XZ.

use std::ops::Range;
use std::sync::Arc;

use glam::camera::rh;
use glam::{Mat4, Vec2, Vec3};

use crate::{Color, ModelId, Shape, Size, Tag};

/// The part of a frame that is in 3D. `Frame::sprites` and `Frame::unlit` are drawn over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub camera: Camera3d,
    pub sun: Sun,
    /// What stays still. Each group is sent to the GPU once: keep it, and give a clone here.
    pub groups: Vec<Group>,
    /// What moves. It is sent in every frame.
    pub moving: Vec<Instance>,
    /// Small lights near the floor. There can be thousands: they do not give shadow.
    pub lamps: Vec<Lamp>,
    /// Smoke, fire, dust or steam, made of soft balls. They are sent in every frame.
    pub puffs: Vec<Puff>,
    /// In meters. What is far fades into `Frame::clear_color`, and from here on it is not drawn.
    pub view_distance: f32,
    pub look: Look,
    pub quality: Quality,
}

/// How much work a scene gives to the GPU. The default is for a computer that can take it: a game lets the
/// player choose. It can change at any time, but not in every frame: some parts are made again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// The edges of things without steps. It asks for four times the memory.
    pub smooth: bool,
    /// The pixels of each side of the image of the shadows: 2048, or 1024 for softer and cheaper ones.
    /// With 0 the sun gives no shadow.
    pub shadows: u32,
    /// The part of the pixels of each side of the window that the scene has, up to 1. With less it is
    /// blurred. Sprites are not.
    pub scale: f32,
    /// Multiplies the distance from where the simple models are used.
    pub detail: f32,
}

/// How the light of a scene is shown. The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Darkens where the light of the sky hardly enters. `None` costs nothing.
    pub corners: Option<Corners>,
    /// The shade of clouds that nobody sees.
    pub clouds: Option<Clouds>,
    pub haze: Option<Haze>,
    /// How the lakes of the shapes look.
    pub water: Water,
    /// How much of what shines by itself spills around it. With 0 it costs nothing.
    pub glow: f32,
    /// Multiplies all the light.
    pub exposure: f32,
    /// Above 1, what is dark gets darker, and what is bright, brighter.
    pub contrast: f32,
    /// With 0, everything is gray.
    pub saturation: f32,
    /// How dark the corners of the screen are, from 0 to 1.
    pub vignette: f32,
}

/// The soft shade of yards, of eaves and of the foot of the walls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corners {
    /// With 1, as much as in reality.
    pub strength: f32,
    /// In meters: how far something is still a wall for what is next to it.
    pub reach: f32,
}

/// They cover part of the sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// The part of the sky that they take, from 0 to 1.
    pub cover: f32,
    /// How much sun they stop, from 0 to 1.
    pub shade: f32,
    /// Of a cloud, in meters.
    pub size: f32,
    /// Where the wind took them, in meters. The game moves it.
    pub offset: Vec2,
}

/// The air that is seen between the eye and things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub color: Color,
    /// In the thickest part, how many meters hide two thirds of what is behind.
    pub distance: f32,
    /// How high it goes, in meters: with a few, it is a mist that stays on the floor.
    pub height: f32,
}

/// The water of every [`Shape::water`]. It returns the sky and the sun, more when it is seen from the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Where the floor is not seen any more.
    pub color: Color,
    /// How many meters of water hide two thirds of the floor.
    pub clear: f32,
    /// From one wave to the next one, in meters.
    pub size: f32,
    /// How high they are for that size: with 0 it is a mirror, and with 1 there is wind.
    pub waves: f32,
    /// Seconds that the waves moved. The game moves it.
    pub time: f32,
}

/// A small light, as the one of a street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// On the floor, below it. What is over a hill does not light what is below.
    pub position: Vec3,
    /// How far it reaches, in meters.
    pub reach: f32,
    pub color: Color,
    /// Where walls stop it: meters from it to -X, -Z, +X and +Z. `None` if nothing does.
    pub walls: Option<[f32; 4]>,
    /// How its walls are turned, in radians, as [`Instance::turn`].
    pub turn: f32,
}

/// A soft ball that lets see what is behind it. Many of them, one over the other, are a smoke: the game moves
/// them, makes them grow, and takes their alpha away.
///
/// They have light, but they do not give shadow, and a ray goes through them. Each one paints again all the
/// pixels that it covers: many large ones near the eye are the most expensive thing of a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    /// Of its middle.
    pub position: Vec3,
    /// From one side to the other, in meters.
    pub size: f32,
    /// Its alpha is how much it hides in the middle. Towards the border it is always less.
    pub color: Color,
    /// How much it shines by itself, from 0 to 1. With 1 it is fire, that shows its own color at night. From
    /// a half on, it also spills around as [`Look::glow`] says.
    pub lit: f32,
    /// Which form it has. Two numbers that are far from each other give two different ones, and if it
    /// changes little by little, it boils. Below some thousands.
    pub shape: f32,
}

impl Default for Water {
    fn default() -> Self {
        Self { color: Color::rgb(44, 84, 88), clear: 1.6, size: 5.0, waves: 0.35, time: 0.0 }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            corners: None,
            clouds: None,
            haze: None,
            water: Water::default(),
            glow: 0.0,
            exposure: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            vignette: 0.0,
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self { smooth: true, shadows: 2048, scale: 1.0, detail: 1.0 }
    }
}

/// The light that comes from the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// Points to the sun, from anywhere.
    pub direction: Vec3,
    pub color: Color,
    /// With 1, what faces the sun shows its own colors.
    pub intensity: f32,
    /// What comes from the whole sky, and reaches also the shadows.
    pub ambient: Color,
    /// What the floor returns, and reaches what looks down.
    pub ground: Color,
}

/// An eye with perspective.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3d {
    pub eye: Vec3,
    /// What stays in the center of the screen. Shadows are drawn around it.
    pub target: Vec3,
    /// How much it sees from top to bottom, in radians.
    pub field_of_view: f32,
}

/// A line from the eye through a point of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    /// Its length is 1.
    pub direction: Vec3,
}

/// One copy of a model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub model: ModelId,
    pub position: Vec3,
    /// Around the vertical, in radians. Seen from above, to the left.
    pub turn: f32,
    /// Around its own front, that is its +Z, before `turn`: the blades of a mill, or a wheel. In radians, and to
    /// the left for who looks at it from the front.
    pub spin: f32,
    pub scale: f32,
    /// Multiplies the materials whose name starts with `tint`.
    pub tint: Color,
    /// How much its materials with emission shine, from 0 to 1.
    pub lit: f32,
    /// What it represents. Without it, a ray goes through.
    pub tag: Option<Tag>,
}

/// Copies that stay where they are. Cloning it is free: the clones are the same group.
///
/// It is skipped when it is out of the screen, and rebuilding it costs more the larger it is. The copies
/// that are near are chosen one by one, so a huge one also costs more there. A piece of the map of a few
/// hundred meters works well.
#[derive(Clone, Debug)]
pub struct Group(pub(crate) Arc<GroupData>);

#[derive(Debug)]
pub(crate) struct GroupData {
    /// Sorted by model.
    pub instances: Vec<Instance>,
    /// The places of `instances` that each model uses.
    pub models: Vec<(usize, Range<usize>)>,
    /// A ball that contains each one of `instances`.
    pub balls: Vec<(Vec3, f32)>,
    pub shape: Shape,
    pub center: Vec3,
    pub radius: f32,
    /// The height of its lowest part.
    pub low: f32,
}

/// What a ray found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub tag: Tag,
    /// The origin of the copy, not the place where the ray touched it.
    pub position: Vec3,
    /// From the start of the ray.
    pub distance: f32,
}

impl Camera3d {
    /// Looks at `target` from `distance` meters. `turn` goes around it: with 0 it looks towards -Z.
    /// `tilt` is how high it is: with 0 it is on the floor, and with a quarter of a turn, above.
    pub fn around(target: Vec3, distance: f32, turn: f32, tilt: f32) -> Self {
        let (up, away) = tilt.sin_cos();
        let (side, back) = turn.sin_cos();
        let eye = target + Vec3::new(side * away, up, back * away) * distance;
        Self { eye, target, field_of_view: 40_f32.to_radians() }
    }

    /// Through a point of the screen, in physical pixels from the top left corner.
    pub fn ray(&self, point: Vec2, viewport: Size) -> Ray {
        let size = Vec2::new(viewport.width.max(1) as f32, viewport.height.max(1) as f32);
        let side = (point / size * 2.0 - 1.0) * Vec2::new(size.x / size.y, -1.0);
        let [right, up, forward] = self.axes();
        let half = (self.field_of_view / 2.0).tan();
        let direction = forward + (right * side.x + up * side.y) * half;
        Ray { origin: self.eye, direction: direction.normalize() }
    }

    /// Where a point of the world is seen, in physical pixels from the top left corner. `None` if it
    /// is behind the eye.
    pub fn to_screen(&self, position: Vec3, viewport: Size) -> Option<Vec2> {
        let size = Vec2::new(viewport.width.max(1) as f32, viewport.height.max(1) as f32);
        let [right, up, forward] = self.axes();
        let away = position - self.eye;
        let depth = away.dot(forward);
        if depth <= 0.0 {
            return None;
        }
        let half = (self.field_of_view / 2.0).tan() * depth;
        let side = Vec2::new(away.dot(right) / (half * size.x / size.y), -away.dot(up) / half);
        Some((side + 1.0) / 2.0 * size)
    }

    /// From world to clip space.
    pub(crate) fn view_projection(&self, viewport: Size, view_distance: f32) -> Mat4 {
        let aspect = viewport.width.max(1) as f32 / viewport.height.max(1) as f32;
        let far = view_distance.max(1.0);
        // As far as possible, because the depth loses precision when it starts close to the eye.
        let near = (self.eye.distance(self.target) * 0.05).clamp(0.1, far / 2.0);
        rh::proj::directx::perspective(self.field_of_view, aspect, near, far)
            * rh::view::look_to_mat4(self.eye, self.axes()[2], self.up())
    }

    /// Right, up and forward.
    pub(crate) fn axes(&self) -> [Vec3; 3] {
        let forward = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(self.up()).normalize();
        [right, right.cross(forward), forward]
    }

    /// Straight down there is no vertical to follow.
    fn up(&self) -> Vec3 {
        let forward = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
        if forward.y.abs() > 0.9999 { Vec3::NEG_Z } else { Vec3::Y }
    }
}

impl Ray {
    /// Where it crosses the horizontal plane at `height`. `None` if it does not.
    pub fn at_height(&self, height: f32) -> Option<Vec3> {
        let distance = (height - self.origin.y) / self.direction.y;
        (distance.is_finite() && distance >= 0.0).then(|| self.origin + self.direction * distance)
    }

    fn meets_sphere(&self, center: Vec3, radius: f32) -> bool {
        let away = center - self.origin;
        let along = away.dot(self.direction).max(0.0);
        (away - self.direction * along).length_squared() <= radius * radius
    }

    /// The distance to the box of a copy, turned as it is.
    fn meets(&self, instance: &Instance) -> Option<f32> {
        let back = instance.way().transpose();
        let scale = instance.scale;
        let origin = back.transform_vector3(self.origin - instance.position);
        let direction = back.transform_vector3(self.direction);
        let [low, high] = instance.model.bounds.map(|corner| (corner * scale - origin) / direction);
        let (enters, leaves) = (low.min(high).max_element(), low.max(high).min_element());
        (enters <= leaves && leaves >= 0.0).then_some(enters.max(0.0))
    }
}

impl Instance {
    pub const fn new(model: ModelId, position: Vec3) -> Self {
        let tint = Color::rgb(255, 255, 255);
        Self { model, position, turn: 0.0, spin: 0.0, scale: 1.0, tint, lit: 1.0, tag: None }
    }

    #[must_use]
    pub const fn turned(self, turn: f32) -> Self {
        Self { turn, ..self }
    }

    /// Around its own front, as a wheel. Its middle is the origin of the model.
    #[must_use]
    pub const fn spun(self, spin: f32) -> Self {
        Self { spin, ..self }
    }

    #[must_use]
    pub const fn scaled(self, scale: f32) -> Self {
        Self { scale, ..self }
    }

    #[must_use]
    pub const fn tinted(self, tint: Color) -> Self {
        Self { tint, ..self }
    }

    /// Turns on or off what shines by itself, as the windows of a house.
    #[must_use]
    pub const fn lit(self, lit: f32) -> Self {
        Self { lit, ..self }
    }

    /// Says which object of the game this copy belongs to.
    #[must_use]
    pub const fn tagged(self, name: &'static str, id: u32) -> Self {
        Self { tag: Some(Tag { name, id }), ..self }
    }

    /// From the model to how it is placed, without its scale.
    fn way(&self) -> Mat4 {
        Mat4::from_rotation_y(self.turn) * Mat4::from_rotation_z(self.spin)
    }

    /// A ball that contains it.
    pub(crate) fn ball(&self) -> (Vec3, f32) {
        let [low, high] = self.model.bounds;
        let center = self.way().transform_vector3((low + high) / 2.0);
        (self.position + center * self.scale, (high - low).length() / 2.0 * self.scale)
    }

    /// The eight corners of its box.
    fn corners(&self) -> [Vec3; 8] {
        let [low, high] = self.model.bounds;
        let turn = self.way();
        std::array::from_fn(|index| {
            let side = |bit: usize| (index >> bit & 1) as f32;
            let part = Vec3::new(side(0), side(1), side(2));
            self.position + turn.transform_vector3((low + (high - low) * part) * self.scale)
        })
    }

    /// The rectangle it covers on the screen: its lowest and its highest corner, in pixels.
    pub(crate) fn on_screen(&self, camera: &Camera3d, viewport: Size) -> Option<[Vec2; 2]> {
        self.corners().into_iter().try_fold(
            [Vec2::INFINITY, Vec2::NEG_INFINITY],
            |[low, high], corner| {
                let point = camera.to_screen(corner, viewport)?;
                Some([low.min(point), high.max(point)])
            },
        )
    }
}

impl Group {
    pub fn new(instances: Vec<Instance>) -> Self {
        Self::with_shape(instances, Shape::new())
    }

    /// Also with pieces made by the game. A ray goes through them.
    pub fn with_shape(mut instances: Vec<Instance>, shape: Shape) -> Self {
        instances.sort_by_key(|instance| instance.model.index);
        let mut models: Vec<(usize, Range<usize>)> = Vec::new();
        let mut corners = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        let balls: Vec<_> = instances.iter().map(Instance::ball).collect();
        for (place, instance) in instances.iter().enumerate() {
            match models.last_mut() {
                Some((model, range)) if *model == instance.model.index => range.end = place + 1,
                _ => models.push((instance.model.index, place..place + 1)),
            }
            let (center, radius) = balls[place];
            corners = [corners[0].min(center - radius), corners[1].max(center + radius)];
        }
        for place in shape.places() {
            corners = [corners[0].min(place), corners[1].max(place)];
        }
        let nothing = instances.is_empty() && shape.places().next().is_none();
        let [low, high] = if nothing { [Vec3::ZERO; 2] } else { corners };
        let (center, radius) = ((low + high) / 2.0, (high - low).length() / 2.0);
        Self(Arc::new(GroupData { instances, models, balls, shape, center, radius, low: low.y }))
    }

    pub fn instances(&self) -> &[Instance] {
        &self.0.instances
    }
}

/// Two groups are equal if they are the same one.
impl PartialEq for Group {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Scene {
    /// The closest copy with a tag that `ray` finds. It uses the box around each copy.
    pub fn pick(&self, ray: Ray) -> Option<Hit> {
        self.picked(ray).map(|(hit, _)| hit)
    }

    pub(crate) fn picked(&self, ray: Ray) -> Option<(Hit, &Instance)> {
        let near =
            self.groups.iter().filter(|group| ray.meets_sphere(group.0.center, group.0.radius));
        near.flat_map(|group| &group.0.instances)
            .chain(&self.moving)
            .filter_map(|instance| {
                let tag = instance.tag?;
                let distance = ray.meets(instance)?;
                Some((Hit { tag, position: instance.position, distance }, instance))
            })
            .min_by(|(a, _), (b, _)| a.distance.total_cmp(&b.distance))
    }

    pub(crate) fn tagged(&self, tag: Tag) -> Option<&Instance> {
        let still = self.groups.iter().flat_map(|group| &group.0.instances);
        self.moving.iter().chain(still).find(|instance| instance.tag == Some(tag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::MaterialId;

    const VIEWPORT: Size = Size { width: 1280, height: 720 };

    fn model(index: usize) -> ModelId {
        ModelId { index, bounds: [Vec3::new(-5.0, 0.0, -1.0), Vec3::new(5.0, 4.0, 1.0)] }
    }

    #[test]
    fn a_point_of_the_floor_goes_to_the_screen_and_back() {
        let camera = Camera3d::around(Vec3::new(30.0, 0.0, -12.0), 80.0, 0.7, 0.8);
        let center = camera.to_screen(camera.target, VIEWPORT).expect("in front");
        assert!((center - Vec2::new(640.0, 360.0)).length() < 0.01, "{center}");
        for point in [Vec2::new(100.0, 650.0), Vec2::new(1200.0, 200.0)] {
            let floor = camera.ray(point, VIEWPORT).at_height(0.0).expect("floor");
            assert!(floor.y.abs() < 0.001);
            let back = camera.to_screen(floor, VIEWPORT).expect("in front");
            assert!((back - point).length() < 0.05, "{back} is not {point}");
            // The same place that is used to draw.
            let clip = camera.view_projection(VIEWPORT, 1000.0).project_point3(floor);
            let drawn = Vec2::new((clip.x + 1.0) * 640.0, (1.0 - clip.y) * 360.0);
            assert!((drawn - point).length() < 0.05, "{drawn} is not {point}");
            assert!((0.0..1.0).contains(&clip.z));
        }
        // Up, the ray never touches the floor. And what is behind is not on the screen.
        let level = Camera3d::around(Vec3::Y, 10.0, 0.0, 0.0);
        assert_eq!(level.ray(Vec2::new(640.0, 0.0), VIEWPORT).at_height(0.0), None);
        assert_eq!(level.to_screen(Vec3::new(0.0, 0.0, 50.0), VIEWPORT), None);
    }

    #[test]
    fn the_camera_can_look_straight_down() {
        let camera = Camera3d::around(Vec3::ZERO, 50.0, 0.0, std::f32::consts::FRAC_PI_2);
        let right = camera.to_screen(Vec3::X, VIEWPORT).expect("in front");
        assert!(right.x > 640.0 && (right.y - 360.0).abs() < 0.1, "{right}");
    }

    #[test]
    fn a_ray_finds_the_closest_copy_as_it_is_turned() {
        let wall = |z, id| Instance::new(model(0), Vec3::new(0.0, 0.0, z)).tagged("wall", id);
        let quarter = std::f32::consts::FRAC_PI_2;
        let mut scene = Scene {
            camera: Camera3d::around(Vec3::Y, 50.0, 0.0, 0.0),
            sun: Sun {
                direction: Vec3::Y,
                color: Color::rgb(255, 255, 255),
                intensity: 1.0,
                ambient: Color::rgb(0, 0, 0),
                ground: Color::rgb(0, 0, 0),
            },
            groups: vec![Group::new(vec![wall(-20.0, 1), wall(0.0, 2)])],
            // Closer, but it cannot be selected.
            moving: vec![Instance::new(model(0), Vec3::new(0.0, 0.0, 10.0))],
            lamps: vec![],
            puffs: vec![],
            view_distance: 100.0,
            look: Look::default(),
            quality: Default::default(),
        };
        let at = |x| Ray { origin: Vec3::new(x, 1.0, 50.0), direction: Vec3::NEG_Z };
        let found = scene.pick(at(4.0)).expect("a wall");
        assert_eq!((found.tag.id, found.distance), (2, 49.0));
        assert_eq!(scene.pick(at(6.0)), None);
        // Turned, it is as narrow as it was deep.
        scene.groups = vec![Group::new(vec![wall(0.0, 2).turned(quarter)])];
        assert_eq!(scene.pick(at(4.0)), None);
        assert!(scene.pick(at(0.5)).is_some());
        // Twice as large, it reaches there.
        scene.groups = vec![Group::new(vec![wall(0.0, 2).turned(quarter).scaled(2.0)])];
        assert!(scene.pick(at(1.5)).is_some());
        // As a wheel, it stands on its side: it reaches 5 meters up, and not to the left.
        scene.groups = vec![Group::new(vec![wall(0.0, 2).spun(quarter)])];
        let up = Ray { origin: Vec3::new(-2.0, 4.5, 50.0), direction: Vec3::NEG_Z };
        assert!(scene.pick(up).is_some() && scene.pick(at(4.0)).is_none());
    }

    #[test]
    fn a_group_joins_the_copies_of_each_model() {
        let copy = |index, x| Instance::new(model(index), Vec3::new(x, 0.0, 0.0));
        let group = Group::new(vec![copy(1, 0.0), copy(0, 10.0), copy(1, 200.0)]);
        assert_eq!(group.0.models, [(0, 0..1), (1, 1..3)]);
        for instance in group.instances() {
            let (center, radius) = instance.ball();
            assert!(center.distance(group.0.center) + radius <= group.0.radius + 0.001);
        }
        assert_eq!(Group::new(vec![]).0.radius, 0.0);
        let mut shape = Shape::new();
        let corners = [0.0, 1.0, 2.0]
            .map(|turn: f32| (Vec3::new(500.0 + turn.cos(), 0.0, turn.sin()), Vec2::ZERO));
        shape.polygon(MaterialId(0), Color::WHITE, &corners);
        let both = Group::with_shape(vec![copy(0, 0.0)], shape);
        for (corner, _) in corners {
            assert!(corner.distance(both.0.center) <= both.0.radius + 0.001);
        }
        assert!(group == group.clone() && group != Group::new(group.instances().to_vec()));
    }
}
