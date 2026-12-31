//! Development mode: tools drawn over the running game, on PC and web.
//!
//! `palamedes-platform` includes it only with its `dev` feature. A published game does not have it.

pub mod protocol;

#[cfg(feature = "tools")]
mod jumps;
#[cfg(feature = "tools")]
mod link;
#[cfg(feature = "tools")]
mod panel;
#[cfg(feature = "tools")]
mod session;
#[cfg(feature = "tools")]
mod tools;

#[cfg(feature = "tools")]
pub use panel::Request;
#[cfg(feature = "tools")]
pub use session::DevSession;
#[cfg(feature = "tools")]
pub use tools::{DevTools, Painting, Update};
