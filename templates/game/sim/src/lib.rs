//! The rules of the game. Knows nothing about screens, keyboards or sounds.
//!
//! This is an example to replace: somebody walks and takes coins.

use palamedes_core::{Entities, Interpolated, Random, Simulation, TICKS_PER_SECOND, Vec2};
use serde::{Deserialize, Serialize};

/// From the center of the map to its edges.
pub const MAP: Vec2 = Vec2::new(300.0, 160.0);

/// What the player wants to do in a tick. Actions of the game, never keys.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Actions {
    /// Where to walk. Its length does not matter.
    pub direction: Vec2,
}

/// The numbers of `assets/data/tuning.json`, that are adjusted while playing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// World units per second.
    pub speed: f32,
    /// How close the player has to be to take a coin.
    pub reach: f32,
    /// How many coins there are at once.
    pub coins: u32,
    /// How loud a coin is, from 0 to 1.
    pub coin_volume: f32,
}

/// Something that happened in one tick, for the sounds and the effects. No rule depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    CoinTaken,
}

/// The whole state: everything that affects the result is here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub player: Interpolated<Vec2>,
    pub coins: Entities<Coin>,
    pub taken: u32,
    /// What happened in the last tick.
    pub events: Vec<Event>,
    random: Random,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coin {
    pub position: Vec2,
}

impl World {
    /// The same seed and the same actions always give the same game.
    pub fn new(seed: u64) -> Self {
        Self {
            player: Interpolated::new(Vec2::ZERO),
            coins: Entities::new(),
            taken: 0,
            events: Vec::new(),
            random: Random::new(seed),
        }
    }
}

impl Simulation for World {
    type Input = Actions;
    type Tuning = Tuning;

    fn step(&mut self, actions: &Actions, tuning: &Tuning) {
        self.player.start_tick();
        self.events.clear();

        // Move. Normalized, so that diagonals are not faster.
        let direction = actions.direction.normalize_or_zero();
        let step = direction * tuning.speed / TICKS_PER_SECOND as f32;
        self.player.move_to((self.player.current() + step).clamp(-MAP, MAP));

        // Detect, without changing anything.
        let player = self.player.current();
        let taken: Vec<_> = self
            .coins
            .iter()
            .filter(|(_, coin)| coin.position.distance(player) <= tuning.reach)
            .map(|(id, _)| id)
            .collect();

        let left = self.coins.count() - taken.len();

        // Apply.
        for coin in taken {
            if self.coins.kill(coin) {
                self.taken += 1;
                self.events.push(Event::CoinTaken);
            }
        }

        // Clean: what died leaves and what was born enters here, once per tick.
        for _ in left..tuning.coins as usize {
            let position =
                Vec2::new(self.random.between(-MAP.x..MAP.x), self.random.between(-MAP.y..MAP.y));
            self.coins.spawn(Coin { position });
        }
        self.coins.clean();
    }
}

#[cfg(test)]
mod tests;
