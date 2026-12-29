// The order in which an app made of views hears things: its viewport
// first, and messages in the order they were sent.

import { expect, test } from "bun:test";
import { SceneProxy, type ViewportSize } from "../../src/index.ts";
import { Cx, ImperativeAdapter } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import type { Commands } from "../../src/widgets/commands.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Spacer } from "../../src/widgets/linear.ts";
import { ScrollId, ScrollView } from "../../src/widgets/scroll.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { type App, ViewAdapter } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import type { Constraints, Size } from "../../src/widgets/layout.ts";
import type {
  EventCx,
  LayoutCx,
  WidgetPointer,
  WidgetView,
} from "../../src/widgets/widget.ts";
import { Bench } from "../bench.ts";
import { STYLE } from "./model.ts";
import { PLAIN } from "../helpers.ts";

/** Records what it hears. A "scroll" scrolls its view to 120, and a
 * button fills its viewport and sends "tap". */
class Recorder implements App<string> {
  readonly heard: string[] = [];
  readonly scroll = ScrollId.create();
  send: (message: string) => void = () => {};

  constructor(private readonly atOnce: readonly string[] = []) {}

  connect(send: (message: string) => void): void {
    this.send = send;
    this.atOnce.forEach(send);
  }

  viewportChanged([width, height]: ViewportSize): void {
    this.heard.push(`viewport ${width}x${height}`);
  }

  update(message: string, commands: Commands<string>): void {
    this.heard.push(message);
    if (message === "scroll") {
      commands.scrollTo(this.scroll, 120);
    }
  }

  view(): View<string> {
    return element(new Stack(), {
      children: [
        element(new ScrollView("vertical", { id: this.scroll }), {
          sizing: Sizing.fixed(100, 200),
          children: element(new Spacer(), { sizing: Sizing.fixed(100, 500) }),
        }),
        element(new Button("tap", STYLE, { onTap: "tap" }), {
          sizing: Sizing.FILL,
        }),
      ],
    });
  }
}

function started(app: Recorder, wakes = true) {
  const ui = new SceneProxy();
  const adapter = new ImperativeAdapter(new ViewAdapter(app));
  if (wakes) {
    adapter.onWake(() => {});
  }
  adapter.start(ui);
  const { widgets } = adapter;
  const offset = () => {
    const scroll = widgets.find(ScrollView, () => true);
    return scroll === undefined ? undefined : widgets.widget(scroll).offset;
  };
  /** A tap on the button. */
  const tap = () => {
    const button = widgets.find(Button<string>, () => true);
    const layer = button === undefined ? undefined : widgets.layer(button);
    const at = { pointerId: 1, x: 5, y: 5, layer, ...PLAIN };
    adapter.pointer(ui, { phase: "down", ...at });
    adapter.pointer(ui, { phase: "up", ...at });
  };
  return { ui, adapter, offset, tap };
}

test("the first messages hear the viewport first, and scroll the first view", () => {
  const app = new Recorder(["scroll"]);
  const { offset } = started(app);
  expect(app.heard).toEqual(["viewport 800x600", "scroll"]);
  expect(offset()).toBe(120);
});

test("a message from outside is handled before a later one of a widget", () => {
  const app = new Recorder();
  const { tap } = started(app);
  app.heard.length = 0;
  app.send("outside");
  tap();
  expect(app.heard).toEqual(["outside", "tap"]);
});

test("a message from outside is handled before a later viewport", () => {
  const app = new Recorder();
  const { ui, adapter, offset } = started(app);
  app.heard.length = 0;
  app.send("scroll");
  ui.setViewport(400, 300);
  adapter.viewportChanged(ui);
  expect(app.heard).toEqual(["scroll", "viewport 400x300"]);
  expect(offset()).toBe(120);
});

test("a message that nothing wakes for asks for a tick at once", () => {
  const app = new Recorder();
  const adapter = new ViewAdapter(app);
  const cx = new Cx(new Widgets<string>(), new SceneProxy());
  cx.setRoot(adapter.start(cx));
  expect(adapter.tickInterval()).toBeUndefined();
  app.send("outside");
  expect(adapter.tickInterval()).toBe(0);
  adapter.tick(cx);
  expect(app.heard.at(-1)).toBe("outside");
  expect(adapter.tickInterval()).toBeUndefined();

  // One that is woken for needs no interval.
  const woken = started(new Recorder());
  woken.adapter.app.app.send("outside");
  expect(woken.adapter.tickInterval()).toBeUndefined();
});

/** A box that sends `onPress` for each press within it, before what is
 * pressed hears it, and leaves the press to that. */
class PressBox implements WidgetView<string> {
  readonly stack = new Stack();

  constructor(readonly onPress: string) {}

  measure(cx: LayoutCx, constraints: Constraints): Size {
    return this.stack.measure(cx, constraints);
  }

  place(cx: LayoutCx, size: Size): void {
    this.stack.place(cx, size);
  }

  intercept(cx: EventCx<string>, event: WidgetPointer): boolean {
    if (event.phase === "down") {
      cx.send(this.onPress);
    }
    return false;
  }

  makeWidget(): PressBox {
    return new PressBox(this.onPress);
  }

  reconcileWidget(): void {}
}

test("the widgets follow once the messages of an event are handled", () => {
  // A press anywhere hides the button, and a press on its box shows it
  // again: the button is shown through the press, and is tapped.
  class Toolbar implements App<string> {
    readonly heard: string[] = [];
    shown = true;

    update(message: string): void {
      this.heard.push(message);
      if (message === "elsewhere") {
        this.shown = false;
      } else if (message === "toolbar") {
        this.shown = true;
      }
    }

    view(): View<string> {
      const button = element<string>(
        new Button("tool", STYLE, { onTap: "tapped" }),
        {
          sizing: Sizing.FILL,
        },
      );
      return element(new PressBox("elsewhere"), {
        sizing: Sizing.FILL,
        children: element(new PressBox("toolbar"), {
          sizing: Sizing.fixed(100, 40),
          children: this.shown ? button : [],
        }),
      });
    }
  }
  const app = new Toolbar();
  const bench = new Bench(app, 400, 300);
  bench.tapText("tool");
  expect(app.heard).toEqual(["elsewhere", "toolbar", "tapped"]);
});
