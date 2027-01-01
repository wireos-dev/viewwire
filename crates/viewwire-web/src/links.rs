//! Which link a press opens: the one it went down on, if it came up on
//! the same link, no farther away than a tap may move (protocol.md,
//! "Links"). The browser opens a window only in the handler of the
//! user's input, so the display decides it here, as the press ends,
//! and opens it at once, or in the `touchend` that follows a finger's
//! `pointerup`, which iOS's Safari asks for.

use std::sync::Arc;

/// A press that went down on a link.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkPress {
    /// The browser's pointer.
    pub pointer: i32,
    /// The layer that has the link.
    pub layer: u32,
    pub link: Arc<str>,
    /// Where it went down, in logical pixels.
    pub x: f32,
    pub y: f32,
    /// How far, in logical pixels, it may move and still be a tap: the
    /// display's `tap_slop`, or `touch_tap_slop` for a finger or a pen.
    pub slop: f32,
}

impl LinkPress {
    /// The link to open as the press of `pointer` comes up at `x`, `y`
    /// over the link `under`, with the layer that has it: this press's,
    /// if it is the same pointer, on the same link, within the slop.
    pub fn released(
        self,
        pointer: i32,
        x: f32,
        y: f32,
        under: Option<(u32, Arc<str>)>,
    ) -> Option<Arc<str>> {
        let moved = (x - self.x).hypot(y - self.y);
        let same = under.is_some_and(|(layer, link)| layer == self.layer && link == self.link);
        (pointer == self.pointer && moved <= self.slop && same).then_some(self.link)
    }
}

/// Opens `link` in a new window or tab of the browser, with no opener
/// and no referrer, so that the page opened cannot reach the display's.
/// Must be called in the handler of the user's input.
pub fn open(link: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    // With "noopener" the browser returns no window, whether it opened
    // one or not, so there is nothing to check.
    if let Err(error) =
        window.open_with_url_and_target_and_features(link, "_blank", "noopener,noreferrer")
    {
        web_sys::console::warn_1(&format!("ViewWire: cannot open {link}: {error:?}").into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://github.com/wireos-dev/wireos";

    fn press() -> LinkPress {
        LinkPress {
            pointer: 1,
            layer: 7,
            link: LINK.into(),
            x: 100.0,
            y: 50.0,
            slop: 4.0,
        }
    }

    fn on_link() -> Option<(u32, Arc<str>)> {
        Some((7, LINK.into()))
    }

    #[test]
    fn a_tap_on_a_link_opens_it() {
        assert_eq!(
            press().released(1, 100.0, 50.0, on_link()),
            Some(LINK.into())
        );
        assert_eq!(
            press().released(1, 103.0, 52.0, on_link()),
            Some(LINK.into())
        );
    }

    #[test]
    fn a_drag_opens_nothing() {
        assert_eq!(press().released(1, 105.0, 50.0, on_link()), None);
    }

    #[test]
    fn a_release_elsewhere_or_of_another_pointer_opens_nothing() {
        assert_eq!(press().released(1, 100.0, 50.0, None), None);
        assert_eq!(
            press().released(1, 100.0, 50.0, Some((8, LINK.into()))),
            None
        );
        // The link changed while the press was down.
        let other = Some((7, "https://example.com/".into()));
        assert_eq!(press().released(1, 100.0, 50.0, other), None);
        assert_eq!(press().released(2, 100.0, 50.0, on_link()), None);
    }
}
