//! The same as `lights`, in a game with so many images that they need several layers.
//!
//! - PC: `cargo run -p examples --bin layers`
//! - Capture without a window: `cargo run -p examples --bin layers -- --capture out.png`
//! - Web, from `examples/`: `trunk serve layers.html`
//!
//! It does not move, so that `tools/check_web.sh` can compare the browser with the capture.

use palamedes_platform::{PlatformError, WindowConfig, run};
use palamedes_render::{
    Camera, Color, Frame, Image, Light, Lighting, Size, Sprite, Textures, Vec2,
};

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: layers".into(), width: 1280, height: 720 };
    let mut textures = Textures::new();
    // Each one fills a layer. With the one of the die they are six, that the web takes for a cube.
    let size = Size { width: 2048, height: 2048 };
    for _ in 0..5 {
        textures.add(Image { size, pixels: vec![255; 2048 * 2048 * 4] });
    }
    let die = textures.add(Image::from_png(include_bytes!("../../assets/die.png"))?);
    let light = Light {
        position: Vec2::new(-20.0, 10.0),
        height: 20.0,
        radius: 90.0,
        color: Color::rgb(255, 190, 110),
        intensity: 1.5,
    };
    let frame = Frame {
        lighting: Some(Lighting {
            bloom: 0.5,
            vignette: 0.5,
            ..Lighting::new(Color::rgb(60, 60, 90), vec![light])
        }),
        unlit: vec![Sprite::new(die, Vec2::new(60.0, 0.0))],
        ..Frame::new(
            Color::rgb(38, 70, 83),
            Camera { center: Vec2::ZERO, min_visible_height: 120 },
            vec![Sprite::new(die, Vec2::ZERO)],
        )
    };

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        return palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref());
    }
    run(config, textures, move |_| frame.clone())
}
