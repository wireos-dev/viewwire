// A widget hears the size the display laid its text out at, and the
// capabilities the display has.

import { expect, test } from "bun:test";
import {
  type App,
  Column,
  type EventCx,
  Feature,
  ImperativeAdapter,
  Label,
  type LayoutCx,
  type LayerId,
  type SceneProxy,
  type Size,
  type TextSizeEvent,
  type WidgetView,
  element,
  hex,
  size,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

/** A widget as wide as its text, as the display measures it: it asks
 * for the size when it sets the text, and lays itself out by it. */
class Fitted implements WidgetView<never> {
  heard: TextSizeEvent[] = [];
  private width = 0;

  constructor(private readonly content: string) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    const font = { family: "sans-serif", size: 20 };
    const text = { content: this.content, font, reportSize: true };
    ui.set(layer, { text, textColor: hex(0) });
  }

  measure(): Size {
    return size(this.width, 25);
  }

  textSize(cx: EventCx<never>, event: TextSizeEvent): void {
    this.heard.push(event);
    this.width = event.width;
    cx.requestLayout();
  }

  makeWidget(): Fitted {
    return this;
  }

  reconcileWidget(): void {}
}

test("a widget is told the size of its text, and lays itself out by it", () => {
  const fitted = new Fitted("hello, 世界");
  const app: App<never> = {
    update() {},
    view: () =>
      element(new Column(), { children: [new Label("above"), fitted] }),
  };
  const bench = new Bench(app);
  // Seven clusters of half an em and two wide ones of a whole em, in the
  // bench's fonts, at 20 pixels.
  expect(
    fitted.heard.map(({ width, height, baseline }) => [
      width,
      height,
      baseline,
    ]),
  ).toEqual([[110, 25, 20]]);
  // Laid out again after the report, the widget is as wide as its text.
  expect(bench.rectOf("hello, 世界")[2]).toBe(110);
  // Laid out again, the same size is not reported again.
  bench.resize(640, 480);
  expect(fitted.heard).toHaveLength(1);
});

test("the bench's fonts can be given wider clusters, and reports can stop", () => {
  const fitted = new Fitted("⌘0");
  const app: App<never> = { update() {}, view: () => fitted };
  const bench = new Bench(app);
  bench.advance("⌘", 0.95);
  // Measured again: 0.95 and 0.5 ems at 20 pixels.
  expect(fitted.heard.map(({ width }) => width)).toEqual([20, 29]);
  bench.reportsTextSizes = false;
  bench.advance("0", 1);
  expect(fitted.heard).toHaveLength(2);
  // What was not reported is reported once reports come again.
  bench.reportsTextSizes = true;
  bench.sync();
  expect(fitted.heard.map(({ width }) => width)).toEqual([20, 29, 39]);
});

test("an app sees the display's capabilities, and hears when they change", () => {
  const seen: string[] = [];
  const app: App<never> = {
    update() {},
    view: () => new Label("plain"),
  };
  const bench = new Bench(
    new ImperativeAdapter({
      start(cx) {
        seen.push(`start ${cx.capabilities?.has(Feature.TEXT_SIZE_REPORTS)}`);
        return cx.add(new Label("plain"));
      },
      update() {},
      capabilitiesChanged(cx) {
        seen.push(`changed ${cx.capabilities?.screenPixelsPerLogicalPixel}`);
      },
    }),
  );
  bench.capabilities({ features: ["keys"], screenPixelsPerLogicalPixel: 2 });
  expect(seen).toEqual(["start true", "changed 2"]);
  // A view app is reconciled, and its widgets laid out again.
  new Bench(app).capabilities({ features: [], screenPixelsPerLogicalPixel: 3 });
});

/** A widget ten monospace cells wide, at 20 pixels, as the display's
 * metrics say, with a mark so that it is drawn. */
class Ruler implements WidgetView<never> {
  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { backgroundColor: hex(0x336699) });
  }

  measure(cx: LayoutCx): Size {
    const cell = cx.ui.capabilities?.font("monospace")?.zeroAdvance ?? 0.6;
    return size(10 * cell * 20, 20);
  }

  makeWidget(): Ruler {
    return new Ruler();
  }

  reconcileWidget(): void {}
}

test("a change of capabilities has every widget measured again", () => {
  const app: App<never> = {
    update() {},
    view: () => element(new Column(), { children: [new Ruler()] }),
  };
  const bench = new Bench(app);
  const width = () =>
    bench.draw().find((one) => one.kind === "fill")?.rect?.[2];
  // The bench's monospace cell is half an em.
  expect(width()).toBe(100);
  const monospace = {
    family: "monospace",
    zeroAdvance: 0.6,
    ascent: 0.9,
    descent: 0.25,
    lineHeight: 1.2,
  };
  bench.capabilities({ screenPixelsPerLogicalPixel: 2, fonts: [monospace] });
  expect(width()).toBe(120);
});

test("a view app hears where the user is", () => {
  const zones: (string | undefined)[] = [];
  const app: App<never> = {
    view: () => element(new Label("time")),
    update() {},
    capabilitiesChanged(capabilities) {
      zones.push(capabilities.region.timeZone);
    },
  };
  const bench = new Bench(app);
  bench.capabilities({
    features: [],
    screenPixelsPerLogicalPixel: 1,
    timeZone: "Asia/Taipei",
  });
  expect(zones).toEqual([undefined, "Asia/Taipei"]);
});
