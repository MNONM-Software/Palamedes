//! Turns texts into sprites, with one image for each letter.

use std::collections::HashMap;

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont, VariableFont, point};
use glam::Vec2;

use crate::{Color, Image, RenderError, Size, Sprite, TextureId, Textures};

/// The font that comes with the engine: Jersey 10, with the license SIL Open Font 1.1.
const JERSEY: &[u8] = include_bytes!("../assets/Jersey10-Regular.ttf");
/// Each dot takes 75 of the 1400 units of the font.
const JERSEY_SIZE: f32 = 1400.0 / 75.0;
/// In pixels. A larger one does not leave space for anything else.
const MAX_SIZE: f32 = 512.0;

/// The letters of one font, with one size and one color. It has the symbols of the languages of western
/// Europe. The ones that are missing are drawn as an empty box.
#[derive(Clone, Debug)]
pub struct Font {
    letters: HashMap<char, Letter>,
    missing: Letter,
    line_height: f32,
    /// From the top of a line to the middle of its capital letters.
    middle: f32,
}

#[derive(Clone, Copy, Debug)]
struct Letter {
    /// `None` for the space.
    texture: Option<TextureId>,
    /// From the top left corner of its place to the center of its image.
    center: Vec2,
    /// To the next letter.
    step: f32,
}

impl Font {
    /// Any font, from the bytes of its TTF or OTF file, with soft edges. `size` is in units of the
    /// world, like the size of a text in a web page.
    pub fn smooth(
        textures: &mut Textures,
        file: &[u8],
        size: f32,
        color: Color,
    ) -> Result<Self, RenderError> {
        Self::load(textures, &open(file)?, size, color, |coverage| coverage)
    }

    /// Like [`smooth`](Self::smooth), for a file that has every thickness inside: 400 is a normal text and
    /// 700 a bold one. They are called variable fonts.
    pub fn weighted(
        textures: &mut Textures,
        file: &[u8],
        weight: f32,
        size: f32,
        color: Color,
    ) -> Result<Self, RenderError> {
        let mut font = open(file)?;
        if !font.set_variation(b"wght", weight) {
            let reason = "it has only one thickness: use `Font::smooth`, or a variable font";
            return Err(RenderError::Font(reason.into()));
        }
        Self::load(textures, &font, size, color, |coverage| coverage)
    }

    /// A font made of dots, with hard edges. They are only right at the size they were drawn for,
    /// `original`, or at that size a whole number of times.
    pub fn pixel(
        textures: &mut Textures,
        file: &[u8],
        original: f32,
        times: u8,
        color: Color,
    ) -> Result<Self, RenderError> {
        let size = original * f32::from(times);
        Self::load(textures, &open(file)?, size, color, |coverage| f32::from(coverage >= 0.5))
    }

    /// The font that comes with the engine, made of dots. With 1, a capital letter is 10 units high.
    pub fn included(textures: &mut Textures, times: u8, color: Color) -> Result<Self, RenderError> {
        Self::pixel(textures, JERSEY, JERSEY_SIZE, times, color)
    }

    fn load(
        textures: &mut Textures,
        font: &FontRef,
        size: f32,
        color: Color,
        edge: impl Fn(f32) -> f32,
    ) -> Result<Self, RenderError> {
        if !(1.0..=MAX_SIZE).contains(&size) {
            return Err(RenderError::InvalidFontSize { size, max: MAX_SIZE });
        }
        let per_em = font.units_per_em().ok_or_else(|| RenderError::Font("no size".into()))?;
        // ab_glyph measures from the highest to the lowest point, and everybody else by the em.
        let scale = PxScale::from(size * font.height_unscaled() / per_em);
        let scaled = font.as_scaled(scale);
        // On whole pixels, so that every letter is as sharp as the first one.
        let baseline = scaled.ascent().round();
        let line_height = (scaled.height() + scaled.line_gap()).round().max(1.0);

        let mut letters = HashMap::new();
        for symbol in symbols() {
            let id = font.glyph_id(symbol);
            if id.0 == 0 {
                continue;
            }
            let step = scaled.h_advance(id).round();
            let glyph = id.with_scale_and_position(scale, point(0.0, baseline));
            let letter = match font.outline_glyph(glyph) {
                Some(outline) => {
                    let bounds = outline.px_bounds();
                    let size =
                        Size { width: bounds.width() as u32, height: bounds.height() as u32 };
                    let mut coverage = vec![0.0; size.width as usize * size.height as usize];
                    outline.draw(|x, y, part| {
                        coverage[(y * size.width + x) as usize] = edge(part.clamp(0.0, 1.0));
                    });
                    let corner = Vec2::new(bounds.min.x, -bounds.min.y);
                    Letter::new(textures, size, corner, step, color, &coverage)
                }
                None => Letter { texture: None, center: Vec2::ZERO, step },
            };
            letters.insert(symbol, letter);
        }

        let capital = font
            .outline_glyph(font.glyph_id('H').with_scale(scale))
            .map_or(baseline, |outline| -outline.px_bounds().min.y)
            .max(3.0);
        let missing = {
            let (width, height) = ((capital * 0.6).round().max(3.0) as u32, capital as u32);
            let border = |index: u32| {
                let (x, y) = (index % width, index / width);
                x == 0 || y == 0 || x == width - 1 || y == height - 1
            };
            let coverage: Vec<f32> =
                (0..width * height).map(|index| f32::from(border(index))).collect();
            let corner = Vec2::new(0.0, capital - baseline);
            let step = width as f32 + 1.0;
            Letter::new(textures, Size { width, height }, corner, step, color, &coverage)
        };
        let middle = (baseline - capital / 2.0).round();
        Ok(Self { letters, missing, line_height, middle })
    }

    /// From one line to the next one.
    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|symbol| self.letter(symbol).step).sum()
    }

    /// One line, with its top left corner at `corner`.
    pub fn line(&self, text: &str, corner: Vec2) -> impl Iterator<Item = Sprite> {
        // On whole pixels: otherwise the letters would lose dots.
        let mut corner = corner.round();
        text.chars().filter_map(move |symbol| {
            let letter = self.letter(symbol);
            let position = corner + letter.center;
            corner.x += letter.step;
            Some(Sprite::new(letter.texture?, position))
        })
    }

    /// One line, with the middle of its capital letters at `center`.
    pub fn centered(&self, text: &str, center: Vec2) -> impl Iterator<Item = Sprite> {
        self.line(text, center + Vec2::new(self.width(text) / -2.0, self.middle))
    }

    /// Cuts a text between words, so that no line is wider than `limit`. Only a word that does not fit
    /// by itself is wider. It also cuts where the text has a line break.
    pub fn wrap(&self, text: &str, limit: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let longer = if line.is_empty() { word.into() } else { format!("{line} {word}") };
                if line.is_empty() || self.width(&longer) <= limit {
                    line = longer;
                } else {
                    lines.push(std::mem::replace(&mut line, word.into()));
                }
            }
            lines.push(line);
        }
        lines
    }

    fn letter(&self, symbol: char) -> &Letter {
        self.letters.get(&symbol).unwrap_or(&self.missing)
    }
}

impl Letter {
    /// `corner` is the top left one of the image, from the one of its place.
    fn new(
        textures: &mut Textures,
        size: Size,
        corner: Vec2,
        step: f32,
        color: Color,
        coverage: &[f32],
    ) -> Self {
        let alpha = |part: f32| (part * f32::from(color.a)).round() as u8;
        let pixels =
            coverage.iter().flat_map(|&part| [color.r, color.g, color.b, alpha(part)]).collect();
        let center = corner + Vec2::new(size.width as f32, -(size.height as f32)) / 2.0;
        Self { texture: Some(textures.add(Image { size, pixels })), center, step }
    }
}

/// The ones of Latin-1, and the ones that a word processor writes by itself.
fn symbols() -> impl Iterator<Item = char> {
    (' '..='~').chain('\u{a0}'..='ÿ').filter(|&symbol| symbol != '\u{ad}').chain("–—‘’“”…€".chars())
}

fn open(file: &[u8]) -> Result<FontRef<'_>, RenderError> {
    FontRef::try_from_slice(file).map_err(|e| RenderError::Font(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Color = Color::rgb(255, 255, 255);

    fn font(textures: &mut Textures, times: u8) -> Font {
        Font::included(textures, times, WHITE).expect("the font of the engine")
    }

    #[test]
    fn the_included_font_writes_spanish_with_hard_edges() {
        let mut textures = Textures::new();
        let font = font(&mut textures, 1);
        for symbol in "ABCÑñáéíóúüÁÉÍÓÚÜ¿?¡!0123456789.,:;()/+-\"".chars() {
            assert!(font.letters.contains_key(&symbol), "{symbol}");
        }
        let mut alphas =
            textures.images.iter().flat_map(|image| image.pixels.iter().skip(3).step_by(4));
        assert!(alphas.all(|&alpha| alpha == 0 || alpha == 255));
        assert_eq!(font.middle, (font.middle).round());
    }

    #[test]
    fn a_font_with_one_thickness_says_so() {
        let error = Font::weighted(&mut Textures::new(), JERSEY, 700.0, 16.0, WHITE);
        assert!(error.expect_err("it is not variable").to_string().contains("Font::smooth"));
    }

    /// If the original size was wrong, the letters would not have whole dots.
    #[test]
    fn twice_the_size_has_every_dot_twice() {
        let (mut small, mut large) = (Textures::new(), Textures::new());
        let (one, two) = (font(&mut small, 1), font(&mut large, 2));
        for symbol in "AgÑ¿8".chars() {
            let (one, two) = (one.letters[&symbol], two.letters[&symbol]);
            let image = |textures: &Textures, letter: Letter| {
                textures.images[letter.texture.expect("a drawing").0].clone()
            };
            let (a, b) = (image(&small, one), image(&large, two));
            assert_eq!((a.size.width * 2, a.size.height * 2), (b.size.width, b.size.height));
            assert_eq!((one.step * 2.0, one.center * 2.0), (two.step, two.center));
            for (index, pixel) in b.pixels.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (index as u32 % b.size.width / 2, index as u32 / b.size.width / 2);
                assert_eq!(*pixel, a.pixels.as_chunks::<4>().0[(y * a.size.width + x) as usize]);
            }
        }
    }

    #[test]
    fn a_smooth_font_has_soft_edges() {
        let mut textures = Textures::new();
        Font::smooth(&mut textures, JERSEY, 20.0, WHITE).expect("a font");
        let mut alphas =
            textures.images.iter().flat_map(|image| image.pixels.iter().skip(3).step_by(4));
        assert!(alphas.any(|&alpha| alpha > 0 && alpha < 255));
    }

    #[test]
    fn a_missing_symbol_is_a_box_and_a_space_is_nothing() {
        let font = font(&mut Textures::new(), 1);
        let sprites: Vec<_> = font.line("a 漢", Vec2::ZERO).collect();
        assert_eq!(sprites.len(), 2);
        assert_eq!(Some(sprites[1].texture), font.missing.texture);
        assert!(font.width(" ") > 0.0);
    }

    #[test]
    fn long_texts_are_cut_between_words() {
        let font = font(&mut Textures::new(), 1);
        let limit = font.width("Una casa y");
        assert_eq!(font.wrap("Una casa y una calle", limit), ["Una casa y", "una calle"]);
        assert_eq!(font.wrap("Una\n\ncasa", limit), ["Una", "", "casa"]);
        assert_eq!(font.wrap("Larguísimamente sí", 5.0), ["Larguísimamente", "sí"]);
    }

    #[test]
    fn a_centered_text_has_the_same_space_at_both_sides() {
        let font = font(&mut Textures::new(), 1);
        let sprites: Vec<_> = font.centered("HH", Vec2::ZERO).collect();
        // One unit is the separation after the last letter, and another one is the rounding.
        assert!((sprites[0].position.x + sprites[1].position.x).abs() <= 2.0);
        assert!(sprites[0].position.y.abs() <= 0.5);
    }

    #[test]
    fn wrong_files_and_sizes_are_errors() {
        let mut textures = Textures::new();
        let result = Font::smooth(&mut textures, b"not a font", 20.0, WHITE);
        assert!(matches!(result, Err(RenderError::Font(_))));
        for size in [0.0, -3.0, f32::NAN, 1e9] {
            let result = Font::smooth(&mut textures, JERSEY, size, WHITE);
            assert!(matches!(result, Err(RenderError::InvalidFontSize { .. })));
        }
        assert!(Font::included(&mut textures, 0, WHITE).is_err());
    }
}
