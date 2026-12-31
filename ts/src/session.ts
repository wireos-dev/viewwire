// One app connected to one display.

import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  type DisplayToApp,
  DisplayToAppSchema,
  GestureEvent_Phase,
  KeyEvent_Phase,
  PointerEvent_Phase,
  PongSchema,
  WheelEvent_DeltaMode,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type {
  DeltaMode,
  GesturePhase,
  KeyPhase,
  PointerPhase,
  SceneGraphApp,
} from "./app.ts";
import {
  Capabilities,
  capabilitiesError,
  textSizeError,
} from "./capabilities.ts";
import { shortestInterval } from "./interval.ts";
import { keyError } from "./key.ts";
import { type IntoSceneGraphApp, intoSceneGraphApp } from "./into.ts";
import { LayerId } from "./layer-id.ts";
import { pointerButtonError, wheelError } from "./pointer.ts";
import { SceneProxy } from "./scene-proxy.ts";
import { TEXT_FIELD_EVENT_KINDS, textFieldError } from "./text-field.ts";
import { wireError } from "./wire-check.ts";

/** Why a message from the display was dropped. The session stays usable. */
export class InputError extends Error {
  /** `"decode"` if the bytes are not a message; `"invalidValue"` if a
   * position or size is NaN, infinite, or negative where it must not be,
   * or another value is one no display may send, such as a key event
   * beyond the protocol's limits. The message names the field that was
   * wrong, never its value. */
  readonly kind: "decode" | "invalidValue";

  constructor(kind: "decode" | "invalidValue", detail: string) {
    super(
      kind === "decode"
        ? `cannot decode message: ${detail}`
        : `invalid ${detail}`,
    );
    this.name = "InputError";
    this.kind = kind;
  }
}

const POINTER_PHASES: Partial<Record<PointerEvent_Phase, PointerPhase>> = {
  [PointerEvent_Phase.DOWN]: "down",
  [PointerEvent_Phase.UP]: "up",
  [PointerEvent_Phase.CANCEL]: "cancel",
  [PointerEvent_Phase.MOVE]: "move",
  [PointerEvent_Phase.LEAVE]: "leave",
  [PointerEvent_Phase.BUTTON_DOWN]: "buttonDown",
  [PointerEvent_Phase.BUTTON_UP]: "buttonUp",
};

const DELTA_MODES: Partial<Record<WheelEvent_DeltaMode, DeltaMode>> = {
  [WheelEvent_DeltaMode.PIXEL]: "pixel",
  [WheelEvent_DeltaMode.LINE]: "line",
  [WheelEvent_DeltaMode.PAGE]: "page",
};

const GESTURE_PHASES: Partial<Record<GestureEvent_Phase, GesturePhase>> = {
  [GestureEvent_Phase.BEGAN]: "began",
  [GestureEvent_Phase.CHANGED]: "changed",
  [GestureEvent_Phase.ENDED]: "ended",
};

/** The most pongs that wait to be taken. A ping beyond it is not
 * answered, as if it were lost. */
export const MAX_PONGS = 8;

const KEY_PHASES: Partial<Record<KeyEvent_Phase, KeyPhase>> = {
  [KeyEvent_Phase.DOWN]: "down",
  [KeyEvent_Phase.UP]: "up",
};

/**
 * One app connected to one display, independent of the transport.
 *
 * The transport passes each message from the display to `handleMessage`
 * and sends whatever `takeMessage` returns, until it returns none.
 *
 * The session answers the display's pings itself: the app never sees
 * them, and so never forwards them to an app it embeds.
 */
export class Session {
  private readonly app: SceneGraphApp;
  private readonly ui = new SceneProxy();
  private started = false;
  private woken: (() => void) | undefined;
  /** The ids of the pings not answered yet, oldest first. */
  private readonly pongs: number[] = [];

  /** `app` is an `App` made of views, or a `SceneGraphApp`. */
  constructor(app: IntoSceneGraphApp) {
    this.app = intoSceneGraphApp(app);
    this.app.onWake?.(() => this.woken?.());
  }

  /** Has `woken` called whenever the app asks to be ticked at once, as
   * `SceneGraphApp.onWake` says: the transport then calls `tick` soon,
   * not inside the call, and sends what `takeMessage` returns. */
  onWake(woken: () => void): void {
    this.woken = woken;
  }

  /** Lets the app build its initial UI, ideally after the display's first
   * message, which reports its viewport. Later calls do nothing. */
  start(): void {
    if (!this.started) {
      this.started = true;
      this.app.start(this.ui);
    }
  }

  /**
   * Decodes, validates, and dispatches one message from the display.
   *
   * Everything from the display is untrusted, so an invalid message is
   * dropped and reported, by throwing an `InputError`, and the session
   * continues.
   */
  handleMessage(bytes: Uint8Array): void {
    // The decoder does not look at wire types: see wire-check.ts.
    const refusal = wireError(DisplayToAppSchema, bytes);
    if (refusal !== undefined) {
      throw new InputError("decode", refusal);
    }
    let message: DisplayToApp;
    try {
      message = fromBinary(DisplayToAppSchema, bytes);
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      throw new InputError("decode", detail);
    }
    const body = message.body;
    switch (body.case) {
      case "viewport": {
        const { width, height, softKeyboard, softKeyboardHeight } = body.value;
        const valid = (v: number) => Number.isFinite(v) && v >= 0;
        if (!valid(width) || !valid(height)) {
          throw new InputError("invalidValue", "viewport size");
        }
        if (!valid(softKeyboardHeight)) {
          throw new InputError("invalidValue", "soft keyboard height");
        }
        const keyboard = softKeyboard ? softKeyboardHeight : undefined;
        // Compared as the protocol carries sizes, in single precision.
        const [oldWidth, oldHeight] = this.ui.viewport;
        const changed =
          Math.fround(oldWidth) !== width ||
          Math.fround(oldHeight) !== height ||
          this.ui.softKeyboard !== keyboard;
        this.ui.setViewport(width, height);
        this.ui.setSoftKeyboard(keyboard);
        // A display may report the same size again, for example after it
        // reconnects.
        if (this.started && changed) {
          this.app.viewportChanged?.(this.ui);
        }
        break;
      }
      case "pointer": {
        const pointer = body.value;
        if (!Number.isFinite(pointer.x) || !Number.isFinite(pointer.y)) {
          throw new InputError("invalidValue", "pointer position");
        }
        const invalidButton = pointerButtonError(pointer);
        if (invalidButton !== undefined) {
          throw new InputError("invalidValue", invalidButton);
        }
        const phase = POINTER_PHASES[pointer.phase];
        if (phase === undefined) {
          // Unknown phases come from a newer display.
          return;
        }
        if (this.started) {
          const { pointerId, x, y, button, buttons } = pointer;
          const { shift, control, alt, meta } = pointer;
          this.app.pointer?.(this.ui, {
            ...{ phase, pointerId, x, y, button, buttons },
            ...{ shift, control, alt, meta },
            layer: LayerId.fromWire(pointer.layerId),
          });
        }
        break;
      }
      case "gesture": {
        const gesture = body.value;
        // Written so that NaN fails.
        if (!(gesture.value >= 0 && gesture.value <= 1)) {
          throw new InputError("invalidValue", "gesture value");
        }
        const phase = GESTURE_PHASES[gesture.phase];
        if (phase === undefined) {
          // Unknown phases come from a newer display.
          return;
        }
        const layer = LayerId.fromWire(gesture.layerId);
        if (layer === undefined) {
          throw new InputError("invalidValue", "gesture layer");
        }
        if (this.started) {
          const { value, span } = gesture;
          this.app.gesture?.(this.ui, { phase, layer, value, span });
        }
        break;
      }
      case "key": {
        const key = body.value;
        const invalid = keyError(key);
        if (invalid !== undefined) {
          throw new InputError("invalidValue", invalid);
        }
        const phase = KEY_PHASES[key.phase];
        const layer = LayerId.fromWire(key.layerId);
        if (phase === undefined || layer === undefined) {
          // Unknown phases come from a newer display.
          return;
        }
        if (this.started) {
          const { code, shift, control, alt, meta, repeat, text } = key;
          const modifiers = { shift, control, alt, meta };
          const event = { phase, layer, code, key: key.key, ...modifiers };
          this.app.key?.(this.ui, { ...event, repeat, text });
        }
        break;
      }
      case "capabilities": {
        const invalid = capabilitiesError(body.value);
        if (invalid !== undefined) {
          throw new InputError("invalidValue", invalid);
        }
        const capabilities = Capabilities.fromMessage(body.value);
        const changed = !capabilities.equals(this.ui.capabilities);
        this.ui.setCapabilities(capabilities);
        // A display may send the same again, as after a resize.
        if (this.started && changed) {
          this.app.capabilitiesChanged?.(this.ui);
        }
        break;
      }
      case "textSize": {
        const size = body.value;
        const invalid = textSizeError(size);
        if (invalid !== undefined) {
          throw new InputError("invalidValue", invalid);
        }
        const layer = LayerId.fromWire(size.layerId);
        if (this.started && layer !== undefined) {
          const { width, height, baseline } = size;
          this.app.textSize?.(this.ui, { layer, width, height, baseline });
        }
        break;
      }
      case "textField": {
        const field = body.value;
        const invalid = textFieldError(field);
        if (invalid !== undefined) {
          throw new InputError("invalidValue", invalid);
        }
        const kind = TEXT_FIELD_EVENT_KINDS[field.kind];
        const layer = LayerId.fromWire(field.layerId);
        if (kind === undefined || layer === undefined) {
          // A kind from a newer display.
          return;
        }
        if (kind === "focus" || kind === "blur") {
          this.ui.textFieldFocused(layer, kind === "focus");
        }
        if (this.started) {
          this.app.textField?.(this.ui, {
            layer,
            kind,
            value: field.value,
            revision: Number(field.revision),
            selection: [field.selectionStart, field.selectionEnd],
          });
        }
        break;
      }
      case "wheel": {
        const wheel = body.value;
        const invalid = wheelError(wheel);
        if (invalid !== undefined) {
          throw new InputError("invalidValue", invalid);
        }
        const deltaMode = DELTA_MODES[wheel.deltaMode];
        const layer = LayerId.fromWire(wheel.layerId);
        if (deltaMode === undefined || layer === undefined) {
          // A unit from a newer display, which no app can scroll by.
          return;
        }
        if (this.started) {
          const { x, y, deltaX, deltaY, shift, control, alt, meta } = wheel;
          this.app.wheel?.(this.ui, {
            ...{ layer, x, y, deltaX, deltaY, deltaMode },
            ...{ shift, control, alt, meta },
          });
        }
        break;
      }
      case "ping":
        // Answered before the app starts too.
        if (this.pongs.length < MAX_PONGS) {
          this.pongs.push(body.value.id);
        }
        break;
      default:
        // A message from a newer display.
        break;
    }
  }

  /** Advances the app's timer. Call it every `tickInterval`. */
  tick(): void {
    if (this.started) {
      this.app.tick?.(this.ui);
    }
  }

  /** How often the app wants `tick` called, in milliseconds, if at all.
   * Throws if the app asks for an interval that is not a finite number,
   * zero or more. */
  tickInterval(): number | undefined {
    return shortestInterval([this.app.tickInterval?.()]);
  }

  /** The next encoded message to send to the display: the answer to a
   * ping first, then a transaction if the app changed anything. Call it
   * until it returns none. */
  takeMessage(): Uint8Array | undefined {
    const id = this.pongs.shift();
    if (id !== undefined) {
      const body = { case: "pong" as const, value: create(PongSchema, { id }) };
      return toBinary(AppToDisplaySchema, create(AppToDisplaySchema, { body }));
    }
    const transaction = this.ui.takeTransaction();
    if (!transaction) {
      return undefined;
    }
    const body = { case: "transaction" as const, value: transaction };
    return toBinary(AppToDisplaySchema, create(AppToDisplaySchema, { body }));
  }
}
