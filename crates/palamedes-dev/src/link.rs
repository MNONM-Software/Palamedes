//! The connection of the game with the `palamedes` program. Never waits: it is read once per frame.

use std::time::Duration;

use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use serde_json::{Value, json};

use crate::protocol::{ADDRESS, Files, Packet, ToGame, ToProgram, VERSION, Who};

const RETRY: Duration = Duration::from_secs(3);

/// What arrived since the last frame.
#[derive(Debug, PartialEq)]
pub(crate) enum News {
    /// The data files, after connecting or after changing them.
    Files(Files),
    /// The folder of a mark that was saved.
    Marked(String),
    Failed(String),
    /// The agent asks something. Answer with [`Link::answer`].
    Ask(u64, ToGame),
}

/// What the program was asked, to understand its answer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expected {
    Welcome,
    Files,
    Mark,
}

#[derive(Default)]
pub(crate) struct Link {
    tuning_file: Option<String>,
    socket: Option<(WsSender, WsReceiver)>,
    /// True once the program accepted this game.
    ready: bool,
    /// Why the program did not accept it. Trying again would not help.
    refused: bool,
    retry_at: Duration,
    next: u64,
    expected: Vec<(u64, Expected)>,
}

impl Link {
    pub fn new(tuning_file: Option<String>) -> Self {
        Self { tuning_file, ..Self::default() }
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn has_tuning_file(&self) -> bool {
        self.tuning_file.is_some()
    }

    /// `now` is any clock that only moves forward.
    pub fn poll(&mut self, now: Duration) -> Vec<News> {
        if self.socket.is_none() && !self.refused && now >= self.retry_at {
            self.retry_at = now + RETRY;
            self.socket = ewebsock::connect(format!("ws://{ADDRESS}/"), Options::default()).ok();
        }
        let mut news = Vec::new();
        while let Some(event) = self.socket.as_ref().and_then(|(_, receiver)| receiver.try_recv()) {
            match event {
                WsEvent::Opened => {
                    let who = Who::Game { tuning_file: self.tuning_file.clone() };
                    let hello = ToProgram::Hello { version: VERSION.into(), who };
                    self.send(hello, Expected::Welcome);
                }
                WsEvent::Message(WsMessage::Text(text)) => news.extend(self.read(&text)),
                WsEvent::Message(_) => {}
                WsEvent::Error(_) | WsEvent::Closed => {
                    if self.expected.iter().any(|(_, what)| *what != Expected::Welcome) {
                        news.push(News::Failed("`palamedes` closed before saving".into()));
                    }
                    self.disconnect();
                    self.retry_at = now + RETRY;
                }
            }
        }
        news
    }

    fn disconnect(&mut self) {
        self.socket = None;
        self.ready = false;
        self.expected.clear();
    }

    fn read(&mut self, text: &str) -> Option<News> {
        let (id, result) = match serde_json::from_str::<Packet<ToGame>>(text) {
            Ok(Packet::Ask { id, ask }) => return Some(News::Ask(id, ask)),
            Ok(Packet::Answer { id, result }) => (id, result),
            Err(e) => return Some(News::Failed(format!("Cannot understand `palamedes`: {e}"))),
        };
        let place = self.expected.iter().position(|(expected, _)| *expected == id)?;
        let (_, what) = self.expected.remove(place);
        let answer = match result {
            Ok(answer) => answer,
            Err(cause) => {
                if what == Expected::Welcome {
                    self.refused = true;
                    self.disconnect();
                }
                return Some(News::Failed(cause));
            }
        };
        self.ready = true;
        let news = match what {
            Expected::Welcome | Expected::Files => serde_json::from_value(answer).map(News::Files),
            Expected::Mark => serde_json::from_value(answer).map(News::Marked),
        };
        Some(news.unwrap_or_else(|e| News::Failed(format!("Cannot understand `palamedes`: {e}"))))
    }

    /// Asks for something that changes the files. The answer arrives in [`Link::poll`].
    pub fn change_files(&mut self, ask: ToProgram) {
        self.send(ask, Expected::Files);
    }

    /// The image, if any, must be sent before.
    pub fn mark(&mut self, ask: ToProgram) {
        self.send(ask, Expected::Mark);
    }

    pub fn answer(&mut self, id: u64, result: Result<Value, String>) {
        self.send_text(&Packet::Answer { id, result });
    }

    pub fn image(&mut self, png: Vec<u8>) {
        if let Some((sender, _)) = &mut self.socket {
            sender.send(WsMessage::Binary(png));
        }
    }

    fn send(&mut self, ask: ToProgram, what: Expected) {
        self.next += 1;
        self.expected.push((self.next, what));
        self.send_text(&Packet::Ask { id: self.next, ask });
    }

    fn send_text(&mut self, packet: &Packet<ToProgram>) {
        if let Some((sender, _)) = &mut self.socket {
            sender.send(WsMessage::Text(json!(packet).to_string()));
        }
    }
}
