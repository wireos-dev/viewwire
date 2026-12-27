//! The limits of a [`KeyEvent`], which the display keeps to when it sends
//! one and the app checks when it receives one.

use crate::v1::{KeyEvent, key_event::Phase};

/// The most bytes of `KeyEvent.code`.
pub const MAX_CODE_BYTES: usize = 32;
/// The most bytes of `KeyEvent.key`.
pub const MAX_KEY_BYTES: usize = 64;
/// The most bytes of `KeyEvent.text`.
pub const MAX_TEXT_BYTES: usize = 64;

/// What is wrong with `event`, if it breaks a limit of the protocol. The
/// answer names the field and never quotes it, so that it can be logged.
///
/// An event with a phase this version does not know breaks none: the
/// receiver ignores it.
pub fn invalid(event: &KeyEvent) -> Option<&'static str> {
    let code = &event.code;
    if event.layer_id == 0 {
        Some("key event without a layer")
    } else if code.len() > MAX_CODE_BYTES || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Some("key code")
    } else if event.key.is_empty() || !is_text(&event.key, MAX_KEY_BYTES) {
        Some("key value")
    } else if !is_text(&event.text, MAX_TEXT_BYTES) {
        Some("key text")
    } else if event.phase() == Phase::Up && (event.repeat || !event.text.is_empty()) {
        Some("key up that repeats or enters text")
    } else {
        None
    }
}

/// Whether `text` is at most `max` bytes without control characters.
fn is_text(text: &str, max: usize) -> bool {
    text.len() <= max && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;

    fn down(key: &str, text: &str) -> KeyEvent {
        KeyEvent {
            phase: Phase::Down.into(),
            layer_id: 7,
            code: "KeyA".into(),
            key: key.into(),
            text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_key_event_survives_encoding() {
        let event = KeyEvent {
            shift: true,
            control: true,
            alt: true,
            meta: true,
            repeat: true,
            ..down("é", "é")
        };
        let decoded = KeyEvent::decode(event.encode_to_vec().as_slice()).unwrap();
        assert_eq!(decoded, event);
        assert_eq!(invalid(&decoded), None);
    }

    #[test]
    fn named_keys_and_unknown_codes_are_valid() {
        let mut event = down("ArrowUp", "");
        event.code = String::new();
        assert_eq!(invalid(&event), None);
        let up = KeyEvent {
            phase: Phase::Up.into(),
            ..down("a", "")
        };
        assert_eq!(invalid(&up), None);
    }

    #[test]
    fn limits_are_enforced() {
        let with = |change: fn(&mut KeyEvent)| {
            let mut event = down("a", "a");
            change(&mut event);
            invalid(&event)
        };
        assert_eq!(with(|e| e.layer_id = 0), Some("key event without a layer"));
        assert_eq!(with(|e| e.code = "Key A".into()), Some("key code"));
        assert_eq!(with(|e| e.code = "A".repeat(33)), Some("key code"));
        assert_eq!(with(|e| e.code = "A".repeat(32)), None);
        assert_eq!(with(|e| e.key = String::new()), Some("key value"));
        assert_eq!(with(|e| e.key = "a".repeat(65)), Some("key value"));
        assert_eq!(with(|e| e.key = "\u{1b}".into()), Some("key value"));
        assert_eq!(with(|e| e.key = "a".repeat(64)), None);
        assert_eq!(with(|e| e.text = "\r".into()), Some("key text"));
        assert_eq!(with(|e| e.text = "\u{9b}".into()), Some("key text"));
        assert_eq!(with(|e| e.text = "é".repeat(33)), Some("key text"));
        assert_eq!(with(|e| e.text = "é".repeat(32)), None);
    }

    #[test]
    fn an_up_neither_repeats_nor_enters_text() {
        let up = |change: fn(&mut KeyEvent)| {
            let mut event = down("a", "");
            event.phase = Phase::Up.into();
            change(&mut event);
            invalid(&event)
        };
        assert!(up(|e| e.repeat = true).is_some());
        assert!(up(|e| e.text = "a".into()).is_some());
        // A phase from a newer version is for the receiver to ignore.
        assert_eq!(up(|e| e.phase = 99), None);
    }
}
