use std::time::Duration;

use palamedes_core::{Interpolated, Recording, Session, Simulation, Vec2};
use serde::{Deserialize, Serialize};

/// Something that moves with inertia, so that any difference grows with time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Ball {
    position: Interpolated<Vec2>,
    speed: Vec2,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Push(Vec2);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Tuning {
    force: f32,
}

const TUNING: Tuning = Tuning { force: 0.37 };

impl Simulation for Ball {
    type Input = Push;
    type Tuning = Tuning;

    fn step(&mut self, input: &Push, tuning: &Tuning) {
        self.position.start_tick();
        self.speed = (self.speed + input.0.normalize_or_zero() * tuning.force) * 0.97;
        self.position.move_to(self.position.current() + self.speed);
    }
}

fn ball() -> Ball {
    Ball { position: Interpolated::new(Vec2::new(0.1, 0.2)), speed: Vec2::ZERO }
}

/// Plays `ticks` ticks at `fps`, with a direction that changes with the tick number.
fn play(fps: u32, ticks: usize) -> Session<Ball> {
    let mut session = Session::recorded(ball(), TUNING);
    let mut tick = 0;
    while session.recording().expect("recorded").ticks() < ticks {
        session.advance(Duration::from_secs(1) / fps, || {
            tick += 1;
            Push(Vec2::new((tick / 7 % 3) as f32 - 1.0, (tick / 11 % 3) as f32 - 1.0))
        });
    }
    session
}

#[test]
fn the_result_does_not_depend_on_the_frame_rate() {
    let reference = play(60, 600);
    for fps in [75, 144, 165, 1000] {
        assert_eq!(play(fps, 600).simulation(), reference.simulation(), "{fps} fps");
    }
}

#[test]
fn a_replay_gives_the_same_result() {
    // Not a whole number of seconds, to also check the incomplete one.
    let session = play(60, 635);
    let recording = session.recording().expect("recorded");
    assert_eq!(recording.last(), session.simulation());
    assert_eq!(recording.replay(), Ok(()));
}

#[test]
fn a_recording_survives_json_without_losing_a_bit() {
    let session = play(60, 635);
    let recording = session.recording().expect("recorded");
    let restored =
        Recording::<Ball>::from_json(&recording.to_json().expect("to json")).expect("from json");
    assert_eq!(restored.replay(), Ok(()));
    assert_eq!(&restored, recording_of(&session));
}

fn recording_of(session: &Session<Ball>) -> &Recording<Ball> {
    session.recording().expect("recorded")
}

#[test]
fn a_changed_input_is_found_in_its_second() {
    let session = play(60, 635);
    let mut json: serde_json::Value =
        serde_json::from_str(&recording_of(&session).to_json().expect("to json")).expect("json");
    // Tick 400 is in second 6, which goes from tick 360 to 420.
    json["inputs"][400] = serde_json::json!([0.5, -0.25]);
    let changed = Recording::<Ball>::from_json(&json.to_string()).expect("from json");
    let divergence = changed.replay().expect_err("must diverge");
    assert_eq!((divergence.first_tick, divergence.last_tick), (360, 420));
}

#[test]
fn a_recording_of_another_game_is_an_error() {
    let error = Recording::<Ball>::from_json("{}").expect_err("must fail");
    assert!(error.to_string().contains("record it again"));
}

#[test]
fn a_replay_repeats_the_changes_of_tuning_in_their_tick() {
    let mut session = Session::recorded(ball(), TUNING);
    for tick in 0..300 {
        if tick % 70 == 30 {
            // Only the last value before a tick matters.
            session.set_tuning(Tuning { force: 99.0 });
            session.set_tuning(Tuning { force: tick as f32 / 100.0 });
        }
        session.step_once(Push(Vec2::ONE));
    }
    let json = recording_of(&session).to_json().expect("to json");
    assert!(!json.contains("99.0"));
    let restored = Recording::<Ball>::from_json(&json).expect("from json");
    assert_eq!(restored.replay(), Ok(()));

    let mut changed: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(changed["tuning_changes"].as_array().map(Vec::len), Some(4));
    changed["tuning_changes"][1]["tick"] = 101.into();
    let changed = Recording::<Ball>::from_json(&changed.to_string()).expect("from json");
    assert_eq!(changed.replay().expect_err("must diverge").first_tick, 60);
}

#[test]
fn a_paused_game_only_advances_when_asked() {
    let mut session = Session::new(ball(), TUNING);
    let second = Duration::from_secs(1);
    session.step_once(Push(Vec2::X));
    let state = session.simulation().clone();
    session.advance(second, || Push(Vec2::X));
    assert!(session.is_paused());
    assert_eq!(session.simulation(), &state);
    assert!(session.alpha() > 0.999, "the last tick must be drawn complete");

    session.step_once(Push(Vec2::X));
    assert_ne!(session.simulation(), &state);

    // Continues from the image that was on the screen, without recovering the pause.
    session.resume();
    let mut ticks = 0;
    session.advance(second / 240, || {
        ticks += 1;
        Push(Vec2::X)
    });
    assert_eq!(ticks, 1);
    assert!(session.alpha() < 0.3);
}
