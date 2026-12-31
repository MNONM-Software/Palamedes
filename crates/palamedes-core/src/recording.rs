use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Simulation, TICKS_PER_SECOND};

const TICKS_PER_SNAPSHOT: usize = TICKS_PER_SECOND as usize;

/// A game that was played: where it started, the input of each tick, each change of the tuning and
/// a copy of the state every second.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Recording<S: Simulation> {
    initial: S,
    tuning: S::Tuning,
    tuning_changes: Vec<TuningChange<S::Tuning>>,
    inputs: Vec<S::Input>,
    /// The state after each whole second.
    snapshots: Vec<S>,
    last: S,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct TuningChange<T> {
    /// The first tick that used it, counting from 0.
    tick: usize,
    tuning: T,
}

impl<S: Simulation> Recording<S> {
    pub fn new(initial: S, tuning: S::Tuning) -> Self {
        Self {
            last: initial.clone(),
            initial,
            tuning,
            tuning_changes: Vec::new(),
            inputs: Vec::new(),
            snapshots: Vec::new(),
        }
    }

    /// Adds a tick: what it received and the state that resulted from it.
    pub(crate) fn push(&mut self, input: S::Input, tuning: &S::Tuning, state: &S) {
        let known = self.tuning_changes.last().map_or(&self.tuning, |change| &change.tuning);
        if known != tuning {
            let change = TuningChange { tick: self.inputs.len(), tuning: tuning.clone() };
            self.tuning_changes.push(change);
        }
        self.inputs.push(input);
        if self.inputs.len().is_multiple_of(TICKS_PER_SNAPSHOT) {
            self.snapshots.push(state.clone());
        }
        self.last.clone_from(state);
    }

    pub fn ticks(&self) -> usize {
        self.inputs.len()
    }

    /// The state when the recording ended.
    pub fn last(&self) -> &S {
        &self.last
    }

    /// Plays the same inputs again, with the tuning that each tick had, and checks that the result is the same.
    pub fn replay(&self) -> Result<(), Divergence> {
        let mut simulation = self.initial.clone();
        let mut tuning = &self.tuning;
        let mut changes = self.tuning_changes.iter().peekable();
        let mut tick = 0;
        for (second, inputs) in self.inputs.chunks(TICKS_PER_SNAPSHOT).enumerate() {
            for input in inputs {
                while let Some(change) = changes.next_if(|change| change.tick <= tick) {
                    tuning = &change.tuning;
                }
                simulation.step(input, tuning);
                tick += 1;
            }
            // The last second may be incomplete: it is compared with the final state.
            if simulation != *self.snapshots.get(second).unwrap_or(&self.last) {
                let first_tick = second * TICKS_PER_SNAPSHOT;
                return Err(Divergence { first_tick, last_tick: first_tick + inputs.len() });
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, RecordingError> {
        serde_json::to_string(self).map_err(|e| RecordingError(e.to_string()))
    }

    pub fn from_json(json: &str) -> Result<Self, RecordingError> {
        serde_json::from_str(json).map_err(|e| RecordingError(e.to_string()))
    }
}

/// The game no longer gives the result that was recorded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Divergence {
    /// Up to this tick, the result is the same.
    pub first_tick: usize,
    /// In this tick, it is already different.
    pub last_tick: usize,
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { first_tick, last_tick } = self;
        write!(
            f,
            "The replay is the same up to tick {first_tick} (second {}) and different in tick \
             {last_tick}. Either the rules changed and the game must be recorded again, or `step` \
             uses something that is not in the state",
            first_tick / TICKS_PER_SNAPSHOT
        )
    }
}

/// Same text as `Display`: it is what Rust prints when `main` returns an error.
impl fmt::Debug for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Divergence {}

/// The recording cannot be converted to or from JSON.
#[derive(Clone, PartialEq, Eq)]
pub struct RecordingError(String);

impl fmt::Display for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Cannot convert the recording: {}. If the state or the input of the game changed, \
             record it again",
            self.0
        )
    }
}

/// Same text as `Display`: it is what Rust prints when `main` returns an error.
impl fmt::Debug for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for RecordingError {}
