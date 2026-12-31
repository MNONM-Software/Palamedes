use std::collections::HashSet;

use winit::keyboard::{KeyCode, PhysicalKey};

/// Declares the keys once, with their `winit` name.
macro_rules! keys {
    ($($key:ident = $code:ident),* $(,)?) => {
        /// A key by its place on the keyboard, with the name it has on a US one. `W`, `A`, `S` and
        /// `D` are together on every keyboard, whatever is printed on them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Key { $($key),* }

        impl Key {
            pub(crate) fn from_winit(key: PhysicalKey) -> Option<Self> {
                match key {
                    $(PhysicalKey::Code(KeyCode::$code) => Some(Self::$key),)*
                    _ => None,
                }
            }
        }
    };
}

keys! {
    A = KeyA,
    B = KeyB,
    C = KeyC,
    D = KeyD,
    E = KeyE,
    F = KeyF,
    G = KeyG,
    H = KeyH,
    I = KeyI,
    J = KeyJ,
    K = KeyK,
    L = KeyL,
    M = KeyM,
    N = KeyN,
    O = KeyO,
    P = KeyP,
    Q = KeyQ,
    R = KeyR,
    S = KeyS,
    T = KeyT,
    U = KeyU,
    V = KeyV,
    W = KeyW,
    X = KeyX,
    Y = KeyY,
    Z = KeyZ,
    Digit0 = Digit0,
    Digit1 = Digit1,
    Digit2 = Digit2,
    Digit3 = Digit3,
    Digit4 = Digit4,
    Digit5 = Digit5,
    Digit6 = Digit6,
    Digit7 = Digit7,
    Digit8 = Digit8,
    Digit9 = Digit9,
    ArrowUp = ArrowUp,
    ArrowDown = ArrowDown,
    ArrowLeft = ArrowLeft,
    ArrowRight = ArrowRight,
    Space = Space,
    Enter = Enter,
    Escape = Escape,
    Tab = Tab,
    Backspace = Backspace,
    ShiftLeft = ShiftLeft,
    ShiftRight = ShiftRight,
    ControlLeft = ControlLeft,
    ControlRight = ControlRight,
}

/// What the player is pressing, to turn it into actions of the game.
#[derive(Clone, Debug, Default)]
pub struct Keyboard {
    held: HashSet<Key>,
    /// Pressed since the last tick, even if already released.
    pressed: HashSet<Key>,
}

impl Keyboard {
    /// True while the key is down. A tap shorter than a tick counts for one tick.
    pub fn is_down(&self, key: Key) -> bool {
        self.held.contains(&key) || self.pressed.contains(&key)
    }

    /// True only in the first tick after pressing the key.
    pub fn was_pressed(&self, key: Key) -> bool {
        self.pressed.contains(&key)
    }

    pub(crate) fn press(&mut self, key: Key) {
        // The system repeats a held key: only the first time counts.
        if self.held.insert(key) {
            self.pressed.insert(key);
        }
    }

    pub(crate) fn release(&mut self, key: Key) {
        self.held.remove(&key);
    }

    /// The window lost the keyboard, and will not know when the keys are released.
    pub(crate) fn release_all(&mut self) {
        self.held.clear();
    }

    pub(crate) fn end_tick(&mut self) {
        self.pressed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_between_ticks_is_not_lost() {
        let mut keyboard = Keyboard::default();
        keyboard.press(Key::Space);
        keyboard.release(Key::Space);
        assert!(keyboard.is_down(Key::Space) && keyboard.was_pressed(Key::Space));
        keyboard.end_tick();
        assert!(!keyboard.is_down(Key::Space) && !keyboard.was_pressed(Key::Space));
    }

    #[test]
    fn a_held_key_is_pressed_only_once() {
        let mut keyboard = Keyboard::default();
        keyboard.press(Key::W);
        keyboard.end_tick();
        keyboard.press(Key::W);
        assert!(keyboard.is_down(Key::W) && !keyboard.was_pressed(Key::W));
    }

    #[test]
    fn losing_the_window_releases_the_keys() {
        let mut keyboard = Keyboard::default();
        keyboard.press(Key::W);
        keyboard.end_tick();
        keyboard.release_all();
        assert!(!keyboard.is_down(Key::W));
    }
}
