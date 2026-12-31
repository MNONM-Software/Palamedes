//! What an agent can do. It speaks MCP through the standard input and output, and passes everything
//! to the server.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use palamedes_dev::protocol::{Change, ToGame, ToProgram};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::Value;

use crate::client::Client;

#[derive(Clone)]
struct Agent {
    client: Arc<Mutex<Client>>,
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many ticks to run, from 1 to 600. A second has 60.
    ticks: u32,
}

#[derive(Deserialize, JsonSchema)]
struct TuningParams {
    /// Where the value is in the tuning, as a JSON pointer: `/speed`, `/enemies/0/life`.
    path: String,
    /// The new value.
    value: Value,
}

type Answer = Result<String, String>;

#[tool_router]
impl Agent {
    #[tool(
        name = "status",
        description = "What the person is seeing in the running game: the tick, whether it is \
                       paused, the object they SELECTED (what they mean by \"this one\"), the \
                       tuning, and which values they changed without saving."
    )]
    async fn status(&self) -> Answer {
        self.game(ToGame::Status).await
    }

    #[tool(name = "state", description = "The whole state of the running simulation, as JSON.")]
    async fn state(&self) -> Answer {
        self.game(ToGame::State).await
    }

    #[tool(name = "pause", description = "Pauses the running game.")]
    async fn pause(&self) -> Answer {
        self.game(ToGame::Pause).await
    }

    #[tool(name = "resume", description = "Lets a paused game continue.")]
    async fn resume(&self) -> Answer {
        self.game(ToGame::Resume).await
    }

    #[tool(
        name = "step",
        description = "Pauses the game and runs an exact number of ticks. Returns the new status."
    )]
    async fn step(&self, Parameters(StepParams { ticks }): Parameters<StepParams>) -> Answer {
        self.game(ToGame::Step { ticks }).await
    }

    #[tool(
        name = "set_tuning",
        description = "Changes a tuning value in the running game, without writing it to the file: \
                       to keep it, edit the JSON or let the person press Save. Values that the \
                       person pinned are rejected."
    )]
    async fn set_tuning(
        &self,
        Parameters(TuningParams { path, value }): Parameters<TuningParams>,
    ) -> Answer {
        self.game(ToGame::SetTuning(Change { path, value })).await
    }

    #[tool(
        name = "capture",
        description = "Takes an image of the running game, without the tools. Returns the path of \
                       a PNG: open it to see it."
    )]
    async fn capture(&self) -> Answer {
        self.game(ToGame::Capture).await
    }

    #[tool(
        name = "marks",
        description = "The marks the person left while playing: a note, the selected object and the \
                       tuning. Each folder also has the state, an image and a recording that repeats \
                       the game up to that tick. Works without a running game. Delete the folder \
                       when it is solved."
    )]
    async fn marks(&self) -> Answer {
        self.ask(ToProgram::Marks).await
    }

    async fn game(&self, ask: ToGame) -> Answer {
        self.ask(ToProgram::Game(ask)).await
    }

    async fn ask(&self, ask: ToProgram) -> Answer {
        let client = self.client.clone();
        let answer = tokio::task::spawn_blocking(move || {
            client.lock().unwrap_or_else(PoisonError::into_inner).ask(ask)
        });
        let value = answer.await.map_err(|e| e.to_string())??;
        Ok(format!("{value:#}"))
    }
}

#[tool_handler(
    name = "palamedes",
    instructions = "The game that the person is playing with the Palamedes engine. When they say \
                    \"this\" or \"that one\", call `status` to see what they selected."
)]
impl ServerHandler for Agent {}

pub async fn run(root: &Path) -> Result<(), String> {
    let client = Arc::new(Mutex::new(Client::new(root)));
    // From now on, so that the person can save from the game without opening anything. If it fails,
    // the first tool that is used says why.
    let early = client.clone();
    tokio::task::spawn_blocking(move || {
        let _ = early.lock().unwrap_or_else(PoisonError::into_inner).connect();
    });
    let service =
        Agent { client }.serve(rmcp::transport::stdio()).await.map_err(|e| e.to_string())?;
    service.waiting().await.map(drop).map_err(|e| e.to_string())
}
