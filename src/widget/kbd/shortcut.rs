use std::fmt::{self, Display};

use iced_core::{
    keyboard::{self, key},
    svg,
};

use crate::icon;

/// A typed keyboard shortcut that can be displayed or matched against a key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: keyboard::Modifiers,
    pub key: Key,
}

/// A rendered segment of a [`Shortcut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Icon(Icon),
    Text(&'static str),
    Character(char),
}

impl Part {
    pub(super) fn content(self, buffer: &mut [u8; 4]) -> Result<&str, Icon> {
        match self {
            Self::Icon(icon) => Err(icon),
            Self::Text(text) => Ok(text),
            Self::Character(character) => Ok(character.encode_utf8(buffer)),
        }
    }
}

/// An SVG icon representing a keyboard modifier or named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    Command,
    Control,
    Option,
    Shift,
    Enter,
    Backspace,
    Tab,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

impl Icon {
    pub(super) fn handle(self) -> svg::Handle {
        match self {
            Self::Command => icon::command(),
            Self::Control => icon::chevron_up(),
            Self::Option => icon::option(),
            Self::Shift => icon::arrow_big_up(),
            Self::Enter => icon::corner_down_left(),
            Self::Backspace => icon::delete(),
            Self::Tab => icon::arrow_right_to_line(),
            Self::Space => icon::space(),
            Self::ArrowUp => icon::arrow_up(),
            Self::ArrowDown => icon::arrow_down(),
            Self::ArrowLeft => icon::arrow_left(),
            Self::ArrowRight => icon::arrow_right(),
        }
    }
}

impl Shortcut {
    /// Creates a new keyboard shortcut.
    pub const fn new(modifiers: keyboard::Modifiers, key: Key) -> Self {
        Self { modifiers, key }
    }

    /// Creates an unmodified shortcut for a key.
    ///
    /// Chain modifier methods such as [`Self::command`] or [`Self::shift`] to add modifiers.
    pub fn key(key: impl Into<Key>) -> Self {
        Self::new(keyboard::Modifiers::NONE, key.into())
    }

    /// Adds the platform command modifier (Cmd on macOS, Ctrl elsewhere).
    #[must_use]
    pub const fn command(mut self) -> Self {
        self.modifiers = self.modifiers.union(keyboard::Modifiers::COMMAND);
        self
    }

    /// Adds the control modifier.
    #[must_use]
    pub const fn control(mut self) -> Self {
        self.modifiers = self.modifiers.union(keyboard::Modifiers::CTRL);
        self
    }

    /// Adds the alt/option modifier.
    #[must_use]
    pub const fn alt(mut self) -> Self {
        self.modifiers = self.modifiers.union(keyboard::Modifiers::ALT);
        self
    }

    /// Adds the shift modifier.
    #[must_use]
    pub const fn shift(mut self) -> Self {
        self.modifiers = self.modifiers.union(keyboard::Modifiers::SHIFT);
        self
    }

    /// Adds the logo/super modifier.
    #[must_use]
    pub const fn logo(mut self) -> Self {
        self.modifiers = self.modifiers.union(keyboard::Modifiers::LOGO);
        self
    }

    /// Returns `true` if the pressed key and modifiers trigger this shortcut.
    pub fn matches(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> bool {
        modifiers == self.modifiers && self.key.matches(key)
    }

    /// Returns the ordered visual parts for rendering this shortcut.
    pub(super) fn parts(&self) -> Vec<Part> {
        self.parts_for_platform(cfg!(target_os = "macos"))
    }

    /// Translates [`Shortcut`] into an ordered list of visual [`Part`] list.
    /// macOS uses modifier icons, and other platforms use text labels separated by `+`.
    fn parts_for_platform(&self, macos: bool) -> Vec<Part> {
        let modifiers = self.modifiers;
        let mut parts = Vec::with_capacity(6);

        let push = |parts: &mut Vec<Part>, part: Part| {
            if !macos && !parts.is_empty() {
                parts.push(Part::Text("+"));
            }
            parts.push(part);
        };

        if macos {
            if modifiers.logo() {
                push(&mut parts, Part::Icon(Icon::Command));
            }
            if modifiers.control() {
                push(&mut parts, Part::Icon(Icon::Control));
            }
            if modifiers.alt() {
                push(&mut parts, Part::Icon(Icon::Option));
            }
            if modifiers.shift() {
                push(&mut parts, Part::Icon(Icon::Shift));
            }
        } else {
            if modifiers.control() {
                push(&mut parts, Part::Text("Ctrl"));
            }
            if modifiers.alt() {
                push(&mut parts, Part::Text("Alt"));
            }
            if modifiers.logo() {
                push(&mut parts, Part::Text("Super"));
            }
            if modifiers.shift() {
                push(&mut parts, Part::Text("Shift"));
            }
        }

        let key_part = match self.key {
            Key::Character(character) => Part::Character(character.to_ascii_uppercase()),
            Key::Named(named) => named_key_part(named),
        };
        push(&mut parts, key_part);

        parts
    }

    fn format_for_platform(&self, f: &mut fmt::Formatter<'_>, macos: bool) -> fmt::Result {
        let modifiers = self.modifiers;
        let labels = if macos {
            [
                (modifiers.logo(), "Cmd"),
                (modifiers.control(), "Ctrl"),
                (modifiers.alt(), "Opt"),
                (modifiers.shift(), "Shift"),
            ]
        } else {
            [
                (modifiers.control(), "Ctrl"),
                (modifiers.alt(), "Alt"),
                (modifiers.logo(), "Super"),
                (modifiers.shift(), "Shift"),
            ]
        };

        for (_, label) in labels.iter().filter(|(pressed, _)| *pressed) {
            write!(f, "{label}+")?;
        }

        match self.key {
            Key::Character(character) => write!(f, "{}", character.to_ascii_uppercase()),
            Key::Named(named) => f.write_str(named_key_label(named)),
        }
    }
}

impl Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.format_for_platform(f, cfg!(target_os = "macos"))
    }
}

fn named_key_part(named: key::Named) -> Part {
    match named {
        key::Named::Enter => Part::Icon(Icon::Enter),
        key::Named::Tab => Part::Icon(Icon::Tab),
        key::Named::Space => Part::Icon(Icon::Space),
        key::Named::Escape => Part::Text("Esc"),
        key::Named::Backspace => Part::Icon(Icon::Backspace),
        key::Named::Delete => Part::Text("Del"),
        key::Named::ArrowUp => Part::Icon(Icon::ArrowUp),
        key::Named::ArrowDown => Part::Icon(Icon::ArrowDown),
        key::Named::ArrowLeft => Part::Icon(Icon::ArrowLeft),
        key::Named::ArrowRight => Part::Icon(Icon::ArrowRight),
        _ => Part::Text(named_key_label(named)),
    }
}

fn named_key_label(named: key::Named) -> &'static str {
    match named {
        key::Named::Enter => "Enter",
        key::Named::Tab => "Tab",
        key::Named::Space => "Space",
        key::Named::Escape => "Esc",
        key::Named::Backspace => "Backspace",
        key::Named::Delete => "Delete",
        key::Named::ArrowUp => "Up",
        key::Named::ArrowDown => "Down",
        key::Named::ArrowLeft => "Left",
        key::Named::ArrowRight => "Right",
        key::Named::Home => "Home",
        key::Named::End => "End",
        key::Named::PageUp => "PgUp",
        key::Named::PageDown => "PgDn",
        key::Named::Insert => "Ins",
        key::Named::F1 => "F1",
        key::Named::F2 => "F2",
        key::Named::F3 => "F3",
        key::Named::F4 => "F4",
        key::Named::F5 => "F5",
        key::Named::F6 => "F6",
        key::Named::F7 => "F7",
        key::Named::F8 => "F8",
        key::Named::F9 => "F9",
        key::Named::F10 => "F10",
        key::Named::F11 => "F11",
        key::Named::F12 => "F12",
        _ => "Key",
    }
}

/// The key portion of a [`Shortcut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A character key.
    Character(char),
    /// A named keyboard key.
    Named(key::Named),
}

impl From<char> for Key {
    fn from(character: char) -> Self {
        Self::Character(character)
    }
}

impl From<key::Named> for Key {
    fn from(named: key::Named) -> Self {
        Self::Named(named)
    }
}

impl Key {
    /// Returns `true` if the pressed key matches this key, ignoring ASCII case.
    pub fn matches(self, key: &keyboard::Key) -> bool {
        match (self, key.as_ref()) {
            (Self::Character(expected), keyboard::Key::Character(actual)) => actual
                .chars()
                .next()
                .is_some_and(|actual| actual.eq_ignore_ascii_case(&expected)),
            (Self::Named(expected), keyboard::Key::Named(actual)) => expected == actual,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_labels_use_deterministic_modifier_order() {
        let label = Shortcut::key('p').command().shift().to_string();
        let expected = if cfg!(target_os = "macos") {
            "Cmd+Shift+P"
        } else {
            "Ctrl+Shift+P"
        };

        assert_eq!(label, expected);

        struct Formatted(Shortcut, bool);
        impl Display for Formatted {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.format_for_platform(formatter, self.1)
            }
        }

        let all = Shortcut::key('k').shift().alt().control().logo();
        assert_eq!(Formatted(all, true).to_string(), "Cmd+Ctrl+Opt+Shift+K");
        assert_eq!(Formatted(all, false).to_string(), "Ctrl+Alt+Super+Shift+K");
    }

    #[test]
    fn shortcut_parts_use_symbols_and_deterministic_order() {
        let mac_shift_cmd = Shortcut::key('c').shift().logo();
        assert_eq!(
            mac_shift_cmd.parts_for_platform(true),
            vec![
                Part::Icon(Icon::Command),
                Part::Icon(Icon::Shift),
                Part::Character('C'),
            ]
        );

        let other_shift_ctrl = Shortcut::key('c').shift().control();
        assert_eq!(
            other_shift_ctrl.parts_for_platform(false),
            vec![
                Part::Text("Ctrl"),
                Part::Text("+"),
                Part::Text("Shift"),
                Part::Text("+"),
                Part::Character('C'),
            ]
        );

        let enter = Shortcut::key(key::Named::Enter).logo();
        assert_eq!(
            enter.parts_for_platform(true),
            vec![Part::Icon(Icon::Command), Part::Icon(Icon::Enter)]
        );

        let escape = Shortcut::key(key::Named::Escape);
        assert_eq!(escape.parts_for_platform(true), vec![Part::Text("Esc")]);
    }

    #[test]
    fn function_and_navigation_keys_have_labels_in_both_presentations() {
        for (named, label) in [(key::Named::F5, "F5"), (key::Named::PageDown, "PgDn")] {
            let shortcut = Shortcut::key(named);
            assert_eq!(shortcut.to_string(), label);
            assert_eq!(shortcut.parts_for_platform(true), vec![Part::Text(label)]);
            assert_eq!(shortcut.parts_for_platform(false), vec![Part::Text(label)]);
        }
    }
}
