//! The logic of the `character` example. Like the `sim` crate of a game, it only uses
//! `palamedes-core`.

use palamedes_core::{Interpolated, Simulation, TICKS_PER_SECOND, Vec2};
use serde::{Deserialize, Serialize};

/// The center of the character cannot leave this distance from the origin.
const LIMIT: Vec2 = Vec2::new(300.0, 160.0);

/// What the player wants to do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Actions {
    /// Where to walk. Its length does not matter.
    pub direction: Vec2,
    /// Jump at once in the direction the character faces.
    pub blink: bool,
}

/// The numbers of `assets/walker.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// World units per second.
    pub speed: f32,
    /// World units that a blink jumps.
    pub blink: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Walker {
    pub position: Interpolated<Vec2>,
    facing: Vec2,
}

impl Walker {
    pub fn new() -> Self {
        Self { position: Interpolated::new(Vec2::ZERO), facing: Vec2::X }
    }
}

impl Default for Walker {
    fn default() -> Self {
        Self::new()
    }
}

impl Simulation for Walker {
    type Input = Actions;
    type Tuning = Tuning;

    fn step(&mut self, actions: &Actions, tuning: &Tuning) {
        self.position.start_tick();
        // Normalized, so that diagonals are not faster.
        let direction = actions.direction.normalize_or_zero();
        if direction != Vec2::ZERO {
            self.facing = direction;
        }
        let inside = |position: Vec2| position.clamp(-LIMIT, LIMIT);
        let step = direction * tuning.speed / TICKS_PER_SECOND as f32;
        self.position.move_to(inside(self.position.current() + step));
        if actions.blink {
            self.position.teleport_to(inside(self.position.current() + self.facing * tuning.blink));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: Tuning = Tuning { speed: 140.0, blink: 96.0 };

    fn walk(direction: Vec2, ticks: u32) -> Vec2 {
        let mut walker = Walker::new();
        for _ in 0..ticks {
            walker.step(&Actions { direction, blink: false }, &TUNING);
        }
        walker.position.current()
    }

    #[test]
    fn a_second_moves_the_declared_speed_also_in_diagonal() {
        assert!((walk(Vec2::X, 60).length() - TUNING.speed).abs() < 0.01);
        assert!((walk(Vec2::ONE, 60).length() - TUNING.speed).abs() < 0.01);
    }

    #[test]
    fn the_character_stays_inside() {
        assert_eq!(walk(Vec2::ONE, 1000), LIMIT);
    }

    #[test]
    fn a_blink_is_not_drawn_in_between() {
        let mut walker = Walker::new();
        walker.step(&Actions { direction: Vec2::ZERO, blink: true }, &TUNING);
        assert_eq!(walker.position.at(0.0), Vec2::X * TUNING.blink);
    }
}
