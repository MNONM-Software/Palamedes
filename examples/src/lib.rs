//! Shared by the examples.

pub mod walker;

use std::time::Duration;

use palamedes_platform::FrameInfo;
use palamedes_render::{Color, Font, Image, RenderError, Size, Sprite, TextureId, Textures, Vec2};

/// Dark, to read the text over anything.
const BACKGROUND: Size = Size { width: 128, height: 80 };
const REFRESH: Duration = Duration::from_millis(500);

/// Shows frames per second and processor time per frame, averaged over half a second.
pub struct FrameCounter {
    font: Font,
    background: TextureId,
    frames: u32,
    time: Duration,
    draw_time: Duration,
    lines: [String; 2],
}

impl FrameCounter {
    pub fn new(textures: &mut Textures) -> Result<Self, RenderError> {
        let pixels = [20, 20, 30, 255].repeat((BACKGROUND.width * BACKGROUND.height) as usize);
        Ok(Self {
            background: textures.add(Image { size: BACKGROUND, pixels }),
            font: Font::included(textures, 2, Color::rgb(255, 255, 255))?,
            frames: 0,
            time: Duration::ZERO,
            draw_time: Duration::ZERO,
            lines: ["0 FPS".into(), "0.00 ms".into()],
        })
    }

    pub fn update(&mut self, info: FrameInfo) {
        self.frames += 1;
        self.time += info.delta;
        self.draw_time += info.draw_time;
        if self.time >= REFRESH {
            let frames = f64::from(self.frames);
            let fps = frames / self.time.as_secs_f64();
            let draw_ms = self.draw_time.as_secs_f64() * 1000.0 / frames;
            self.lines = [format!("{fps:.0} FPS"), format!("{draw_ms:.2} ms")];
            (self.frames, self.time, self.draw_time) = (0, Duration::ZERO, Duration::ZERO);
        }
    }

    /// The text as sprites, with its top left corner at `top_left`.
    pub fn sprites(&self, top_left: Vec2) -> impl Iterator<Item = Sprite> {
        let half = Vec2::new(BACKGROUND.width as f32, -(BACKGROUND.height as f32)) / 2.0;
        let background = Sprite::new(self.background, top_left + half);
        let text = self.lines.iter().enumerate().flat_map(move |(row, line)| {
            let down = row as f32 * self.font.line_height();
            self.font.line(line, top_left + Vec2::new(6.0, -down))
        });
        std::iter::once(background).chain(text)
    }
}

/// Compiles the examples of the guide for the agent.
#[cfg(doctest)]
#[doc = include_str!("../../agent/PALAMEDES.md")]
struct Guide;
