// Keys reach the widget with the keyboard focus, and no other.

import { expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  type EventCx,
  type KeyEvent,
  Keys,
  Label,
  type LayerId,
  type SceneProxy,
  type Size,
  Sizing,
  type View,
  type WidgetView,
  element,
  hex,
  size,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

/** What an app heard: which `Keys` a key came from, or a tap. */
type Msg = readonly [from: string, event: KeyEvent] | "tap";

/** Two `Keys`, the second without autofocus and with a button in it, and
 * a label outside both; it records the messages it gets. */
class Two implements App<Msg> {
  readonly heard: string[] = [];
  /** Whether the second `Keys` is shown. */
  both = true;

  update(message: Msg): void {
    if (message === "tap") {
      this.heard.push("tap");
      return;
    }
    const [from, { phase, key, text, shift, repeat }] = message;
    const flags = `${shift ? " shift" : ""}${repeat ? " repeat" : ""}`;
    this.heard.push(`${from}: ${phase} ${key} [${text}]${flags}`);
  }

  view(): View<Msg> {
    const keys = (name: string, autofocus: boolean) =>
      new Keys<Msg>({ onKey: (event) => [name, event], autofocus });
    return element(new Column(), {
      sizing: Sizing.FILL,
      children: [
        new Label("outside"),
        element(keys("first", true), { children: new Label("first") }),
        this.both &&
          element(keys("second", false), {
            children: new Button("second", STYLE, { onTap: "tap" }),
          }),
      ],
    });
  }
}

test("keys go to the Keys with the focus, as they were sent", () => {
  const app = new Two();
  const bench = new Bench(app);
  expect(bench.key("A", { text: "A", shift: true, repeat: true })).toBe(true);
  bench.key("ArrowUp", { phase: "up" });
  expect(app.heard).toEqual([
    "first: down A [A] shift repeat",
    "first: up ArrowUp []",
  ]);
});

test("a press moves the focus, and still presses", () => {
  const app = new Two();
  const bench = new Bench(app);
  bench.tapText("second");
  bench.type("b");
  // A press outside both moves nothing.
  bench.tapText("outside");
  bench.key("c", { text: "c" });
  bench.tapText("first");
  bench.key("d", { text: "d" });
  expect(app.heard).toEqual([
    "tap",
    "second: down b [b]",
    "second: up b []",
    "second: down c [c]",
    "first: down d [d]",
  ]);
});

test("no key is sent once the focused widget is removed", () => {
  const app = new Two();
  const bench = new Bench(app);
  bench.tapText("second");
  app.both = false;
  bench.tick();
  expect(bench.display.keyboardFocus).toBe(0);
  expect(bench.key("a", { text: "a" })).toBe(false);
  expect(bench.type("a")).toBe(false);
  expect(app.heard).toEqual(["tap"]);
});

test("without a Keys, an app is sent no key", () => {
  const app: App<never> = { update() {}, view: () => new Label("plain") };
  const bench = new Bench(app);
  expect(bench.display.keyboardFocus).toBe(0);
  expect(bench.key("a", { text: "a" })).toBe(false);
});

/** A widget that takes keys itself, as a text field would: it takes the
 * focus when it is mounted and shows what is typed on its layer. */
class Field implements WidgetView<string> {
  private typed = "";

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.setKeyboardFocus(layer);
  }

  measure(): Size {
    return size(100, 20);
  }

  key(cx: EventCx<string>, event: KeyEvent): void {
    if (event.key === "Enter" && event.phase === "down") {
      cx.send(this.typed);
    }
    this.typed += event.text;
    cx.ui.set(cx.layer, { text: { content: this.typed } });
  }

  makeWidget(): Field {
    return new Field();
  }

  reconcileWidget(): void {}
}

test("a widget with a key method takes the keys of its own layer", () => {
  const sent: string[] = [];
  const outer: string[] = [];
  const app: App<string | KeyEvent> = {
    update(message) {
      if (typeof message === "string") {
        sent.push(message);
      } else {
        outer.push(message.key);
      }
    },
    // The Keys around the field hears nothing while the field has the
    // focus: a key goes to the nearest widget that takes keys.
    view: () =>
      element(new Keys<string | KeyEvent>({ onKey: (event) => event }), {
        children: new Field(),
      }),
  };
  const bench = new Bench(app);
  bench.type("hey");
  expect(bench.texts()).toEqual(["hey"]);
  bench.key("Enter");
  expect(sent).toEqual(["hey"]);
  expect(outer).toEqual([]);
});
