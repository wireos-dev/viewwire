//! The limits of a [`TextSizeEvent`], which the display keeps to when it
//! sends one and the app checks when it receives one.

use crate::v1::TextSizeEvent;

/// The largest width, height, or baseline, as for every number in the
/// protocol.
pub const MAX_SIZE: f32 = 1e6;

/// What is wrong with `event`, if it breaks a limit of the protocol. The
/// answer names the field, so that it can be logged.
pub fn invalid(event: &TextSizeEvent) -> Option<&'static str> {
    let valid = |value: f32| (0.0..=MAX_SIZE).contains(&value);
    if event.layer_id == 0 {
        Some("text size without a layer")
    } else if !valid(event.width) || !valid(event.height) {
        Some("text size")
    } else if !valid(event.baseline) || event.baseline > event.height {
        Some("text baseline")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;

    fn event() -> TextSizeEvent {
        TextSizeEvent {
            layer_id: 4,
            width: 120.5,
            height: 18.5,
            baseline: 14.75,
        }
    }

    #[test]
    fn a_text_size_survives_encoding() {
        let decoded = TextSizeEvent::decode(event().encode_to_vec().as_slice()).unwrap();
        assert_eq!(decoded, event());
        assert_eq!(invalid(&decoded), None);
    }

    #[test]
    fn limits_are_enforced() {
        let with = |change: fn(&mut TextSizeEvent)| {
            let mut event = event();
            change(&mut event);
            invalid(&event)
        };
        assert_eq!(with(|e| e.layer_id = 0), Some("text size without a layer"));
        assert_eq!(with(|e| e.width = -1.0), Some("text size"));
        assert_eq!(with(|e| e.width = f32::NAN), Some("text size"));
        assert_eq!(with(|e| e.height = 2e6), Some("text size"));
        assert_eq!(with(|e| e.baseline = f32::INFINITY), Some("text baseline"));
        assert_eq!(with(|e| e.baseline = 19.0), Some("text baseline"));
        // Empty text, or text in a font of size 0, has no size.
        let empty = |e: &mut TextSizeEvent| (e.width, e.height, e.baseline) = (0.0, 0.0, 0.0);
        assert_eq!(with(empty), None);
    }
}
