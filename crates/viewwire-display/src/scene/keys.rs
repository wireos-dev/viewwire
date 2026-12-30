//! The keyboard focus, and the key events it lets through.

use viewwire_protocol::keys;
use viewwire_protocol::v1::KeyEvent;

use super::Scene;

impl Scene {
    /// The layer that has the keyboard focus, if any. While none has it,
    /// the display sends the app no key event and leaves every key to
    /// its platform.
    pub fn keyboard_focus(&self) -> Option<u32> {
        self.keyboard_focus
    }

    /// Whether a press on `layer`, the layer under it, lands where keys
    /// go: on the layer that has the keyboard focus or inside it, and
    /// that layer is no text field, whose own control takes the keys.
    /// A display without a physical keyboard brings up its on-screen one
    /// for such a press, since the app is waiting for keys there and
    /// draws no control of its own to tap.
    pub fn takes_keys_at(&self, layer: Option<u32>) -> bool {
        self.keyboard_focus.is_some_and(|focus| {
            self.text_field(focus).is_none() && self.ancestors(layer).contains(&focus)
        })
    }

    /// The event to send the app for a key that the display saw: `event`
    /// with the focused layer as its layer. `None`, so that nothing is
    /// sent, while no layer has the focus, and for an event that breaks
    /// a limit of the protocol.
    pub fn key_event(&self, event: KeyEvent) -> Option<KeyEvent> {
        let event = KeyEvent {
            layer_id: self.keyboard_focus?,
            ..event
        };
        keys::invalid(&event).is_none().then_some(event)
    }
}
