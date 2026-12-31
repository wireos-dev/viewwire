// The display's thresholds that the SDK's widgets need, mirrored from
// the one place the display keeps them,
// `crates/viewwire-display/src/input_thresholds.rs`; a test pins that
// the two agree. An app that needs one reads it from the display, in
// `Capabilities`, and falls back on these.

/** How far, in logical pixels, a press may move between going down and
 * up and still be a tap, for any pointer: the display's `TAP_SLOP`,
 * which it sends as `Capabilities.tapSlop`. A scroll view's content
 * loses its press once the pointer moves farther, since the display
 * then scrolls. */
export const TAP_SLOP = 4;

/** How far, in logical pixels, a finger or a pen may move and still be a
 * tap, which brings up the soft keyboard: the display's
 * `TOUCH_TAP_SLOP`, in CSS pixels, which are logical pixels on a phone
 * and on a tablet; the display sends it in logical pixels as
 * `Capabilities.touchTapSlop`. */
export const TOUCH_TAP_SLOP = 10;
