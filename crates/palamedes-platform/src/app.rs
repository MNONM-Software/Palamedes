use std::sync::Arc;
use std::time::Duration;

use palamedes_core::Vec2;
use palamedes_render::{Frame, RenderError, Size, Textures, WindowRenderer};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::{FrameInfo, Key, Keyboard, Mouse, MouseButton, PlatformError, WindowConfig};

/// How long to wait before trying again when the window cannot be drawn to.
const RETRY: Duration = Duration::from_millis(100);

/// Browsers and touchpads give the wheel in pixels. This many are one step, in logical pixels.
const PIXELS_PER_STEP: f64 = 100.0;

/// What runs inside the window.
pub(crate) trait Host {
    fn frame(&mut self, info: FrameInfo, keyboard: &mut Keyboard, mouse: &mut Mouse) -> Frame;
    fn closed(&mut self);

    /// The player pressed a key or a button of the mouse.
    fn touched(&mut self) {}

    /// What the tools can control. `None` if there is no simulation, and then there are no tools.
    #[cfg(feature = "dev")]
    fn dev_session(&mut self) -> Option<&mut dyn palamedes_dev::DevSession> {
        None
    }

    #[cfg(feature = "dev")]
    fn step_once(&mut self, _: &mut Keyboard, _: &mut Mouse) {}

    #[cfg(feature = "dev")]
    fn tuning_file(&self) -> Option<String> {
        None
    }
}

/// Sent to the event loop when the GPU answers.
pub(crate) type GpuReady = Result<WindowRenderer, RenderError>;

enum State {
    /// The system has not let us open the window yet.
    Starting,
    /// The window is open. On web, several events can arrive in this state.
    WaitingForGpu {
        window: Arc<Window>,
    },
    Ready {
        window: Arc<Window>,
        renderer: Box<WindowRenderer>,
    },
}

/// Starts with the first frame.
struct Clock {
    start: Instant,
    last: Instant,
    draw_time: Duration,
}

pub(crate) struct App {
    config: WindowConfig,
    /// Held until the GPU is ready to receive them.
    textures: Textures,
    host: Box<dyn Host>,
    keyboard: Keyboard,
    mouse: Mouse,
    clock: Option<Clock>,
    proxy: EventLoopProxy<GpuReady>,
    state: State,
    /// Created with the first image.
    #[cfg(feature = "dev")]
    tools: Option<palamedes_dev::DevTools>,
    #[cfg(not(target_arch = "wasm32"))]
    error: Option<PlatformError>,
}

impl App {
    pub fn new(
        config: WindowConfig,
        textures: Textures,
        host: Box<dyn Host>,
        proxy: EventLoopProxy<GpuReady>,
    ) -> Self {
        Self {
            config,
            textures,
            host,
            keyboard: Keyboard::default(),
            mouse: Mouse::default(),
            clock: None,
            proxy,
            state: State::Starting,
            #[cfg(feature = "dev")]
            tools: None,
            #[cfg(not(target_arch = "wasm32"))]
            error: None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_result(self) -> Result<(), PlatformError> {
        self.error.map_or(Ok(()), Err)
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: PlatformError) {
        event_loop.exit();
        // On web nobody receives the error, because `run` already returned: show it in the console.
        #[cfg(target_arch = "wasm32")]
        panic!("{error}");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.error = Some(error);
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let State::Ready { window, renderer } = &mut self.state else { return };
        renderer.resize(size_of(window));
        let target = match renderer.begin() {
            Ok(Some(target)) => target,
            // Nobody can see it. Trying again without a pause would use a whole core.
            Ok(None) => return event_loop.set_control_flow(ControlFlow::wait_duration(RETRY)),
            Err(e) => return self.fail(event_loop, e.into()),
        };

        let now = Instant::now();
        let clock =
            self.clock.get_or_insert(Clock { start: now, last: now, draw_time: Duration::ZERO });
        let info = FrameInfo {
            elapsed: now - clock.start,
            delta: now - clock.last,
            draw_time: clock.draw_time,
            viewport: renderer.size(),
        };
        let frame = self.host.frame(info, &mut self.keyboard, &mut self.mouse);
        clock.last = now;

        #[cfg(feature = "dev")]
        let mut painting = None;
        #[cfg(feature = "dev")]
        if let (Some(tools), Some(session)) = (&mut self.tools, self.host.dev_session()) {
            let update = tools.update(window, renderer, &frame, info.elapsed, session);
            if update.request.resumed {
                self.keyboard.end_tick();
                self.mouse.end_tick();
            }
            for _ in 0..update.request.steps {
                self.host.step_once(&mut self.keyboard, &mut self.mouse);
            }
            painting = update.painting.map(|painting| (tools, painting));
        }

        let before = Instant::now();
        #[cfg(feature = "dev")]
        let drawn = match painting {
            Some((tools, painting)) => {
                renderer.draw_with(&target, &frame, |overlay| tools.paint(painting, overlay))
            }
            None => renderer.draw(&target, &frame),
        };
        #[cfg(not(feature = "dev"))]
        let drawn = renderer.draw(&target, &frame);
        if let Err(e) = drawn {
            return self.fail(event_loop, e.into());
        }
        clock.draw_time = before.elapsed();
        window.pre_present_notify();
        renderer.present(target);
        window.request_redraw();
    }

    fn window_attributes(&self) -> WindowAttributes {
        let attributes = Window::default_attributes().with_title(&self.config.title);
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            // No size: the page's CSS decides it.
            attributes.with_append(true)
        }
        #[cfg(not(target_arch = "wasm32"))]
        attributes
            .with_inner_size(winit::dpi::LogicalSize::new(self.config.width, self.config.height))
    }
}

impl ApplicationHandler<GpuReady> for App {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, State::Ready { window, .. }) =
            (cause, &self.state)
        {
            event_loop.set_control_flow(ControlFlow::Wait);
            window.request_redraw();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !matches!(self.state, State::Starting) {
            return;
        }
        let window = match event_loop.create_window(self.window_attributes()) {
            Ok(window) => Arc::new(window),
            Err(e) => return self.fail(event_loop, PlatformError::Window(e.to_string())),
        };
        // In a page, the canvas does not get the keyboard until it is clicked or focused.
        #[cfg(target_arch = "wasm32")]
        window.focus_window();
        self.state = State::WaitingForGpu { window: window.clone() };

        let proxy = self.proxy.clone();
        let textures = std::mem::take(&mut self.textures);
        let request = async move {
            let size = size_of(&window);
            // Sending only fails if the window was closed in the meantime.
            let _ = proxy.send_event(WindowRenderer::new(window, size, &textures).await);
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(request);
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(request);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.host.closed();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, gpu: GpuReady) {
        let mut renderer = match gpu {
            Ok(renderer) => renderer,
            Err(e) => return self.fail(event_loop, e.into()),
        };
        let State::WaitingForGpu { window } = &self.state else { return };
        let window = window.clone();
        // The window may have changed size while we waited.
        renderer.resize(size_of(&window));
        window.request_redraw();
        #[cfg(feature = "dev")]
        if self.host.dev_session().is_some() {
            self.tools =
                Some(palamedes_dev::DevTools::new(&window, &renderer, self.host.tuning_file()));
        }
        self.state = State::Ready { window, renderer: Box::new(renderer) };
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            return event_loop.exit();
        }
        let is_press = match &event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            _ => false,
        };
        if is_press {
            self.host.touched();
        }
        #[cfg(feature = "dev")]
        if let (Some(tools), State::Ready { window, .. }) = (&mut self.tools, &self.state)
            && tools.on_event(window, &event)
        {
            return;
        }
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(key) = Key::from_winit(event.physical_key) {
                    match event.state {
                        ElementState::Pressed => self.keyboard.press(key),
                        ElementState::Released => self.keyboard.release(key),
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse.move_to(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(button) = MouseButton::from_winit(button) {
                    match state {
                        ElementState::Pressed => self.mouse.press(button),
                        ElementState::Released => self.mouse.release(button),
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    MouseScrollDelta::PixelDelta(pixels) => {
                        let State::Ready { window, .. } = &self.state else { return };
                        (pixels.to_logical::<f64>(window.scale_factor()).y / PIXELS_PER_STEP) as f32
                    }
                };
                self.mouse.scroll(steps);
            }
            WindowEvent::Focused(false) => {
                self.keyboard.release_all();
                self.mouse.release_all();
            }
            // PC can send many sizes per frame. The next frame uses the last one: drawing each one
            // leaves the window behind the mouse.
            WindowEvent::Resized(_) if cfg!(not(target_arch = "wasm32")) => {
                if let State::Ready { window, .. } = &self.state {
                    window.request_redraw();
                }
            }
            // Browsers send one size per frame, and erase the canvas when it changes. It has to be
            // drawn now, before it is shown: otherwise it flickers.
            WindowEvent::Resized(_) | WindowEvent::RedrawRequested => self.draw(event_loop),
            _ => {}
        }
    }
}

fn size_of(window: &Window) -> Size {
    let size = window.inner_size();
    Size { width: size.width, height: size.height }
}
