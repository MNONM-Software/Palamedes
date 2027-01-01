//! Opens the window and runs the event loop. The system drives the loop, not the engine:
//! browsers do not allow a loop that never returns.

mod app;
mod audio;
mod error;
mod game;
mod keyboard;
mod mouse;
mod music;
#[cfg(any(test, target_arch = "wasm32"))]
mod packing;
mod storage;

use std::time::Duration;

use palamedes_core::Session;
use palamedes_render::{Frame, Size, Textures};
use winit::event_loop::EventLoop;

pub use audio::{Audio, Sound};
pub use error::PlatformError;
pub use game::Game;
pub use keyboard::{Key, Keyboard};
pub use mouse::{Mouse, MouseButton};
pub use music::Music;
pub use storage::Storage;

use app::{App, GpuReady, Host};
use game::{DrawHost, GameHost};

/// The game window. On web the canvas fills the page and the size is ignored.
#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

/// What is known when a frame is about to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct FrameInfo {
    /// Time since the first frame.
    pub elapsed: Duration,
    /// Time since the previous frame.
    pub delta: Duration,
    /// How long the processor worked to draw the previous frame. Does not include waiting for the
    /// screen, nor the work of the GPU.
    pub draw_time: Duration,
    /// Window size in physical pixels.
    pub viewport: Size,
}

/// Opens a window and plays `game`, until the window is closed.
///
/// On PC it returns when the window closes. On web it returns immediately and the game keeps
/// running in the browser; later errors go to the browser console.
pub fn run_game<G: Game>(
    config: WindowConfig,
    textures: Textures,
    session: Session<G::Simulation>,
    game: G,
) -> Result<(), PlatformError> {
    // Every game is recorded in development mode, because any moment can end up in a mark.
    #[cfg(feature = "dev")]
    let session = {
        let mut session = session;
        session.record();
        session
    };
    open(config, textures, Box::new(GameHost::new(session, game)))
}

/// Like [`run_game`], for something that only draws: calls `draw` for each frame.
pub fn run(
    config: WindowConfig,
    textures: Textures,
    draw: impl FnMut(FrameInfo) -> Frame + 'static,
) -> Result<(), PlatformError> {
    open(config, textures, Box::new(DrawHost(draw)))
}

fn open(
    config: WindowConfig,
    textures: Textures,
    host: Box<dyn Host>,
) -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    let event_loop = EventLoop::<GpuReady>::with_user_event()
        .build()
        .map_err(|e| PlatformError::EventLoop(e.to_string()))?;
    let app = App::new(config, textures, host, event_loop.create_proxy());

    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = app;
        event_loop.run_app(&mut app).map_err(|e| PlatformError::EventLoop(e.to_string()))?;
        app.into_result()
    }
}

/// Draws `frame` without opening a window and saves it as a PNG at `path`.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_capture(
    config: &WindowConfig,
    textures: &Textures,
    frame: &Frame,
    path: &std::path::Path,
) -> Result<(), PlatformError> {
    let size = Size { width: config.width, height: config.height };
    let image = pollster::block_on(palamedes_render::capture(textures, frame, size))?;
    std::fs::write(path, image.to_png()?)
        .map_err(|e| PlatformError::WriteCapture { path: path.to_owned(), cause: e })
}
