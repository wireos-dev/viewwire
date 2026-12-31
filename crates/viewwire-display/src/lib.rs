//! Platform-independent core of a ViewWire display.
//!
//! [`Scene`] holds the layer tree received from an app. It applies
//! transactions atomically, validating everything it receives, and evaluates
//! animations against a clock supplied by the caller. [`Scene::draw`]
//! flattens the visible tree into a list of draw commands (shadows, fills,
//! images, gradients, and text on quads placed in 3D, with offscreen passes
//! for subtree effects) that a platform renderer can draw without knowing
//! anything about layers.
//!
//! Nothing in this crate touches a GPU, a window, or the network, so it can
//! be tested natively and shared by every display.

mod animation;
pub mod box_drawing;
mod easing;
mod error;
pub mod input_thresholds;
mod matrix;
pub mod round_trip;
mod scene;
mod value;

pub use easing::CubicBezier;
pub use error::Error;
pub use matrix::Mat4;
pub use round_trip::{RoundTrip, RoundTrips};
pub use scene::{
    Clip, DrawCommand, EditCommand, Eye, FieldClip, GestureEvent, GesturePhase, Highlight,
    MAX_BINDINGS, MAX_CLIPS, MAX_SNAP_POINTS, PlacedTextField, PointerPhase, Quad, Scene,
    TextExtent,
};
pub use value::{
    BlendMode, Cell, Color, Font, Gradient, GradientShape, GradientStop, HorizontalAlignment, Lens,
    Light, MAX_BACKDROP_BLUR, MAX_COLOR_COMPONENT, MAX_GRADIENT_STOPS, MAX_LENS_STRENGTH,
    MAX_MAGNITUDE, Rect, Shadow, SubtreeEffect, Text, TextField, TextFieldKind, TextFieldPurpose,
    Transform, VerticalAlignment, cells,
};
