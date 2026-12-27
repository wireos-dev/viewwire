//! Adds up the turns of a wheel over a layer that asks for wheel events,
//! so that the display sends at most one wheel event for each frame.

use viewwire_protocol::pointer::MAX_MAGNITUDE;
use viewwire_protocol::v1::WheelEvent;
use viewwire_protocol::v1::wheel_event::DeltaMode;

use crate::moves::Modifiers;

/// Turns of a wheel, added up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// The layer that asked for wheel events.
    pub layer: u32,
    /// Where the pointer was at the last turn.
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub mode: DeltaMode,
    pub modifiers: Modifiers,
}

impl Wheel {
    /// Whether `other` can be added to this: over the same layer, in the
    /// same unit, with the same modifiers.
    fn joins(&self, other: &Wheel) -> bool {
        self.layer == other.layer && self.mode == other.mode && self.modifiers == other.modifiers
    }

    pub fn message(&self) -> WheelEvent {
        let Modifiers {
            shift,
            control,
            alt,
            meta,
        } = self.modifiers;
        WheelEvent {
            layer_id: self.layer,
            x: self.x,
            y: self.y,
            delta_x: self.delta_x,
            delta_y: self.delta_y,
            delta_mode: self.mode.into(),
            shift,
            control,
            alt,
            meta,
        }
    }
}

/// The turns not sent yet.
#[derive(Debug, Default)]
pub struct PendingWheel {
    wheel: Option<Wheel>,
}

impl PendingWheel {
    /// Adds a turn to those not sent yet. Returns those, to be sent at
    /// once, if the turn cannot be added to them. Deltas are kept within
    /// the protocol's limits.
    pub fn turned(&mut self, turn: Wheel) -> Option<Wheel> {
        let clamp = |delta: f32| delta.clamp(-MAX_MAGNITUDE, MAX_MAGNITUDE);
        match &mut self.wheel {
            Some(pending) if pending.joins(&turn) => {
                pending.x = turn.x;
                pending.y = turn.y;
                pending.delta_x = clamp(pending.delta_x + turn.delta_x);
                pending.delta_y = clamp(pending.delta_y + turn.delta_y);
                None
            }
            _ => self.wheel.replace(Wheel {
                delta_x: clamp(turn.delta_x),
                delta_y: clamp(turn.delta_y),
                ..turn
            }),
        }
    }

    /// Takes the turns not sent yet.
    pub fn take(&mut self) -> Option<Wheel> {
        self.wheel.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(layer: u32, delta_y: f32) -> Wheel {
        Wheel {
            layer,
            x: 1.0,
            y: 2.0,
            delta_x: 0.0,
            delta_y,
            mode: DeltaMode::Pixel,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn turns_over_one_layer_add_up() {
        let mut pending = PendingWheel::default();
        assert_eq!(pending.turned(turn(3, 10.0)), None);
        let moved = Wheel {
            x: 5.0,
            ..turn(3, -4.0)
        };
        assert_eq!(pending.turned(moved), None);
        let wheel = pending.take().unwrap();
        assert_eq!((wheel.delta_y, wheel.x), (6.0, 5.0));
        assert_eq!(pending.take(), None);
    }

    #[test]
    fn turns_that_differ_are_not_added() {
        let mut pending = PendingWheel::default();
        pending.turned(turn(3, 10.0));
        // Another layer.
        assert_eq!(pending.turned(turn(4, 1.0)), Some(turn(3, 10.0)));
        // Another unit.
        let lines = Wheel {
            mode: DeltaMode::Line,
            ..turn(4, 3.0)
        };
        assert_eq!(pending.turned(lines), Some(turn(4, 1.0)));
        // Other modifiers: a pinch is not a scroll.
        let pinch = Wheel {
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
            ..lines
        };
        assert_eq!(pending.turned(pinch), Some(lines));
        assert_eq!(pending.take(), Some(pinch));
    }

    #[test]
    fn deltas_stay_within_the_protocols_limits() {
        let mut pending = PendingWheel::default();
        pending.turned(turn(3, 9e5));
        pending.turned(turn(3, 9e5));
        let message = pending.take().unwrap().message();
        assert_eq!(message.delta_y, 1e6);
        assert_eq!(viewwire_protocol::pointer::invalid_wheel(&message), None);
    }
}
