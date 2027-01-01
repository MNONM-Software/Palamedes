//! A few houses in 3D, with a path made by code, a bonfire, a sun, shadows and a sprite on top.
//!
//! - PC: `cargo run --release -p examples --bin town`
//! - Web, from `examples/`: `trunk serve town.html --release`
//! - Capture without a window: add `-- --capture out.png` to the PC command
//! - Many houses, and a frame counter: compile with `HOUSES=100000` before the command
//!
//! Without a number it does not move, so that `tools/check_web.sh` can compare the browser with the
//! capture.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use examples::FrameCounter;
use palamedes_core::Random;
use palamedes_platform::{FrameInfo, PlatformError, WindowConfig, run};
use palamedes_render::{
    Camera, Camera3d, Clouds, Color, Corners, Frame, Group, Haze, Image, Instance, Lamp, Look,
    Material, MaterialId, Model, Puff, Quality, RenderError, Scene, Shape, Sprite, Sun, Textures,
    Vec2, Vec3,
};

const PAINTS: [Color; 4] = [
    Color::rgb(230, 200, 140),
    Color::rgb(190, 90, 70),
    Color::rgb(150, 180, 190),
    Color::rgb(240, 236, 225),
];
/// Meters between two houses, and houses on each side of a group.
const STEP: f32 = 16.0;
const SIDE: u32 = 20;

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: town".into(), width: 1280, height: 720 };
    let mut textures = Textures::new();
    let die = textures.add(Image::from_png(include_bytes!("../../assets/die.png"))?);
    let mut counter = FrameCounter::new(&mut textures)?;
    let many = many();
    let groups = town(&mut textures, many.unwrap_or(12))?;
    let game = move |info: FrameInfo| {
        counter.update(info);
        let camera = Camera { center: Vec2::ZERO, min_visible_height: 720 };
        let corner = camera.visible_size(info.viewport) * Vec2::new(-0.5, 0.5);
        let mut sprites = vec![Sprite::new(die, corner + Vec2::new(60.0, -60.0))];
        let (distance, turn) = match many {
            None => (75.0, 0.6),
            Some(_) => {
                sprites = counter.sprites(corner).collect();
                (260.0, info.elapsed.as_secs_f32() * 0.1)
            }
        };
        let scene = Scene {
            camera: Camera3d::around(Vec3::ZERO, distance, turn, FRAC_PI_4),
            sun: Sun {
                direction: Vec3::new(-0.6, 0.8, 0.5),
                color: Color::rgb(255, 238, 214),
                intensity: 1.0,
                ambient: Color::rgb(150, 165, 190),
                ground: Color::rgb(116, 112, 96),
            },
            groups: groups.clone(),
            moving: vec![],
            lamps: vec![Lamp {
                position: Vec3::new(0.0, 0.0, 8.0),
                reach: 14.0,
                color: Color::rgb(255, 190, 110),
                walls: None,
                turn: 0.0,
            }],
            puffs: bonfire(Vec3::new(0.0, 0.0, 8.0)).collect(),
            view_distance: 1500.0,
            look: Look {
                corners: Some(Corners { strength: 1.0, reach: 3.0 }),
                clouds: Some(Clouds { cover: 0.5, shade: 0.5, size: 60.0, offset: Vec2::ZERO }),
                haze: Some(Haze {
                    color: Color::rgb(206, 208, 204),
                    distance: 200.0,
                    height: 12.0,
                }),
                glow: 0.5,
                vignette: 0.2,
                ..Default::default()
            },
            quality: Quality::default(),
        };
        Frame { scene: Some(scene), ..Frame::new(Color::rgb(170, 190, 205), camera, sprites) }
    };

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        let mut game = game;
        let frame = game(FrameInfo {
            elapsed: std::time::Duration::ZERO,
            delta: std::time::Duration::ZERO,
            draw_time: std::time::Duration::ZERO,
            viewport: palamedes_render::Size { width: config.width, height: config.height },
        });
        return palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref());
    }
    run(config, textures, game)
}

/// The houses asked for, if any. When it is compiled, because a page has no arguments.
fn many() -> Option<u32> {
    option_env!("HOUSES")?.parse().ok()
}

/// In square groups, so that what is out of the screen can be skipped.
fn town(textures: &mut Textures, houses: u32) -> Result<Vec<Group>, RenderError> {
    let mut models = Model::from_glb(include_bytes!("../../assets/town.glb"))?;
    let mut take = |name: &str| {
        models.remove(name).ok_or_else(|| RenderError::Model(format!("it has no `{name}`")))
    };
    let house = textures.add_model(take("house")?.with_far(take("house_far")?, 250.0));
    let tree = textures.add_model(take("tree")?);
    let floor = textures.add_model(take("floor")?);

    let stone = textures.add_material(Material::plain(Color::rgb(196, 184, 160)));

    let mut random = Random::new(4);
    let side = (houses as f32).sqrt().ceil() as u32;
    let place = |index: u32| (index as f32 - (side - 1) as f32 / 2.0) * STEP;
    let mut groups = Vec::new();
    for start in (0..side)
        .step_by(SIDE as usize)
        .flat_map(|z| (0..side).step_by(SIDE as usize).map(move |x| [x, z]))
    {
        let mut copies = Vec::new();
        for index in 0..SIDE * SIDE {
            let [x, z] = [start[0] + index % SIDE, start[1] + index / SIDE];
            if x >= side || z >= side || z * side + x >= houses {
                continue;
            }
            let at = Vec3::new(place(x), 0.0, place(z));
            let paint = PAINTS[random.below(PAINTS.len() as u32) as usize];
            let turn = random.below(4) as f32 * FRAC_PI_2;
            copies.push(
                Instance::new(house, at).turned(turn).tinted(paint).tagged("house", z * side + x),
            );
            let beside = Vec3::new(random.between(6.0..9.0), 0.0, random.between(6.0..9.0));
            copies.push(Instance::new(tree, at + beside).scaled(random.between(0.7..1.3)));
        }
        let (middle, wide) = ((SIDE - 1) as f32 / 2.0, SIDE as f32 * STEP);
        let center = if side <= SIDE {
            Vec3::ZERO
        } else {
            Vec3::new(place(start[0]) + middle * STEP, 0.0, place(start[1]) + middle * STEP)
        };
        copies.push(Instance::new(floor, center).scaled(wide / 80.0));
        groups.push(Group::new(copies));
    }
    groups.push(Group::with_shape(vec![], path(stone)));
    Ok(groups)
}

/// Flames, and the smoke that goes up from them. A game would move each one a bit in every frame.
fn bonfire(place: Vec3) -> impl Iterator<Item = Puff> {
    const FLAMES: u8 = 9;
    const SMOKE: u8 = 14;
    let flames = (0..FLAMES).map(move |index| {
        let part = f32::from(index) / f32::from(FLAMES);
        let (side, front) = (f32::from(index) * 2.4).sin_cos();
        let away = Vec3::new(side, 0.0, front) * (1.0 - part) * 0.7;
        Puff {
            position: place + away + Vec3::Y * (0.5 + part * 2.2),
            size: 2.0 - part * 1.1,
            color: Color::rgb(255, 190 - index * 12, 70 - index * 6),
            lit: 1.0,
            shape: f32::from(index) * 9.0,
        }
    });
    let smoke = (0..SMOKE).map(move |index| {
        let part = f32::from(index) / f32::from(SMOKE);
        Puff {
            position: place + Vec3::new(part * part * 5.0, 2.8 + part * 10.0, 0.0),
            size: 1.4 + part * 4.0,
            color: Color::rgb(96, 92, 90).with_alpha((150.0 * (1.0 - part)) as u8),
            lit: 0.0,
            shape: f32::from(index) * 9.0,
        }
    });
    flames.chain(smoke)
}

/// A ring around the houses of the middle, in short straight pieces.
fn path(stone: MaterialId) -> Shape {
    const PIECES: u16 = 48;
    let mut shape = Shape::new();
    let at = |piece: u16, away: f32| {
        let (side, front) = (f32::from(piece) / f32::from(PIECES) * TAU).sin_cos();
        let place = Vec2::new(side, front) * away;
        (Vec3::new(place.x, 0.06, place.y), place)
    };
    for piece in 0..PIECES {
        let corners = [at(piece, 13.0), at(piece, 16.0), at(piece + 1, 16.0), at(piece + 1, 13.0)];
        shape.polygon(stone, Color::WHITE, &corners);
        // Earth around it, that gets lost in the grass.
        let earth =
            |(place, image), alpha| (place, image, Color::rgb(150, 120, 90).with_alpha(alpha));
        for [near, far] in [[13.0, 11.0], [16.0, 18.5]] {
            let corners = [(piece, near), (piece, far), (piece + 1, far), (piece + 1, near)];
            let mut corners = corners
                .map(|(piece, away)| earth(at(piece, away), if away == near { 210 } else { 0 }));
            if far < near {
                corners.reverse();
            }
            shape.paint(stone, &corners);
        }
    }
    shape
}
