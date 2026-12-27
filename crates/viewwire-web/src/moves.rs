//! Coalesces pointer movement, so that the display reports at most one
//! movement per pointer for each frame, with the latest position, buttons,
//! and modifiers.

/// The modifier keys held during a pointer event or a wheel's turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

/// A pointer's movement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub pointer_id: u32,
    pub x: f32,
    pub y: f32,
    /// The buttons held, as the protocol's mask.
    pub buttons: u32,
    pub modifiers: Modifiers,
}

/// Movements seen since they were last sent, at most one per pointer.
#[derive(Debug, Default)]
pub struct PendingMoves {
    /// In the order the pointers first moved.
    moves: Vec<Move>,
}

impl PendingMoves {
    /// Records that a pointer moved, replacing any earlier movement of it
    /// that was not sent yet.
    pub fn moved(&mut self, movement: Move) {
        let pointer_id = movement.pointer_id;
        match self.moves.iter_mut().find(|m| m.pointer_id == pointer_id) {
            Some(pending) => *pending = movement,
            None => self.moves.push(movement),
        }
    }

    /// Takes a pointer's pending movement, so that it can be sent before a
    /// press of the same pointer and is not reported after it.
    pub fn take(&mut self, pointer_id: u32) -> Option<Move> {
        let index = self.moves.iter().position(|m| m.pointer_id == pointer_id)?;
        Some(self.moves.remove(index))
    }

    /// Takes every pending movement.
    pub fn drain(&mut self) -> std::vec::Drain<'_, Move> {
        self.moves.drain(..)
    }

    /// The pending movements, without taking them.
    pub fn pending(&self) -> &[Move] {
        &self.moves
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pointer_id: u32, x: f32, y: f32) -> Move {
        Move {
            pointer_id,
            x,
            y,
            buttons: 0,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn keeps_only_the_latest_movement_of_each_pointer() {
        let mut moves = PendingMoves::default();
        moves.moved(at(1, 0.0, 0.0));
        moves.moved(at(2, 5.0, 5.0));
        let shifted = Move {
            buttons: 4,
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            ..at(1, 3.0, 4.0)
        };
        moves.moved(shifted);
        assert_eq!(
            moves.drain().collect::<Vec<_>>(),
            vec![shifted, at(2, 5.0, 5.0)]
        );
        assert!(moves.is_empty());
    }

    #[test]
    fn a_press_takes_its_own_pointers_movement() {
        let mut moves = PendingMoves::default();
        moves.moved(at(1, 1.0, 2.0));
        moves.moved(at(2, 5.0, 5.0));
        assert_eq!(moves.take(1), Some(at(1, 1.0, 2.0)));
        assert_eq!(moves.take(1), None);
        assert_eq!(moves.drain().collect::<Vec<_>>(), vec![at(2, 5.0, 5.0)]);
    }
}
