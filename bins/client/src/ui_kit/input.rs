//! Reusable single-line text (`TextField`) and bounded integer (`NumberField`) input buffers.
//!
//! Pure data structures independent of Bevy UI nodes, usable inside both `ModalPrompt`
//! and inline UI fields (shop quantities, trade silver, KTC cart, minimap coordinates).

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::{ButtonInput, KeyCode};

/// Result of feeding one [`KeyboardInput`] event into [`TextField`] or [`NumberField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputOutcome {
    Unchanged,
    Changed,
    Submit,
    Cancel,
}

/// Truncate a single-line string cleanly on a UTF-8 character boundary to at most `max_bytes`.
/// Replaces `\r`/`\n` with spaces and trims outer whitespace.
pub fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> String {
    let cleaned = input.replace(['\r', '\n'], " ");
    let trimmed = cleaned.trim();
    if trimmed.len() <= max_bytes {
        return trimmed.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    trimmed[..end].to_string()
}

/// Single-line UTF-8 text input buffer with byte/character limits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextField {
    pub value: String,
    pub max_bytes: usize,
    pub max_chars: usize,
    pub allow_spaces: bool,
}

impl Default for TextField {
    fn default() -> Self {
        Self::new()
    }
}

impl TextField {
    pub fn new() -> Self {
        Self {
            value: String::new(),
            max_bytes: usize::MAX,
            max_chars: usize::MAX,
            allow_spaces: true,
        }
    }

    pub fn with_initial(mut self, text: impl Into<String>) -> Self {
        self.value.clear();
        self.push_str(&text.into());
        self
    }

    pub fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self.enforce_limits();
        self
    }

    pub fn with_max_chars(mut self, max_chars: usize) -> Self {
        self.max_chars = max_chars;
        self.enforce_limits();
        self
    }

    pub fn with_allow_spaces(mut self, allow_spaces: bool) -> Self {
        self.allow_spaces = allow_spaces;
        if !allow_spaces {
            self.value.retain(|c| !c.is_whitespace());
        }
        self
    }

    fn enforce_limits(&mut self) {
        let mut kept = String::with_capacity(self.value.len().min(self.max_bytes));
        let mut chars = 0usize;
        for ch in self.value.chars() {
            if ch.is_control() || (!self.allow_spaces && ch.is_whitespace()) {
                continue;
            }
            if chars + 1 > self.max_chars || kept.len() + ch.len_utf8() > self.max_bytes {
                break;
            }
            kept.push(ch);
            chars += 1;
        }
        self.value = kept;
    }

    pub fn push_char(&mut self, ch: char) -> bool {
        if ch.is_control() || (!self.allow_spaces && ch.is_whitespace()) {
            return false;
        }
        if self.value.chars().count() >= self.max_chars {
            return false;
        }
        if self.value.len().saturating_add(ch.len_utf8()) > self.max_bytes {
            return false;
        }
        self.value.push(ch);
        true
    }

    pub fn push_str(&mut self, s: &str) -> bool {
        let mut changed = false;
        for ch in s.chars() {
            if self.push_char(ch) {
                changed = true;
            }
        }
        changed
    }

    pub fn pop(&mut self) -> bool {
        self.value.pop().is_some()
    }

    pub fn clear(&mut self) {
        self.value.clear();
    }

    pub fn trimmed(&self) -> &str {
        self.value.trim()
    }

    pub fn display_with_caret(&self, focused: bool) -> String {
        if focused {
            format!("{}_", self.value)
        } else {
            self.value.clone()
        }
    }

    pub fn handle_key(&mut self, ev: &KeyboardInput) -> InputOutcome {
        self.handle_key_filtered(ev, |_| true)
    }

    /// Process one [`KeyboardInput`] event, keeping only typed characters accepted by `allow_char`.
    pub fn handle_key_filtered(
        &mut self,
        ev: &KeyboardInput,
        mut allow_char: impl FnMut(char) -> bool,
    ) -> InputOutcome {
        if ev.state != ButtonState::Pressed {
            return InputOutcome::Unchanged;
        }
        match &ev.logical_key {
            Key::Enter => InputOutcome::Submit,
            Key::Escape => InputOutcome::Cancel,
            Key::Backspace => {
                if self.pop() {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            Key::Space => {
                if allow_char(' ') && self.push_char(' ') {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            _ => {
                let text = ev.text.as_deref().or_else(|| match &ev.logical_key {
                    Key::Character(s) => Some(s.as_str()),
                    _ => None,
                });
                let mut changed = false;
                if let Some(s) = text {
                    for ch in s.chars().filter(|&c| allow_char(c)) {
                        if self.push_char(ch) {
                            changed = true;
                        }
                    }
                }
                if changed {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
        }
    }
}

/// Bounded non-negative integer input buffer (`[min, max]`).
///
/// Tracks `pristine` so typing a digit immediately after opening replaces a default/initial
/// value (e.g. typing `25` into a `1..=500` box yields `25`, not `125`), while `Enter`
/// submits the initial value as-is and `Backspace` edits digit-by-digit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberField {
    pub min: i64,
    pub max: i64,
    pub raw: String,
    pristine: bool,
    max_digits: Option<usize>,
}

impl NumberField {
    pub fn new(min: i64, max: i64) -> Self {
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        Self {
            min,
            max,
            raw: String::new(),
            pristine: true,
            max_digits: None,
        }
    }

    pub fn with_initial(mut self, value: i64) -> Self {
        self.set_value(value);
        self.pristine = true;
        self
    }

    /// Initialize with `value` ready for direct appending (`pristine = false`).
    pub fn with_value(mut self, value: i64) -> Self {
        self.set_value(value);
        self
    }

    /// Initialize from an existing raw digit draft (`pristine = false`), preserving empty drafts.
    pub fn with_raw(mut self, raw: impl Into<String>) -> Self {
        self.raw = raw.into();
        self.pristine = false;
        self
    }

    /// Restrict the maximum number of digits accepted by [`Self::push_digit`] (e.g. `MaxLen=2`).
    pub fn with_max_digits(mut self, max_digits: usize) -> Self {
        self.max_digits = Some(max_digits.max(1));
        self
    }

    /// Update the upper bound cleanly (e.g. when player cash changes mid-edit).
    pub fn set_max_bound(&mut self, max: i64) {
        self.max = max.max(self.min);
        if !self.raw.is_empty() {
            let v = self.value();
            self.raw = v.to_string();
        }
    }

    pub fn value(&self) -> i64 {
        if self.raw.is_empty() {
            return 0i64.clamp(self.min, self.max);
        }
        self.raw
            .parse::<i64>()
            .unwrap_or(self.max)
            .clamp(self.min, self.max)
    }

    pub fn set_value(&mut self, value: i64) {
        let v = value.clamp(self.min, self.max);
        self.raw = v.to_string();
        self.pristine = false;
    }

    pub fn step(&mut self, delta: i64) -> bool {
        let prev = self.value();
        let next = prev.saturating_add(delta).clamp(self.min, self.max);
        self.set_value(next);
        next != prev
    }

    pub fn set_min(&mut self) -> bool {
        let prev = self.value();
        self.set_value(self.min);
        self.value() != prev
    }

    pub fn set_max(&mut self) -> bool {
        let prev = self.value();
        self.set_value(self.max);
        self.value() != prev
    }

    pub fn push_digit(&mut self, ch: char) -> bool {
        if !ch.is_ascii_digit() {
            return false;
        }
        if let Some(limit) = self.max_digits {
            if !self.pristine && self.raw != "0" && self.raw.len() >= limit {
                return false;
            }
        }
        let digit = (ch as u8 - b'0') as i64;
        let current = if self.pristine || self.raw.is_empty() {
            0i64
        } else {
            self.raw.parse::<i64>().unwrap_or(self.max)
        };
        let next = current
            .saturating_mul(10)
            .saturating_add(digit)
            .min(self.max);
        let next_raw = next.to_string();
        let changed = self.pristine || self.raw != next_raw;
        self.pristine = false;
        self.raw = next_raw;
        changed
    }

    pub fn pop(&mut self) -> bool {
        self.pristine = false;
        self.raw.pop().is_some()
    }

    pub fn display_with_caret(&self, focused: bool) -> String {
        let text = if self.raw.is_empty() {
            self.value().to_string()
        } else {
            self.raw.clone()
        };
        if focused {
            format!("{text}_")
        } else {
            text
        }
    }

    pub fn handle_key(&mut self, ev: &KeyboardInput) -> InputOutcome {
        if ev.state != ButtonState::Pressed {
            return InputOutcome::Unchanged;
        }
        match &ev.logical_key {
            Key::Enter => InputOutcome::Submit,
            Key::Escape => InputOutcome::Cancel,
            Key::Backspace => {
                if self.pop() {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            Key::ArrowUp => {
                if self.step(1) {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            Key::ArrowDown => {
                if self.step(-1) {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
            _ => {
                let text = ev.text.as_deref().or_else(|| match &ev.logical_key {
                    Key::Character(s) => Some(s.as_str()),
                    _ => None,
                });
                let mut changed = false;
                if let Some(s) = text {
                    for ch in s.chars() {
                        if self.push_digit(ch) {
                            changed = true;
                        }
                    }
                }
                if changed {
                    InputOutcome::Changed
                } else {
                    InputOutcome::Unchanged
                }
            }
        }
    }

    /// Apply digit/backspace/arrow presses from [`ButtonInput<KeyCode>`] (for systems without `KeyboardInput`).
    pub fn apply_keycodes(&mut self, keys: &ButtonInput<KeyCode>) -> InputOutcome {
        const DIGITS: [(KeyCode, char); 20] = [
            (KeyCode::Digit0, '0'), (KeyCode::Numpad0, '0'),
            (KeyCode::Digit1, '1'), (KeyCode::Numpad1, '1'),
            (KeyCode::Digit2, '2'), (KeyCode::Numpad2, '2'),
            (KeyCode::Digit3, '3'), (KeyCode::Numpad3, '3'),
            (KeyCode::Digit4, '4'), (KeyCode::Numpad4, '4'),
            (KeyCode::Digit5, '5'), (KeyCode::Numpad5, '5'),
            (KeyCode::Digit6, '6'), (KeyCode::Numpad6, '6'),
            (KeyCode::Digit7, '7'), (KeyCode::Numpad7, '7'),
            (KeyCode::Digit8, '8'), (KeyCode::Numpad8, '8'),
            (KeyCode::Digit9, '9'), (KeyCode::Numpad9, '9'),
        ];
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
            return InputOutcome::Submit;
        }
        if keys.just_pressed(KeyCode::Escape) {
            return InputOutcome::Cancel;
        }
        let mut changed = false;
        for (kc, ch) in DIGITS {
            if keys.just_pressed(kc) && self.push_digit(ch) {
                changed = true;
            }
        }
        if keys.just_pressed(KeyCode::Backspace) && self.pop() {
            changed = true;
        }
        if keys.just_pressed(KeyCode::ArrowUp) && self.step(1) {
            changed = true;
        }
        if keys.just_pressed(KeyCode::ArrowDown) && self.step(-1) {
            changed = true;
        }
        if changed {
            InputOutcome::Changed
        } else {
            InputOutcome::Unchanged
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::Entity;
    use bevy::prelude::KeyCode;

    fn key_event(logical_key: Key) -> KeyboardInput {
        KeyboardInput {
            key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn text_field_handles_vietnamese_utf8_limits_and_keys() {
        let mut tf = TextField::new().with_max_bytes(10).with_max_chars(6);
        assert_eq!(tf.handle_key(&key_event(Key::Character("Đ".into()))), InputOutcome::Changed);
        assert_eq!(tf.handle_key(&key_event(Key::Character("ồ".into()))), InputOutcome::Changed);
        assert_eq!(tf.handle_key(&key_event(Key::Space)), InputOutcome::Changed);
        assert_eq!(tf.handle_key(&key_event(Key::Character("HK".into()))), InputOutcome::Changed);
        assert_eq!(tf.value, "Đồ HK"); // bytes: 2 + 3 + 1 + 2 = 8 bytes, 5 chars

        // Multi-byte Vietnamese char (3 bytes) would exceed 10 bytes -> rejected cleanly.
        assert_eq!(tf.handle_key(&key_event(Key::Character("ệ".into()))), InputOutcome::Unchanged);
        // 1-byte ASCII char fits within both 10 bytes and 6 chars.
        assert_eq!(tf.handle_key(&key_event(Key::Character("1".into()))), InputOutcome::Changed);
        assert_eq!(tf.value, "Đồ HK1");
        // Now at 6 chars -> another char rejected.
        assert_eq!(tf.handle_key(&key_event(Key::Character("2".into()))), InputOutcome::Unchanged);

        // Backspace, Enter, Escape
        assert_eq!(tf.handle_key(&key_event(Key::Backspace)), InputOutcome::Changed);
        assert_eq!(tf.value, "Đồ HK");
        assert_eq!(tf.handle_key(&key_event(Key::Enter)), InputOutcome::Submit);
        assert_eq!(tf.handle_key(&key_event(Key::Escape)), InputOutcome::Cancel);
    }

    #[test]
    fn truncate_utf8_bytes_preserves_valid_vietnamese_boundaries() {
        let s = "đ".repeat(200); // 400 bytes
        let cut = truncate_utf8_bytes(&s, 255);
        assert!(cut.len() <= 255);
        assert_eq!(cut.len(), 254);
        assert!(std::str::from_utf8(cut.as_bytes()).is_ok());

        assert_eq!(truncate_utf8_bytes("  Ban\nkiem\r\nvang  ", 255), "Ban kiem  vang");
    }

    #[test]
    fn number_field_clamps_steps_and_ignores_non_digits() {
        let mut nf = NumberField::new(1, 500);
        assert_eq!(nf.value(), 1);

        // Non-digit ignored
        assert_eq!(nf.handle_key(&key_event(Key::Character("a".into()))), InputOutcome::Unchanged);
        // Type 25
        assert_eq!(nf.handle_key(&key_event(Key::Character("2".into()))), InputOutcome::Changed);
        assert_eq!(nf.handle_key(&key_event(Key::Character("5".into()))), InputOutcome::Changed);
        assert_eq!(nf.value(), 25);

        // Typing another '9' -> 259; another '9' -> clamped to 500
        assert_eq!(nf.handle_key(&key_event(Key::Character("9".into()))), InputOutcome::Changed);
        assert_eq!(nf.value(), 259);
        assert_eq!(nf.handle_key(&key_event(Key::Character("9".into()))), InputOutcome::Changed);
        assert_eq!(nf.value(), 500);

        // Step down/up and min/max
        assert_eq!(nf.handle_key(&key_event(Key::ArrowDown)), InputOutcome::Changed);
        assert_eq!(nf.value(), 499);
        assert!(nf.set_max());
        assert_eq!(nf.value(), 500);
        assert!(nf.set_min());
        assert_eq!(nf.value(), 1);

        // Backspace to empty falls back to min (1)
        assert_eq!(nf.handle_key(&key_event(Key::Backspace)), InputOutcome::Changed);
        assert_eq!(nf.value(), 1);
        assert_eq!(nf.handle_key(&key_event(Key::Enter)), InputOutcome::Submit);
        assert_eq!(nf.handle_key(&key_event(Key::Escape)), InputOutcome::Cancel);
    }

    #[test]
    fn number_field_max_digits_with_value_and_keycodes() {
        // KTC / Split style: existing value appends up to 2 digits, 3rd digit ignored
        let mut nf = NumberField::new(0, 99).with_value(1).with_max_digits(2);
        assert_eq!(nf.handle_key(&key_event(Key::Character("5".into()))), InputOutcome::Changed);
        assert_eq!(nf.value(), 15);
        assert_eq!(nf.handle_key(&key_event(Key::Character("7".into()))), InputOutcome::Unchanged);
        assert_eq!(nf.value(), 15);

        // ButtonInput<KeyCode> path used by ShopConfirm
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Backspace);
        assert_eq!(nf.apply_keycodes(&keys), InputOutcome::Changed);
        assert_eq!(nf.value(), 1);
        keys.clear();
        keys.press(KeyCode::Digit8);
        assert_eq!(nf.apply_keycodes(&keys), InputOutcome::Changed);
        assert_eq!(nf.value(), 18);

        // Filtered TextField path used by minimap coord input
        let mut coord = TextField::new().with_max_chars(24);
        assert_eq!(
            coord.handle_key_filtered(&key_event(Key::Character("478,x999".into())), |c| {
                c.is_ascii_digit() || matches!(c, ' ' | ',' | '/' | '-' | '(' | ')')
            }),
            InputOutcome::Changed
        );
        assert_eq!(coord.value, "478,999");
    }
}
