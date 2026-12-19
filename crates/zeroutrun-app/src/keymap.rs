// SPDX-License-Identifier: MIT
//! From the keys of the CardputerZero to the keys of the game, and what is held down.
//!
//! The layout of the owner (2026-12-19): A and F steer, O brakes, P is the gas, Space the boost: steering under the left hand,
//! pedals under the right one. W, S and D, the Cardputer arrows on the punctuation keys (`,` `.` `;` `/`) and real arrow keys
//! still work.

use crate::input::{Key, KeyEvent};
use zeroutrun_core::Keys;

/// The game keys a physical key stands for (several, never: at most one).
pub fn map_key(key: Key) -> u16 {
    match key {
        Key::Left => Keys::LEFT,
        Key::Right => Keys::RIGHT,
        Key::Up => Keys::GAS,
        Key::Down => Keys::BRAKE,
        Key::Enter => Keys::START,
        Key::Esc => Keys::MENU,
        Key::Char(c) => match c.to_ascii_lowercase() {
            'a' | ',' => Keys::LEFT,
            'f' | 'd' | '/' => Keys::RIGHT,
            'p' | 'w' | ';' => Keys::GAS,
            'o' | 's' | '.' => Keys::BRAKE,
            ' ' => Keys::BOOST,
            'm' => Keys::MUTE,
            'r' => Keys::RESET,
            'c' => Keys::GARAGE,
            _ => 0,
        },
        _ => 0,
    }
}

/// What is held now, and what was pressed since the game last looked: a key that goes down and up between two looks is not
/// lost.
#[derive(Default)]
pub struct Input {
    held: u16,
    latch: u16,
}

impl Input {
    pub fn on_event(&mut self, ev: KeyEvent) {
        let bits = map_key(ev.key);
        if ev.pressed {
            self.held |= bits;
            self.latch |= bits;
        } else {
            self.held &= !bits;
        }
    }

    /// An event that an overlay (the question about the external screen, the help) may have taken: its presses are the overlay's, but
    /// its releases always count, or a key that was down when the overlay came would stay down for the game when it is let go.
    pub fn on_event_through(&mut self, ev: KeyEvent, swallowed: bool) {
        if !swallowed || !ev.pressed {
            self.on_event(ev);
        }
    }

    /// The keys for the next step of the game.
    pub fn take(&mut self) -> Keys {
        let keys = Keys(self.held | self.latch);
        self.latch = 0;
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(key: Key, pressed: bool) -> KeyEvent {
        KeyEvent { key, pressed }
    }

    #[test]
    fn the_letters_and_the_cardputer_arrows_do_the_same() {
        for (a, b, bit) in [('a', ',', Keys::LEFT), ('d', '/', Keys::RIGHT), ('w', ';', Keys::GAS), ('s', '.', Keys::BRAKE)] {
            assert_eq!(map_key(Key::Char(a)), bit);
            assert_eq!(map_key(Key::Char(b)), bit);
            assert_eq!(map_key(Key::Char(a.to_ascii_uppercase())), bit, "shift does not change the meaning");
        }
        assert_eq!(map_key(Key::Left), Keys::LEFT);
        assert_eq!(map_key(Key::Up), Keys::GAS);
        assert_eq!(map_key(Key::Char(' ')), Keys::BOOST);
        assert_eq!(map_key(Key::Esc), Keys::MENU);
        assert_eq!(map_key(Key::Char('z')), 0);
    }

    #[test]
    fn the_layout_of_the_owner() {
        assert_eq!(map_key(Key::Char('a')), Keys::LEFT);
        assert_eq!(map_key(Key::Char('f')), Keys::RIGHT);
        assert_eq!(map_key(Key::Char('o')), Keys::BRAKE);
        assert_eq!(map_key(Key::Char('p')), Keys::GAS);
        assert_eq!(map_key(Key::Char('P')), Keys::GAS, "shift changes nothing");
        assert_eq!(map_key(Key::Char(' ')), Keys::BOOST);
        // pause is on Esc and Enter now, not on P
        assert_eq!(map_key(Key::Esc), Keys::MENU);
        assert_eq!(map_key(Key::Enter), Keys::START);
    }

    #[test]
    fn a_key_held_is_held_until_it_is_released() {
        let mut i = Input::default();
        i.on_event(ev(Key::Char('w'), true));
        assert!(i.take().has(Keys::GAS));
        assert!(i.take().has(Keys::GAS), "still down on the next step");
        i.on_event(ev(Key::Char('w'), false));
        assert!(!i.take().has(Keys::GAS));
    }

    #[test]
    fn a_quick_tap_between_two_steps_is_not_lost() {
        let mut i = Input::default();
        i.on_event(ev(Key::Enter, true));
        i.on_event(ev(Key::Enter, false));
        assert!(i.take().has(Keys::START), "seen once");
        assert!(!i.take().has(Keys::START), "and only once");
    }

    #[test]
    fn a_key_let_go_while_an_overlay_is_open_does_not_stay_down() {
        let mut i = Input::default();
        i.on_event(ev(Key::Char('p'), true)); // gas down in the race
        i.on_event_through(ev(Key::Char('h'), true), true); // the help opens: this press is the help's
        i.on_event_through(ev(Key::Char('p'), false), true); // the gas is let go while the help is open
        i.on_event_through(ev(Key::Char('h'), false), true);
        let _ = i.take(); // the latched press of the gas is seen once
        assert!(!i.take().has(Keys::GAS), "the gas is not held when the help closes");
        // presses taken by the overlay never reach the game
        i.on_event_through(ev(Key::Enter, true), true);
        assert!(!i.take().has(Keys::START));
        // and without an overlay everything passes
        i.on_event_through(ev(Key::Enter, true), false);
        assert!(i.take().has(Keys::START));
    }

    #[test]
    fn a_key_pressed_as_a_capital_and_released_as_a_small_letter_does_not_stick() {
        let mut i = Input::default();
        i.on_event(ev(Key::Char('A'), true));
        i.on_event(ev(Key::Char('a'), false));
        let _ = i.take();
        assert!(!i.take().has(Keys::LEFT));
    }
}
