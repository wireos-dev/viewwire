import { expect, test } from "bun:test";
import {
  type MessageInitShape,
  create,
  fromBinary,
  toBinary,
} from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  DisplayToAppSchema,
  GestureEvent_Phase,
  KeyEvent_Phase,
  PointerEvent_Phase,
  WheelEvent_DeltaMode,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { SceneGraphApp } from "../src/app.ts";
import { InputError, MAX_PONGS, Session } from "../src/session.ts";
import { rect } from "../src/values.ts";
import { Display } from "./display.ts";

/** A session whose app records what it receives. */
function recording(): [Session, string[]] {
  const log: string[] = [];
  const recorder: SceneGraphApp = {
    start(ui) {
      const [w, h] = ui.viewport;
      const root = ui.createLayer({ frame: rect(0, 0, w, h) });
      ui.setRoot(root);
      log.push(`start ${w}x${h}`);
    },
    viewportChanged(ui) {
      const [w, h] = ui.viewport;
      const keyboard = ui.softKeyboard;
      log.push(
        `viewport ${w}x${h}${keyboard === undefined ? "" : ` keyboard ${keyboard}`}`,
      );
    },
    pointer(_ui, event) {
      log.push(`${event.phase} ${event.layer}`);
    },
    gesture(_ui, event) {
      log.push(`${event.phase} ${event.layer} ${event.value}`);
    },
    key(_ui, event) {
      const { phase, layer, code, key, text } = event;
      const { shift, control, alt, meta, repeat } = event;
      const flags = [shift, control, alt, meta, repeat].map(Number).join("");
      log.push(`${phase} ${layer} ${code} ${key} ${flags} [${text}]`);
    },
  };
  return [new Session(recorder), log];
}

type Body = NonNullable<MessageInitShape<typeof DisplayToAppSchema>["body"]>;

function encode(body: Body): Uint8Array {
  return toBinary(DisplayToAppSchema, create(DisplayToAppSchema, { body }));
}

function viewport(
  width: number,
  height: number,
  keyboard?: number,
): Uint8Array {
  const softKeyboard = keyboard !== undefined;
  const softKeyboardHeight = keyboard ?? 0;
  return encode({
    case: "viewport",
    value: { width, height, softKeyboard, softKeyboardHeight },
  });
}

function pointer(phase: number, x: number, layerId: number): Uint8Array {
  const value = { phase, pointerId: 1, x, y: 0, layerId };
  return encode({ case: "pointer", value });
}

function gesture(phase: number, layerId: number, value: number): Uint8Array {
  const event = { phase, layerId, value, span: 100 };
  return encode({ case: "gesture", value: event });
}

type Key = MessageInitShape<typeof DisplayToAppSchema>["body"] & {
  case: "key";
};

/** A key event for layer 3, with `more` in place of what a plain down of
 * the physical key A has. */
function key(key: string, text = "", more: Key["value"] = {}): Uint8Array {
  const phase = KeyEvent_Phase.DOWN;
  const value = { phase, layerId: 3, code: "KeyA", key, text, ...more };
  return encode({ case: "key", value });
}

/** The error that handling `bytes` throws. */
function refused(session: Session, bytes: Uint8Array): InputError {
  try {
    session.handleMessage(bytes);
  } catch (error) {
    if (error instanceof InputError) {
      return error;
    }
    throw error;
  }
  throw new Error("the message was not refused");
}

test("start sees the reported viewport", () => {
  const [session, log] = recording();
  session.handleMessage(viewport(320, 480));
  session.start();
  expect(log).toEqual(["start 320x480"]);
  const bytes = session.takeMessage();
  expect(bytes).toBeDefined();
  const message = fromBinary(AppToDisplaySchema, bytes as Uint8Array);
  expect(message.body.case).toBe("transaction");
  // The display takes it as it is.
  const display = new Display();
  display.apply(bytes as Uint8Array, 0);
  expect(display.hitTest(300, 400, 0)).toBe(1);
  expect(session.takeMessage()).toBeUndefined();
});

test("starting again does nothing", () => {
  const [session, log] = recording();
  session.start();
  session.start();
  expect(log).toEqual(["start 800x600"]);
});

test("the same viewport again is not a change", () => {
  const [session, log] = recording();
  session.handleMessage(viewport(320, 480));
  session.start();
  session.handleMessage(viewport(320, 480));
  session.handleMessage(viewport(640, 480));
  expect(log).toEqual(["start 320x480", "viewport 640x480"]);
});

test("a soft keyboard shown or hidden is a change of the viewport", () => {
  const [session, log] = recording();
  session.handleMessage(viewport(320, 480));
  session.start();
  session.handleMessage(viewport(320, 200, 280));
  // The same size, with the keyboard gone: still a change.
  session.handleMessage(viewport(320, 200));
  expect(log).toEqual([
    "start 320x480",
    "viewport 320x200 keyboard 280",
    "viewport 320x200",
  ]);
});

test("dispatches viewport changes and pointers after start", () => {
  const [session, log] = recording();
  session.handleMessage(pointer(PointerEvent_Phase.DOWN, 0, 1));
  session.start();
  session.handleMessage(viewport(100, 50));
  session.handleMessage(pointer(PointerEvent_Phase.UP, 0, 0));
  session.handleMessage(pointer(PointerEvent_Phase.MOVE, 0, 1));
  session.handleMessage(pointer(PointerEvent_Phase.LEAVE, 0, 0));
  session.handleMessage(pointer(PointerEvent_Phase.CANCEL, 0, 2));
  expect(log).toEqual([
    "start 800x600",
    "viewport 100x50",
    "up undefined",
    "move 1",
    "leave undefined",
    "cancel 2",
  ]);
});

test("rejects invalid input and keeps going", () => {
  const [session, log] = recording();
  session.start();
  expect(refused(session, Uint8Array.of(0xff, 0xff, 0xff)).kind).toBe("decode");
  for (const invalid of [
    viewport(Number.NaN, 1),
    viewport(1, -1),
    viewport(Infinity, 1),
    viewport(1, 1, -1),
    viewport(1, 1, Number.NaN),
    pointer(PointerEvent_Phase.DOWN, Infinity, 1),
    pointer(PointerEvent_Phase.DOWN, Number.NaN, 1),
  ]) {
    expect(refused(session, invalid).kind).toBe("invalidValue");
  }
  session.handleMessage(pointer(PointerEvent_Phase.DOWN, 1, 1));
  expect(log.at(-1)).toBe("down 1");
  // What was refused changed nothing.
  expect(log.length).toBe(2);
});

test("dispatches gestures and rejects invalid ones", () => {
  const [session, log] = recording();
  session.start();
  const G = GestureEvent_Phase;
  session.handleMessage(gesture(G.BEGAN, 1, 0.25));
  session.handleMessage(gesture(G.ENDED, 1, 1));
  session.handleMessage(gesture(G.UNSPECIFIED, 1, 0.5));
  for (const invalid of [
    gesture(G.CHANGED, 1, 1.5),
    gesture(G.CHANGED, 1, Number.NaN),
  ]) {
    expect(refused(session, invalid).message).toBe("invalid gesture value");
  }
  expect(refused(session, gesture(G.CHANGED, 0, 0.5)).message).toBe(
    "invalid gesture layer",
  );
  expect(log.slice(1)).toEqual(["began 1 0.25", "ended 1 1"]);
});

test("ignores unknown phases", () => {
  const [session, log] = recording();
  session.start();
  session.handleMessage(pointer(PointerEvent_Phase.UNSPECIFIED, 0, 1));
  // A phase that a newer display knows.
  session.handleMessage(pointer(99, 0, 1));
  session.handleMessage(gesture(99, 1, 0.5));
  // A message with nothing this version knows.
  session.handleMessage(new Uint8Array(0));
  expect(log.length).toBe(1);
});

test("a session ticks its app once it has started", () => {
  let ticks = 0;
  const app: SceneGraphApp = {
    start() {},
    tickInterval: () => (ticks < 2 ? 5 : undefined),
    tick(ui) {
      ticks += 1;
      ui.createLayer();
    },
  };
  const ticking = new Session(app);
  ticking.tick();
  expect(ticks).toBe(0);
  ticking.start();
  expect(ticking.tickInterval()).toBe(5);
  ticking.tick();
  ticking.tick();
  expect(ticking.tickInterval()).toBeUndefined();
  expect(ticking.takeMessage()).toBeDefined();
  // An app that has no timer, and hears of nothing, is still an app.
  const quiet = new Session({ start() {} });
  quiet.start();
  expect(quiet.tickInterval()).toBeUndefined();
  quiet.tick();
  quiet.handleMessage(viewport(1, 1));
  quiet.handleMessage(pointer(PointerEvent_Phase.DOWN, 0, 1));
  quiet.handleMessage(gesture(GestureEvent_Phase.BEGAN, 1, 0.5));
});

test("dispatches keys as they were sent", () => {
  const [session, log] = recording();
  // Before the app has started, a key is dropped.
  session.handleMessage(key("a", "a"));
  session.start();
  session.handleMessage(key("A", "A", { shift: true, repeat: true }));
  session.handleMessage(
    key("c", "", { control: true, alt: true, meta: true, code: "KeyC" }),
  );
  session.handleMessage(key("ArrowUp", "", { phase: KeyEvent_Phase.UP }));
  session.handleMessage(key("\u{1f600}", "\u{1f600}", { code: "" }));
  // A phase from a newer display is ignored.
  session.handleMessage(key("a", "", { phase: 99 as KeyEvent_Phase }));
  expect(log.slice(1)).toEqual([
    "down 3 KeyA A 10001 [A]",
    "down 3 KeyC c 01110 []",
    "up 3 KeyA ArrowUp 00000 []",
    "down 3  \u{1f600} 00000 [\u{1f600}]",
  ]);
});

test("drops keys that break a limit, without quoting them", () => {
  const [session, log] = recording();
  session.start();
  const up = { phase: KeyEvent_Phase.UP };
  const invalid: [Uint8Array, string][] = [
    [key("a", "a", { layerId: 0 }), "invalid key layer"],
    [key("a", "a", { code: "Key A" }), "invalid key code"],
    [key("a", "a", { code: "A".repeat(33) }), "invalid key code"],
    [key(""), "invalid key value"],
    [key("k".repeat(65)), "invalid key value"],
    // 33 characters of two bytes each are 66 bytes.
    [key("\u00e9".repeat(33)), "invalid key value"],
    [key("\u001b"), "invalid key value"],
    [key("Enter", "\r"), "invalid key text"],
    [key("a", "\u009b"), "invalid key text"],
    [key("s", "secret".repeat(11)), "invalid key text"],
    [key("a", "a", up), "invalid key up with text or repeat"],
    [
      key("a", "", { ...up, repeat: true }),
      "invalid key up with text or repeat",
    ],
  ];
  for (const [bytes, message] of invalid) {
    const error = refused(session, bytes);
    expect(error.kind).toBe("invalidValue");
    expect(error.message).toBe(message);
  }
  // What is just within the limits is heard.
  session.handleMessage(key("\u00e9".repeat(32), "k".repeat(64)));
  session.handleMessage(key("a", "a", { code: "A".repeat(32) }));
  expect(log.length).toBe(3);
});

/** A session whose app records the capabilities and text sizes it
 * hears. */
function measuring(): [Session, string[]] {
  const log: string[] = [];
  const app: SceneGraphApp = {
    start(ui) {
      log.push(`start ${ui.capabilities?.features.join(",")}`);
    },
    capabilitiesChanged(ui) {
      const told = ui.capabilities;
      const monospace = told?.font("monospace")?.zeroAdvance;
      const density = told?.logicalPixelsPerInch;
      log.push(
        `capabilities ${told?.features.join(",")} x${told?.screenPixelsPerLogicalPixel} ${density} ${monospace}`,
      );
    },
    textSize(_ui, { layer, width, height, baseline }) {
      log.push(`text ${layer} ${width}x${height} ${baseline}`);
    },
  };
  return [new Session(app), log];
}

function capabilities(
  features: string[],
  screenPixelsPerInch?: number,
): Uint8Array {
  const monospace = {
    family: "monospace",
    zeroAdvance: 0.5,
    ascent: 1,
    descent: 0.25,
    lineHeight: 1.25,
  };
  const value = {
    features,
    screenPixelsPerLogicalPixel: 2,
    screenPixelsPerInch,
    fonts: [monospace],
  };
  return encode({ case: "capabilities", value });
}

function textSize(
  layerId: number,
  width: number,
  height: number,
  baseline: number,
): Uint8Array {
  const value = { layerId, width, height, baseline };
  return encode({ case: "textSize", value });
}

test("keeps the capabilities and dispatches their changes", () => {
  const [session, log] = measuring();
  session.handleMessage(capabilities(["keys"]));
  session.start();
  // The same again is no change; another density is.
  session.handleMessage(capabilities(["keys"]));
  session.handleMessage(capabilities(["keys", "fixed-pitch-text"], 220));
  expect(log).toEqual([
    "start keys",
    "capabilities keys,fixed-pitch-text x2 110 0.5",
  ]);
});

test("reads the shortcut modifier, and Control from a display that does not say", () => {
  const modifier = (shortcutModifier: number) => {
    let seen: string | undefined;
    const app: SceneGraphApp = {
      start(ui) {
        seen = ui.capabilities?.shortcutModifier;
      },
    };
    const session = new Session(app);
    const value = { screenPixelsPerLogicalPixel: 2, shortcutModifier };
    session.handleMessage(encode({ case: "capabilities", value }));
    session.start();
    return seen;
  };
  expect(modifier(0)).toBe("control");
  expect(modifier(1)).toBe("control");
  expect(modifier(2)).toBe("meta");
  // From a newer display.
  expect(modifier(99)).toBe("control");
});

test("reads where the user is, and leaves out what the display does not know", () => {
  const region = (value: object) => {
    let seen: object | undefined;
    const app: SceneGraphApp = {
      start(ui) {
        seen = ui.capabilities?.region;
      },
    };
    const session = new Session(app);
    const body = { screenPixelsPerLogicalPixel: 2, ...value };
    session.handleMessage(encode({ case: "capabilities", value: body }));
    session.start();
    return seen;
  };
  expect(
    region({
      timeZone: "Asia/Taipei",
      locale: "zh-TW",
      firstDayOfWeek: 7,
      hourCycle: 1,
    }),
  ).toEqual({
    timeZone: "Asia/Taipei",
    locale: "zh-TW",
    firstDayOfWeek: 7,
    hourCycle: 12,
  });
  expect(region({ hourCycle: 2 })).toEqual({ hourCycle: 24 });
  expect(region({ hourCycle: 99 })).toEqual({});
  // What breaks a limit is refused, naming the field.
  expect(() => region({ timeZone: "Asia/Taipei " })).toThrow("time zone");
  expect(() => region({ timeZone: "a".repeat(65) })).toThrow("time zone");
  expect(() => region({ locale: "en_US" })).toThrow("locale");
  expect(() => region({ firstDayOfWeek: 8 })).toThrow("first day");
});

test("reads how far a pointer may move and still tap, if the display says", () => {
  const slops = (value: object) => {
    let seen: object | undefined;
    const app: SceneGraphApp = {
      start(ui) {
        seen = ui.capabilities?.tapSlops;
      },
    };
    const session = new Session(app);
    const body = { screenPixelsPerLogicalPixel: 2, ...value };
    session.handleMessage(encode({ case: "capabilities", value: body }));
    session.start();
    return seen;
  };
  expect(slops({ tapSlop: 4, touchTapSlop: 10 })).toEqual({
    tapSlop: 4,
    touchTapSlop: 10,
  });
  // A display older than the fields.
  expect(slops({})).toEqual({});
  expect(() => slops({ tapSlop: 0 })).toThrow("tap slop");
  expect(() => slops({ touchTapSlop: 65 })).toThrow("touch tap slop");
  expect(() => slops({ touchTapSlop: Number.NaN })).toThrow("touch tap slop");
});

test("drops capabilities that break a limit", () => {
  const [session, log] = measuring();
  session.start();
  const font = (more: object) => ({
    family: "monospace",
    zeroAdvance: 0.5,
    ascent: 1,
    descent: 0.25,
    lineHeight: 1.25,
    ...more,
  });
  const cases: [Uint8Array, string][] = [
    [capabilities(["Keys"]), "invalid capability features"],
    [capabilities(["keys", "keys"]), "invalid capability features"],
    [capabilities([], 0), "invalid screen pixels per inch"],
    [
      encode({
        case: "capabilities",
        value: { screenPixelsPerLogicalPixel: 0 },
      }),
      "invalid screen pixels per logical pixel",
    ],
    [
      encode({
        case: "capabilities",
        value: { screenPixelsPerLogicalPixel: 1, fonts: [font({}), font({})] },
      }),
      "invalid capability fonts",
    ],
    [
      encode({
        case: "capabilities",
        value: {
          screenPixelsPerLogicalPixel: 1,
          fonts: [font({ family: "a;b" })],
        },
      }),
      "invalid font metrics family",
    ],
    [
      encode({
        case: "capabilities",
        value: {
          screenPixelsPerLogicalPixel: 1,
          fonts: [font({ ascent: 17 })],
        },
      }),
      "invalid font metrics",
    ],
    [
      encode({
        case: "capabilities",
        value: {
          screenPixelsPerLogicalPixel: 1,
          fonts: [font({ lineHeight: 1 })],
        },
      }),
      "invalid font metrics line height",
    ],
  ];
  for (const [bytes, message] of cases) {
    expect(refused(session, bytes).message).toBe(message);
  }
  expect(log).toEqual(["start undefined"]);
});

test("dispatches text sizes after start and drops invalid ones", () => {
  const [session, log] = measuring();
  session.handleMessage(textSize(3, 1, 1, 1));
  session.start();
  session.handleMessage(textSize(3, 120.5, 18, 14.5));
  const cases: [Uint8Array, string][] = [
    [textSize(0, 1, 1, 1), "invalid text size without a layer"],
    [textSize(3, Number.NaN, 1, 1), "invalid text size"],
    [textSize(3, 1, 10, 11), "invalid text baseline"],
  ];
  for (const [bytes, message] of cases) {
    expect(refused(session, bytes).message).toBe(message);
  }
  expect(log).toEqual(["start undefined", "text 3 120.5x18 14.5"]);
});

/** A session whose app records the buttons, modifiers, and wheels it
 * hears. */
function pressing(): [Session, string[]] {
  const log: string[] = [];
  const app: SceneGraphApp = {
    start() {},
    pointer(_ui, event) {
      const { phase, button, buttons, shift, control, alt, meta } = event;
      const flags = [shift, control, alt, meta].map(Number).join("");
      log.push(`${phase} ${button} ${buttons} ${flags}`);
    },
    wheel(_ui, event) {
      const { layer, x, y, deltaX, deltaY, deltaMode, control } = event;
      log.push(`wheel ${layer} ${x},${y} ${deltaX},${deltaY} ${deltaMode}`);
      if (control) {
        log.push("pinch");
      }
    },
  };
  return [new Session(app), log];
}

/** A phase that only a newer display sends. */
const NEWER = 99 as PointerEvent_Phase;

function button(
  phase: PointerEvent_Phase,
  button: number,
  buttons: number,
): Uint8Array {
  const value = { phase, pointerId: 1, layerId: 3, button, buttons };
  return encode({ case: "pointer", value: { ...value, shift: true } });
}

function wheel(
  layerId: number,
  deltaY: number,
  deltaMode: WheelEvent_DeltaMode,
  control = false,
): Uint8Array {
  const value = { layerId, x: 10, y: 20, deltaX: 1, deltaY, deltaMode };
  return encode({ case: "wheel", value: { ...value, control } });
}

test("dispatches buttons with the modifiers and drops invalid ones", () => {
  const [session, log] = pressing();
  session.start();
  const { DOWN, MOVE, BUTTON_DOWN, BUTTON_UP } = PointerEvent_Phase;
  session.handleMessage(button(DOWN, 0, 1));
  session.handleMessage(button(BUTTON_DOWN, 2, 5));
  session.handleMessage(button(BUTTON_UP, 2, 1));
  // A phase from a newer display may have any button.
  session.handleMessage(button(NEWER, 7, 0));
  const cases: [Uint8Array, string][] = [
    [button(MOVE, 2, 0), "invalid pointer button"],
    [button(BUTTON_DOWN, 0, 1), "invalid pointer button"],
    [button(BUTTON_DOWN, 32, 0), "invalid pointer button"],
    [button(NEWER, 32, 0), "invalid pointer button"],
  ];
  for (const [bytes, message] of cases) {
    expect(refused(session, bytes).message).toBe(message);
  }
  expect(log).toEqual([
    "down 0 1 1000",
    "buttonDown 2 5 1000",
    "buttonUp 2 1 1000",
  ]);
});

test("dispatches wheels after start and drops invalid ones", () => {
  const [session, log] = pressing();
  const { PIXEL, LINE, PAGE } = WheelEvent_DeltaMode;
  session.handleMessage(wheel(3, 1, PIXEL));
  session.start();
  session.handleMessage(wheel(3, -12.5, PIXEL));
  session.handleMessage(wheel(4, 3, LINE, true));
  session.handleMessage(wheel(4, 1, PAGE));
  // A unit from a newer display, which no app can scroll by.
  session.handleMessage(wheel(4, 1, 9 as WheelEvent_DeltaMode));
  const cases: [Uint8Array, string][] = [
    [wheel(0, 1, PIXEL), "invalid wheel without a layer"],
    [wheel(3, Number.NaN, PIXEL), "invalid wheel delta"],
    [wheel(3, 2e6, PIXEL), "invalid wheel delta"],
  ];
  for (const [bytes, message] of cases) {
    expect(refused(session, bytes).message).toBe(message);
  }
  expect(log).toEqual([
    "wheel 3 10,20 1,-12.5 pixel",
    "wheel 4 10,20 1,3 line",
    "pinch",
    "wheel 4 10,20 1,1 page",
  ]);
});

test("drops a text field event that breaks a limit", () => {
  const session = new Session({ start() {} });
  session.start();
  const field = (value: string, selectionEnd: number, layerId = 1) =>
    encode({
      case: "textField",
      value: {
        layerId,
        kind: 1,
        value,
        revision: 1n,
        selectionStart: 0,
        selectionEnd,
      },
    });
  expect(() => session.handleMessage(field("\u{1f600}", 1))).not.toThrow();
  expect(() => session.handleMessage(field("\u{1f600}", 2))).toThrow(
    "text field selection",
  );
  expect(() => session.handleMessage(field("", 0, 0))).toThrow(
    "text field layer",
  );
});

function ping(id: number): Uint8Array {
  return encode({ case: "ping", value: { id } });
}

function pongId(bytes: Uint8Array | undefined): number | undefined {
  if (!bytes) {
    return undefined;
  }
  const body = fromBinary(AppToDisplaySchema, bytes).body;
  return body.case === "pong" ? body.value.id : undefined;
}

test("pings are answered by the session, ahead of transactions", () => {
  const [session, log] = recording();
  // Before the app starts too.
  session.handleMessage(ping(7));
  expect(pongId(session.takeMessage())).toBe(7);
  expect(session.takeMessage()).toBeUndefined();

  session.handleMessage(viewport(320, 480));
  session.start();
  session.handleMessage(ping(8));
  session.handleMessage(ping(9));
  expect(pongId(session.takeMessage())).toBe(8);
  expect(pongId(session.takeMessage())).toBe(9);
  const transaction = session.takeMessage();
  expect(transaction).toBeDefined();
  expect(pongId(transaction)).toBeUndefined();
  expect(session.takeMessage()).toBeUndefined();
  // The app never sees a ping, so it cannot forward one.
  expect(log).toEqual(["start 320x480"]);
});

test("the pongs that wait are bounded", () => {
  const [session] = recording();
  for (let id = 0; id < MAX_PONGS + 5; id++) {
    session.handleMessage(ping(id));
  }
  const answered: (number | undefined)[] = [];
  for (let m = session.takeMessage(); m; m = session.takeMessage()) {
    answered.push(pongId(m));
  }
  expect(answered).toEqual([...Array(MAX_PONGS).keys()]);
});
