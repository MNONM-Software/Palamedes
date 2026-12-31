//! The part of the engine that a simulation can use. Knows nothing about GPUs, windows, files or
//! clocks.
//!
//! A game's logic is a [`Simulation`]: it only moves forward with `step`, 60 times per second of
//! game. The same start and the same inputs always give the same result.

mod entities;
mod interpolated;
mod random;
mod recording;
mod session;
mod timestep;

pub use entities::{Entities, Id};
pub use glam::Vec2;
pub use interpolated::Interpolated;
pub use random::Random;
pub use recording::{Divergence, Recording, RecordingError};
pub use session::Session;
pub use timestep::{TICK, TICKS_PER_SECOND, Timestep};

use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The whole state of a game and how it advances.
///
/// Everything that affects the result must be in the state, so that it can be saved, restored and
/// compared. Do not read clocks, files or global variables from `step`.
pub trait Simulation: Clone + Debug + PartialEq + Serialize + DeserializeOwned + 'static {
    /// What the player wants to do in a tick: actions of the game, never keys.
    type Input: Clone + Debug + PartialEq + Serialize + DeserializeOwned;

    /// The numbers that are adjusted while playing, such as speeds. They are not part of the state:
    /// they come from the data of the game, and can change between ticks.
    type Tuning: Clone + Debug + PartialEq + Serialize + DeserializeOwned;

    /// Advances one tick, a sixtieth of a second.
    fn step(&mut self, input: &Self::Input, tuning: &Self::Tuning);
}
