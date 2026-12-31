use palamedes_core::{Session, Simulation};
use palamedes_render::Frame;

use crate::app::Host;
use crate::{Audio, FrameInfo, Keyboard, Mouse};

/// Joins a simulation with the player: turns keys and the mouse into actions, and the state into sprites.
pub trait Game: 'static {
    type Simulation: Simulation;

    /// What the player wants to do in this tick.
    fn controls(
        &mut self,
        keyboard: &Keyboard,
        mouse: &Mouse,
    ) -> <Self::Simulation as Simulation>::Input;

    /// What to show, with the tuning of this moment. `alpha` is where the frame is between the last two ticks, for
    /// [`Interpolated::at`](palamedes_core::Interpolated::at).
    fn draw(
        &mut self,
        simulation: &Self::Simulation,
        tuning: &<Self::Simulation as Simulation>::Tuning,
        alpha: f32,
        info: FrameInfo,
    ) -> Frame;

    /// Right after each tick, also when a frame runs several. Here the game turns what happened in it
    /// into sounds.
    fn ticked(
        &mut self,
        _simulation: &Self::Simulation,
        _tuning: &<Self::Simulation as Simulation>::Tuning,
        _audio: &mut Audio,
    ) {
    }

    /// The JSON file the tuning comes from, relative to the folder of the project. Development mode
    /// saves there the values adjusted while playing, and uses the ones it has when it connects.
    fn tuning_file(&self) -> Option<&str> {
        None
    }

    /// The window is closing. A good moment to save the recording. On web it may never be called.
    fn closed(&mut self, _session: &Session<Self::Simulation>) {}
}

pub(crate) struct GameHost<G: Game> {
    session: Session<G::Simulation>,
    game: G,
    audio: Audio,
}

impl<G: Game> GameHost<G> {
    pub fn new(session: Session<G::Simulation>, game: G) -> Self {
        let mut audio = Audio::default();
        // On web it waits for the player: browsers do not let a page make noise by itself.
        if cfg!(not(target_arch = "wasm32")) {
            audio.start();
        }
        Self { session, game, audio }
    }

    fn tick(&mut self, keyboard: &mut Keyboard, mouse: &mut Mouse) {
        self.session.tick(self.game.controls(keyboard, mouse));
        keyboard.end_tick();
        mouse.end_tick();
        self.game.ticked(self.session.simulation(), self.session.tuning(), &mut self.audio);
    }
}

impl<G: Game> Host for GameHost<G> {
    fn frame(&mut self, info: FrameInfo, keyboard: &mut Keyboard, mouse: &mut Mouse) -> Frame {
        self.audio.start_frame();
        for _ in 0..self.session.due(info.delta) {
            self.tick(keyboard, mouse);
        }
        let (simulation, tuning) = (self.session.simulation(), self.session.tuning());
        self.game.draw(simulation, tuning, self.session.alpha(), info)
    }

    fn touched(&mut self) {
        self.audio.start();
    }

    fn closed(&mut self) {
        self.game.closed(&self.session);
    }

    #[cfg(feature = "dev")]
    fn dev_session(&mut self) -> Option<&mut dyn palamedes_dev::DevSession> {
        Some(&mut self.session)
    }

    #[cfg(feature = "dev")]
    fn step_once(&mut self, keyboard: &mut Keyboard, mouse: &mut Mouse) {
        self.session.pause();
        self.tick(keyboard, mouse);
    }

    #[cfg(feature = "dev")]
    fn tuning_file(&self) -> Option<String> {
        self.game.tuning_file().map(str::to_owned)
    }
}

/// Something that only draws, without a simulation.
pub(crate) struct DrawHost<F>(pub F);

impl<F: FnMut(FrameInfo) -> Frame> Host for DrawHost<F> {
    fn frame(&mut self, info: FrameInfo, _: &mut Keyboard, _: &mut Mouse) -> Frame {
        (self.0)(info)
    }

    fn closed(&mut self) {}
}
