//! Joins the rules of the game with the engine.
//!
//! - Play: `cargo run`, with `--features dev` for the development tools
//! - See a moment without a window: `cargo run -- --capture 600 out.png`, in ticks
//! - Check a recording: `cargo run -- --replay marks/001/recording.json`

mod shapes;
mod view;

use my_game_sim::{Actions, Event, Tuning, World};

use palamedes_core::{Session, Vec2};
use palamedes_platform::{Audio, FrameInfo, Game, Key, Keyboard, Mouse, Sound, WindowConfig};
use palamedes_render::{Frame, Textures};

use view::View;

struct App {
    view: View,
    coin: Sound,
}

impl Game for App {
    type Simulation = World;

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
        }
    }

    fn draw(&mut self, world: &World, _: &Tuning, alpha: f32, _: FrameInfo) -> Frame {
        self.view.draw(world, alpha)
    }

    fn ticked(&mut self, world: &World, tuning: &Tuning, audio: &mut Audio) {
        for event in &world.events {
            match event {
                Event::CoinTaken => audio.play(&self.coin, tuning.coin_volume),
            }
        }
    }

    fn tuning_file(&self) -> Option<&str> {
        Some("assets/data/tuning.json")
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tuning: Tuning = serde_json::from_str(include_str!("../../assets/data/tuning.json"))
        .map_err(|e| format!("Fix `assets/data/tuning.json`: {e}"))?;
    let mut textures = Textures::new();
    let view = View::new(&mut textures)?;
    let config = WindowConfig { title: "my-game".into(), width: 1280, height: 720 };

    #[cfg(not(target_arch = "wasm32"))]
    match &std::env::args().skip(1).collect::<Vec<_>>()[..] {
        [flag, path] if flag == "--replay" => {
            let json = std::fs::read_to_string(path)?;
            let recording = palamedes_core::Recording::<World>::from_json(&json)?;
            recording.replay()?;
            println!("The {} ticks give the same result", recording.ticks());
            return Ok(());
        }
        [flag, ticks, path] if flag == "--capture" => {
            let mut session = Session::new(World::new(1), tuning);
            for _ in 0..ticks.parse::<u32>()? {
                session.step_once(Actions::default());
            }
            let frame = view.draw(session.simulation(), 1.0);
            palamedes_platform::save_capture(&config, &textures, &frame, path.as_ref())?;
            return Ok(());
        }
        _ => {}
    }

    let coin = Sound::from_wav(include_bytes!("../../assets/sounds/coin.wav"))?;
    let session = Session::new(World::new(1), tuning);
    palamedes_platform::run_game(config, textures, session, App { view, coin })?;
    Ok(())
}
