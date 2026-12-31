use palamedes_core::{Session, Simulation};
use serde_json::Value;

/// What the tools can do with a game, without knowing its types: they see its data as JSON.
pub trait DevSession {
    fn ticks(&self) -> u64;
    fn is_paused(&self) -> bool;
    fn pause(&mut self);
    fn resume(&mut self);
    fn state(&self) -> Value;
    fn tuning(&self) -> Value;
    /// Fails if the game does not accept the value, for example a negative number in a `u32`.
    fn set_tuning(&mut self, tuning: Value) -> Result<(), String>;
    /// The game until now, as JSON. `None` if it is not being recorded.
    fn recording(&self) -> Option<Result<String, String>>;
}

impl<S: Simulation> DevSession for Session<S> {
    fn ticks(&self) -> u64 {
        self.ticks()
    }

    fn is_paused(&self) -> bool {
        self.is_paused()
    }

    fn pause(&mut self) {
        self.pause();
    }

    fn resume(&mut self) {
        self.resume();
    }

    fn state(&self) -> Value {
        to_json(self.simulation())
    }

    fn tuning(&self) -> Value {
        to_json(self.tuning())
    }

    fn set_tuning(&mut self, tuning: Value) -> Result<(), String> {
        self.set_tuning(serde_json::from_value(tuning).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn recording(&self) -> Option<Result<String, String>> {
        self.recording().map(|recording| recording.to_json().map_err(|e| e.to_string()))
    }
}

/// The tools must not stop the game: data that JSON cannot represent is shown as its error.
fn to_json(data: &impl serde::Serialize) -> Value {
    serde_json::to_value(data).unwrap_or_else(|e| Value::String(format!("Cannot show it: {e}")))
}
