//! 10,000 moving sprites, with a frame counter.
//!
//! - PC: `cargo run --release -p examples --bin many_sprites`
//! - Web, from `examples/`: `trunk serve many_sprites.html --release`
//! - Capture without a window: add `-- --capture out.png` to the PC command

use std::time::Duration;

use examples::FrameCounter;
use palamedes_platform::{FrameInfo, PlatformError, WindowConfig, run};
use palamedes_render::{Camera, Color, Frame, Image, Sprite, TextureId, Textures, Vec2};

const COUNT: u32 = 10_000;
const CAMERA: Camera = Camera { center: Vec2::ZERO, min_visible_height: 720 };

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: many sprites".into(), width: 1280, height: 720 };
    let mut textures = Textures::new();
    let die = textures.add(Image::from_png(include_bytes!("../../assets/die.png"))?);
    let mut counter = FrameCounter::new(&mut textures)?;
    let game = move |info: FrameInfo| {
        counter.update(info);
        let visible = CAMERA.visible_size(info.viewport);
        let mut sprites: Vec<Sprite> =
            (0..COUNT).map(|index| moving_die(die, index, info.elapsed, visible)).collect();
        sprites.extend(counter.sprites(Vec2::new(-visible.x, visible.y) / 2.0));
        Frame::new(Color::rgb(38, 70, 83), CAMERA, sprites)
    };

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        let mut game = game;
        let frame = game(FrameInfo {
            elapsed: Duration::ZERO,
            delta: Duration::ZERO,
            draw_time: Duration::ZERO,
            viewport: palamedes_render::Size { width: config.width, height: config.height },
        });
        return palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref());
    }
    run(config, textures, game)
}

/// Each die has its own start and speed, and bounces on the edges of the visible area.
fn moving_die(texture: TextureId, index: u32, elapsed: Duration, visible: Vec2) -> Sprite {
    let seconds = elapsed.as_secs_f32();
    let axis = |salt: u32, length: f32| {
        let start = random(index * 4 + salt) * 2.0 * length;
        let speed = 20.0 + random(index * 4 + salt + 1) * 100.0;
        // Goes from 0 to `length` and back.
        let travelled = (start + speed * seconds) % (2.0 * length);
        length / 2.0 - (travelled - length).abs()
    };
    Sprite::new(texture, Vec2::new(axis(0, visible.x), axis(2, visible.y)))
}

/// A number from 0 to 1 that only depends on `seed`.
fn random(seed: u32) -> f32 {
    let mut bits = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x85EB_CA6B);
    bits = (bits ^ (bits >> 13)).wrapping_mul(0xC2B2_AE35);
    (bits ^ (bits >> 16)) as f32 / u32::MAX as f32
}
