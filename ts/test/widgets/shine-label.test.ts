// A label whose letters let a band of colors through, in step with every
// band of light.

import { expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  MAX_SHINE_COLORS,
  SHINE_PERIOD_MS,
  ShineLabel,
  TEXT_SHINE_BAND,
  TEXT_SHINE_SWEEP_MS,
  Sizing,
  type View,
  element,
  hex,
  textShineGradient,
} from "../../src/index.ts";
import { Bench, type Drawn } from "../bench.ts";

const GRAY = hex(0x666666);
const RED = hex(0xff0000);
const BLUE = hex(0x0000ff);
/** Delay of the band below: after an icon's band, for one. */
const DELAY_MS = 800;

test("the band is the text's color but for the colors between", () => {
  const gradient = textShineGradient(GRAY, [RED, BLUE], 1.5, 0.25);
  expect(gradient.shape).toEqual({
    kind: "linear",
    start: [-0.5, 0.5],
    end: [1, 0.5],
  });
  expect(gradient.stops).toEqual([
    [0, GRAY],
    [1 / 3, RED],
    [2 / 3, BLUE],
    [1, GRAY],
  ]);
});

test("a band has a color or more, and no more than a gradient holds", () => {
  const colors = (count: number) => () =>
    new ShineLabel("Ask", { colors: Array(count).fill(RED) });
  expect(colors(0)).toThrow("1 to 6 colors");
  expect(colors(MAX_SHINE_COLORS + 1)).toThrow("1 to 6 colors");
  expect(colors(MAX_SHINE_COLORS)).not.toThrow();
});

type Msg = "next";

/** A label in gray but for a band of red and blue, and below it a button
 * that changes its text to the next of `texts`. */
function label(texts: readonly string[]): App<Msg> {
  let shown = 0;
  return {
    view: (): View<Msg> =>
      element(new Column({ gap: 10 }), {
        sizing: Sizing.FILL,
        children: [
          element(
            new ShineLabel(texts[shown] ?? "", {
              color: GRAY,
              colors: [RED, BLUE],
              delayMs: DELAY_MS,
            }),
          ),
          element(
            new Button<Msg>(
              "Next",
              { background: BLUE, pressedBackground: RED, text: GRAY },
              { onTap: "next" },
            ),
            { sizing: Sizing.fixed(100, 40) },
          ),
        ],
      }),
    update: () => {
      shown += 1;
    },
  };
}

/** The drawn text's gradient, and where its band's center is. */
function band(bench: Bench, time: number): [Drawn, number] {
  bench.now = time;
  const [text] = bench.draw().filter((one) => one.kind === "text");
  if (!text?.gradient) {
    throw new Error(`no gradient: ${JSON.stringify(text)}`);
  }
  const { start = [NaN], end = [NaN] } = text.gradient.shape;
  return [text, (start[0] + end[0]) / 2];
}

test("the band slides through the letters after its delay, every period", () => {
  const bench = new Bench(label(["Ask Calendar\u2026"]));
  const enter = -TEXT_SHINE_BAND / 2;
  // The text keeps its color for an older display.
  const [text, before] = band(bench, DELAY_MS - 1);
  expect(text.color).toEqual([0.4, 0.4, 0.4, 1]);
  expect(text.gradient?.stops.length).toBe(4);
  // Before its delay, far past the right side since the last period,
  // where it went on at the same speed; in the middle halfway through
  // its sweep, and out of sight on the right side after it.
  expect(before + enter).toBeGreaterThan(1);
  const [, middle] = band(bench, DELAY_MS + TEXT_SHINE_SWEEP_MS / 2);
  expect(middle).toBeCloseTo(0.5, 3);
  const [, after] = band(bench, DELAY_MS + TEXT_SHINE_SWEEP_MS);
  expect(after).toBeCloseTo(1 - enter, 3);
  // And again in the next period.
  const next = SHINE_PERIOD_MS + DELAY_MS + TEXT_SHINE_SWEEP_MS / 2;
  expect(band(bench, next)[1]).toBeCloseTo(0.5, 3);
});

test("text that changes keeps its band in step", () => {
  const texts = ["Ask Calendar\u2026", "Ask Reminders\u2026"];
  const bench = new Bench(label(texts));
  const middle = DELAY_MS + TEXT_SHINE_SWEEP_MS / 2;
  expect(band(bench, middle)[1]).toBeCloseTo(0.5, 3);
  bench.tapText("Next");
  const [drawn, center] = band(bench, SHINE_PERIOD_MS + middle);
  expect(drawn.text).toBe(texts[1]);
  expect(center).toBeCloseTo(0.5, 3);
});
