//! A 32x32 sprite, enlarged by a whole number to fill the window.
//!
//! - PC: `cargo run -p examples --bin sprite`
//! - Capture without a window: `cargo run -p examples --bin sprite -- --capture out.png`
//! - Web, from `examples/`: `trunk serve sprite.html`

use palamedes_platform::{PlatformError, WindowConfig, run};
use palamedes_render::{Camera, Color, Frame, Image, Sprite, Textures, Vec2};

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: sprite".into(), width: 1280, height: 720 };
    let mut textures = Textures::new();
    let die = textures.add(Image::from_png(include_bytes!("../../assets/die.png"))?);
    let frame = Frame::new(
        Color::rgb(38, 70, 83),
        Camera { center: Vec2::ZERO, min_visible_height: 64 },
        vec![Sprite::new(die, Vec2::ZERO)],
    );

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        return palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref());
    }
    run(config, textures, move |_| frame.clone())
}
