use std::collections::HashSet;

use palamedes_core::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub(crate) fn from_winit(button: winit::event::MouseButton) -> Option<Self> {
        match button {
            winit::event::MouseButton::Left => Some(Self::Left),
            winit::event::MouseButton::Right => Some(Self::Right),
            winit::event::MouseButton::Middle => Some(Self::Middle),
            _ => None,
        }
    }
}

/// Where the player points, and what buttons they press.
#[derive(Clone, Debug, Default)]
pub struct Mouse {
    position: Option<Vec2>,
    held: HashSet<MouseButton>,
    /// Pressed since the last tick, even if already released.
    pressed: HashSet<MouseButton>,
    /// Since the last tick.
    scrolled: f32,
}

impl Mouse {
    /// In physical pixels from the top left corner of the window, as `Camera::to_world` expects.
    /// Outside of the window it stays where it left. `None` if it was never inside.
    pub fn position(&self) -> Option<Vec2> {
        self.position
    }

    /// True while the button is down. A click shorter than a tick counts for one tick.
    pub fn is_down(&self, button: MouseButton) -> bool {
        self.held.contains(&button) || self.pressed.contains(&button)
    }

    /// True only in the first tick after pressing the button.
    pub fn was_pressed(&self, button: MouseButton) -> bool {
        self.pressed.contains(&button)
    }

    /// How many steps the wheel turned since the last tick. Away from the player is positive. A
    /// touchpad gives parts of a step.
    pub fn scrolled(&self) -> f32 {
        self.scrolled
    }

    pub(crate) fn scroll(&mut self, steps: f32) {
        self.scrolled += steps;
    }

    pub(crate) fn move_to(&mut self, position: Vec2) {
        self.position = Some(position);
    }

    pub(crate) fn press(&mut self, button: MouseButton) {
        self.held.insert(button);
        self.pressed.insert(button);
    }

    pub(crate) fn release(&mut self, button: MouseButton) {
        self.held.remove(&button);
    }

    /// The window lost the mouse, and may not know when the buttons are released.
    pub(crate) fn release_all(&mut self) {
        self.held.clear();
    }

    pub(crate) fn end_tick(&mut self) {
        self.pressed.clear();
        self.scrolled = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_between_ticks_counts_once() {
        let mut mouse = Mouse::default();
        mouse.press(MouseButton::Left);
        mouse.release(MouseButton::Left);
        assert!(mouse.is_down(MouseButton::Left) && mouse.was_pressed(MouseButton::Left));
        assert!(!mouse.was_pressed(MouseButton::Right));
        mouse.end_tick();
        assert!(!mouse.is_down(MouseButton::Left) && !mouse.was_pressed(MouseButton::Left));
    }

    #[test]
    fn the_wheel_adds_up_until_the_tick() {
        let mut mouse = Mouse::default();
        mouse.scroll(1.0);
        mouse.scroll(0.5);
        assert_eq!(mouse.scrolled(), 1.5);
        mouse.end_tick();
        assert_eq!(mouse.scrolled(), 0.0);
    }

    #[test]
    fn a_held_button_is_down_until_it_is_released_or_the_window_is_lost() {
        let mut mouse = Mouse::default();
        for end in [|mouse: &mut Mouse| mouse.release(MouseButton::Left), Mouse::release_all] {
            mouse.press(MouseButton::Left);
            mouse.end_tick();
            assert!(mouse.is_down(MouseButton::Left) && !mouse.was_pressed(MouseButton::Left));
            end(&mut mouse);
            assert!(!mouse.is_down(MouseButton::Left));
        }
    }
}
