//! Chooses what each pass draws, and with how much detail. Nothing here talks to the GPU.

use std::ops::Range;

use glam::{Mat4, Vec3, Vec4};

use crate::scene::GroupData;
use crate::{Instance, RenderError, Scene};

pub(crate) const INSTANCE_BYTES: usize = 28;
/// With fewer copies than this, or when some are out of the screen, one more command costs more than sending them again next to the
/// other ones that use the same model.
const MANY: usize = 100;

/// Where the triangles of a model are in the buffer of indices.
#[derive(Clone, Debug)]
pub(crate) struct Mesh {
    pub near: Range<u32>,
    /// The simple version, and from how many meters on it is used.
    pub far: Option<(Range<u32>, f32)>,
}

/// One command: some copies of one model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draw {
    /// The group that has them, or `None` for the ones that were put together for this frame.
    pub group: Option<usize>,
    pub indices: Range<u32>,
    pub instances: Range<usize>,
}

/// What a pass draws.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Chosen {
    pub draws: Vec<Draw>,
    /// The groups whose shape is drawn.
    pub shapes: Vec<usize>,
}

/// From where a pass looks.
pub(crate) struct Sight {
    sides: [Vec4; 6],
    /// The simple models depend on the distance to the eye, also in the shadows: what is seen and
    /// its shadow have to be alike. A simple roof that is a bit higher would leave the real one dark.
    eye: Vec3,
    /// Multiplies the distance from where they are used.
    detail: f32,
    casts: Option<Casts>,
}

/// To leave out what gives its shadow only where nobody looks.
struct Casts {
    seen: [Vec4; 6],
    to_sun: Vec3,
    /// How low a shadow can fall.
    lowest: f32,
}

impl Sight {
    pub fn of_eye(clip: Mat4, scene: &Scene) -> Self {
        let detail = scene.quality.detail.max(0.0);
        Self { sides: sides(clip), eye: scene.camera.eye, detail, casts: None }
    }

    /// `shadow` is what the sun sees, and `clip`, what the eye sees.
    pub fn of_sun(shadow: Mat4, clip: Mat4, scene: &Scene) -> Self {
        let lowest = scene.groups.iter().map(|group| group.0.low).fold(f32::INFINITY, f32::min);
        let to_sun = scene.sun.direction.normalize_or(Vec3::Y);
        let casts = lowest.is_finite().then_some(Casts { seen: sides(clip), to_sun, lowest });
        Self { casts, ..Self::of_eye(shadow, scene) }
    }

    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        is_inside(&self.sides, center, radius)
            && self.casts.as_ref().is_none_or(|casts| casts.reach(center, radius))
    }

    /// Whether nothing of a ball is out. In a shadow it is enough to be close to it.
    fn sees_all(&self, center: Vec3, radius: f32) -> bool {
        let sides = self.casts.as_ref().map_or(&self.sides, |casts| &casts.seen);
        sides.iter().all(|side| side.dot(center.extend(1.0)) >= radius)
    }
}

impl Casts {
    /// Whether some part of the shadow of a ball can be seen.
    fn reach(&self, center: Vec3, radius: f32) -> bool {
        // A sun that is almost on the floor gives endless shadows.
        let length = (center.y + radius - self.lowest).max(0.0) / self.to_sun.y.max(0.02);
        let end = center - self.to_sun * length;
        let away = |side: &Vec4, place: Vec3| side.dot(place.extend(1.0));
        self.seen.iter().all(|side| away(side, center).max(away(side, end)) >= -radius)
    }
}

/// Keeps its memory from one frame to the next.
#[derive(Debug, Default)]
pub(crate) struct Chooser {
    /// The copies of each model, with all its detail and simple.
    kinds: Vec<[Vec<u8>; 2]>,
    /// The ones that were put together for this frame, one pass after the other.
    pub bytes: Vec<u8>,
}

impl Chooser {
    /// Before the passes of each frame.
    pub fn clear(&mut self, meshes: usize) {
        self.kinds.resize_with(meshes, Default::default);
        self.bytes.clear();
    }

    pub fn choose(
        &mut self,
        meshes: &[Mesh],
        scene: &Scene,
        sight: &Sight,
    ) -> Result<Chosen, RenderError> {
        let mut chosen = Chosen::default();
        for (place, group) in scene.groups.iter().enumerate() {
            let group: &GroupData = &group.0;
            if !sight.sees(group.center, group.radius) {
                continue;
            }
            if !group.shape.is_empty() {
                chosen.shapes.push(place);
            }
            let away = sight.eye.distance(group.center);
            let is_whole = sight.sees_all(group.center, group.radius);
            for (model, copies) in &group.models {
                let from = simple_from(&meshes[*model], sight);
                let is_simple = away - group.radius >= from;
                let is_mixed = !is_simple && away + group.radius >= from;
                if copies.len() >= MANY && !is_mixed && is_whole {
                    chosen.draws.push(Draw {
                        group: Some(place),
                        indices: indices(&meshes[*model], is_simple),
                        instances: copies.clone(),
                    });
                    continue;
                }
                for index in copies.clone() {
                    self.add(&group.instances[index], group.balls[index], from, sight);
                }
            }
        }
        for instance in &scene.moving {
            let index = instance.model.index;
            let loaded = meshes.len();
            let mesh = meshes.get(index).ok_or(RenderError::UnknownModel { index, loaded })?;
            self.add(instance, instance.ball(), simple_from(mesh, sight), sight);
        }
        // What is near covers what is behind: it goes first, and the rest is not painted twice.
        let mut joined = Vec::new();
        for (kinds, mesh) in self.kinds.iter_mut().zip(meshes) {
            for (kind, is_simple) in kinds.iter_mut().zip([false, true]) {
                if kind.is_empty() {
                    continue;
                }
                let start = self.bytes.len() / INSTANCE_BYTES;
                self.bytes.append(kind);
                let instances = start..self.bytes.len() / INSTANCE_BYTES;
                joined.push(Draw { group: None, indices: indices(mesh, is_simple), instances });
            }
        }
        joined.append(&mut chosen.draws);
        chosen.draws = joined;
        Ok(chosen)
    }

    fn add(&mut self, copy: &Instance, ball: (Vec3, f32), from: f32, sight: &Sight) {
        let (center, radius) = ball;
        if sight.sees(center, radius) {
            let is_simple = sight.eye.distance(center) - radius >= from;
            add_instance(&mut self.kinds[copy.model.index][usize::from(is_simple)], copy);
        }
    }
}

fn simple_from(mesh: &Mesh, sight: &Sight) -> f32 {
    mesh.far.as_ref().map_or(f32::INFINITY, |(_, from)| from * sight.detail)
}

fn indices(mesh: &Mesh, is_simple: bool) -> Range<u32> {
    match &mesh.far {
        Some((far, _)) if is_simple => far.clone(),
        _ => mesh.near.clone(),
    }
}

pub(crate) fn add_instance(bytes: &mut Vec<u8>, copy: &Instance) {
    let Instance { position, turn, spin, scale, tint, lit, .. } = copy;
    let mut packed = [0; INSTANCE_BYTES];
    let values = [position.x, position.y, position.z, *turn, *scale, *spin];
    for (place, value) in packed.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *place = value.to_ne_bytes();
    }
    let lit = (lit.clamp(0.0, 1.0) * 255.0).round() as u8;
    packed[24..].copy_from_slice(&[tint.r, tint.g, tint.b, lit]);
    bytes.extend_from_slice(&packed);
}

/// The six planes around what `clip` shows. What is inside is on the positive side of all of them.
fn sides(clip: Mat4) -> [Vec4; 6] {
    let [x, y, z, w] = [0, 1, 2, 3].map(|row| clip.row(row));
    [w + x, w - x, w + y, w - y, z, w - z].map(|side| side / side.truncate().length())
}

fn is_inside(sides: &[Vec4; 6], center: Vec3, radius: f32) -> bool {
    sides.iter().all(|side| side.dot(center.extend(1.0)) >= -radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera3d, Color, Group, ModelId, Size, Sun};

    const VIEWPORT: Size = Size { width: 160, height: 90 };

    /// The eye is 100 meters from the center, to +Z and a bit up. It sees the horizon.
    fn scene(groups: Vec<Group>) -> Scene {
        let black = Color::rgb(0, 0, 0);
        Scene {
            camera: Camera3d::around(Vec3::ZERO, 100.0, 0.0, 0.25),
            sun: Sun {
                direction: Vec3::new(1.0, 1.0, 0.0),
                color: black,
                intensity: 1.0,
                ambient: black,
                ground: black,
            },
            groups,
            moving: vec![],
            lamps: vec![],
            puffs: vec![],
            view_distance: 1000.0,
            look: Default::default(),
            quality: Default::default(),
        }
    }

    fn copy(x: f32, z: f32) -> Instance {
        let bounds = [Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0)];
        Instance::new(ModelId { index: 0, bounds }, Vec3::new(x, 0.0, z))
    }

    fn choose(scene: &Scene, sight: &Sight) -> Vec<(Option<usize>, Range<u32>, usize)> {
        let meshes = [Mesh { near: 0..3, far: Some((3..6, 200.0)) }];
        let mut chooser = Chooser::default();
        chooser.clear(meshes.len());
        let chosen = chooser.choose(&meshes, scene, sight).expect("known models");
        let sent = chosen.draws.iter().filter(|draw| draw.group.is_none());
        let sent: usize = sent.map(|draw| draw.instances.len() * INSTANCE_BYTES).sum();
        assert_eq!(sent, chooser.bytes.len());
        chosen.draws.into_iter().map(|one| (one.group, one.indices, one.instances.len())).collect()
    }

    fn clip(scene: &Scene) -> Mat4 {
        scene.camera.view_projection(VIEWPORT, scene.view_distance)
    }

    #[test]
    fn only_what_can_be_seen_is_inside() {
        let scene = scene(vec![]);
        let sides = sides(clip(&scene));
        assert!(is_inside(&sides, Vec3::ZERO, 1.0));
        assert!(!is_inside(&sides, Vec3::new(200.0, 0.0, 0.0), 1.0));
        assert!(is_inside(&sides, Vec3::new(200.0, 0.0, 0.0), 180.0));
        assert!(!is_inside(&sides, scene.camera.eye + Vec3::Z * 20.0, 5.0), "behind");
        assert!(!is_inside(&sides, Vec3::new(0.0, 0.0, -1900.0), 5.0), "too far");
    }

    #[test]
    fn each_copy_has_the_detail_of_its_distance() {
        // One near, two far, and one that is not seen.
        let group = Group::new(
            [(0.0, 0.0), (0.0, -200.0), (2.0, -210.0), (0.0, 300.0)]
                .map(|(x, z)| copy(x, z))
                .to_vec(),
        );
        let mut scene = scene(vec![group]);
        scene.moving = vec![copy(3.0, 0.0)];
        let seen = choose(&scene, &Sight::of_eye(clip(&scene), &scene));
        assert_eq!(seen, [(None, 0..3, 2), (None, 3..6, 2)]);
        scene.quality.detail = 0.1;
        let seen = choose(&scene, &Sight::of_eye(clip(&scene), &scene));
        assert_eq!(seen, [(None, 3..6, 4)]);
        scene.moving[0].model.index = 7;
        let sight = Sight::of_eye(clip(&scene), &scene);
        assert!(
            Chooser::default().choose(&[], &Scene { groups: vec![], ..scene }, &sight).is_err()
        );
    }

    #[test]
    fn many_far_copies_are_not_sent_again() {
        let far = |count: usize| {
            Group::new((0..count).map(|index| copy(index as f32 * 0.1, -400.0)).collect())
        };
        let scene = scene(vec![far(MANY), far(5), far(6)]);
        let seen = choose(&scene, &Sight::of_eye(clip(&scene), &scene));
        assert_eq!(seen, [(None, 3..6, 11), (Some(0), 3..6, MANY)]);
    }

    #[test]
    fn what_is_out_of_the_screen_gives_shadow_if_it_falls_inside() {
        // The sun is at +X, as high as far: the shadow of what is at +X comes towards the center.
        let sun = Mat4::from_translation(Vec3::Z * 0.5) * Mat4::from_scale(Vec3::splat(0.001));
        let shaded = |x: f32, height: f32| {
            let floor = copy(0.0, 0.0);
            let one = Instance { position: Vec3::new(x, height, 0.0), ..floor };
            let scene = scene(vec![Group::new(vec![floor]), Group::new(vec![one])]);
            let sight = Sight::of_sun(sun, clip(&scene), &scene);
            choose(&scene, &sight).iter().map(|(_, _, count)| count).sum::<usize>() == 2
        };
        assert!(shaded(20.0, 0.0), "it is seen");
        assert!(!shaded(150.0, 0.0), "its shadow is out of the screen too");
        assert!(shaded(150.0, 120.0), "its shadow is seen");
        assert!(!shaded(-150.0, 120.0), "its shadow goes away");
    }
}
