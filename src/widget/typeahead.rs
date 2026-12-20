//! Timed prefix-search navigation shared by menu widgets.

use iced_core::{
    keyboard,
    time::{Duration, Instant},
};

/// The default inactivity window before a typeahead query resets.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_millis(700);

/// Tracks timed prefix-search input for jumping between enabled menu items.
#[derive(Debug, Default, Clone)]
pub(crate) struct Typeahead {
    /// The normalized query typed so far.
    query: String,
    /// The timestamp of the most recent accepted keystroke.
    last_typed: Option<Instant>,
}

impl Typeahead {
    /// Clears the current query buffer.
    pub(crate) fn clear(&mut self) {
        self.query.clear();
        self.last_typed = None;
    }

    /// Returns whether a non-empty query is still within the active timeout window.
    pub(crate) fn is_active(&self, now: Instant) -> bool {
        !self.query.is_empty()
            && self
                .last_typed
                .is_some_and(|last| now.saturating_duration_since(last) <= DEFAULT_TIMEOUT)
    }

    /// Appends printable input to the timed query and returns the next matching item index.
    pub(crate) fn push<T>(
        &mut self,
        items: &[T],
        current_index: Option<usize>,
        input: &str,
        now: Instant,
        title_of: impl Fn(&T) -> Option<&str>,
    ) -> Option<usize> {
        if !is_printable(input) {
            return None;
        }

        let active = self.is_active(now);
        if !active {
            self.query.clear();
        }

        let normalized = input.to_lowercase();
        if self.query.is_empty() && normalized.trim().is_empty() {
            return None;
        }

        let single_char_repeat = active && is_single_char(&self.query) && self.query == normalized;
        if single_char_repeat {
            let repeated = format!("{}{}", self.query, normalized);
            self.last_typed = Some(now);
            if let Some(index) =
                find_prefix_match(items, &repeated, current_index.unwrap_or(0), &title_of)
            {
                self.query = repeated;
                return Some(index);
            }

            let next_start = current_index.map_or(0, |index| index + 1);
            return find_prefix_match(items, &self.query, next_start, &title_of);
        }

        self.query.push_str(&normalized);
        self.last_typed = Some(now);

        let start = if active {
            current_index.unwrap_or(0)
        } else {
            0
        };
        find_prefix_match(items, &self.query, start, &title_of)
    }
}

/// Returns whether the keyboard modifiers are allowed for typeahead input.
pub(crate) fn allows_modifiers(modifiers: keyboard::Modifiers) -> bool {
    !modifiers.control() && !modifiers.alt() && !modifiers.logo()
}

/// Returns whether the input text contains printable characters without control codes.
pub(crate) fn is_printable(input: &str) -> bool {
    !input.is_empty() && !input.chars().any(char::is_control)
}

fn is_single_char(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some() && chars.next().is_none()
}

fn find_prefix_match<T>(
    items: &[T],
    lowercase_query: &str,
    start_index: usize,
    title_of: &impl Fn(&T) -> Option<&str>,
) -> Option<usize> {
    let len = items.len();
    if len == 0 || lowercase_query.is_empty() {
        return None;
    }

    let start = start_index % len;
    (0..len).find_map(|offset| {
        let index = (start + offset) % len;
        title_of(&items[index])
            .filter(|title| starts_with_ignore_case(title, lowercase_query))
            .map(|_| index)
    })
}

fn starts_with_ignore_case(title: &str, lowercase_query: &str) -> bool {
    if title.is_ascii() && lowercase_query.is_ascii() {
        return title
            .as_bytes()
            .get(..lowercase_query.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(lowercase_query.as_bytes()));
    }

    let mut title_chars = title.chars().flat_map(char::to_lowercase);
    for query_char in lowercase_query.chars() {
        if title_chars.next() != Some(query_char) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[Option<&str>] = &[
        None,
        Some("Apple"),
        None,
        Some("Review"),
        Some("Rename"),
        Some("Reset"),
        Some("Save"),
        Some("Save As"),
    ];

    fn step(
        typeahead: &mut Typeahead,
        items: &[Option<&str>],
        current: &mut Option<usize>,
        input: &str,
        now: Instant,
    ) -> Option<usize> {
        let matched = typeahead.push(items, *current, input, now, |item| *item);
        if let Some(index) = matched {
            *current = Some(index);
        }
        matched
    }

    #[test]
    fn jumps_to_first_matching_prefix() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(3));
    }

    #[test]
    fn refines_match_as_more_characters_are_typed() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(3));
        assert_eq!(
            step(
                &mut typeahead,
                SAMPLE,
                &mut current,
                "e",
                t0 + Duration::from_millis(100)
            ),
            Some(3)
        );
        assert_eq!(
            step(
                &mut typeahead,
                SAMPLE,
                &mut current,
                "n",
                t0 + Duration::from_millis(200)
            ),
            Some(4)
        );
    }

    #[test]
    fn matches_case_insensitively() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        step(&mut typeahead, SAMPLE, &mut current, "R", t0);
        step(&mut typeahead, SAMPLE, &mut current, "E", t0);
        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "N", t0), Some(4));
    }

    #[test]
    fn resets_query_after_timeout() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        step(&mut typeahead, SAMPLE, &mut current, "r", t0);
        let expired = t0 + DEFAULT_TIMEOUT + Duration::from_millis(1);

        assert!(!typeahead.is_active(expired));
        assert_eq!(
            step(&mut typeahead, SAMPLE, &mut current, "s", expired),
            Some(6)
        );
    }

    #[test]
    fn cycles_on_repeated_character() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(3));
        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(4));
        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(5));
        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "r", t0), Some(3));
    }

    #[test]
    fn prefers_repeated_character_prefix_before_cycling() {
        let items = &[Some("Review"), Some("Rrule"), Some("Rename")];
        let mut typeahead = Typeahead::default();
        let mut current = Some(0);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, items, &mut current, "r", t0), Some(0));
        assert_eq!(step(&mut typeahead, items, &mut current, "r", t0), Some(1));
    }

    #[test]
    fn prefix_only_returns_none_on_miss() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "v", t0), None);
        assert_eq!(current, Some(1));
    }

    #[test]
    fn ignores_leading_whitespace_and_control_characters() {
        let mut typeahead = Typeahead::default();
        let mut current = Some(1);
        let t0 = Instant::now();

        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, " ", t0), None);
        assert_eq!(step(&mut typeahead, SAMPLE, &mut current, "\n", t0), None);
        assert!(!typeahead.is_active(t0));
    }

    #[test]
    fn allows_only_unmodified_and_shift_modifiers() {
        assert!(allows_modifiers(keyboard::Modifiers::empty()));
        assert!(allows_modifiers(keyboard::Modifiers::SHIFT));
        assert!(!allows_modifiers(keyboard::Modifiers::CTRL));
        assert!(!allows_modifiers(keyboard::Modifiers::ALT));
        assert!(!allows_modifiers(keyboard::Modifiers::LOGO));
    }
}
