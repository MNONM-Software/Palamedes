use std::ops::Range;

use serde::{Deserialize, Serialize};

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
/// Which of the sequences of the algorithm is used. Any odd number works.
const INCREMENT: u64 = (54 << 1) | 1;

/// Random numbers that repeat: the same seed always gives the same ones, on every platform.
///
/// It must be part of the state of the game. The algorithm is PCG32 (<https://www.pcg-random.org>).
/// Not for passwords or anything secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Random {
    state: u64,
}

impl Random {
    pub const fn new(seed: u64) -> Self {
        let state = INCREMENT.wrapping_add(seed);
        Self { state: state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT) }
    }

    /// Any whole number of 32 bits.
    pub fn bits(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
        let mixed = (((old >> 18) ^ old) >> 27) as u32;
        mixed.rotate_right((old >> 59) as u32)
    }

    /// From 0, included, to 1, not included.
    pub fn unit(&mut self) -> f32 {
        // An `f32` has 24 exact bits.
        (self.bits() >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, range: Range<f32>) -> f32 {
        range.start + (range.end - range.start) * self.unit()
    }

    /// A whole number from 0 to `count - 1`, for example to choose from a list. 0 if `count` is 0.
    pub fn below(&mut self, count: u32) -> u32 {
        ((u64::from(self.bits()) * u64::from(count)) >> 32) as u32
    }

    /// True with this probability, from 0 to 1.
    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_numbers_of_the_reference() {
        // From the demo of the official C library, with seed 42 and sequence 54.
        let mut random = Random::new(42);
        let numbers = [(); 6].map(|()| random.bits());
        let expected =
            [0xa15c_02b7, 0x7b47_f409, 0xba1d_3330, 0x83d2_f293, 0xbfa4_784b, 0xcbed_606e];
        assert_eq!(numbers, expected);
    }

    #[test]
    fn stays_in_range_and_reaches_every_option() {
        let mut random = Random::new(7);
        let mut seen = [0_u32; 3];
        for _ in 0..3000 {
            assert!((-2.0..5.0).contains(&random.between(-2.0..5.0)));
            seen[random.below(3) as usize] += 1;
        }
        assert!(seen.iter().all(|&times| (850..1150).contains(&times)), "{seen:?}");
        assert_eq!(random.below(0), 0);
        assert!(!random.chance(0.0) && random.chance(1.0));
    }

    #[test]
    fn continues_the_same_after_saving() {
        let mut random = Random::new(1 << 60);
        random.bits();
        let json = serde_json::to_string(&random).expect("save");
        let mut opened: Random = serde_json::from_str(&json).expect("open");
        assert_eq!(opened.bits(), random.bits());
    }
}
