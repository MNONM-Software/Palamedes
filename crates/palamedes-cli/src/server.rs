//! The local server. Games and agents connect to it, and it is the one that touches the files.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use palamedes_dev::protocol::{Packet, ToGame, ToProgram, VERSION, Who};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

use crate::project::{Project, touches_pin};

/// A game answers in its next frame, unless nobody is looking at it.
const PATIENCE: Duration = Duration::from_secs(5);

type Answer = Result<Value, String>;

/// Shared by all the connections.
struct Hub {
    project: Project,
    /// The last one to arrive is the one the agent sees.
    games: Mutex<Vec<Game>>,
    /// Who is waiting for each answer of a game.
    waiting: Mutex<HashMap<u64, oneshot::Sender<Answer>>>,
    next: AtomicU64,
    connections: AtomicUsize,
}

#[derive(Clone)]
struct Game {
    connection: u64,
    outbox: mpsc::UnboundedSender<Message>,
    tuning_file: Option<String>,
}

/// Serves until the program is stopped or, with `idle_limit`, until nobody is connected for that
/// long.
pub async fn serve(
    listener: TcpListener,
    project: Project,
    idle_limit: Option<Duration>,
) -> std::io::Result<()> {
    let hub = Arc::new(Hub {
        project,
        games: Mutex::default(),
        waiting: Mutex::default(),
        next: AtomicU64::new(1),
        connections: AtomicUsize::new(0),
    });
    let app = Router::new().route("/", any(accept)).with_state(hub.clone());
    tokio::select! {
        result = axum::serve(listener, app) => result,
        () = nobody_left(&hub, idle_limit) => Ok(()),
    }
}

async fn nobody_left(hub: &Hub, limit: Option<Duration>) {
    let Some(limit) = limit else { return std::future::pending().await };
    let step = limit / 10;
    let mut idle = Duration::ZERO;
    while idle < limit {
        tokio::time::sleep(step).await;
        idle =
            if hub.connections.load(Ordering::Relaxed) == 0 { idle + step } else { Duration::ZERO };
    }
}

async fn accept(headers: HeaderMap, State(hub): State<Arc<Hub>>, ws: WebSocketUpgrade) -> Response {
    if !is_local(&headers) {
        return (StatusCode::FORBIDDEN, "Only for games running on this machine").into_response();
    }
    ws.on_upgrade(async move |socket| {
        hub.connections.fetch_add(1, Ordering::Relaxed);
        hub.talk(socket).await;
        hub.connections.fetch_sub(1, Ordering::Relaxed);
    })
}

/// Any page open in the browser can try to connect to this machine, and the browser says which one
/// it is. Programs send no origin.
fn is_local(headers: &HeaderMap) -> bool {
    let local = |address: &str| {
        let host = address.rsplit_once(':').map_or(address, |(host, _)| host);
        matches!(host, "127.0.0.1" | "localhost" | "[::1]")
    };
    let is = |name, prefix: &str| {
        headers.get(name).map(|value| {
            value.to_str().is_ok_and(|value| value.strip_prefix(prefix).is_some_and(local))
        })
    };
    is(header::HOST, "") == Some(true) && is(header::ORIGIN, "http://").unwrap_or(true)
}

impl Hub {
    async fn talk(&self, mut socket: WebSocket) {
        let connection = self.next.fetch_add(1, Ordering::Relaxed);
        let (outbox, mut to_send) = mpsc::unbounded_channel();
        let mut who = None;
        let mut image = None;
        loop {
            let message = tokio::select! {
                message = socket.recv() => message,
                Some(message) = to_send.recv() => {
                    if socket.send(message).await.is_err() {
                        break;
                    }
                    continue;
                }
            };
            let text = match message {
                Some(Ok(Message::Text(text))) => text,
                Some(Ok(Message::Binary(bytes))) => {
                    image = Some(bytes);
                    continue;
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
            };
            // Something that does not speak this protocol.
            let Ok(packet) = serde_json::from_str::<Packet<ToProgram>>(&text) else { break };
            match packet {
                Packet::Ask { id, ask } => {
                    let result = match (ask, &who) {
                        (ToProgram::Hello { version, who: new }, None) => {
                            let result = self.welcome(&version, &new);
                            if result.is_ok() {
                                if let Who::Game { tuning_file } = &new {
                                    let (outbox, tuning_file) =
                                        (outbox.clone(), tuning_file.clone());
                                    lock(&self.games).push(Game {
                                        connection,
                                        outbox,
                                        tuning_file,
                                    });
                                }
                                who = Some(new);
                            }
                            result
                        }
                        (ask, Some(who)) => self.answer(ask, who, image.take()).await,
                        (_, None) => Err("The first message must be `Hello`".into()),
                    };
                    let answer = Packet::<ToGame>::Answer { id, result };
                    if socket.send(to_message(&answer)).await.is_err() {
                        break;
                    }
                }
                Packet::Answer { id, result } => {
                    if let Some(waiting) = lock(&self.waiting).remove(&id) {
                        // It only fails if the agent got tired of waiting.
                        let _ = waiting.send(self.with_image(result, image.take()));
                    }
                }
            }
        }
        lock(&self.games).retain(|game| game.connection != connection);
    }

    fn welcome(&self, version: &str, who: &Who) -> Answer {
        if version != VERSION {
            return Err(format!(
                "The program `palamedes` is version {VERSION} and the other side is {version}. \
                 Install the version that the game uses"
            ));
        }
        match who {
            Who::Game { tuning_file } => {
                self.project.files(tuning_file.as_deref()).map(|files| json!(files))
            }
            Who::Agent { root } if *root == self.project.root().to_string_lossy() => {
                Ok(Value::Null)
            }
            Who::Agent { .. } => Err(format!(
                "`palamedes` is already running for another project, `{}`. Close it first",
                self.project.root().display()
            )),
        }
    }

    async fn answer(&self, ask: ToProgram, who: &Who, image: Option<Bytes>) -> Answer {
        let tuning_file = || match who {
            Who::Game { tuning_file: Some(file) } => Ok(file.as_str()),
            _ => Err("The game does not say where its tuning is. Implement `Game::tuning_file`"
                .to_owned()),
        };
        match ask {
            ToProgram::Hello { .. } => Err("`Hello` goes only once".into()),
            ToProgram::Save { changes } => {
                let file = tuning_file()?;
                self.project.save(file, &changes)?;
                Ok(json!(self.project.files(Some(file))?))
            }
            ToProgram::Pin { change, on } => {
                let file = tuning_file()?;
                self.project.pin(file, &change, on)?;
                Ok(json!(self.project.files(Some(file))?))
            }
            ToProgram::Mark(mark) => Ok(json!(self.project.add_mark(&mark, image.as_deref())?)),
            ToProgram::Marks => self.project.marks(),
            ToProgram::Game(ask) => self.ask_game(ask).await,
        }
    }

    async fn ask_game(&self, ask: ToGame) -> Answer {
        let game = lock(&self.games).last().cloned();
        let game = game.ok_or(
            "No game is running. Ask the person to open it in development mode, with the feature \
             `dev`",
        )?;
        if let ToGame::SetTuning(change) = &ask {
            let pins = self.project.files(game.tuning_file.as_deref())?.pins;
            if let Some(pin) = touches_pin(&pins, &change.path) {
                return Err(format!(
                    "The person pinned `{pin}`. Ask for permission: only they can unpin it, from \
                     the game"
                ));
            }
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting).insert(id, sender);
        let sent = game.outbox.send(to_message(&Packet::Ask { id, ask }));
        let answer = match sent {
            Ok(()) => tokio::time::timeout(PATIENCE, answer).await.ok().and_then(Result::ok),
            Err(_) => None,
        };
        lock(&self.waiting).remove(&id);
        answer.unwrap_or_else(|| {
            Err("The game did not answer. It does not run while its window or tab is hidden: ask \
                 the person to bring it to the front"
                .into())
        })
    }

    /// Leaves an image where the agent can open it, and says where in the answer.
    fn with_image(&self, result: Answer, image: Option<Bytes>) -> Answer {
        let (Some(image), Ok(mut answer)) = (image, result.clone()) else { return result };
        let path = self.project.save_capture(&image)?;
        if let Value::Object(fields) = &mut answer {
            fields.insert("file".into(), json!(path));
        }
        Ok(answer)
    }
}

fn to_message(packet: &Packet<ToGame>) -> Message {
    Message::text(json!(packet).to_string())
}

/// If another connection failed while it had the lock, its data is still valid: every change is a
/// single operation.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn allowed(host: &'static str, origin: Option<&'static str>) -> bool {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static(host));
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, HeaderValue::from_static(origin));
        }
        is_local(&headers)
    }

    #[test]
    fn only_local_pages_and_programs_can_connect() {
        assert!(allowed("127.0.0.1:4977", None));
        assert!(allowed("127.0.0.1:4977", Some("http://127.0.0.1:8080")));
        assert!(allowed("127.0.0.1:4977", Some("http://localhost:8080")));
        for origin in
            ["https://evil.com", "http://localhost.evil.com:80", "null", "http://evil.com"]
        {
            assert!(!allowed("127.0.0.1:4977", Some(origin)), "{origin}");
        }
        // A page can make its own name point to this machine.
        assert!(!allowed("evil.com:4977", None));
        assert!(!is_local(&HeaderMap::new()));
    }
}
