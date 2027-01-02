//! Which key does what. Every action has exactly one key, and no key has two.

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// Anything that can be pressed, except for the left mouse button, which belongs to the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    Key(KeyCode),
    Mouse(MouseButton),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Run,
    Cage,
    Lamp,
    Aim,
    Break,
    Seal,
    LetDown,
    Rebuild,
    Mend,
    Eat,
    Warm,
    Look,
    Mute,
    Leave,
    Down,
}

pub struct About {
    pub label: &'static str,
    /// Its name in `settings.txt`.
    pub key: &'static str,
    pub hint: &'static str,
    usual: Input,
}

impl Action {
    pub const ALL: [Action; 20] = [
        Action::Forward,
        Action::Back,
        Action::Left,
        Action::Right,
        Action::Jump,
        Action::Run,
        Action::Cage,
        Action::Lamp,
        Action::Aim,
        Action::Break,
        Action::Seal,
        Action::LetDown,
        Action::Rebuild,
        Action::Mend,
        Action::Eat,
        Action::Warm,
        Action::Look,
        Action::Mute,
        Action::Leave,
        Action::Down,
    ];

    pub fn about(self) -> About {
        let a = |label, key, hint, code| About { label, key, hint, usual: Input::Key(code) };
        match self {
            Action::Forward => a("Forward", "key-forward", "", KeyCode::KeyW),
            Action::Back => a("Back", "key-back", "", KeyCode::KeyS),
            Action::Left => a("Left", "key-left", "", KeyCode::KeyA),
            Action::Right => a("Right", "key-right", "", KeyCode::KeyD),
            Action::Jump => a("Jump, and climb", "key-jump", "Hold it at a wall to climb. Without a body it takes you up.", KeyCode::Space),
            Action::Run => a("Run", "key-run", "Hold it.", KeyCode::ShiftLeft),
            Action::Cage => a("Use", "key-cage", "Take, read, light a brand, or go somewhere with a cage.", KeyCode::KeyE),
            Action::Lamp => a("Lamp", "key-lamp", "On and off.", KeyCode::KeyF),
            Action::Aim => About { usual: Input::Mouse(MouseButton::Right), ..a("Aim", "key-aim", "Hold it. The next four work while you do.", KeyCode::KeyQ) },
            Action::Break => a("Break", "key-break", "While you aim.", KeyCode::KeyB),
            Action::Seal => a("Wall up", "key-wall-up", "While you aim.", KeyCode::KeyC),
            Action::LetDown => a("Let down", "key-let-down", "While you aim.", KeyCode::KeyR),
            Action::Rebuild => a("Rebuild", "key-rebuild", "While you aim.", KeyCode::KeyT),
            Action::Mend => a("Bind a wound", "key-mend", "With a strip of linen.", KeyCode::KeyG),
            Action::Eat => a("Eat", "key-eat", "Grey caps.", KeyCode::KeyQ),
            Action::Warm => a("Warm yourself", "key-warm", "With a cell that is still warm.", KeyCode::KeyX),
            Action::Look => a("Look at your hands", "key-hands", "And at what you need, carry and want.", KeyCode::KeyH),
            Action::Mute => a("Sound on and off", "key-mute", "", KeyCode::KeyM),
            Action::Leave => a("Leave your body", "key-leave-body", "You fly. The same key takes you back.", KeyCode::KeyV),
            Action::Down => a("Sink, without a body", "key-down", "", KeyCode::ControlLeft),
        }
    }
}

const MOUSE: [(MouseButton, &str); 4] =
    [(MouseButton::Right, "Right mouse"), (MouseButton::Middle, "Middle mouse"), (MouseButton::Back, "Mouse back"), (MouseButton::Forward, "Mouse forward")];

/// What can be chosen, with names as on an English keyboard. What is missing has a fixed meaning: Esc, the
/// digits that change the style, and the upper row, except for what nothing uses.
#[rustfmt::skip]
const NAMES: [(KeyCode, &str); 88] = [
    (KeyCode::KeyA, "A"), (KeyCode::KeyB, "B"), (KeyCode::KeyC, "C"), (KeyCode::KeyD, "D"), (KeyCode::KeyE, "E"), (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"), (KeyCode::KeyH, "H"), (KeyCode::KeyI, "I"), (KeyCode::KeyJ, "J"), (KeyCode::KeyK, "K"), (KeyCode::KeyL, "L"),
    (KeyCode::KeyM, "M"), (KeyCode::KeyN, "N"), (KeyCode::KeyO, "O"), (KeyCode::KeyP, "P"), (KeyCode::KeyQ, "Q"), (KeyCode::KeyR, "R"),
    (KeyCode::KeyS, "S"), (KeyCode::KeyT, "T"), (KeyCode::KeyU, "U"), (KeyCode::KeyV, "V"), (KeyCode::KeyW, "W"), (KeyCode::KeyX, "X"),
    (KeyCode::KeyY, "Y"), (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit8, "8"), (KeyCode::Digit9, "9"), (KeyCode::Digit0, "0"),
    (KeyCode::F6, "F6"), (KeyCode::F7, "F7"), (KeyCode::F8, "F8"), (KeyCode::F9, "F9"),
    (KeyCode::Space, "Space"), (KeyCode::Tab, "Tab"), (KeyCode::CapsLock, "Caps Lock"), (KeyCode::Enter, "Enter"), (KeyCode::Backspace, "Backspace"),
    (KeyCode::ShiftLeft, "Left Shift"), (KeyCode::ShiftRight, "Right Shift"), (KeyCode::ControlLeft, "Left Ctrl"), (KeyCode::ControlRight, "Right Ctrl"),
    (KeyCode::AltLeft, "Left Alt"), (KeyCode::AltRight, "Right Alt"),
    (KeyCode::ArrowUp, "Arrow up"), (KeyCode::ArrowDown, "Arrow down"), (KeyCode::ArrowLeft, "Arrow left"), (KeyCode::ArrowRight, "Arrow right"),
    (KeyCode::Insert, "Insert"), (KeyCode::Delete, "Delete"), (KeyCode::Home, "Home"), (KeyCode::End, "End"),
    (KeyCode::PageUp, "Page up"), (KeyCode::PageDown, "Page down"),
    (KeyCode::Minus, "Minus"), (KeyCode::Equal, "Equals"), (KeyCode::BracketLeft, "Left bracket"), (KeyCode::BracketRight, "Right bracket"),
    (KeyCode::Semicolon, "Semicolon"), (KeyCode::Quote, "Quote"), (KeyCode::Backquote, "Backquote"), (KeyCode::Backslash, "Backslash"),
    (KeyCode::IntlBackslash, "Left backslash"), (KeyCode::Comma, "Comma"), (KeyCode::Period, "Period"), (KeyCode::Slash, "Slash"),
    (KeyCode::Numpad0, "Number 0"), (KeyCode::Numpad1, "Number 1"), (KeyCode::Numpad2, "Number 2"), (KeyCode::Numpad3, "Number 3"),
    (KeyCode::Numpad4, "Number 4"), (KeyCode::Numpad5, "Number 5"), (KeyCode::Numpad6, "Number 6"), (KeyCode::Numpad7, "Number 7"),
    (KeyCode::Numpad8, "Number 8"), (KeyCode::Numpad9, "Number 9"), (KeyCode::NumpadAdd, "Number plus"), (KeyCode::NumpadSubtract, "Number minus"),
    (KeyCode::NumpadMultiply, "Number times"), (KeyCode::NumpadDivide, "Number divide"), (KeyCode::NumpadDecimal, "Number point"),
    (KeyCode::NumpadEnter, "Number enter"), (KeyCode::NumLock, "Num Lock"), (KeyCode::ScrollLock, "Scroll Lock"), (KeyCode::Pause, "Pause"),
    (KeyCode::ContextMenu, "Menu"), (KeyCode::IntlRo, "Ro"), (KeyCode::IntlYen, "Yen"),
];

impl Input {
    /// `None` if it cannot be chosen.
    fn known(self) -> Option<&'static str> {
        match self {
            Input::Key(code) => NAMES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n),
            Input::Mouse(button) => MOUSE.iter().find(|(b, _)| *b == button).map(|(_, n)| *n),
        }
    }

    pub fn name(self) -> &'static str {
        self.known().expect("only keys with a name are ever chosen")
    }

    fn named(name: &str) -> Option<Input> {
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        let key = NAMES.iter().find(|(_, n)| same(n)).map(|(c, _)| Input::Key(*c));
        key.or_else(|| MOUSE.iter().find(|(_, n)| same(n)).map(|(b, _)| Input::Mouse(*b)))
    }
}

/// What became of a wish for another key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Yes,
    /// This action had the key, and got the old one in return.
    Swapped(Action),
    /// That key has a meaning that cannot be changed.
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys([Input; Action::ALL.len()]);

impl Default for Keys {
    fn default() -> Keys {
        Keys(Action::ALL.map(|a| a.about().usual))
    }
}

impl Keys {
    pub fn get(&self, a: Action) -> Input {
        self.0[a as usize]
    }

    pub fn name(&self, a: Action) -> &'static str {
        self.get(a).name()
    }

    pub fn action(&self, input: Input) -> Option<Action> {
        Action::ALL.into_iter().find(|a| self.get(*a) == input)
    }

    pub fn bind(&mut self, a: Action, input: Input) -> Bound {
        if input.known().is_none() {
            return Bound::No;
        }
        let other = self.action(input).filter(|o| *o != a);
        if let Some(o) = other {
            self.0[o as usize] = self.get(a);
        }
        self.0[a as usize] = input;
        other.map_or(Bound::Yes, Bound::Swapped)
    }

    /// From the file. Whatever it says, no key ends up with two actions.
    pub fn read(&mut self, a: Action, name: &str) {
        if let Some(input) = Input::named(name) {
            self.bind(a, input);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all_different(k: &Keys) -> bool {
        k.0.iter().collect::<HashSet<_>>().len() == k.0.len()
    }

    #[test]
    fn every_action_has_a_key_and_every_key_a_name() {
        let k = Keys::default();
        for (i, a) in Action::ALL.into_iter().enumerate() {
            assert_eq!(a as usize, i);
            assert_eq!(k.action(k.get(a)), Some(a));
            assert_eq!(Input::named(k.name(a)), Some(k.get(a)));
        }
        let names: HashSet<String> = NAMES.iter().map(|n| n.1).chain(MOUSE.iter().map(|n| n.1)).map(str::to_lowercase).collect();
        assert_eq!(names.len(), NAMES.len() + MOUSE.len(), "two keys have the same name");
        assert_eq!(NAMES.iter().map(|n| n.0).collect::<HashSet<_>>().len(), NAMES.len());
    }

    #[test]
    fn two_actions_never_share_a_key() {
        let mut k = Keys::default();
        assert_eq!(k.bind(Action::Lamp, Input::Key(KeyCode::KeyL)), Bound::Yes);
        assert_eq!(k.bind(Action::Lamp, Input::Key(KeyCode::KeyW)), Bound::Swapped(Action::Forward));
        assert_eq!((k.name(Action::Lamp), k.name(Action::Forward)), ("W", "L"));
        assert_eq!(k.bind(Action::Lamp, Input::Key(KeyCode::KeyW)), Bound::Yes, "it has that one already");
        for fixed in [Input::Key(KeyCode::Escape), Input::Key(KeyCode::F12), Input::Key(KeyCode::Digit1), Input::Mouse(MouseButton::Left)] {
            let before = k;
            assert_eq!(k.bind(Action::Lamp, fixed), Bound::No);
            assert_eq!(k, before);
        }
        assert!(all_different(&k));
    }

    #[test]
    fn a_file_that_gives_one_key_to_two_actions_does_no_harm() {
        let mut k = Keys::default();
        for (a, name) in [(Action::Jump, "e"), (Action::Run, "E"), (Action::Lamp, "Hammer"), (Action::Aim, "q"), (Action::Mend, "")] {
            k.read(a, name);
        }
        assert!(all_different(&k));
        assert_eq!((k.name(Action::Run), k.name(Action::Aim), k.name(Action::Lamp)), ("E", "Q", "F"));
    }
}
