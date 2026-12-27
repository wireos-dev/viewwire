//! Turns the buttons each pointer holds into presses.
//!
//! Browsers fire `pointerdown` only when a pointer goes from no buttons to
//! some, and `pointerup` only when it goes back to none; a button pressed or
//! released while another is held arrives as `pointermove`. So the presses
//! are found by comparing the buttons that every pointer event reports with
//! what was last seen, whichever event reports them.

use viewwire_protocol::pointer::{MAX_BUTTON, PRIMARY};

/// A button of a pointer that went down or up, numbered as the protocol
/// numbers buttons: 0 the primary, 1 the middle, 2 the secondary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub button: u32,
    pub down: bool,
}

impl Press {
    /// Whether this is the primary button, which goes down and up with
    /// the phases that looks and gesture values follow.
    pub fn is_primary(self) -> bool {
        self.button == PRIMARY
    }
}

/// The buttons each pointer holds, as the protocol's mask: bit n for
/// button n.
#[derive(Debug, Default)]
pub struct Presses {
    held: Vec<(u32, u32)>,
}

impl Presses {
    /// Records that `pointer_id` reports `buttons` held, and returns the
    /// buttons that went down or up since, the lowest first.
    pub fn update(&mut self, pointer_id: u32, buttons: u32) -> Vec<Press> {
        let index = self.held.iter().position(|&(id, _)| id == pointer_id);
        let before = index.map_or(0, |index| self.held[index].1);
        match (index, buttons) {
            (Some(index), 0) => {
                self.held.remove(index);
            }
            (Some(index), _) => self.held[index].1 = buttons,
            (None, 0) => {}
            (None, _) => self.held.push((pointer_id, buttons)),
        }
        let changed = before ^ buttons;
        (0..=MAX_BUTTON)
            .filter(|button| changed & (1 << button) != 0)
            .map(|button| Press {
                button,
                down: buttons & (1 << button) != 0,
            })
            .collect()
    }

    /// The buttons `pointer_id` holds.
    pub fn held(&self, pointer_id: u32) -> u32 {
        self.held
            .iter()
            .find(|&&(id, _)| id == pointer_id)
            .map_or(0, |&(_, buttons)| buttons)
    }

    /// Forgets a pointer whose press the browser cancelled.
    pub fn cancel(&mut self, pointer_id: u32) {
        self.held.retain(|&(id, _)| id != pointer_id);
    }
}

/// A `PointerEvent.buttons` value of the W3C, whose bits are the primary,
/// the secondary, the middle, back, forward, and the eraser, as the
/// protocol's mask, whose bits follow `PointerEvent.button`: the primary,
/// the middle, the secondary, and the rest in the same order.
pub fn buttons_from_web(buttons: u16) -> u32 {
    let buttons = u32::from(buttons);
    let (secondary, middle) = (buttons & 2, buttons & 4);
    (buttons & !6) | (secondary << 1) | (middle >> 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: u16 = 1;
    const RIGHT: u16 = 2;
    const MIDDLE: u16 = 4;

    fn press(button: u32, down: bool) -> Vec<Press> {
        vec![Press { button, down }]
    }

    fn update(presses: &mut Presses, pointer_id: u32, web: u16) -> Vec<Press> {
        presses.update(pointer_id, buttons_from_web(web))
    }

    #[test]
    fn web_buttons_are_numbered_as_the_protocol_numbers_them() {
        assert_eq!(buttons_from_web(LEFT), 1);
        assert_eq!(buttons_from_web(MIDDLE), 2);
        assert_eq!(buttons_from_web(RIGHT), 4);
        // Back, forward, and the eraser keep their bits.
        assert_eq!(buttons_from_web(8 | 16 | 32), 8 | 16 | 32);
        assert_eq!(buttons_from_web(LEFT | RIGHT | MIDDLE), 7);
    }

    #[test]
    fn each_button_presses_whatever_else_is_held() {
        let mut presses = Presses::default();
        // Left down, right down, left up, right up: the left's release comes
        // as a move while the right is held.
        assert_eq!(update(&mut presses, 1, LEFT), press(0, true));
        assert_eq!(update(&mut presses, 1, LEFT | RIGHT), press(2, true));
        assert_eq!(update(&mut presses, 1, RIGHT), press(0, false));
        assert_eq!(presses.held(1), 4);
        assert_eq!(update(&mut presses, 1, 0), press(2, false));
        assert_eq!(presses.held(1), 0);
        // Nothing changed, nothing pressed.
        assert_eq!(update(&mut presses, 1, 0), vec![]);
        // Two at once, the lowest first.
        assert_eq!(
            update(&mut presses, 1, MIDDLE | LEFT),
            vec![
                Press {
                    button: 0,
                    down: true
                },
                Press {
                    button: 1,
                    down: true
                }
            ]
        );
        assert!(update(&mut presses, 1, MIDDLE)[0] == press(0, false)[0]);
        assert!(!press(1, true)[0].is_primary());
    }

    #[test]
    fn pointers_press_independently() {
        let mut presses = Presses::default();
        assert_eq!(update(&mut presses, 1, LEFT), press(0, true));
        assert_eq!(update(&mut presses, 2, LEFT), press(0, true));
        assert_eq!(update(&mut presses, 1, 0), press(0, false));
        assert_eq!(update(&mut presses, 2, LEFT), vec![]);
    }

    #[test]
    fn a_cancelled_press_does_not_end_in_an_up() {
        let mut presses = Presses::default();
        update(&mut presses, 1, LEFT);
        presses.cancel(1);
        assert_eq!(update(&mut presses, 1, 0), vec![]);
        assert_eq!(update(&mut presses, 1, LEFT), press(0, true));
    }
}
