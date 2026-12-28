//! App-side ViewWire framework, at the level of layers.
//!
//! An app implements [`SceneGraphApp`] and changes its UI through
//! [`SceneProxy`], the app's stand-in for the display's scene graph, which
//! assigns layer IDs, records the structure of the tree, and collects
//! changes into transactions. Widgets, views, and everything above them
//! are in the TypeScript package `viewwire`, in `ts/`, which most apps are
//! written with.
//!
//! A [`Session`] connects an app to one display: it decodes and validates what
//! the display sends and encodes what the app changed. It does no networking,
//! so any transport that moves whole messages can carry it. Over a byte
//! stream, [`stream`] marks where each message ends.
//!
//! An app can run other apps inside its own layers with [`Embedded`], and
//! with [`RemoteApp`] such an app can run in another process.

mod capabilities;
mod checks;
pub mod easing;
mod effects;
mod embed;
mod remote;
#[cfg(unix)]
pub mod serve;
mod session;
pub mod stream;
mod text;
mod transform;
mod ui;

use std::time::Duration;

pub use capabilities::{Capabilities, FontMetrics, HourCycle, ShortcutModifier, feature};
pub use effects::{Gradient, GradientShape, Light, Shadow, SubtreeEffect};
pub use embed::Embedded;
pub use remote::{Link, RemoteApp, RemoteError};
pub use session::{InputError, Session};
pub use text::{Font, HorizontalAlignment, Text, VerticalAlignment};
pub use transform::Transform;
pub use ui::{Deceleration, GestureValue, Keyframes, LayerId, Look, Props, SceneProxy, Transition};
pub use viewwire_protocol::v1::{
    BlendMode, Color, CubicBezier, Rect, TextField, edit_text_field::Command as EditCommand,
    text_field,
};

/// An app written with the layers of the scene graph, the lowest level an
/// app can be written at, and what a [`Session`] runs.
///
/// All methods receive the [`SceneProxy`] to change; the changes made during
/// one call reach the display as one transaction.
pub trait SceneGraphApp: Send {
    /// Builds the initial UI. [`SceneProxy::viewport`] is already the display's
    /// size if the display reported it in time.
    fn start(&mut self, ui: &mut SceneProxy);

    /// Called when the display's drawing area changed size.
    fn viewport_changed(&mut self, _ui: &mut SceneProxy) {}

    /// Called when the display told the app what it is and has, in
    /// [`SceneProxy::capabilities`], after the app started: right after
    /// it, as a display sends them after the viewport, and whenever they
    /// change.
    fn capabilities_changed(&mut self, _ui: &mut SceneProxy) {}

    /// Called for each validated pointer event.
    fn pointer(&mut self, _ui: &mut SceneProxy, _event: &PointerEvent) {}

    /// Called when a pointer changed a gesture value that the app set with
    /// [`SceneProxy::set_gesture_value`].
    fn gesture(&mut self, _ui: &mut SceneProxy, _event: &GestureEvent) {}

    /// Called for each validated key event, which the display sends only
    /// while a layer has the keyboard focus; see
    /// [`SceneProxy::set_keyboard_focus`].
    fn key(&mut self, _ui: &mut SceneProxy, _event: &KeyEvent) {}

    /// Called with the size the display laid out a layer's text at, for
    /// text that asks with [`Text::report_size`]: once it is laid out, and
    /// whenever the size changes.
    fn text_size(&mut self, _ui: &mut SceneProxy, _event: &TextSizeEvent) {}

    /// Called for each validated wheel event, which the display sends
    /// only over layers that ask with [`Props::wheel_events`].
    fn wheel(&mut self, _ui: &mut SceneProxy, _event: &WheelEvent) {}

    /// Called for each validated event of a text field, a layer that sets
    /// [`Props::text_field`]: the user changed its text, it took or lost
    /// the keyboard focus, or Enter was pressed in a single line. By the
    /// time it is called, [`SceneProxy::keyboard_focus`] says what the
    /// display did with the focus.
    fn text_field(&mut self, _ui: &mut SceneProxy, _event: &TextFieldEvent) {}

    /// How often [`SceneGraphApp::tick`] should be called, if at all.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called every [`SceneGraphApp::tick_interval`].
    fn tick(&mut self, _ui: &mut SceneProxy) {}

    /// Whether the app has ended by itself and will draw nothing more, as
    /// a [`RemoteApp`] has when its process exited. Whatever runs the app
    /// may then stop it.
    fn finished(&self) -> bool {
        false
    }
}

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    /// The primary button went down: the left mouse button, a touch, a
    /// pen's contact.
    Down,
    /// The primary button went up.
    Up,
    /// The pointer was taken away without being released; undo whatever the
    /// press started.
    Cancel,
    /// The pointer moved, whether or not it is down. The display reports at
    /// most one movement per frame, so positions in between are not seen.
    Move,
    /// A pointer that is not down left the drawing area; end whatever
    /// hovering started.
    Leave,
    /// A button other than the primary went down; [`PointerEvent::button`]
    /// says which. Only from a display with the feature
    /// [`feature::POINTER_BUTTONS`].
    ButtonDown,
    /// A button other than the primary went up. A platform may take the
    /// pointer, as a browser's context menu does, so it need not come.
    ButtonUp,
}

/// A validated pointer event from the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    pub pointer_id: u32,
    /// Position in logical pixels relative to the drawing area.
    pub x: f32,
    pub y: f32,
    /// The deepest layer the display found under the pointer. It may name a
    /// layer that no longer exists; use [`SceneProxy::is_within`] to test it.
    pub layer: Option<LayerId>,
    /// The button that went down or up, as [`button`] numbers them: 0, the
    /// primary, with [`PointerPhase::Down`] and [`PointerPhase::Up`], the
    /// button with [`PointerPhase::ButtonDown`] and
    /// [`PointerPhase::ButtonUp`], and 0 otherwise. At most 31.
    pub button: u32,
    /// The buttons held after the event: bit n for button n. 0 from a
    /// display without the feature [`feature::POINTER_BUTTONS`].
    pub buttons: u32,
    /// The modifier keys held, as in [`KeyEvent`].
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

impl PointerEvent {
    /// An event of `phase` at (`x`, `y`) over `layer`, with the primary
    /// button and nothing held, as a host makes one for an app it shows.
    pub fn new(
        phase: PointerPhase,
        pointer_id: u32,
        x: f32,
        y: f32,
        layer: Option<LayerId>,
    ) -> Self {
        PointerEvent {
            phase,
            pointer_id,
            x,
            y,
            layer,
            button: button::PRIMARY,
            buttons: 0,
            shift: false,
            control: false,
            alt: false,
            meta: false,
        }
    }
}

/// The numbers of a pointer's buttons, as the W3C Pointer Events
/// specification numbers them, and as [`PointerEvent::button`] and the
/// bits of [`PointerEvent::buttons`] do.
pub mod button {
    pub use viewwire_protocol::pointer::{BACK, ERASER, FORWARD, MIDDLE, PRIMARY, SECONDARY};
}

/// A validated wheel event from the display: a wheel, or a trackpad's
/// scrolling, over a layer that asked with [`Props::wheel_events`]. The
/// display adds up the turns between frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelEvent {
    /// The layer that asked. It may name a layer that no longer exists.
    pub layer: LayerId,
    /// Position of the pointer in logical pixels relative to the drawing
    /// area.
    pub x: f32,
    pub y: f32,
    /// How far the wheel turned, in [`WheelEvent::delta_mode`]'s unit:
    /// positive to scroll right and down.
    pub delta_x: f32,
    pub delta_y: f32,
    pub delta_mode: DeltaMode,
    /// The modifier keys held, as in [`KeyEvent`]. A trackpad's pinch
    /// comes as a wheel with `control`.
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

/// What happened in a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldEventKind {
    /// The user changed the text or the selection.
    Change,
    /// The field took the keyboard focus.
    Focus,
    /// The field lost the keyboard focus.
    Blur,
    /// Enter was pressed in a single line.
    Submit,
}

/// A validated event of a text field.
#[derive(Clone, PartialEq)]
pub struct TextFieldEvent {
    /// The field. It may name a layer that no longer exists.
    pub layer: LayerId,
    pub kind: TextFieldEventKind,
    /// The text now: Markdown in a rich text field.
    pub value: String,
    /// The last revision of the app's that the display had shown; an app
    /// that has set a greater one since may drop the event.
    pub revision: u64,
    /// The selection, in Unicode scalar values of `value`, from its start
    /// to its end; 0 in a rich text field.
    pub selection: (u32, u32),
}

/// What the user typed is theirs: a log shows its length only.
impl std::fmt::Debug for TextFieldEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextFieldEvent")
            .field("layer", &self.layer)
            .field("kind", &self.kind)
            .field("value_bytes", &self.value.len())
            .field("revision", &self.revision)
            .field("selection", &self.selection)
            .finish()
    }
}

/// The unit of a wheel's deltas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeltaMode {
    /// Logical pixels.
    Pixel,
    /// Lines, of a size the app chooses.
    Line,
    /// Pages, of a size the app chooses.
    Page,
}

/// A gesture value that a pointer changed on the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureEvent {
    pub phase: GesturePhase,
    /// The handle. It may name a layer that no longer exists.
    pub layer: LayerId,
    /// The value, from 0 to 1.
    pub value: f32,
    /// The length of the value's track when the display computed `value`,
    /// in logical pixels: the distance from the start to the end that the
    /// display had then. An app that changes the track, as a scroll view
    /// does when its content grows, may hear a value measured along the
    /// old one; `value * span` is how far the value was from its start
    /// either way.
    pub span: f32,
}

/// What a gesture value's pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    /// A pointer went down on the handle and put the value where it is.
    Began,
    /// The pointer moved the value. Values in between are not seen.
    Changed,
    /// The pointer went up or was cancelled, leaving the value where it is.
    Ended,
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPhase {
    Down,
    Up,
}

/// A validated key event from the display.
///
/// Keys are named as in the W3C UI Events specification. An up may come
/// without its down and a down without its up, since the focus can move
/// while a key is held.
///
/// What the user types is not for logs: `Debug` shows the phase and the
/// layer only.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub phase: KeyPhase,
    /// The layer that had the keyboard focus. It may name a layer that no
    /// longer exists, or one that never had the focus.
    pub layer: LayerId,
    /// The physical key, whatever the layout, such as `KeyA` or `Enter`:
    /// at most 32 bytes of ASCII letters and digits, empty if unknown.
    pub code: String,
    /// What the key means with the layout and the modifiers held: a name
    /// such as `Enter` or `ArrowUp`, or the characters produced, such as
    /// `a` or `A`. From 1 to 64 bytes, without control characters.
    pub key: String,
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// Command on a Mac, the Windows key elsewhere.
    pub meta: bool,
    /// Whether this down repeats a key that is held.
    pub repeat: bool,
    /// The text the press enters, if any: empty for a key that produces
    /// no character, on an up, and while Control or Meta is held. At most
    /// 64 bytes, without control characters.
    pub text: String,
}

impl std::fmt::Debug for KeyEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyEvent")
            .field("phase", &self.phase)
            .field("layer", &self.layer)
            .finish_non_exhaustive()
    }
}

/// The size the display laid out the text of a layer at, validated.
///
/// A report comes after the transaction that set the text, so it may
/// describe text the app has replaced since; a report for the new text
/// follows if its size differs, so the last one is right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSizeEvent {
    /// The layer. It may name a layer that no longer exists.
    pub layer: LayerId,
    /// The text's advance in logical pixels, which the horizontal
    /// alignment places; for fixed-pitch text, the width of its cells.
    pub width: f32,
    /// Its line box, which the vertical alignment places.
    pub height: f32,
    /// From the top of the line box down to the baseline.
    pub baseline: f32,
}

/// Builds an opaque color from a `0xRRGGBB` value.
pub const fn hex(rgb: u32) -> Color {
    Color {
        red: ((rgb >> 16) & 0xff) as f32 / 255.0,
        green: ((rgb >> 8) & 0xff) as f32 / 255.0,
        blue: (rgb & 0xff) as f32 / 255.0,
        alpha: 1.0,
    }
}

/// Builds a color from straight-alpha components. Alpha is from 0 to 1; red,
/// green, and blue are from 0 to 1 for SDR colors, and up to 16 for colors
/// brighter than SDR white on HDR screens.
pub const fn rgba(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

/// `color` made `intensity` times as bright, keeping its alpha. Above 1, the
/// result is brighter than SDR: an HDR screen shows it brighter, and an SDR
/// screen clips each component to 1, so a white or gray stays neutral there
/// while a saturated color shifts toward white.
pub const fn brighter(color: Color, intensity: f32) -> Color {
    Color {
        red: color.red * intensity,
        green: color.green * intensity,
        blue: color.blue * intensity,
        alpha: color.alpha,
    }
}

/// Builds a rectangle.
pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A fully transparent color.
pub const TRANSPARENT: Color = Color {
    red: 0.0,
    green: 0.0,
    blue: 0.0,
    alpha: 0.0,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_splits_channels() {
        let color = hex(0xff8000);
        assert_eq!(color.red, 1.0);
        assert!((color.green - 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(color.blue, 0.0);
        assert_eq!(color.alpha, 1.0);
    }

    #[test]
    fn brighter_scales_color_but_not_alpha() {
        let color = brighter(rgba(1.0, 0.5, 0.25, 0.8), 3.0);
        assert_eq!(
            (color.red, color.green, color.blue, color.alpha),
            (3.0, 1.5, 0.75, 0.8)
        );
    }

    #[test]
    fn the_display_accepts_colors_brighter_than_sdr_white() {
        let mut ui = SceneProxy::new();
        let layer = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 10.0, 10.0))
                .background_color(brighter(hex(0xffffff), 4.0)),
        );
        ui.set_root(layer);
        let mut scene = viewwire_display::Scene::new();
        scene
            .apply(&ui.take_transaction().expect("changes"), 0.0)
            .expect("valid");
    }
}
