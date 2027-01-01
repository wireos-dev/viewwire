//! Where the secondary button and the wheel go: to the platform or the
//! display itself, or to the app, as the layers under the pointer ask;
//! and which link a tap opens.

use std::sync::Arc;

use super::Scene;

impl Scene {
    /// Whether the display keeps its platform's response to the secondary
    /// button, such as a context menu, from happening over `layer`: if it
    /// or one of its ancestors asks with `suppress_context_menu`.
    pub fn context_menu_suppressed(&self, layer: Option<u32>) -> bool {
        self.ancestors(layer)
            .into_iter()
            .any(|id| self.layers[&id].suppress_context_menu)
    }

    /// The link that a tap on `layer` opens, if any: that of `layer` or
    /// of its innermost ancestor that has one, with the layer that has
    /// it, so that a display can tell that a press went down and up on
    /// the same link.
    pub fn link_at(&self, layer: Option<u32>) -> Option<(u32, Arc<str>)> {
        self.ancestors(layer).into_iter().find_map(|id| {
            let link = self.layers[&id].link.as_ref()?;
            Some((id, link.clone()))
        })
    }

    /// The layer to report a wheel over `layer` to, if any: of `layer` and
    /// its ancestors, the innermost that asks with `wheel_events`, unless
    /// the handle of a gesture value that takes the wheel, and that no
    /// pointer drags, is closer to the pointer. `None` leaves the wheel to
    /// gesture values, as [`Scene::wheel`] moves them. A wheel with
    /// Control, which is how a browser reports a trackpad's pinch, moves
    /// no gesture value, so no handle keeps it from a layer that asks.
    pub fn wheel_events_layer(&self, layer: Option<u32>, control: bool) -> Option<u32> {
        for id in self.ancestors(layer) {
            let layer = &self.layers[&id];
            if layer.wheel_events {
                return Some(id);
            }
            let handle = layer
                .gesture
                .as_ref()
                .is_some_and(|gesture| gesture.wheel && gesture.grab.is_none());
            if handle && !control {
                return None;
            }
        }
        None
    }
}
