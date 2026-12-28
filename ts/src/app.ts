// An app written with layers, and what it hears from the display.

import type { TextFieldEvent } from "./text-field.ts";
import type { LayerId } from "./layer-id.ts";
import type { SceneProxy } from "./scene-proxy.ts";

/**
 * An app written with the layers of the scene graph, the lowest level an
 * app can be written at, and what a `Session` runs.
 *
 * All methods receive the `SceneProxy` to change; the changes made during
 * one call reach the display as one transaction. Only `start` is
 * required.
 */
export interface SceneGraphApp {
  /** Builds the initial UI. `SceneProxy.viewport` is already the
   * display's size if the display reported it in time. */
  start(ui: SceneProxy): void;

  /** Called when the display's drawing area changed size. */
  viewportChanged?(ui: SceneProxy): void;

  /** Called when the display told the app what it is and has, in
   * `SceneProxy.capabilities`, after the app started: right after it, as
   * a display sends them after the viewport, and whenever they change. */
  capabilitiesChanged?(ui: SceneProxy): void;

  /** Called for each validated pointer event. */
  pointer?(ui: SceneProxy, event: PointerEvent): void;

  /** Called when a pointer changed a gesture value that the app set with
   * `SceneProxy.setGestureValue`. */
  gesture?(ui: SceneProxy, event: GestureEvent): void;

  /** Called for each validated key event, which the display sends only
   * while a layer has the keyboard focus; see
   * `SceneProxy.setKeyboardFocus`. */
  key?(ui: SceneProxy, event: KeyEvent): void;

  /** Called with the size the display laid out a layer's text at, for
   * text that asks with `reportSize`: once it is laid out, and whenever
   * the size changes. */
  textSize?(ui: SceneProxy, event: TextSizeEvent): void;

  /** Called for each validated wheel event, which the display sends only
   * over layers that ask with `wheelEvents`. */
  wheel?(ui: SceneProxy, event: WheelEvent): void;

  /** Called for each validated event of a text field, a layer that sets
   * `textField`. By then `SceneProxy.keyboardFocus` says what the display
   * did with the focus. */
  textField?(ui: SceneProxy, event: TextFieldEvent): void;

  /** How often `tick` should be called, in milliseconds, if at all: a
   * finite number, zero or more. Anything else is an error, which ends
   * an app that is served. */
  tickInterval?(): number | undefined;

  /** Called every `tickInterval`. */
  tick?(ui: SceneProxy): void;

  /**
   * Gives the app `wake`, once, before `start`. The app calls it when
   * something outside the display happened that it has to show, such as
   * a message on a connection of its own, at any time: whatever runs the
   * app then calls `tick` soon, and sends the display what changed,
   * without waiting for `tickInterval` or for input.
   */
  onWake?(wake: () => void): void;

  /** Whether the app has ended by itself and will draw nothing more, as
   * an app in another process has when its process exited. Whatever runs
   * the app may then stop it. */
  finished?(): boolean;
}

/**
 * What a pointer did.
 *
 * - `"down"` and `"up"`: the primary button, the left mouse button or a
 *   touch or a pen's contact, was pressed and released.
 * - `"buttonDown"` and `"buttonUp"`: another button was pressed and
 *   released; `PointerEvent.button` says which. Only from a display with
 *   `Feature.POINTER_BUTTONS`. A platform may take the pointer, as a
 *   browser's context menu does, so the up need not come.
 * - `"cancel"`: the pointer was taken away without being released; undo
 *   whatever the press started.
 * - `"move"`: the pointer moved, whether or not it is down. The display
 *   reports at most one movement per frame, so positions in between are
 *   not seen.
 * - `"leave"`: a pointer that is not down left the drawing area; end
 *   whatever hovering started.
 */
export type PointerPhase =
  "down" | "up" | "cancel" | "move" | "leave" | "buttonDown" | "buttonUp";

/** The modifier keys held during an event. */
export interface Modifiers {
  readonly shift: boolean;
  readonly control: boolean;
  readonly alt: boolean;
  /** Command on a Mac, the Windows key elsewhere. */
  readonly meta: boolean;
}

/** A validated pointer event from the display. */
export interface PointerEvent extends Modifiers {
  readonly phase: PointerPhase;
  readonly pointerId: number;
  /** Position in logical pixels relative to the drawing area. */
  readonly x: number;
  readonly y: number;
  /** The deepest layer the display found under the pointer, if any. It
   * may name a layer that no longer exists; use `SceneProxy.isWithin` to
   * test it. */
  readonly layer: LayerId | undefined;
  /** The button that went down or up, numbered as `PointerButton` numbers them:
   * 0, the primary, with `"down"` and `"up"`, the button with
   * `"buttonDown"` and `"buttonUp"`, and 0 otherwise. At most 31. */
  readonly button: number;
  /** The buttons held after the event: bit n for button n. 0 from a
   * display without `Feature.POINTER_BUTTONS`. */
  readonly buttons: number;
}

/** How a wheel's deltas are measured: in logical pixels, or in lines or
 * pages of a size the app chooses. */
export type DeltaMode = "pixel" | "line" | "page";

/** A validated wheel event from the display: a wheel, or a trackpad's
 * scrolling, over a layer that asked with `wheelEvents`. The display adds
 * up the turns between frames. A trackpad's pinch comes with `control`. */
export interface WheelEvent extends Modifiers {
  /** The layer that asked. It may name a layer that no longer exists. */
  readonly layer: LayerId;
  /** Position of the pointer in logical pixels relative to the drawing
   * area. */
  readonly x: number;
  readonly y: number;
  /** How far the wheel turned, in `deltaMode`'s unit: positive to scroll
   * right and down. */
  readonly deltaX: number;
  readonly deltaY: number;
  readonly deltaMode: DeltaMode;
}

/**
 * What a gesture value's pointer did.
 *
 * - `"began"`: a pointer went down on the handle and put the value where
 *   it is.
 * - `"changed"`: the pointer moved the value. Values in between are not
 *   seen.
 * - `"ended"`: the pointer went up or was cancelled, leaving the value
 *   where it is.
 */
export type GesturePhase = "began" | "changed" | "ended";

/** A gesture value that a pointer changed on the display. */
export interface GestureEvent {
  readonly phase: GesturePhase;
  /** The handle. It may name a layer that no longer exists. */
  readonly layer: LayerId;
  /** The value, from 0 to 1. */
  readonly value: number;
  /** The length of the value's track when the display computed `value`,
   * in logical pixels: the distance from the start to the end that the
   * display had then. An app that changes the track, as a scroll view
   * does when its content grows, may hear a value measured along the old
   * one; `value * span` is how far the value was from its start either
   * way. */
  readonly span: number;
}

/** What a key did. */
export type KeyPhase = "down" | "up";

/**
 * A validated key event from the display.
 *
 * Keys are named as in the W3C UI Events specification, as a browser's
 * `KeyboardEvent` names them. An up may come without its down, and a
 * down without its up, since the focus can move while a key is held.
 *
 * What the user types is not for logs: do not print a key event.
 */
export interface KeyEvent extends Modifiers {
  readonly phase: KeyPhase;
  /** The layer that had the keyboard focus. It may name a layer that no
   * longer exists, or one that never had the focus. */
  readonly layer: LayerId;
  /** The physical key, whatever the layout, such as `"KeyA"` or
   * `"Enter"`: at most 32 bytes of ASCII letters and digits, empty if
   * the display does not know it. */
  readonly code: string;
  /** What the key means with the layout and the modifiers held: a name
   * such as `"Enter"` or `"ArrowUp"`, or the characters produced, such
   * as `"a"` or `"A"`. From 1 to 64 bytes, without control characters. */
  readonly key: string;
  /** Whether this down repeats a key that is held. */
  readonly repeat: boolean;
  /** The text the press enters, if any: empty for a key that produces
   * no character, on an up, and while Control or Meta is held. At most
   * 64 bytes, without control characters. */
  readonly text: string;
}

/**
 * The size the display laid out the text of a layer at, validated.
 *
 * A report comes after the transaction that set the text, so it may
 * describe text the app has replaced since; a report for the new text
 * follows if its size differs, so the last one is right.
 */
export interface TextSizeEvent {
  /** The layer. It may name a layer that no longer exists. */
  readonly layer: LayerId;
  /** The text's advance in logical pixels, which the horizontal
   * alignment places; for fixed-pitch text, the width of its cells. */
  readonly width: number;
  /** Its line box, which the vertical alignment places. */
  readonly height: number;
  /** From the top of the line box down to the baseline. */
  readonly baseline: number;
}
