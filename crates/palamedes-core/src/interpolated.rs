use std::ops::{Add, Mul, Sub};

use serde::{Deserialize, Serialize};

/// A value that is drawn smoothly between ticks, such as a position.
///
/// Call [`start_tick`](Self::start_tick) once at the beginning of each `step`, also if the value
/// is not going to change: otherwise it repeats its last movement and trembles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Interpolated<T> {
    previous: T,
    current: T,
}

impl<T: Copy> Interpolated<T> {
    pub fn new(value: T) -> Self {
        Self { previous: value, current: value }
    }

    pub fn start_tick(&mut self) {
        self.previous = self.current;
    }

    /// Changes the value. It is drawn passing through the values in between.
    pub fn move_to(&mut self, value: T) {
        self.current = value;
    }

    /// Changes the value at once, without passing through the values in between.
    pub fn teleport_to(&mut self, value: T) {
        *self = Self::new(value);
    }

    /// The real value. The simulation must always use this one.
    pub fn current(&self) -> T {
        self.current
    }
}

impl<T> Interpolated<T>
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>,
{
    /// The value to draw, where `alpha` goes from 0 (previous tick) to 1 (current tick).
    pub fn at(&self, alpha: f32) -> T {
        self.previous + (self.current - self.previous) * alpha
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movement_is_drawn_in_between() {
        let mut value = Interpolated::new(10.0);
        value.start_tick();
        value.move_to(20.0);
        assert_eq!([value.at(0.0), value.at(0.5), value.at(1.0)], [10.0, 15.0, 20.0]);
    }

    #[test]
    fn a_teleport_is_not_drawn_in_between() {
        let mut value = Interpolated::new(10.0);
        value.start_tick();
        value.move_to(12.0);
        value.teleport_to(500.0);
        assert_eq!([value.at(0.0), value.at(0.5), value.at(1.0)], [500.0; 3]);
    }

    #[test]
    fn a_still_value_does_not_tremble() {
        let mut value = Interpolated::new(10.0);
        value.move_to(20.0);
        value.start_tick();
        assert_eq!([value.at(0.0), value.at(0.5)], [20.0; 2]);
    }
}
