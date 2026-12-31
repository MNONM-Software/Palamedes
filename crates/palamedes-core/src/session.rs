use std::time::Duration;

use crate::{Recording, Simulation, Timestep};

/// A simulation being played: gives it ticks as time passes, and can record them.
#[derive(Clone, Debug)]
pub struct Session<S: Simulation> {
    simulation: S,
    tuning: S::Tuning,
    timestep: Timestep,
    paused: bool,
    ticks: u64,
    recording: Option<Recording<S>>,
}

impl<S: Simulation> Session<S> {
    pub fn new(simulation: S, tuning: S::Tuning) -> Self {
        let timestep = Timestep::new();
        Self { simulation, tuning, timestep, paused: false, ticks: 0, recording: None }
    }

    /// Like `new`, but keeps everything needed to repeat the game.
    pub fn recorded(simulation: S, tuning: S::Tuning) -> Self {
        let mut session = Self::new(simulation, tuning);
        session.record();
        session
    }

    /// Records from now on. Does nothing if it was already recording.
    pub fn record(&mut self) {
        self.recording
            .get_or_insert_with(|| Recording::new(self.simulation.clone(), self.tuning.clone()));
    }

    /// Runs the ticks that fit in the time since the previous frame, asking for the input of each
    /// one. Does nothing while paused.
    pub fn advance(&mut self, delta: Duration, mut input: impl FnMut() -> S::Input) {
        for _ in 0..self.due(delta) {
            self.tick(input());
        }
    }

    /// How many ticks fit in the time since the previous frame: none while paused. For whoever needs to
    /// do something after each one, and then has to run them all with [`Session::tick`].
    pub fn due(&mut self, delta: Duration) -> u32 {
        if self.paused { 0 } else { self.timestep.advance(delta) }
    }

    /// Stops the game. What is drawn from now on is the last tick, complete.
    pub fn pause(&mut self) {
        self.paused = true;
        self.timestep.fill();
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Pauses, if it was not paused, and runs exactly one tick.
    pub fn step_once(&mut self, input: S::Input) {
        self.pause();
        self.tick(input);
    }

    /// Runs one tick, also while paused.
    pub fn tick(&mut self, input: S::Input) {
        self.simulation.step(&input, &self.tuning);
        self.ticks += 1;
        if let Some(recording) = &mut self.recording {
            recording.push(input, &self.tuning, &self.simulation);
        }
    }

    /// How many ticks have run.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    pub fn tuning(&self) -> &S::Tuning {
        &self.tuning
    }

    /// Changes the tuning from the next tick on. A recording repeats the change in the same tick.
    pub fn set_tuning(&mut self, tuning: S::Tuning) {
        self.tuning = tuning;
    }

    pub fn simulation(&self) -> &S {
        &self.simulation
    }

    /// Where the current frame is between the last two ticks, for [`Interpolated::at`].
    ///
    /// [`Interpolated::at`]: crate::Interpolated::at
    pub fn alpha(&self) -> f32 {
        self.timestep.alpha()
    }

    /// The game until now. It is a whole copy: ask for it only to save it or to check it.
    pub fn recording(&self) -> Option<Recording<S>> {
        self.recording.as_ref().map(|recording| recording.until(&self.simulation))
    }
}
