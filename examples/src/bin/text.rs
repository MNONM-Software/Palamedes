//! Texts of three sizes, a long one in several lines, and a symbol that the font does not have.
//!
//! - PC: `cargo run -p examples --bin text`
//! - Capture without a window: `cargo run -p examples --bin text -- --capture out.png`
//! - Web, from `examples/`: `trunk serve text.html`
//!
//! It does not move, so that `tools/check_web.sh` can compare the browser with the capture.

use palamedes_platform::{PlatformError, WindowConfig, run};
use palamedes_render::{Camera, Color, Font, Frame, Textures, Vec2};

const LONG: &str = "El pingüino Ñandú preguntó: ¿cuánto cuesta un café? ¡Sólo $ 1.250, (o 2 x 1)! \
                    Este párrafo se corta solo entre palabras.";

fn main() -> Result<(), PlatformError> {
    let config = WindowConfig { title: "Palamedes: text".into(), width: 1280, height: 720 };
    let mut textures = Textures::new();
    let title = Font::included(&mut textures, 3, Color::rgb(255, 200, 69))?;
    let subtitle = Font::included(&mut textures, 2, Color::rgb(232, 236, 244))?;
    let plain = Font::included(&mut textures, 1, Color::rgb(170, 180, 200))?;

    let mut sprites: Vec<_> = title.centered("Palamedes", Vec2::new(0.0, 120.0)).collect();
    sprites.extend(subtitle.centered("Primero el dado, después el juego", Vec2::new(0.0, 70.0)));
    for (row, line) in plain.wrap(LONG, 260.0).iter().enumerate() {
        let corner = Vec2::new(-130.0, 30.0 - row as f32 * plain.line_height());
        sprites.extend(plain.line(line, corner));
    }
    sprites.extend(plain.centered("Sin dibujo: 漢", Vec2::new(0.0, -120.0)));
    let camera = Camera { center: Vec2::ZERO, min_visible_height: 360 };
    let frame = Frame::new(Color::rgb(24, 26, 38), camera, sprites);

    #[cfg(not(target_arch = "wasm32"))]
    if let [_, flag, path] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--capture"
    {
        return palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref());
    }
    run(config, textures, move |_| frame.clone())
}
