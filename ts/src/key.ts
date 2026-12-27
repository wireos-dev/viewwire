// The limits of a key event, which the display keeps to when it sends
// one and the app checks when it receives one.

import {
  type KeyEvent,
  KeyEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";

/** The most bytes of a key event's `code`, `key`, and `text`. */
export const MAX_CODE_BYTES = 32;
export const MAX_KEY_BYTES = 64;
export const MAX_TEXT_BYTES = 64;

const encoder = new TextEncoder();

/** Whether `text` has a control character: U+0000 to U+001F, or U+007F
 * to U+009F. */
function hasControl(text: string): boolean {
  for (let index = 0; index < text.length; index += 1) {
    const unit = text.charCodeAt(index);
    if (unit < 0x20 || (unit >= 0x7f && unit <= 0x9f)) {
      return true;
    }
  }
  return false;
}

/** Whether `text` is at most `max` bytes of UTF-8 without control
 * characters. */
function isText(text: string, max: number): boolean {
  // No string of more UTF-16 units than `max` fits, so a long one is
  // not encoded to find out.
  const fits = text.length <= max && encoder.encode(text).length <= max;
  return fits && !hasControl(text);
}

/**
 * What is wrong with `event`, if it breaks a limit of the protocol, or
 * `undefined`. The answer names the field and never quotes it, so that
 * it can be logged.
 *
 * An event with a phase this version does not know breaks none: the
 * receiver ignores it.
 */
export function keyError(event: KeyEvent): string | undefined {
  if (event.layerId === 0) {
    return "key layer";
  }
  if (
    event.code.length > MAX_CODE_BYTES ||
    !/^[0-9A-Za-z]*$/.test(event.code)
  ) {
    return "key code";
  }
  if (event.key === "" || !isText(event.key, MAX_KEY_BYTES)) {
    return "key value";
  }
  if (!isText(event.text, MAX_TEXT_BYTES)) {
    return "key text";
  }
  const up = event.phase === KeyEvent_Phase.UP;
  if (up && (event.repeat || event.text !== "")) {
    return "key up with text or repeat";
  }
  return undefined;
}
