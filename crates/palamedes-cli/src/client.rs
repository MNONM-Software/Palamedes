//! The connection of an agent with the server, which it starts if it is not running.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use palamedes_dev::protocol::{ADDRESS, Packet, ToGame, ToProgram, VERSION, Who};
use serde_json::{Value, json};

/// More than what the server waits for a game.
const PATIENCE: Duration = Duration::from_secs(8);
const START: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(5);

enum Failure {
    /// There is no server.
    NoServer,
    /// The server is there, and refused.
    Refused(String),
}

pub struct Client {
    root: PathBuf,
    connection: Option<Connection>,
}

struct Connection {
    sender: WsSender,
    receiver: WsReceiver,
    next: u64,
}

impl Client {
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_owned(), connection: None }
    }

    /// Blocks until the answer arrives.
    pub fn ask(&mut self, ask: ToProgram) -> Result<Value, String> {
        // The server may have been closed since the last time.
        if self.connection.as_ref().is_some_and(Connection::is_closed) {
            self.connection = None;
        }
        self.connect()?;
        let connection = self.connection.as_mut().ok_or("Not connected")?;
        connection.ask(ask).map_err(|failure| {
            self.connection = None;
            match failure {
                Failure::NoServer => "`palamedes` closed. Try again".into(),
                Failure::Refused(cause) => cause,
            }
        })?
    }

    /// Connects, and starts a server in the background if there is none.
    pub fn connect(&mut self) -> Result<(), String> {
        if self.connection.is_some() {
            return Ok(());
        }
        let start = Instant::now();
        let mut started = false;
        loop {
            match Connection::open(&self.root) {
                Ok(connection) => {
                    self.connection = Some(connection);
                    return Ok(());
                }
                Err(Failure::Refused(cause)) => return Err(cause),
                Err(Failure::NoServer) if !started => {
                    start_server(&self.root)?;
                    started = true;
                }
                Err(Failure::NoServer) if start.elapsed() > START => {
                    return Err(format!(
                        "Cannot start the server at {ADDRESS}. Run `palamedes dev` in a terminal to \
                         see why"
                    ));
                }
                Err(Failure::NoServer) => sleep(Duration::from_millis(50)),
            }
        }
    }
}

/// Whether a server is running for this project. The error says why it cannot be used.
pub fn is_running(root: &Path) -> Result<bool, String> {
    match Connection::open(root) {
        Ok(_) => Ok(true),
        Err(Failure::NoServer) => Ok(false),
        Err(Failure::Refused(cause)) => Err(cause),
    }
}

impl Connection {
    fn open(root: &Path) -> Result<Self, Failure> {
        let (sender, receiver) = ewebsock::connect(format!("ws://{ADDRESS}/"), Options::default())
            .map_err(Failure::Refused)?;
        let mut connection = Self { sender, receiver, next: 0 };
        match connection.wait(PATIENCE)? {
            WsEvent::Opened => {}
            _ => return Err(Failure::NoServer),
        }
        let who = Who::Agent { root: root.to_string_lossy().into_owned() };
        connection
            .ask(ToProgram::Hello { version: VERSION.into(), who })?
            .map_err(Failure::Refused)?;
        Ok(connection)
    }

    fn is_closed(&self) -> bool {
        matches!(self.receiver.try_recv(), Some(WsEvent::Closed | WsEvent::Error(_)))
    }

    /// The outer error is of the connection, and the inner one is the answer.
    fn ask(&mut self, ask: ToProgram) -> Result<Result<Value, String>, Failure> {
        self.next += 1;
        let packet = Packet::Ask { id: self.next, ask };
        self.sender.send(WsMessage::Text(json!(packet).to_string()));
        loop {
            match self.wait(PATIENCE)? {
                WsEvent::Message(WsMessage::Text(text)) => {
                    match serde_json::from_str::<Packet<ToGame>>(&text) {
                        Ok(Packet::Answer { id, result }) if id == self.next => return Ok(result),
                        // The answer to a question that was abandoned.
                        Ok(_) => {}
                        Err(e) => {
                            return Err(Failure::Refused(format!(
                                "What listens at {ADDRESS} is not `palamedes`, or it is another \
                                 version: {e}"
                            )));
                        }
                    }
                }
                WsEvent::Closed | WsEvent::Error(_) => return Err(Failure::NoServer),
                WsEvent::Opened | WsEvent::Message(_) => {}
            }
        }
    }

    fn wait(&self, limit: Duration) -> Result<WsEvent, Failure> {
        let start = Instant::now();
        loop {
            if let Some(event) = self.receiver.try_recv() {
                return Ok(event);
            }
            if start.elapsed() > limit {
                return Err(Failure::Refused(format!("What listens at {ADDRESS} does not answer")));
            }
            sleep(PAUSE);
        }
    }
}

/// It keeps running when the agent closes, because the game may still need it.
fn start_server(root: &Path) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| format!("Cannot find `palamedes`: {e}"))?;
    let mut command = Command::new(program);
    command
        .args(["dev", "--background"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Otherwise, Ctrl+C in the terminal of the agent would also stop it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
        );
    }
    command.spawn().map(drop).map_err(|e| format!("Cannot start `palamedes dev`: {e}"))
}
