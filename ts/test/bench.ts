// A bench for testing an app: the app in a session, connected to the
// display's real scene, with a pointer to tap and drag where things are
// drawn. The display follows the pointer by itself, as a real one does.
// Apps import it as "viewwire/testing". It needs the scene compiled to
// WebAssembly, which ../scripts/build-test-scene.sh builds.

import {
  type MessageInitShape,
  create,
  fromBinary,
  toBinary,
} from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  CapabilitiesSchema,
  DisplayToAppSchema,
  GestureEvent_Phase,
  KeyEvent_Phase,
  PointerEvent_Phase,
  TextFieldEvent_Kind,
  WheelEvent_DeltaMode,
} from "../gen/viewwire/v1/viewwire_pb.js";
import {
  type DeltaMode,
  ImperativeAdapter,
  type IntoSceneGraphApp,
  type KeyEvent,
  type Modifiers,
  type SceneGraphApp,
  Session,
  ViewAdapter,
  intoSceneGraphApp,
} from "../src/index.ts";
import { Display, type DisplayTextField, type Drawn } from "./display.ts";

export type { DisplayTextField, Drawn } from "./display.ts";

const PHASES = {
  down: PointerEvent_Phase.DOWN,
  move: PointerEvent_Phase.MOVE,
  up: PointerEvent_Phase.UP,
  cancel: PointerEvent_Phase.CANCEL,
  leave: PointerEvent_Phase.LEAVE,
} as const;

const GESTURE_PHASES = {
  began: GestureEvent_Phase.BEGAN,
  changed: GestureEvent_Phase.CHANGED,
  ended: GestureEvent_Phase.ENDED,
} as const;

const DELTA_MODES = {
  pixel: WheelEvent_DeltaMode.PIXEL,
  line: WheelEvent_DeltaMode.LINE,
  page: WheelEvent_DeltaMode.PAGE,
} as const;

/** How far the web display scrolls a gesture value for a line and for a
 * page of a wheel, in logical pixels. */
const WHEEL_LINE = 40;
const WHEEL_PAGE = 800;

/** The modifiers `Bench.pointer`, `Bench.button`, and `Bench.wheel` say
 * are held; what is left out is not. */
export type ModifierOptions = Partial<Modifiers>;

/** What `Bench.wheel` says of a turn besides its deltas: in logical
 * pixels unless `deltaMode` says otherwise, with no modifier unless
 * given. */
export interface WheelOptions extends ModifierOptions {
  readonly deltaMode?: DeltaMode;
}

function modifiers(options: ModifierOptions): Modifiers {
  const { shift = false, control = false, alt = false, meta = false } = options;
  return { shift, control, alt, meta };
}

/** What `Bench.key` says of a key besides its `key` value; what is left
 * out is a down, of an unknown physical key, with no modifier, that
 * does not repeat and enters no text. */
export type KeyOptions = Partial<Omit<KeyEvent, "key" | "layer">>;

/** What the bench's display has, which it tells the app before it
 * starts: every feature it can show, one pixel of the screen for each
 * logical pixel, no physical density, and fonts that measure as `Display.measureTexts`
 * says. */
export const BENCH_CAPABILITIES: MessageInitShape<typeof CapabilitiesSchema> = {
  features: [
    "keys",
    "fixed-pitch-text",
    "text-size-reports",
    "pointer-buttons",
    "wheel-events",
    "text-fields",
  ],
  screenPixelsPerLogicalPixel: 1,
  fonts: ["sans-serif", "serif", "monospace"].map((family) => ({
    family,
    zeroAdvance: 0.5,
    ascent: 1,
    descent: 0.25,
    lineHeight: 1.25,
  })),
};

export class Bench {
  readonly display = new Display();
  private readonly app: SceneGraphApp;
  private readonly session: Session;
  /** The display's time, in milliseconds. */
  now = 0;
  private operations = 0;
  /** Whether the app has asked to be ticked, and whether the bench is
   * giving it something already. */
  private woken = false;
  private busy = false;
  /** Whether the display reports the sizes of text that asks for them,
   * as the bench's does unless a test sets this to false, to see an app
   * on a display that never reports. */
  reportsTextSizes = true;
  /** The buttons each pointer holds, as `PointerEvent.buttons`. */
  private readonly held = new Map<number, number>();

  /** Starts `app` on a display with a viewport of this size. */
  constructor(app: IntoSceneGraphApp, width = 800, height = 600) {
    this.app = intoSceneGraphApp(app);
    this.session = new Session(this.app);
    // A message from outside the display is handled as soon as the
    // bench is not in the middle of something else.
    this.session.onWake(() => {
      this.woken = true;
      if (!this.busy) {
        this.sync();
      }
    });
    this.report(width, height);
    this.capabilities(BENCH_CAPABILITIES);
    this.during(() => this.session.start());
    this.sync();
  }

  private report(width: number, height: number): void {
    const viewport = { case: "viewport" as const, value: { width, height } };
    this.send(create(DisplayToAppSchema, { body: viewport }));
  }

  /** Has the display say it is and has something else, as one whose
   * window moved to another screen does, and reports it to the app. */
  capabilities(
    capabilities: MessageInitShape<typeof CapabilitiesSchema>,
  ): void {
    const value = create(CapabilitiesSchema, capabilities);
    this.send(
      create(DisplayToAppSchema, { body: { case: "capabilities", value } }),
    );
    this.sync();
  }

  /** Has the display's fonts advance a grapheme cluster by `ems` ems,
   * instead of half an em or, if it is wide, a whole one, as another
   * display's fonts may, and reports the sizes of text that this
   * changes. A Mac's `⌘` is nearly an em wide, for example. */
  advance(cluster: string, ems: number): void {
    this.display.setAdvance(cluster, ems);
    this.sync();
  }

  /** Gives the display a viewport of another size, as when its window
   * is resized, and reports it to the app. */
  resize(width: number, height: number): void {
    this.report(width, height);
    this.sync();
  }

  private send(
    message: ReturnType<typeof create<typeof DisplayToAppSchema>>,
  ): void {
    this.during(() =>
      this.session.handleMessage(toBinary(DisplayToAppSchema, message)),
    );
  }

  /** Runs a step of the app's. An app that wakes during it waits for
   * the next `sync`. */
  private during(step: () => void): void {
    const before = this.busy;
    this.busy = true;
    try {
      step();
    } finally {
      this.busy = before;
    }
  }

  /** Gives the display what the app has sent, after ticking the app
   * for as long as it asks to be woken, and reports the sizes of text
   * that asks for them, until the app sends nothing more. Throws if the
   * display would reject any of it. */
  sync(): void {
    for (let rounds = 0; ; rounds += 1) {
      while (this.woken) {
        this.woken = false;
        this.during(() => this.session.tick());
      }
      for (
        let message = this.session.takeMessage();
        message;
        message = this.session.takeMessage()
      ) {
        this.display.apply(message, this.now);
        const { body } = fromBinary(AppToDisplaySchema, message);
        if (body.case === "transaction") {
          this.operations += body.value.operations.length;
        }
      }
      const sizes = this.reportsTextSizes ? this.display.measureTexts() : [];
      if (sizes.length === 0) {
        return;
      }
      if (rounds === 100) {
        throw new Error("the sizes of the app's text never settle");
      }
      for (const { layer: layerId, width, height, baseline } of sizes) {
        const value = { layerId, width, height, baseline };
        this.send(
          create(DisplayToAppSchema, { body: { case: "textSize", value } }),
        );
      }
    }
  }

  /** How many operations the app has sent the display so far: the
   * difference across an event is how much the app changed for it. */
  get operationCount(): number {
    return this.operations;
  }

  /** Puts the pointer at a point, over the layer the display finds
   * there, or over none if it leaves. The display follows it by itself
   * first, so looks begin and end and gesture values are dragged, and
   * then reports it to the app, with the gesture values it changed.
   * `"cancel"` takes a pressed pointer away, and `"leave"` one that is
   * not down. Another `pointerId` is another finger. `"down"` and `"up"`
   * are of the primary button; `button` presses the others. */
  pointer(
    phase: keyof typeof PHASES,
    x: number,
    y: number,
    pointerId = 1,
    options: ModifierOptions = {},
  ): void {
    const held = this.held.get(pointerId) ?? 0;
    const buttons =
      phase === "down"
        ? held | 1
        : phase === "up" || phase === "cancel"
          ? held & ~1
          : held;
    this.sendPointer(PHASES[phase], 0, buttons, x, y, pointerId, options);
  }

  /**
   * Presses a button of the pointer, or releases it with the phase
   * `"up"`, numbered as `PointerButton` numbers them: the primary
   * presses as `pointer` does, and the others with the phases
   * `"buttonDown"` and `"buttonUp"`, which change nothing on the
   * display. The display reports which buttons are held with each
   * event.
   */
  button(
    phase: "down" | "up",
    button: number,
    x: number,
    y: number,
    options: ModifierOptions = {},
  ): void {
    if (button === 0) {
      this.pointer(phase, x, y, 1, options);
      return;
    }
    const held = this.held.get(1) ?? 0;
    const down = phase === "down";
    const buttons = down ? held | (1 << button) : held & ~(1 << button);
    const named = down
      ? PointerEvent_Phase.BUTTON_DOWN
      : PointerEvent_Phase.BUTTON_UP;
    this.sendPointer(named, button, buttons, x, y, 1, options);
  }

  /**
   * Turns a wheel at a point, as the display does: over a layer that
   * asks for wheel events, or within one, it sends the app a wheel
   * event, and elsewhere it moves the gesture values that take the wheel
   * and reports them, unless Control is held, which zooms the page.
   * Returns what happened.
   */
  wheel(
    x: number,
    y: number,
    deltaX: number,
    deltaY: number,
    options: WheelOptions = {},
  ): "sent" | "scrolled" | "nothing" {
    this.frame();
    const { deltaMode = "pixel" } = options;
    const held = modifiers(options);
    const hit = this.display.hitTest(x, y, this.now);
    const layerId = this.display.wheelEventsLayer(hit, held.control);
    if (layerId !== 0) {
      const value = {
        ...{ layerId, x, y, deltaX, deltaY },
        deltaMode: DELTA_MODES[deltaMode],
        ...held,
      };
      this.send(create(DisplayToAppSchema, { body: { case: "wheel", value } }));
      this.sync();
      return "sent";
    }
    if (held.control) {
      return "nothing";
    }
    const unit =
      deltaMode === "line" ? WHEEL_LINE : deltaMode === "page" ? WHEEL_PAGE : 1;
    const moved = this.display.wheel(
      hit,
      deltaX * unit,
      deltaY * unit,
      this.now,
    );
    this.sendGestures();
    this.sync();
    return moved ? "scrolled" : "nothing";
  }

  /** Whether the display keeps the platform's context menu away at a
   * point: over a layer that suppresses it, or within one. */
  contextMenuSuppressed(x: number, y: number): boolean {
    return this.display.contextMenuSuppressed(
      this.display.hitTest(x, y, this.now),
    );
  }

  /** The link that a tap at a point opens, as the display would: that
   * of the layer hit or of its innermost ancestor with one, or
   * `undefined` for none. */
  linkAt(x: number, y: number): string | undefined {
    const link = this.display.linkAt(this.display.hitTest(x, y, this.now));
    return link === "" ? undefined : link;
  }

  private sendPointer(
    phase: PointerEvent_Phase,
    button: number,
    buttons: number,
    x: number,
    y: number,
    pointerId: number,
    options: ModifierOptions,
  ): void {
    this.frame();
    const named = (Object.keys(PHASES) as (keyof typeof PHASES)[]).find(
      (key) => PHASES[key] === phase,
    );
    const layerId =
      phase === PointerEvent_Phase.LEAVE
        ? 0
        : this.display.hitTest(x, y, this.now);
    if (named !== undefined) {
      this.display.pointer(named, pointerId, layerId, x, y, this.now);
    }
    if (buttons === 0) {
      this.held.delete(pointerId);
    } else {
      this.held.set(pointerId, buttons);
    }
    const pointer = {
      ...{ phase, pointerId, x, y, layerId, button, buttons },
      ...modifiers(options),
    };
    this.send(
      create(DisplayToAppSchema, { body: { case: "pointer", value: pointer } }),
    );
    this.sendGestures();
    this.sync();
  }

  /** Sends the app the gesture values the display changed. */
  private sendGestures(): void {
    for (const event of this.display.takeGestureEvents()) {
      const { layer: layerId, value, span } = event;
      const gesture = {
        phase: GESTURE_PHASES[event.phase],
        layerId,
        value,
        span,
      };
      this.send(
        create(DisplayToAppSchema, {
          body: { case: "gesture", value: gesture },
        }),
      );
    }
  }

  /** Presses at one point, moves through `steps` points on the way to
   * another, and releases there, letting `ms` pass after each event:
   * slowly enough, by default, that nothing is flung. */
  drag(
    from: readonly [x: number, y: number],
    to: readonly [x: number, y: number],
    steps = 2,
    ms = 100,
  ): void {
    const at = (step: number): [number, number] => [
      from[0] + ((to[0] - from[0]) * step) / steps,
      from[1] + ((to[1] - from[1]) * step) / steps,
    ];
    this.pointer("down", ...from);
    for (let step = 1; step <= steps; step += 1) {
      this.now += ms;
      this.pointer("move", ...at(step));
    }
    this.now += ms;
    this.pointer("up", ...to);
    this.now += ms;
  }

  /** Draws a frame, as the display does many times a second: a gesture
   * value that a wheel turned, and that it has not turned for a while,
   * settles on a snap point, and the app hears it. Input and ticks draw
   * one first. */
  frame(): void {
    if (this.display.settleWheels(this.now)) {
      this.sendGestures();
    }
    this.sync();
  }

  /** Ticks the app once, as its host does every `tickInterval`. */
  tick(): void {
    this.frame();
    this.during(() => this.session.tick());
    this.sync();
  }

  /** How often the app wants to be ticked, in milliseconds, if at all. */
  tickInterval(): number | undefined {
    return this.session.tickInterval();
  }

  /** Lets what the app waits for in real time be over, and ticks it: the
   * timers of an app made of views fire, and what removed widgets left
   * behind to play their exits goes. An app of layers is only ticked. */
  expire(): void {
    if (this.app instanceof ImperativeAdapter) {
      this.app.expireExits();
      if (this.app.app instanceof ViewAdapter) {
        this.app.app.expireTimers();
      }
    }
    this.tick();
  }

  /** Presses a key, or releases it with the phase `"up"`, as the
   * display reports it: only while a layer has the keyboard focus, and
   * for that layer. Returns whether the app was sent the key. */
  /** What was typed into each field's control, and the app's revision
   * it was typed over. */
  private readonly typed = new Map<number, [string, number]>();

  /** The text fields the display shows, in drawing order, each with the
   * text its control shows: what was typed into it, unless the app has
   * set a newer revision since. */
  fields(): DisplayTextField[] {
    return this.display.textFields(this.now).map((field) => {
      const typed = this.typed.get(field.layer);
      return typed && typed[1] >= field.revision
        ? { ...field, value: typed[0] }
        : field;
    });
  }

  /** The field whose placeholder or value is `text`. Throws if none is. */
  field(text: string): DisplayTextField {
    const found = this.fields().find(
      (field) => field.placeholder === text || field.value === text,
    );
    if (found === undefined) {
      throw new Error(`no text field shows ${JSON.stringify(text)}`);
    }
    return found;
  }

  /** Types into a text field as its control would: gives it the focus
   * first, with a focus event, if it has not, and then reports `value`
   * as a change, with the caret at its end unless `options.selection`
   * says. The display's field keeps the value the app last set, since an
   * app does not send back what it heard. The
   * field is `field`'s layer, or the one whose placeholder or value is
   * `field`. */
  typeInto(
    field: string | number,
    value: string,
    options: {
      readonly selection?: readonly [number, number];
      /** The app's revision the display had shown, if not the field's
       * latest, as when the app's change is still on its way. */
      readonly revision?: number;
    } = {},
  ): void {
    const layer = typeof field === "number" ? field : this.field(field).layer;
    if (this.display.keyboardFocus !== layer) {
      this.display.focusTextField(layer);
      this.fieldEvent(layer, TextFieldEvent_Kind.FOCUS);
    }
    const end = [...value].length;
    this.fieldEvent(
      layer,
      TextFieldEvent_Kind.CHANGE,
      value,
      options.selection ?? [end, end],
      options.revision,
    );
  }

  /** Presses Enter in the focused single line field. */
  submit(): void {
    this.fieldEvent(this.display.keyboardFocus, TextFieldEvent_Kind.SUBMIT);
  }

  /** Takes the focus from the focused text field, as a press elsewhere
   * does, with a blur event. */
  blurField(): void {
    const layer = this.display.keyboardFocus;
    if (this.display.blurTextField(layer)) {
      this.fieldEvent(layer, TextFieldEvent_Kind.BLUR);
    }
  }

  /** The commands the app sent rich text fields since the last call, as
   * `[layer, command]`, the command named as the display names it, such
   * as `"Bold"`. */
  fieldCommands(): [number, string][] {
    return this.display.takeTextFieldCommands();
  }

  private fieldEvent(
    layerId: number,
    kind: TextFieldEvent_Kind,
    value?: string,
    selection: readonly [number, number] = [0, 0],
    shownRevision?: number,
  ): void {
    const field = this.fields().find((one) => one.layer === layerId);
    const shown = value ?? field?.value ?? "";
    const shownBefore = shownRevision ?? field?.revision ?? 0;
    const revision = BigInt(shownBefore);
    if (value !== undefined) {
      this.typed.set(layerId, [value, shownBefore]);
    }
    const [selectionStart, selectionEnd] = selection;
    const body = {
      case: "textField" as const,
      value: {
        layerId,
        kind,
        value: shown,
        revision,
        selectionStart,
        selectionEnd,
      },
    };
    this.send(create(DisplayToAppSchema, { body }));
    this.sync();
  }

  key(key: string, options: KeyOptions = {}): boolean {
    const layerId = this.display.keyboardFocus;
    if (layerId === 0) {
      return false;
    }
    const { phase: named, code = "", repeat = false, text = "" } = options;
    const {
      shift = false,
      control = false,
      alt = false,
      meta = false,
    } = options;
    const phase = named === "up" ? KeyEvent_Phase.UP : KeyEvent_Phase.DOWN;
    const modifiers = { shift, control, alt, meta };
    const value = { phase, layerId, code, key, ...modifiers, repeat, text };
    this.send(create(DisplayToAppSchema, { body: { case: "key", value } }));
    this.sync();
    return true;
  }

  /** Types `text`, a character at a time: for each, a down that enters
   * it and an up. Returns whether the app was sent the keys. */
  type(text: string): boolean {
    let sent = true;
    for (const character of text) {
      sent &&= this.key(character, { text: character });
      sent &&= this.key(character, { phase: "up" });
    }
    return sent;
  }

  /** Presses and releases at a point, then lets `ms` pass. */
  tap(x: number, y: number, ms = 100): void {
    this.pointer("down", x, y);
    this.pointer("up", x, y);
    this.now += ms;
  }

  /** What the display draws now, in drawing order. */
  draw(): Drawn[] {
    return this.display.draw(this.now);
  }

  /** The texts drawn now, in drawing order. */
  texts(): string[] {
    return this.display.texts(this.now);
  }

  /** Where the first text equal to `text` is drawn, as
   * `[x, y, width, height]`. Throws if it is not drawn. */
  rectOf(text: string): [number, number, number, number] {
    const drawn = this.draw().find(
      (one) => one.kind === "text" && one.text === text,
    );
    if (!drawn?.rect) {
      throw new Error(`"${text}" is not drawn`);
    }
    return drawn.rect;
  }

  /** Taps the middle of the first text equal to `text`. */
  tapText(text: string): void {
    const [x, y, width, height] = this.rectOf(text);
    this.tap(x + width / 2, y + height / 2);
  }
}
