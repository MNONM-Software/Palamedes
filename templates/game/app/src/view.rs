//! From the state of the game to what is seen.

use my_game_sim::{MAP, World};

use palamedes_render::{
    Camera, Color, Font, Frame, RenderError, Sprite, TextureId, Textures, Vec2,
};

use crate::shapes::{circle, rectangle};

const BACKGROUND: Color = Color::rgb(24, 26, 38);
/// How much of the world is seen, at least, from top to bottom.
const HEIGHT: u32 = 360;

pub struct View {
    floor: TextureId,
    player: TextureId,
    coin: TextureId,
    text: Font,
}

impl View {
    pub fn new(textures: &mut Textures) -> Result<Self, RenderError> {
        // Room for the player, that stops with its center at the edge.
        let floor = MAP * 2.0 + 24.0;
        Ok(Self {
            floor: textures.add(rectangle(floor.x as u32, floor.y as u32, Color::rgb(44, 48, 66))),
            player: textures.add(circle(24, Color::rgb(232, 236, 244))),
            coin: textures.add(circle(12, Color::rgb(255, 200, 69))),
            text: Font::included(textures, 1, Color::rgb(232, 236, 244))?,
        })
    }

    /// `alpha` is where the frame is between the last two ticks.
    pub fn draw(&self, world: &World, alpha: f32) -> Frame {
        let camera = Camera { center: Vec2::ZERO, min_visible_height: HEIGHT };
        // The last one ends on top.
        let mut sprites = vec![Sprite::new(self.floor, Vec2::ZERO)];
        for (id, coin) in world.coins.iter() {
            sprites.push(Sprite::new(self.coin, coin.position).tagged("coin", id.index()));
        }
        sprites.push(Sprite::new(self.player, world.player.at(alpha)).tagged("player", 0));
        let score = format!("Monedas: {}", world.taken);
        sprites.extend(self.text.centered(&score, Vec2::new(0.0, MAP.y)));
        Frame::new(BACKGROUND, camera, sprites)
    }
}
