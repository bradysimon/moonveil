use std::fmt::{self, Display};

use iced_core::{
    keyboard::{self, key},
    svg,
};

use crate::icon;

/// A typed keyboard shortcut displayed beside an action item.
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

/// A Lucide SVG icon representing a keyboard modifier or named key.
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
    pub(super) fn parts_for_platform(&self, macos: bool) -> Vec<Part> {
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

    pub(super) fn format_for_platform(
        &self,
        f: &mut fmt::Formatter<'_>,
        macos: bool,
    ) -> fmt::Result {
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
        _ => Part::Text("Key"),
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
