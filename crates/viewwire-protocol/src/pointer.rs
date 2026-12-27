//! The limits of a [`PointerEvent`]'s buttons and of a [`WheelEvent`],
//! which the display keeps to when it sends one and the app checks when
//! it receives one, and the numbers of the buttons.

use crate::v1::pointer_event::Phase;
use crate::v1::{PointerEvent, WheelEvent};

/// The primary button: the left mouse button, a touch, a pen's contact.
pub const PRIMARY: u32 = 0;
/// The middle button, or the wheel pressed.
pub const MIDDLE: u32 = 1;
/// The secondary button: the right mouse button, a pen's barrel button.
pub const SECONDARY: u32 = 2;
/// The button that goes back, on a mouse that has one.
pub const BACK: u32 = 3;
/// The button that goes forward, on a mouse that has one.
pub const FORWARD: u32 = 4;
/// A pen's eraser.
pub const ERASER: u32 = 5;

/// The highest number of a button, so that each has a bit of `buttons`.
pub const MAX_BUTTON: u32 = 31;

/// The largest position or delta of a wheel, as for every number in the
/// protocol.
pub const MAX_MAGNITUDE: f32 = 1e6;

/// What is wrong with `event`'s button, if it breaks a limit of the
/// protocol: above [`MAX_BUTTON`], or a number other than 0 with any
/// phase but `PHASE_BUTTON_DOWN` and `PHASE_BUTTON_UP`, or 0 with them.
/// A phase this version does not know, from a newer display, may have
/// any button up to the highest. Its position, checked elsewhere, is not
/// looked at. The answer names the field, so that it can be logged.
pub fn invalid_button(event: &PointerEvent) -> Option<&'static str> {
    let known = Phase::try_from(event.phase).is_ok_and(|phase| phase != Phase::Unspecified);
    let other = matches!(event.phase(), Phase::ButtonDown | Phase::ButtonUp);
    let mismatched = known && other != (event.button != PRIMARY);
    if event.button > MAX_BUTTON || mismatched {
        Some("pointer button")
    } else {
        None
    }
}

/// What is wrong with `event`, if it breaks a limit of the protocol. The
/// answer names the field, so that it can be logged.
pub fn invalid_wheel(event: &WheelEvent) -> Option<&'static str> {
    let valid = |value: f32| value.is_finite() && value.abs() <= MAX_MAGNITUDE;
    if event.layer_id == 0 {
        Some("wheel without a layer")
    } else if !valid(event.x) || !valid(event.y) {
        Some("wheel position")
    } else if !valid(event.delta_x) || !valid(event.delta_y) {
        Some("wheel delta")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;
    use crate::v1::wheel_event::DeltaMode;

    fn wheel() -> WheelEvent {
        WheelEvent {
            layer_id: 4,
            x: 10.0,
            y: 20.0,
            delta_x: 0.0,
            delta_y: -3.0,
            delta_mode: DeltaMode::Line.into(),
            shift: true,
            control: false,
            alt: false,
            meta: true,
        }
    }

    #[test]
    fn a_wheel_survives_encoding() {
        let decoded = WheelEvent::decode(wheel().encode_to_vec().as_slice()).unwrap();
        assert_eq!(decoded, wheel());
        assert_eq!(invalid_wheel(&decoded), None);
    }

    #[test]
    fn wheel_limits_are_enforced() {
        let with = |change: fn(&mut WheelEvent)| {
            let mut event = wheel();
            change(&mut event);
            invalid_wheel(&event)
        };
        assert_eq!(with(|e| e.layer_id = 0), Some("wheel without a layer"));
        assert_eq!(with(|e| e.x = f32::NAN), Some("wheel position"));
        assert_eq!(with(|e| e.y = -2e6), Some("wheel position"));
        assert_eq!(with(|e| e.delta_x = f32::INFINITY), Some("wheel delta"));
        assert_eq!(with(|e| e.delta_y = 1e7), Some("wheel delta"));
        assert_eq!(with(|e| e.delta_y = -1e6), None);
    }

    #[test]
    fn a_button_goes_with_its_phase() {
        let with = |phase: Phase, button: u32| {
            let event = PointerEvent {
                phase: phase.into(),
                button,
                ..Default::default()
            };
            invalid_button(&event)
        };
        assert_eq!(with(Phase::Down, PRIMARY), None);
        assert_eq!(with(Phase::Move, PRIMARY), None);
        assert_eq!(with(Phase::ButtonDown, SECONDARY), None);
        assert_eq!(with(Phase::ButtonUp, MAX_BUTTON), None);
        assert_eq!(with(Phase::Down, SECONDARY), Some("pointer button"));
        assert_eq!(with(Phase::ButtonDown, PRIMARY), Some("pointer button"));
        assert_eq!(with(Phase::ButtonUp, 32), Some("pointer button"));
        // A phase from a newer display.
        let newer = |button| PointerEvent {
            phase: 99,
            button,
            ..Default::default()
        };
        assert_eq!(invalid_button(&newer(SECONDARY)), None);
        assert_eq!(invalid_button(&newer(32)), Some("pointer button"));
    }
}
