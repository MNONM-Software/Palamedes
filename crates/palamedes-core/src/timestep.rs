use std::time::Duration;

pub const TICKS_PER_SECOND: u32 = 60;
/// How much game time passes in a tick.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);

/// After a long pause, the game runs this many ticks and forgets the rest: it slows down instead
/// of rushing to catch up.
const MAX_TICKS_PER_FRAME: u32 = 5;

/// Turns the irregular time between frames into ticks of a fixed length.
#[derive(Clone, Debug, Default)]
pub struct Timestep {
    pending: Duration,
}

impl Timestep {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the time since the previous frame, and returns how many ticks to run now.
    pub fn advance(&mut self, delta: Duration) -> u32 {
        self.pending += delta;
        if self.pending >= TICK * (MAX_TICKS_PER_FRAME + 1) {
            self.pending = Duration::ZERO;
            return MAX_TICKS_PER_FRAME;
        }
        let mut ticks = 0;
        while self.pending >= TICK {
            self.pending -= TICK;
            ticks += 1;
        }
        ticks
    }

    /// Leaves the next tick about to run: the last one is drawn complete, and continuing does not
    /// make the image jump back.
    pub(crate) fn fill(&mut self) {
        self.pending = TICK - Duration::from_nanos(1);
    }

    /// How far the next tick is, from 0 (the last one just ran) to 1.
    pub fn alpha(&self) -> f32 {
        self.pending.as_secs_f32() / TICK.as_secs_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_has_the_same_ticks_at_any_frame_rate() {
        for fps in [24, 30, 60, 75, 144, 165, 1000] {
            let mut timestep = Timestep::new();
            let ticks: u32 =
                (0..fps * 10).map(|_| timestep.advance(Duration::from_secs(1) / fps)).sum();
            assert!((599..=600).contains(&ticks), "{ticks} ticks at {fps} fps");
        }
    }

    #[test]
    fn a_long_pause_is_not_recovered() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.advance(Duration::from_secs(60)), MAX_TICKS_PER_FRAME);
        assert_eq!(timestep.advance(Duration::ZERO), 0);
        assert_eq!(timestep.advance(TICK), 1);
    }

    #[test]
    fn alpha_is_the_part_of_the_tick_that_already_passed() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.advance(TICK / 4), 0);
        assert!((timestep.alpha() - 0.25).abs() < 0.001);
        assert_eq!(timestep.advance(TICK), 1);
        assert!((timestep.alpha() - 0.25).abs() < 0.001);
    }
}
