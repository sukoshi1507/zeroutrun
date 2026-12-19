// SPDX-License-Identifier: MIT
//! What the player holds down, as the game sees it. The app maps the physical keys to these.

/// A set of held game keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys(pub u16);

impl Keys {
    pub const NONE: Keys = Keys(0);
    pub const LEFT: u16 = 1;
    pub const RIGHT: u16 = 2;
    pub const GAS: u16 = 4;
    pub const BRAKE: u16 = 8;
    pub const BOOST: u16 = 16;
    pub const START: u16 = 32;
    pub const PAUSE: u16 = 64;
    pub const MUTE: u16 = 128;
    pub const RESET: u16 = 256;
    pub const GARAGE: u16 = 512;
    /// Esc: pause a race, leave a screen, and on the title screen the app quits.
    pub const MENU: u16 = 1024;

    pub fn has(self, bit: u16) -> bool {
        self.0 & bit != 0
    }

    /// Keys that are down now and were not in `before`.
    pub fn pressed_since(self, before: Keys) -> Keys {
        Keys(self.0 & !before.0)
    }

    pub fn with(self, bit: u16) -> Keys {
        Keys(self.0 | bit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_what_was_not_held_before() {
        let before = Keys::NONE.with(Keys::GAS);
        let now = before.with(Keys::LEFT);
        let p = now.pressed_since(before);
        assert!(p.has(Keys::LEFT) && !p.has(Keys::GAS));
    }
}
