//! A window filled with one color.
//!
//! - PC: `cargo run -p examples --bin clear_color`
//! - Capture without a window: `cargo run -p examples --bin clear_color -- --capture out.png`
//! - Web: `trunk serve examples/index.html`

use palamedes_platform::{PlatformError, WindowConfig, run};
use palamedes_render::{Camera, Color, Frame, Textures, Vec2};

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: clear color".into(), width: 1280, height: 720 };
    let frame = Frame::new(
        Color::rgb(38, 70, 83),
        Camera { center: Vec2::ZERO, min_visible_height: 360 },
        vec![],
    );

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        return palamedes_platform::save_capture(&config, &Textures::new(), &frame, path.as_ref());
    }
    run(config, Textures::new(), move |_| frame.clone())
}
