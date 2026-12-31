use std::time::Duration;

use egui_wgpu::{RendererOptions, ScreenDescriptor};
use palamedes_render::{Frame, Overlay, PendingCapture, Size, WindowRenderer};
use serde_json::{Value, json};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::link::{Link, News};
use crate::panel::{Order, Panel, Program, Scene};
use crate::protocol::{Mark, ToGame, ToProgram};
use crate::{DevSession, Request};

/// The key to the left of the 1, whatever is printed on it.
const TOGGLE: PhysicalKey = PhysicalKey::Code(KeyCode::Backquote);

/// The tools of a window. They start closed.
pub struct DevTools {
    open: bool,
    input: egui_winit::State,
    panel: Panel,
    /// Created the first time the tools are drawn.
    painter: Option<egui_wgpu::Renderer>,
    link: Link,
    /// Questions of the agent that are answered in the next frame, when what they asked for is done.
    asked: Vec<(u64, ToGame)>,
    captures: Vec<(PendingCapture, Purpose)>,
}

/// Who is waiting for an image.
enum Purpose {
    Agent { id: u64, tick: u64 },
    Mark(Box<Mark>),
}

/// What happened in a frame.
#[derive(Default)]
pub struct Update {
    /// `None` if the tools are closed.
    pub painting: Option<Painting>,
    pub request: Request,
}

/// The tools of one frame, ready to be drawn over it.
pub struct Painting {
    shapes: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
}

impl DevTools {
    /// `tuning_file` is where the game keeps its tuning, relative to the folder of the project.
    pub fn new(window: &Window, renderer: &WindowRenderer, tuning_file: Option<String>) -> Self {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::Theme::Dark);
        let id = ctx.viewport_id();
        let max_side = Some(renderer.max_texture_side() as usize);
        let input = egui_winit::State::new(ctx, id, window, None, None, max_side);
        Self {
            open: false,
            input,
            panel: Panel::default(),
            painter: None,
            link: Link::new(tuning_file),
            asked: Vec::new(),
            captures: Vec::new(),
        }
    }

    /// Returns true if the event was for the tools, and the game must not see it.
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        if let WindowEvent::KeyboardInput { event: key, .. } = event
            && key.physical_key == TOGGLE
        {
            if key.state == ElementState::Pressed && !key.repeat {
                self.open = !self.open;
            }
            return true;
        }
        // While closed, only what must be known when they open.
        let lasting = matches!(
            event,
            WindowEvent::Focused(_)
                | WindowEvent::ModifiersChanged(_)
                | WindowEvent::ScaleFactorChanged { .. }
        );
        if !self.open && !lasting {
            return false;
        }
        let _ = self.input.on_window_event(window, event);
        // The game always sees a key or a button being released: otherwise it would stay pressed.
        self.open
            && match event {
                WindowEvent::KeyboardInput { event, .. } => {
                    event.state == ElementState::Pressed
                        && self.input.egui_ctx().egui_wants_keyboard_input()
                }
                // With the tools open, a click selects an object.
                WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
                _ => false,
            }
    }

    /// Attends the agent, shows the tools for a frame, and applies what is done in them. `now` is
    /// any clock that only moves forward.
    pub fn update(
        &mut self,
        window: &Window,
        renderer: &mut WindowRenderer,
        frame: &Frame,
        now: Duration,
        session: &mut dyn DevSession,
    ) -> Update {
        self.finish_captures(renderer);
        let mut request = Request::default();
        let mut orders = Vec::new();
        let mut to_capture = Vec::new();
        let mut painting = None;
        {
            let scene = Scene {
                frame,
                viewport: renderer.size(),
                pick: &|point| renderer.pick(frame, point),
                find: &|tag| renderer.find(frame, tag),
            };
            for (id, ask) in std::mem::take(&mut self.asked) {
                let answer = match ask {
                    ToGame::State => session.state(),
                    ToGame::Capture => {
                        to_capture.push(Purpose::Agent { id, tick: session.ticks() });
                        continue;
                    }
                    _ => json!(self.panel.status(session, &scene)),
                };
                self.link.answer(id, Ok(answer));
            }
            self.attend(now, session, &mut request);

            if self.open {
                let program = match (self.link.is_ready(), self.link.has_tuning_file()) {
                    (false, _) => Program::Missing,
                    (true, false) => Program::WithoutFile,
                    (true, true) => Program::Connected,
                };
                let input = self.input.take_egui_input(window);
                let ctx = self.input.egui_ctx().clone();
                let output = ctx.run_ui(input, |ui| {
                    let (now, new) = self.panel.show(ui.ctx(), session, &scene, program);
                    // egui may repeat a frame: a click counts even if only one of the times sees it.
                    request.steps = request.steps.max(now.steps);
                    request.resumed |= now.resumed;
                    orders.extend(new);
                });
                self.input.handle_platform_output(window, output.platform_output);
                let pixels_per_point = output.pixels_per_point;
                let shapes = ctx.tessellate(output.shapes, pixels_per_point);
                let textures = output.textures_delta;
                painting = Some(Painting { shapes, textures, pixels_per_point });
            }
        }
        for order in orders {
            match order {
                Order::Save(changes) => self.link.change_files(ToProgram::Save { changes }),
                Order::Pin { change, on } => self.link.change_files(ToProgram::Pin { change, on }),
                Order::Mark(mark) => to_capture.push(Purpose::Mark(mark)),
            }
        }
        for purpose in to_capture {
            match renderer.start_capture(frame) {
                Ok(pending) => self.captures.push((pending, purpose)),
                Err(e) => self.deliver(purpose, Err(e.to_string())),
            }
        }
        Update { painting, request }
    }

    /// Reads what the program says.
    fn attend(&mut self, now: Duration, session: &mut dyn DevSession, request: &mut Request) {
        for news in self.link.poll(now) {
            match news {
                News::Files(files) => {
                    self.panel.files(files, session);
                    // The problem that there was, if any, is solved.
                    self.panel.message = None;
                }
                News::Marked(folder) => {
                    self.panel.message = Some(Ok(format!("Saved in `{folder}`")));
                }
                News::Failed(cause) => self.panel.message = Some(Err(cause)),
                News::Ask(id, ask) => match self.panel.obey(&ask, session, request) {
                    Ok(()) => self.asked.push((id, ask)),
                    Err(cause) => self.link.answer(id, Err(cause)),
                },
            }
        }
    }

    fn finish_captures(&mut self, renderer: &WindowRenderer) {
        for (pending, purpose) in std::mem::take(&mut self.captures) {
            match renderer.finish_capture(&pending) {
                Some(image) => {
                    let png = image.and_then(|image| image.to_png()).map_err(|e| e.to_string());
                    self.deliver(purpose, png);
                }
                None => self.captures.push((pending, purpose)),
            }
        }
    }

    fn deliver(&mut self, purpose: Purpose, png: Result<Vec<u8>, String>) {
        match (purpose, png) {
            (Purpose::Agent { id, tick }, Ok(png)) => {
                self.link.image(png);
                self.link.answer(id, Ok::<Value, _>(json!({ "tick": tick })));
            }
            (Purpose::Agent { id, .. }, Err(cause)) => self.link.answer(id, Err(cause)),
            // The note matters more than the image.
            (Purpose::Mark(mark), png) => {
                if let Ok(png) = png {
                    self.link.image(png);
                }
                self.link.mark(ToProgram::Mark(*mark));
            }
        }
    }

    pub fn paint(&mut self, mut painting: Painting, overlay: Overlay<'_>) {
        let Overlay { device, queue, encoder, target, format, size } = overlay;
        let painter = self.painter.get_or_insert_with(|| {
            egui_wgpu::Renderer::new(device, format, RendererOptions::default())
        });
        for (id, changes) in painting.textures.set.drain() {
            for change in changes {
                painter.update_texture(device, queue, id, &change);
            }
        }
        let Size { width, height } = size;
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: painting.pixels_per_point,
        };
        let commands = painter.update_buffers(device, queue, encoder, &painting.shapes, &screen);
        queue.submit(commands);
        let mut pass = Overlay::begin_pass(encoder, target);
        painter.render(&mut pass, &painting.shapes, &screen);
        drop(pass);
        for id in painting.textures.free.drain() {
            painter.free_texture(&id);
        }
    }
}
