// Fades at the edges of a scroll view, from where its onScroll says it
// is.

import { afterEach, beforeEach, expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  Row,
  SCROLL_FADE_LENGTH,
  SCROLL_REPORT_INTERVAL,
  type ScrollPosition,
  ScrollView,
  Sizing,
  Stack,
  type View,
  element,
  hex,
  scrollFades,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

let clock = 0;
const realNow = performance.now.bind(performance);
beforeEach(() => {
  clock = 10_000;
  performance.now = () => clock;
});
afterEach(() => {
  performance.now = realNow;
});

const BACKGROUND = hex(0x1a1f29);
const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x222222),
  text: hex(0xffffff),
};

type Msg =
  | { readonly kind: "scrolled"; readonly position: ScrollPosition }
  | { readonly kind: "tapped"; readonly row: number };

/** Ten buttons of 50 in a view of 100 by 200, along `axis`, with fades. */
class Faded implements App<Msg> {
  position: ScrollPosition | undefined;
  readonly tapped: number[] = [];

  constructor(private readonly axis: "vertical" | "horizontal") {}

  update(message: Msg): void {
    if (message.kind === "scrolled") {
      this.position = message.position;
    } else {
      this.tapped.push(message.row);
    }
  }

  view(): View<Msg> {
    const vertical = this.axis === "vertical";
    const rows = Array.from({ length: 10 }, (_, row) =>
      element<Msg>(
        new Button<Msg>(String(row), STYLE, { onTap: { kind: "tapped", row } }),
        { sizing: vertical ? Sizing.fixed(100, 50) : Sizing.fixed(50, 100) },
      ),
    );
    const list = element<Msg>(
      new ScrollView<Msg>(this.axis, {
        onScroll: (position) => ({ kind: "scrolled", position }),
      }),
      {
        sizing: Sizing.FILL,
        children: element(vertical ? new Column() : new Row(), {
          children: rows,
        }),
      },
    );
    return element<Msg>(new Stack({ horizontal: "start", vertical: "start" }), {
      children: element<Msg>(new Stack(), {
        sizing: vertical ? Sizing.fixed(100, 200) : Sizing.fixed(200, 100),
        children: scrollFades(list, this.position, {
          color: BACKGROUND,
          axis: this.axis,
          sizing: Sizing.FILL,
        }),
      }),
    });
  }
}

/** The fades drawn, each as its rectangle. */
function fades(bench: Bench): [number, number, number, number][] {
  bench.now += 1000;
  bench.sync();
  return bench
    .draw()
    .filter((one) => one.kind === "gradient" && (one.opacity ?? 1) > 0)
    .map((one) => one.rect ?? [0, 0, 0, 0]);
}

test("a fade shows at each edge beyond which there is more", () => {
  const app = new Faded("vertical");
  const bench = new Bench(app, 400, 400);
  // No position yet: no fade.
  expect(fades(bench)).toEqual([]);
  bench.tick();
  expect(fades(bench)).toEqual([
    [0, 200 - SCROLL_FADE_LENGTH, 100, SCROLL_FADE_LENGTH],
  ]);
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(50, 100, 0, 100);
  expect(fades(bench)).toEqual([
    [0, 0, 100, SCROLL_FADE_LENGTH],
    [0, 200 - SCROLL_FADE_LENGTH, 100, SCROLL_FADE_LENGTH],
  ]);
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(50, 100, 0, 1000);
  expect(fades(bench)).toEqual([[0, 0, 100, SCROLL_FADE_LENGTH]]);
  // The fade takes no tap: the row under it is tapped.
  bench.tap(50, 10);
  expect(app.tapped).toEqual([6]);
});

test("across a horizontal scroll view, the fades are at its sides", () => {
  const app = new Faded("horizontal");
  const bench = new Bench(app, 400, 400);
  bench.tick();
  expect(fades(bench)).toEqual([
    [200 - SCROLL_FADE_LENGTH, 0, SCROLL_FADE_LENGTH, 100],
  ]);
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(100, 50, 100, 0);
  expect(fades(bench)).toEqual([
    [0, 0, SCROLL_FADE_LENGTH, 100],
    [200 - SCROLL_FADE_LENGTH, 0, SCROLL_FADE_LENGTH, 100],
  ]);
});
