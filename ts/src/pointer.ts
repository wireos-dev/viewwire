// The limits of a pointer event's buttons and of a wheel event, which the
// display keeps to when it sends one and the app checks when it receives
// one, and the numbers of the buttons.

import {
  type PointerEvent,
  PointerEvent_Phase,
  type WheelEvent,
} from "../gen/viewwire/v1/viewwire_pb.js";

/** The numbers of a pointer's buttons, as the W3C Pointer Events
 * specification numbers them, and as `PointerEvent.button` and the bits
 * of `PointerEvent.buttons` do. */
export const PointerButton = {
  /** The left mouse button, a touch, a pen's contact. */
  PRIMARY: 0,
  /** The middle button, or the wheel pressed. */
  MIDDLE: 1,
  /** The right mouse button, a pen's barrel button. */
  SECONDARY: 2,
  /** The button that goes back, on a mouse that has one. */
  BACK: 3,
  /** The button that goes forward, on a mouse that has one. */
  FORWARD: 4,
  /** A pen's eraser. */
  ERASER: 5,
} as const;

/** The highest number of a button, so that each has a bit of
 * `buttons`. */
export const MAX_BUTTON = 31;

/** The largest position or delta of a wheel. */
const MAX_MAGNITUDE = 1e6;

const KNOWN_PHASES = new Set<number>([
  PointerEvent_Phase.DOWN,
  PointerEvent_Phase.UP,
  PointerEvent_Phase.CANCEL,
  PointerEvent_Phase.MOVE,
  PointerEvent_Phase.LEAVE,
  PointerEvent_Phase.BUTTON_DOWN,
  PointerEvent_Phase.BUTTON_UP,
]);

/**
 * What is wrong with `event`'s button, if it breaks a limit of the
 * protocol, or `undefined`: above `MAX_BUTTON`, or a number other than 0
 * with any phase but `BUTTON_DOWN` and `BUTTON_UP`, or 0 with them. A
 * phase this version does not know, from a newer display, may have any
 * button up to the highest. The answer names the field, so that it can
 * be logged.
 */
export function pointerButtonError(event: PointerEvent): string | undefined {
  const other =
    event.phase === PointerEvent_Phase.BUTTON_DOWN ||
    event.phase === PointerEvent_Phase.BUTTON_UP;
  const mismatched =
    KNOWN_PHASES.has(event.phase) && other !== (event.button !== 0);
  return event.button > MAX_BUTTON || mismatched ? "pointer button" : undefined;
}

/** What is wrong with `event`, if it breaks a limit of the protocol, or
 * `undefined`. The answer names the field, so that it can be logged. */
export function wheelError(event: WheelEvent): string | undefined {
  // Written so that NaN fails.
  const valid = (value: number) => Math.abs(value) <= MAX_MAGNITUDE;
  if (event.layerId === 0) {
    return "wheel without a layer";
  }
  if (!valid(event.x) || !valid(event.y)) {
    return "wheel position";
  }
  if (!valid(event.deltaX) || !valid(event.deltaY)) {
    return "wheel delta";
  }
  return undefined;
}
