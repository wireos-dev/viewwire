//! The limits of a text field and of a [`TextFieldEvent`], which both
//! ends keep to.

use crate::v1::TextFieldEvent;

/// The most bytes of a text field's value, as the app sets it and as the
/// display reports it.
pub const MAX_VALUE_BYTES: usize = 1 << 20;
/// The most bytes of a text field's placeholder.
pub const MAX_PLACEHOLDER_BYTES: usize = 1024;
/// The largest padding of a text field, in logical pixels.
pub const MAX_PADDING: f32 = 10_000.0;

/// What is wrong with `event`, if it breaks a limit of the protocol. The
/// answer names the field and never quotes it, so that it can be logged.
///
/// An event of a kind this version does not know breaks none: the
/// receiver ignores it.
pub fn invalid(event: &TextFieldEvent) -> Option<&'static str> {
    if event.layer_id == 0 {
        return Some("text field layer");
    }
    if event.value.len() > MAX_VALUE_BYTES {
        return Some("text field value");
    }
    if event.selection_start > event.selection_end {
        return Some("text field selection");
    }
    // Counting is linear: only when the end could be past the text.
    let end = event.selection_end as usize;
    if end > event.value.len() / 4 && end > event.value.chars().count() {
        return Some("text field selection");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;
    use crate::v1::text_field_event::Kind;

    fn change(value: &str, start: u32, end: u32) -> TextFieldEvent {
        TextFieldEvent {
            layer_id: 4,
            kind: Kind::Change.into(),
            value: value.into(),
            revision: 2,
            selection_start: start,
            selection_end: end,
        }
    }

    #[test]
    fn an_event_survives_encoding() {
        let event = change("你好 world", 2, 2);
        let decoded = TextFieldEvent::decode(event.encode_to_vec().as_slice()).unwrap();
        assert_eq!(decoded, event);
        assert_eq!(invalid(&decoded), None);
    }

    #[test]
    fn limits_are_enforced() {
        assert_eq!(invalid(&change("你好", 0, 2)), None);
        assert_eq!(invalid(&change("你好", 0, 3)), Some("text field selection"));
        assert_eq!(invalid(&change("abc", 2, 1)), Some("text field selection"));
        let none = TextFieldEvent {
            layer_id: 0,
            ..change("", 0, 0)
        };
        assert_eq!(invalid(&none), Some("text field layer"));
        let long = "a".repeat(MAX_VALUE_BYTES + 1);
        assert_eq!(invalid(&change(&long, 0, 0)), Some("text field value"));
        let most = "a".repeat(MAX_VALUE_BYTES);
        assert_eq!(invalid(&change(&most, 9, 9)), None);
    }
}
