//! Keys typed while the keyboard focus moves, held until it lands.
//!
//! A press on the canvas takes the browser's focus from a text field's
//! control at once, and the app answers the press a round trip later,
//! often by giving the field the focus back, as Notes does when a tool
//! of its toolbar is tapped, or by focusing another layer. Keys typed in
//! between have nowhere to go: the page's own element has the browser's
//! focus, and no layer the app's. A person who taps Bold and goes on
//! typing would lose the first letters, and an Enter typed before the
//! command arrives would end the line before the command styles it.
//!
//! So for a while after a press, the keys that type text or edit it are
//! held instead, while no layer but a text field may take them, until
//! the app gives a layer the focus, and then they are typed, in order,
//! where it landed: into a field's control, after the commands that came
//! with the focus, or to a layer that takes keys, as key events. If the
//! app focuses nothing before the while is over, the keys are dropped,
//! as they were before. A field's control that takes the browser's focus
//! counts as the answer too, as when the user presses it.
//!
//! A focus answers every press that came before it, and lets go of the
//! keys typed until it came; a press after it holds the keys typed after
//! that press for the next answer. The display cannot tell which press
//! the app answered: two tools tapped before the first is answered, with
//! keys typed between them, have those keys typed after the first tool's
//! command, and the second command, which comes later, applies after
//! them.

/// The least time, in milliseconds after a press, that keys are held for
/// the app to give a layer the focus. Picked: an app answers a tap
/// within one round trip and its own handling, which on a slow device
/// is seconds (Chromium drawing in software took over 3 s in
/// `scripts/test-rich-text.py` of WireOS), and keys typed after a press
/// that focuses nothing are held no longer than a person would wait for
/// them to show.
pub const HOLD_MS: f64 = 5000.0;

/// How many round trips, at least, keys are held for after a press, on
/// a connection slow enough that they take longer than [`HOLD_MS`].
/// Picked: a round trip for the press and the app's answer, and as much
/// again for the variation of a mobile network's.
pub const HOLD_ROUND_TRIPS: f64 = 2.0;

/// How long keys are held after a press, in milliseconds, given the
/// median round trip, if one is known.
pub fn hold_for(round_trip: Option<f64>) -> f64 {
    round_trip.map_or(HOLD_MS, |round_trip| {
        HOLD_MS.max(HOLD_ROUND_TRIPS * round_trip)
    })
}

/// A key held: its W3C `key` and `code` values, the text it enters, and
/// whether Shift was held, the one modifier a held key may have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldKey {
    pub key: String,
    pub code: String,
    pub text: String,
    pub shift: bool,
}

/// Whether a key may be held: one that types text, or Enter, Backspace,
/// or Delete, which edit it, without Control, Alt, or Meta. A shortcut, a
/// key that moves the caret, and a modifier alone are not: what they do
/// depends on where the focus is when they are pressed, and a late one
/// would do something else. `text` is what the key enters (see
/// [`crate::keys::text`]).
pub fn holds(key: &str, text: &str, control: bool, alt: bool, meta: bool) -> bool {
    !text.is_empty()
        || (!control && !alt && !meta && matches!(key, "Enter" | "Backspace" | "Delete"))
}

/// The keys held, and until when.
#[derive(Debug, Default)]
pub struct HeldKeys {
    /// When the holding ends, in milliseconds, if it has begun.
    until: Option<f64>,
    /// Whether a press waits for the app's answer.
    pending: bool,
    /// The keys held, oldest first.
    keys: Vec<HeldKey>,
    /// How many of the oldest keys an answer has let go of, which wait
    /// for the frame that lands the focus: a press after the answer holds
    /// the keys typed after it, not these.
    released: usize,
}

impl HeldKeys {
    /// A press at `now`: keys typed from now on are held for `hold_ms`,
    /// or for longer if an earlier press asked.
    pub fn press(&mut self, now: f64, hold_ms: f64) {
        self.pending = true;
        self.extend(now, hold_ms);
    }

    /// Holds keys for `hold_ms` from `now` at least, if any are, as a
    /// press's release does: the app may answer that instead.
    pub fn extend(&mut self, now: f64, hold_ms: f64) {
        if !self.pending && self.keys.is_empty() {
            return;
        }
        let until = now + hold_ms;
        self.until = Some(self.until.map_or(until, |earlier| earlier.max(until)));
    }

    /// The app focused a layer, or the user did: the presses are
    /// answered, and the keys held go where the focus landed.
    pub fn answered(&mut self) {
        self.pending = false;
        self.released = self.keys.len();
    }

    /// Whether keys typed at `now` are held: a press waits for its
    /// answer, or the keys held before still wait to be typed, which a
    /// later key must not overtake. Once the holding is over, the keys
    /// held are dropped.
    pub fn holding(&mut self, now: f64) -> bool {
        self.within(now) && (self.pending || !self.keys.is_empty())
    }

    /// Whether the holding that a press began is not over at `now`, even
    /// if the press is answered: until the answer's focus has landed,
    /// keys still wait for it. Once it is over, the keys held are
    /// dropped.
    pub fn within(&mut self, now: f64) -> bool {
        if self.until.is_some_and(|until| now >= until) {
            self.until = None;
            self.pending = false;
            self.keys.clear();
            self.released = 0;
        }
        self.until.is_some()
    }

    /// Holds `key`.
    pub fn hold(&mut self, key: HeldKey) {
        self.keys.push(key);
    }

    /// Whether keys wait to be typed where the focus landed: an answer
    /// let go of them, or no press waits for one.
    pub fn ready(&self) -> bool {
        self.released > 0 || !self.pending && !self.keys.is_empty()
    }

    /// The keys an answer let go of, oldest first, or every key held if
    /// no press waits for an answer, which then ends the holding.
    pub fn take(&mut self) -> Vec<HeldKey> {
        let count = if self.pending {
            self.released
        } else {
            self.keys.len()
        };
        self.released = 0;
        let keys = self.keys.drain(..count).collect();
        if !self.pending && self.keys.is_empty() {
            self.until = None;
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(text: &str) -> HeldKey {
        HeldKey {
            key: text.to_owned(),
            code: String::new(),
            text: text.to_owned(),
            shift: false,
        }
    }

    fn named(name: &str) -> HeldKey {
        HeldKey {
            key: name.to_owned(),
            code: name.to_owned(),
            text: String::new(),
            shift: false,
        }
    }

    #[test]
    fn nothing_is_held_before_a_press() {
        let mut held = HeldKeys::default();
        assert!(!held.holding(0.0));
        held.extend(0.0, HOLD_MS);
        assert!(!held.holding(1.0));
    }

    #[test]
    fn keys_are_held_after_a_press_and_taken_in_order_once_it_is_answered() {
        let mut held = HeldKeys::default();
        held.press(100.0, HOLD_MS);
        assert!(held.holding(100.0 + HOLD_MS - 1.0));
        held.hold(character("a"));
        held.hold(named("Enter"));
        assert!(!held.ready());
        assert!(held.take().is_empty());
        held.answered();
        assert!(held.within(101.0));
        // Until the keys are typed, the next key waits behind them.
        assert!(held.holding(101.0));
        held.hold(character("b"));
        assert!(held.ready());
        assert_eq!(
            held.take(),
            vec![character("a"), named("Enter"), character("b")]
        );
        // The focus landed: the next keys go where it is.
        assert!(!held.holding(102.0));
        assert!(!held.within(102.0));
        assert!(!held.ready());
    }

    #[test]
    fn an_answer_answers_every_press_before_it() {
        let mut held = HeldKeys::default();
        held.press(0.0, HOLD_MS);
        held.hold(character("a"));
        held.press(10.0, HOLD_MS);
        held.hold(character("b"));
        held.answered();
        assert_eq!(held.take(), vec![character("a"), character("b")]);
        assert!(!held.holding(20.0));
    }

    #[test]
    fn a_press_after_an_answer_holds_only_the_keys_typed_after_it() {
        let mut held = HeldKeys::default();
        held.press(0.0, HOLD_MS);
        held.hold(named("Enter"));
        held.answered();
        // The second tool, pressed before the frame lands the first's
        // focus.
        held.press(10.0, HOLD_MS);
        held.hold(character("J"));
        assert!(held.ready());
        assert_eq!(held.take(), vec![named("Enter")]);
        assert!(!held.ready());
        assert!(held.holding(20.0));
        held.answered();
        assert_eq!(held.take(), vec![character("J")]);
        assert!(!held.holding(30.0));
    }

    #[test]
    fn an_answer_without_keys_still_holds_until_the_while_is_over() {
        let mut held = HeldKeys::default();
        held.press(0.0, HOLD_MS);
        held.answered();
        assert!(!held.holding(1.0));
        assert!(held.within(1.0));
        assert!(!held.within(HOLD_MS));
    }

    #[test]
    fn keys_held_too_long_are_dropped() {
        let mut held = HeldKeys::default();
        held.press(0.0, HOLD_MS);
        held.hold(character("a"));
        assert!(!held.holding(HOLD_MS));
        held.answered();
        assert!(held.take().is_empty());
    }

    #[test]
    fn a_later_press_or_a_release_holds_longer_and_never_shorter() {
        let mut held = HeldKeys::default();
        held.press(0.0, HOLD_MS);
        held.extend(500.0, HOLD_MS);
        assert!(held.holding(HOLD_MS + 400.0));
        let mut held = HeldKeys::default();
        held.press(0.0, 3.0 * HOLD_MS);
        held.press(10.0, HOLD_MS);
        assert!(held.holding(2.0 * HOLD_MS));
    }

    #[test]
    fn a_slow_connection_holds_for_its_round_trips() {
        assert_eq!(hold_for(None), HOLD_MS);
        assert_eq!(hold_for(Some(50.0)), HOLD_MS);
        assert_eq!(hold_for(Some(HOLD_MS)), HOLD_ROUND_TRIPS * HOLD_MS);
    }

    #[test]
    fn text_and_the_keys_that_edit_it_are_held_and_no_other() {
        for (key, text) in [
            ("a", "a"),
            (" ", " "),
            ("Enter", ""),
            ("Backspace", ""),
            ("Delete", ""),
        ] {
            assert!(holds(key, text, false, false, false), "{key}");
        }
        for key in ["ArrowLeft", "Shift", "Escape", "Tab", "Home"] {
            assert!(!holds(key, "", false, false, false), "{key}");
        }
    }

    #[test]
    fn a_shortcut_is_not_held() {
        // Control and Meta make a key a shortcut, which enters no text.
        assert!(!holds("b", "", true, false, false));
        assert!(!holds("Backspace", "", true, false, false));
        assert!(!holds("Backspace", "", false, true, false));
        assert!(!holds("Enter", "", false, false, true));
    }
}
