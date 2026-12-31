//! The thresholds that tell one kind of input from another: a tap from a
//! drag, a fling from a release in place, a wheel that turns from one
//! that stopped. They are kept here, in one place, for every display;
//! an app that needs one of them gets it from the display, in
//! `Capabilities` (design decision 39), and does not keep a copy of its
//! own.
//!
//! The TypeScript SDK mirrors the ones its widgets need in
//! `ts/src/input-thresholds.ts`, and a test there pins that the two
//! agree.

/// How far, in logical pixels, a press may move between going down and
/// up and still be a tap, for any pointer: a press on a gesture value's
/// handle that moves no farther is a tap, and does not drag it
/// (design decision 13), and a wheel that moved a value with snap
/// points no farther in all settles on the nearest (design decision 38).
/// Picked: a mouse moves a few pixels when clicked hard, and a drag
/// begins within the width of a thin line. The display sends it as
/// `Capabilities.tap_slop`.
pub const TAP_SLOP: f32 = 4.0;

/// CSS pixels that a finger or a pen may move between pressing and
/// lifting and still tap, which brings up the soft keyboard where keys
/// go; a longer move is a drag, such as one that scrolls. Picked: a
/// finger that taps moves a few pixels, and one that scrolls a line of
/// text moves more than this. The web display sends it, in logical
/// pixels, as `Capabilities.touch_tap_slop`.
pub const TOUCH_TAP_SLOP: f64 = 10.0;

/// How far back, in milliseconds, the speed of a released gesture value
/// is measured, which it keeps as momentum (design decision 15). Picked:
/// the last few frames of a drag, long enough to smooth the jitter of a
/// finger's samples and short enough that a drag that stopped before the
/// release has no speed.
pub const VELOCITY_WINDOW: f64 = 100.0;

/// The speed, in logical pixels per millisecond, below which a released
/// gesture value does not coast, and at which coasting stops
/// (design decision 15). Picked: 20 logical pixels a second, too slow
/// to see as motion over the length of a frame.
pub const MIN_SPEED: f32 = 0.02;

/// How long, in milliseconds, a wheel must not turn before a value with
/// snap points that it turned settles on one: Chromium's
/// `kDefaultMouseWheelLatchingTransaction`, after which Chromium ends the
/// scroll of a wheel that reports no phases, as a browser's wheel events
/// do not (`content/browser/renderer_host/input/mouse_wheel_phase_handler.h`;
/// design decision 38).
pub const WHEEL_SETTLE_MS: f64 = 500.0;
