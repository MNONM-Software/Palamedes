//! A character that walks with WASD or the arrows, and jumps ahead with the space bar.
//!
//! - PC: `cargo run -p examples --bin character`
//! - Record what you play: add `-- --record game.json`, and close the window to save it
//! - Repeat a recording without a window: add `-- --replay game.json`
//! - Web, from `examples/`: `trunk serve character.html`

use examples::FrameCounter;
use examples::walker::{Actions, Tuning, Walker};
use palamedes_core::{Recording, Session, Vec2};
use palamedes_platform::{FrameInfo, Game, Key, Keyboard, Mouse, WindowConfig, run_game};
use palamedes_render::{Camera, Color, Frame, Image, Size, Sprite, TextureId, Textures};

const CAMERA: Camera = Camera { center: Vec2::ZERO, min_visible_height: 360 };

struct Character {
    die: TextureId,
    mark: TextureId,
    counter: FrameCounter,
    /// Where to save the recording.
    record: Option<String>,
}

impl Game for Character {
    type Simulation = Walker;

    fn controls(&mut self, keyboard: &Keyboard, _: &Mouse) -> Actions {
        let axis = |negative: [Key; 2], positive: [Key; 2]| {
            let pressed = |keys: [Key; 2]| f32::from(keys.iter().any(|&key| keyboard.is_down(key)));
            pressed(positive) - pressed(negative)
        };
        Actions {
            direction: Vec2::new(
                axis([Key::A, Key::ArrowLeft], [Key::D, Key::ArrowRight]),
                axis([Key::S, Key::ArrowDown], [Key::W, Key::ArrowUp]),
            ),
            blink: keyboard.was_pressed(Key::Space),
        }
    }

    fn draw(&mut self, walker: &Walker, _: &Tuning, alpha: f32, info: FrameInfo) -> Frame {
        self.counter.update(info);
        // Fixed marks on the floor, to see the movement.
        let mut sprites: Vec<Sprite> = (-5..=5)
            .flat_map(|x| (-2..=2).map(move |y| Vec2::new(x as f32, y as f32) * 64.0))
            .map(|position| Sprite::new(self.mark, position))
            .collect();
        sprites.push(Sprite::new(self.die, walker.position.at(alpha)).tagged("walker", 0));
        let visible = CAMERA.visible_size(info.viewport);
        sprites.extend(self.counter.sprites(Vec2::new(-visible.x, visible.y) / 2.0));
        Frame::new(Color::rgb(38, 70, 83), CAMERA, sprites)
    }

    fn tuning_file(&self) -> Option<&str> {
        Some("examples/assets/walker.json")
    }

    fn closed(&mut self, session: &Session<Walker>) {
        let (Some(path), Some(recording)) = (&self.record, session.recording()) else { return };
        let saved = recording
            .to_json()
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(path, json).map_err(|e| e.to_string()));
        match saved {
            Ok(()) => println!("Saved {} ticks to `{path}`", recording.ticks()),
            Err(cause) => eprintln!("Cannot save the recording to `{path}`: {cause}"),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let record = match &args[..] {
        [flag, path] if flag == "--replay" => {
            let recording = Recording::<Walker>::from_json(&std::fs::read_to_string(path)?)?;
            recording.replay()?;
            println!("The {} ticks give the same result", recording.ticks());
            return Ok(());
        }
        [flag, path] if flag == "--record" => Some(path.clone()),
        _ => None,
    };

    let mut textures = Textures::new();
    let die = textures.add(Image::from_png(include_bytes!("../../assets/die.png"))?);
    let size = Size { width: 4, height: 4 };
    let mark = textures.add(Image { size, pixels: [70, 105, 118, 255].repeat(16) });
    let counter = FrameCounter::new(&mut textures)?;
    let tuning: Tuning = serde_json::from_str(include_str!("../../assets/walker.json"))
        .map_err(|e| format!("Fix `examples/assets/walker.json`: {e}"))?;
    let session = match record {
        Some(_) => Session::recorded(Walker::new(), tuning),
        None => Session::new(Walker::new(), tuning),
    };
    let config = WindowConfig { title: "Palamedes: character".into(), width: 1280, height: 720 };
    run_game(config, textures, session, Character { die, mark, counter, record })?;
    Ok(())
}
