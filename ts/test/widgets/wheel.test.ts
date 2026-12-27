// The wheel, the buttons other than the primary, and the modifiers, as
// the display reports them to widgets and to apps of layers.

import { expect, test } from "bun:test";
import {
  type App,
  type EventCx,
  Label,
  type LayerId,
  PointerButton,
  type PointerEvent,
  type SceneGraphApp,
  type SceneProxy,
  ScrollView,
  type Size,
  Sizing,
  Spacer,
  Column,
  Stack,
  type WheelEvent,
  type WidgetPointer,
  type WidgetView,
  type WidgetWheel,
  element,
  rect,
  size,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

/** A panel of 100 by 100 that takes the wheel raw and the secondary
 * button, as a terminal does, and records what it hears. */
class Terminal implements WidgetView<never> {
  readonly heard: string[] = [];

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { wheelEvents: true, suppressContextMenu: true });
  }

  measure(): Size {
    return size(100, 100);
  }

  pointer(_cx: EventCx<never>, event: WidgetPointer): "capture" | "handled" {
    const { phase, x, y, buttons, shift } = event;
    this.heard.push(`${phase} ${x},${y} ${buttons} ${shift}`);
    return phase === "down" ? "capture" : "handled";
  }

  wheel(_cx: EventCx<never>, event: WidgetWheel): void {
    const { x, y, deltaY, deltaMode, control } = event;
    this.heard.push(`wheel ${x},${y} ${deltaY} ${deltaMode} ${control}`);
  }

  makeWidget(): Terminal {
    return this;
  }

  reconcileWidget(): void {}
}

/** A scroll view of 100 by 200 over 10 rows of 50, beside a terminal,
 * which is laid out at x = 100. */
function terminalBeside(terminal: Terminal): App<never> {
  const rows = Array.from({ length: 10 }, () =>
    element(new Spacer(), { sizing: Sizing.fixed(100, 50) }),
  );
  const scroll = element(new ScrollView("vertical"), {
    sizing: Sizing.fixed(100, 200),
    children: element(new Column(), { children: rows }),
  });
  return {
    update() {},
    view: () =>
      element(new Stack(), {
        children: element(new Column(), {
          children: [new Label("top"), scroll, terminal],
        }),
      }),
  };
}

test("a widget that asks hears the wheel raw, and a scroll view scrolls", () => {
  const terminal = new Terminal();
  const bench = new Bench(terminalBeside(terminal), 100, 400);
  const [, top, , labelHeight] = bench.rectOf("top");
  const scrollY = top + labelHeight + 100;
  const terminalY = top + labelHeight + 200 + 50;
  // The display moves the scroll view's offset with the wheel itself.
  expect(bench.wheel(50, scrollY, 0, 120)).toBe("scrolled");
  expect(bench.wheel(50, scrollY, 0, 1, { deltaMode: "line" })).toBe(
    "scrolled",
  );
  // Over the terminal, the wheel is the terminal's, in its coordinates,
  // and a pinch too.
  expect(bench.wheel(40, terminalY, 0, 3, { deltaMode: "line" })).toBe("sent");
  expect(bench.wheel(40, terminalY, 0, -2, { control: true })).toBe("sent");
  // A pinch over the scroll view zooms the page, which is not the app's.
  expect(bench.wheel(50, scrollY, 0, 5, { control: true })).toBe("nothing");
  expect(terminal.heard).toEqual([
    "wheel 40,50 3 line false",
    "wheel 40,50 -2 pixel true",
  ]);
  // The context menu is the app's over the terminal only.
  expect(bench.contextMenuSuppressed(40, terminalY)).toBe(true);
  expect(bench.contextMenuSuppressed(50, scrollY)).toBe(false);
});

test("a widget hears the primary button with the buttons held and the modifiers", () => {
  const terminal = new Terminal();
  const bench = new Bench(terminalBeside(terminal), 100, 400);
  const [, top, , labelHeight] = bench.rectOf("top");
  const y = top + labelHeight + 200 + 50;
  bench.pointer("down", 40, y, 1, { shift: true });
  // The secondary button is not reported to widgets, and changes no
  // capture.
  bench.button("down", PointerButton.SECONDARY, 40, y);
  bench.button("up", PointerButton.SECONDARY, 40, y);
  bench.pointer("move", 41, y);
  bench.pointer("up", 41, y);
  expect(terminal.heard).toEqual([
    "down 40,50 1 true",
    "move 41,50 1 false",
    "up 41,50 0 false",
  ]);
});

test("an app of layers hears every button, the modifiers, and wheels", () => {
  const heard: string[] = [];
  let panel: LayerId | undefined;
  const app: SceneGraphApp = {
    start(ui) {
      const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
      panel = ui.createLayer({ frame: rect(100, 100, 100, 100) });
      const inside = ui.createLayer({ frame: rect(10, 10, 20, 20) });
      ui.set(panel, { wheelEvents: true });
      ui.setChildren(panel, [inside]);
      ui.setChildren(root, [panel]);
      ui.setRoot(root);
    },
    pointer(_ui, event: PointerEvent) {
      const { phase, button, buttons, control } = event;
      heard.push(`${phase} ${button} ${buttons} ${control}`);
    },
    wheel(_ui, event: WheelEvent) {
      heard.push(`wheel ${event.layer === panel} ${event.x},${event.y}`);
    },
  };
  const bench = new Bench(app, 400, 300);
  bench.pointer("down", 150, 150);
  bench.button("down", PointerButton.MIDDLE, 150, 150, { control: true });
  bench.pointer("up", 150, 150);
  bench.button("up", PointerButton.MIDDLE, 150, 150);
  // Over a layer within the one that asks, the wheel names that one.
  expect(bench.wheel(115, 115, 0, 10)).toBe("sent");
  // Outside it, nothing takes the wheel.
  expect(bench.wheel(50, 50, 0, 10)).toBe("nothing");
  expect(heard).toEqual([
    "down 0 1 false",
    "buttonDown 1 3 true",
    "up 0 2 false",
    "buttonUp 1 0 false",
    "wheel true 115,115",
  ]);
});
