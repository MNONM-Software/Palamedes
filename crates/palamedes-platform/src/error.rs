use std::{fmt, io, path::PathBuf};

use palamedes_render::RenderError;

/// Something that stopped the game from running. The message says how to fix it.
pub enum PlatformError {
    EventLoop(String),
    Window(String),
    Render(RenderError),
    Sound(String),
    Music(String),
    WriteCapture { path: PathBuf, cause: io::Error },
    Storage { name: String, cause: String },
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(cause) => write!(
                f,
                "Cannot connect to the desktop: {cause}. Without a screen, capture to a file \
                 instead of opening a window"
            ),
            Self::Window(cause) => write!(f, "Cannot open the window: {cause}"),
            Self::Render(cause) => cause.fmt(f),
            Self::Sound(cause) => {
                write!(f, "Cannot read the sound: {cause}. Export it as a WAV without compression")
            }
            Self::Music(cause) => write!(
                f,
                "Cannot read the music: {cause}. Export each layer as OGG Vorbis, all with the same length and sample rate"
            ),
            Self::WriteCapture { path, cause } => write!(
                f,
                "Cannot write the capture to `{}`: {cause}. Check that the folder exists",
                path.display()
            ),
            Self::Storage { name, cause } => {
                write!(f, "Cannot keep or read `{name}` between games: {cause}")
            }
        }
    }
}

/// Same text as `Display`: it is what Rust prints when `main` returns an error.
impl fmt::Debug for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for PlatformError {}

impl From<RenderError> for PlatformError {
    fn from(cause: RenderError) -> Self {
        Self::Render(cause)
    }
}
