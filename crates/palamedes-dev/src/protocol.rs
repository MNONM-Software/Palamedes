//! What a running game and the `palamedes` program say to each other, as JSON over a WebSocket.
//!
//! Both sides can ask, and every question gets one answer with the same number. An image travels
//! as a binary message, right before the text message it belongs to.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Only reachable from the same machine.
pub const ADDRESS: &str = "127.0.0.1:4977";

/// Both sides must have the same version of the engine.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `A` is what this side can ask.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Packet<A> {
    Ask { id: u64, ask: A },
    Answer { id: u64, result: Result<Value, String> },
}

/// What the program can be asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToProgram {
    /// Always the first message. Answers with [`Files`] to a game, and with nothing to an agent.
    Hello { version: String, who: Who },
    /// Writes these values in the tuning file. Answers with [`Files`].
    Save { changes: Vec<Change> },
    /// Fixes a value, and also saves it, or lets it go. Answers with [`Files`].
    Pin { change: Change, on: bool },
    /// Creates a mark. Its image comes before it. Answers with the folder.
    Mark(Mark),
    /// From an agent: passes the question to the running game.
    Game(ToGame),
    /// From an agent: the marks of the project.
    Marks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Who {
    Game {
        /// Relative to the folder of the project.
        tuning_file: Option<String>,
    },
    Agent {
        /// The folder of the project the agent works in.
        root: String,
    },
}

/// What the running game can be asked. All answer with [`Status`] unless they say otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToGame {
    Status,
    /// Answers with the whole state of the simulation.
    State,
    Pause,
    Resume,
    Step {
        ticks: u32,
    },
    SetTuning(Change),
    /// Sends an image, and then answers.
    Capture,
}

/// A value inside a JSON, and where it is, such as `/enemies/0/speed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub value: Value,
}

/// The data files of a game, as they are on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Files {
    pub tuning: Option<Value>,
    pub pins: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub tick: u64,
    pub paused: bool,
    pub selection: Option<Selection>,
    pub tuning: Value,
    /// What was changed while playing and is not in the file.
    pub unsaved: Vec<Change>,
}

/// The object that the person selected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    pub name: String,
    pub id: u32,
    /// Its center, in world units. `None` if it is not being drawn.
    pub position: Option<[f32; 2]>,
}

/// A note about a moment of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub note: String,
    pub status: Status,
    pub state: Value,
    /// The whole game until now, in the format of `Recording::to_json`.
    pub recording: Option<String>,
}
