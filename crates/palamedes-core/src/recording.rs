use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Simulation, TICKS_PER_SECOND};

const TICKS_PER_SNAPSHOT: usize = TICKS_PER_SECOND as usize;
/// How much all the copies of the state can take, written as JSON. A small game does not reach it.
const SNAPSHOTS_BYTES: usize = 64 << 20;
/// Even if each one is huge.
const MIN_SNAPSHOTS: usize = 2;

/// A game that was played: where it started, the input of each tick, each change of the tuning and
/// a copy of the state every so often.
///
/// There is one copy per second, until all of them take 64 MB. From there on, each time that it
/// gets full, it forgets one of every two and waits twice as long between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Recording<S: Simulation> {
    initial: S,
    tuning: S::Tuning,
    tuning_changes: Vec<TuningChange<S::Tuning>>,
    inputs: Vec<S::Input>,
    /// The state after each `ticks_per_snapshot`.
    snapshots: Vec<S>,
    #[serde(default = "every_second")]
    ticks_per_snapshot: usize,
    /// How much the last snapshot that was measured takes.
    #[serde(default)]
    snapshot_bytes: usize,
    last: S,
}

fn every_second() -> usize {
    TICKS_PER_SNAPSHOT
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
            ticks_per_snapshot: TICKS_PER_SNAPSHOT,
            snapshot_bytes: 0,
        }
    }

    /// Adds a tick: what it received and the state that resulted from it. That state is not noted as
    /// the last one: copying it in every tick is slow. See [`Self::until`].
    pub(crate) fn push(&mut self, input: S::Input, tuning: &S::Tuning, state: &S) {
        let known = self.tuning_changes.last().map_or(&self.tuning, |change| &change.tuning);
        if known != tuning {
            let change = TuningChange { tick: self.inputs.len(), tuning: tuning.clone() };
            self.tuning_changes.push(change);
        }
        self.inputs.push(input);
        if self.inputs.len().is_multiple_of(self.ticks_per_snapshot) {
            self.snapshots.push(state.clone());
            // Measuring is slow, so only now and then. A state grows little by little.
            if self.snapshots.len().is_power_of_two() {
                self.snapshot_bytes = json_bytes(state);
            }
            let limit = SNAPSHOTS_BYTES / self.snapshot_bytes.max(1);
            if self.snapshots.len() > limit.max(MIN_SNAPSHOTS) {
                self.thin_out();
            }
        }
    }

    /// Forgets one snapshot of every two.
    fn thin_out(&mut self) {
        self.ticks_per_snapshot *= 2;
        let mut keep = false;
        self.snapshots.retain(|_| {
            keep = !keep;
            !keep
        });
    }

    /// A copy that ends in `last`.
    pub(crate) fn until(&self, last: &S) -> Self {
        Self { last: last.clone(), ..self.clone() }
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
        for (index, inputs) in self.inputs.chunks(self.ticks_per_snapshot).enumerate() {
            for input in inputs {
                while let Some(change) = changes.next_if(|change| change.tick <= tick) {
                    tuning = &change.tuning;
                }
                simulation.step(input, tuning);
                tick += 1;
            }
            // The last part may be incomplete: it is compared with the final state.
            if simulation != *self.snapshots.get(index).unwrap_or(&self.last) {
                let first_tick = index * self.ticks_per_snapshot;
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

/// How much something takes as JSON, without writing it anywhere.
fn json_bytes(value: &impl Serialize) -> usize {
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter(0);
    // What cannot be written will say so when it is saved.
    let _ = serde_json::to_writer(&mut counter, value);
    counter.0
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts, and carries a text of a megabyte.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Heavy {
        ticks: u32,
        load: String,
    }

    impl Simulation for Heavy {
        type Input = u32;
        type Tuning = ();

        fn step(&mut self, input: &u32, (): &()) {
            self.ticks += input;
        }
    }

    fn played(seconds: usize) -> Recording<Heavy> {
        let mut state = Heavy { ticks: 0, load: "x".repeat(1 << 20) };
        let mut recording = Recording::new(state.clone(), ());
        for _ in 0..seconds * TICKS_PER_SNAPSHOT + 7 {
            state.step(&1, &());
            recording.push(1, &(), &state);
        }
        recording.until(&state)
    }

    #[test]
    fn a_large_state_does_not_fill_the_memory() {
        let recording = played(200);
        assert!(recording.snapshots.len() <= 64, "{}", recording.snapshots.len());
        assert_eq!(recording.ticks_per_snapshot, 4 * TICKS_PER_SNAPSHOT);
        for (index, state) in recording.snapshots.iter().enumerate() {
            assert_eq!(state.ticks as usize, (index + 1) * recording.ticks_per_snapshot);
        }
        assert_eq!(recording.replay(), Ok(()));
    }

    #[test]
    fn it_still_finds_where_it_is_different_after_forgetting_some() {
        let mut recording = played(200);
        // From the tick 5000 on, the rules were others.
        for state in recording.snapshots.iter_mut().filter(|state| state.ticks >= 5000) {
            state.ticks += 1;
        }
        let divergence = recording.replay().expect_err("it is different");
        assert!((divergence.first_tick..=divergence.last_tick).contains(&5000), "{divergence}");
    }
}
