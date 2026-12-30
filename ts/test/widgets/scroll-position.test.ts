// A scroll view tells the app where it is with `onScroll`.

import { afterEach, beforeEach, expect, test } from "bun:test";
import {
  type App,
  Column,
  SCROLL_REPORT_INTERVAL,
  SCROLL_SETTLE_DELAY,
  type ScrollPosition,
  ScrollView,
  Sizing,
  Spacer,
  Stack,
  type View,
  element,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

type Msg =
  | { readonly kind: "scrolled"; readonly position: ScrollPosition }
  | { readonly kind: "grow" }
  | { readonly kind: "deaf" };

/** A view of 100 by 200 at the top left, over rows of 50, which records
 * where it heard the view is. */
class Feed implements App<Msg> {
  rows = 10;
  listening = true;
  readonly heard: ScrollPosition[] = [];

  /** What it heard, in whole pixels: a dragged offset comes in single
   * precision. */
  get rounded(): ScrollPosition[] {
    return this.heard.map(({ offset, range }) => ({
      offset: Math.round(offset),
      range,
    }));
  }
  /** Sends the feed a message from outside the display. */
  send: (message: Msg) => void = () => {};

  connect(send: (message: Msg) => void): void {
    this.send = send;
  }

  update(message: Msg): void {
    switch (message.kind) {
      case "scrolled":
        this.heard.push(message.position);
        break;
      case "grow":
        this.rows += 2;
        break;
      case "deaf":
        this.listening = false;
        break;
    }
  }

  view(): View<Msg> {
    const rows = Array.from({ length: this.rows }, () =>
      element(new Spacer(), { sizing: Sizing.fixed(100, 50) }),
    );
    const onScroll = (position: ScrollPosition): Msg => ({
      kind: "scrolled",
      position,
    });
    const options = this.listening ? { onScroll } : {};
    return element(new Stack({ horizontal: "start", vertical: "start" }), {
      children: element(new ScrollView<Msg>("vertical", options), {
        sizing: Sizing.fixed(100, 200),
        children: element(new Column(), { children: rows }),
      }),
    });
  }
}

/** The time that the widgets read, which the tests move by hand. */
let clock = 0;
const realNow = performance.now.bind(performance);
beforeEach(() => {
  clock = 10_000;
  performance.now = () => clock;
});
afterEach(() => {
  performance.now = realNow;
});

test("a scroll view tells where it is after its first layout", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  // Layout sends nothing itself: the view asks for a tick at once.
  expect(feed.heard).toEqual([]);
  expect(bench.tickInterval()).toBe(0);
  bench.tick();
  expect(feed.heard).toEqual([{ offset: 0, range: 300 }]);
  // Nothing changed: no tick, and nothing more is told.
  expect(bench.tickInterval()).toBeUndefined();
  clock += SCROLL_REPORT_INTERVAL;
  bench.tick();
  expect(feed.heard).toHaveLength(1);
});

test("it tells where the display scrolled it, once a second at most", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  bench.tick();
  // A second later, the wheel is told at once.
  clock += SCROLL_REPORT_INTERVAL;
  expect(bench.wheel(50, 100, 0, 120)).toBe("scrolled");
  expect(feed.heard.at(-1)).toEqual({ offset: 120, range: 300 });
  // A slow drag within the second is not told while it moves, though
  // the display reports every movement.
  for (let step = 0; step < 10; step += 1) {
    clock += 50;
    bench.drag([50, 150], [50, 140], 2);
  }
  expect(feed.heard).toHaveLength(2);
  // Each drag ended, and the last was followed by no other.
  expect(bench.tickInterval()).toBe(SCROLL_SETTLE_DELAY);
  clock += SCROLL_SETTLE_DELAY;
  bench.tick();
  expect(feed.rounded.at(-1)).toEqual({ offset: 220, range: 300 });
  expect(bench.tickInterval()).toBeUndefined();
});

test("while it keeps moving, it is told once a second", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  bench.tick();
  // The pointer stays down and moves on, and the view hears it when a
  // second has passed since it last heard.
  bench.pointer("down", 50, 190);
  for (let step = 1; step <= 12; step += 1) {
    clock += 100;
    bench.now += 100;
    bench.pointer("move", 50, 190 - 10 * step);
    if (step === 5) {
      expect(bench.tickInterval()).toBe(SCROLL_REPORT_INTERVAL - 500);
    }
    bench.tick();
  }
  expect(feed.rounded).toEqual([
    { offset: 0, range: 300 },
    { offset: 100, range: 300 },
  ]);
  // Where the drag leaves it is told soon after it ends.
  clock += 100;
  bench.now += 100;
  bench.pointer("up", 50, 70);
  clock += SCROLL_SETTLE_DELAY;
  bench.tick();
  expect(feed.rounded.at(-1)).toEqual({ offset: 120, range: 300 });
});

test("the offset stays within the range", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  bench.tick();
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(50, 100, 0, 1000);
  expect(feed.heard.at(-1)).toEqual({ offset: 300, range: 300 });
});

test("it tells a range that layout changed at the next tick", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  bench.tick();
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(50, 100, 0, 300);
  const before = feed.heard.length;
  clock += SCROLL_REPORT_INTERVAL;
  feed.send({ kind: "grow" });
  bench.sync();
  expect(feed.heard).toHaveLength(before);
  expect(bench.tickInterval()).toBe(0);
  bench.tick();
  expect(feed.heard.at(-1)).toEqual({ offset: 300, range: 400 });
});

test("a view without onScroll tells nothing", () => {
  const feed = new Feed();
  const bench = new Bench(feed, 100, 400);
  bench.tick();
  feed.send({ kind: "deaf" });
  bench.sync();
  const before = feed.heard.length;
  clock += SCROLL_REPORT_INTERVAL;
  bench.wheel(50, 100, 0, 120);
  bench.tick();
  expect(feed.heard).toHaveLength(before);
  expect(bench.tickInterval()).toBeUndefined();
});
