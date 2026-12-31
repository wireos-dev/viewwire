// The band of light: one clock for every band, and the widget.

import { expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  SHINE_PERIOD_MS,
  SHINE_SWEEP_MS,
  Shine,
  Sizing,
  type View,
  element,
  hex,
  shineCourse,
  shineTransition,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

test("a band's timing repeats every period in step with the display's clock", () => {
  expect(shineTransition(80)).toMatchObject({
    durationMs: SHINE_PERIOD_MS,
    delayMs: 80,
    plays: "forever",
    inStep: true,
  });
  expect(shineTransition().delayMs).toBe(0);
});

test("a band's course on a wide layer is as on a square tile as tall", () => {
  const square = shineCourse(40, 40);
  const wide = shineCourse(400, 40);
  expect(wide.slant).toBe(square.slant);
  expect(wide.halfWidth).toBeCloseTo(square.halfWidth / 10, 9);
  expect(wide.enter).toBeCloseTo(square.enter / 10, 9);
  expect(wide.exit - 1).toBeCloseTo((square.exit - 1) / 10, 9);
});

/** Delay of the bands below: an icon's place in a row, for one. */
const DELAY_MS = 500;
/** When the bench's display builds the second band: any time that is
 * not a whole multiple of the period. */
const LATER_MS = 12_345;

type Msg = "more";

/** A band of light over a field, and below it a button that adds a
 * second band, as when another app's field appears later. */
function bands(): App<Msg> {
  let count = 1;
  const band = () =>
    element(new Shine({ delayMs: DELAY_MS }), {
      sizing: Sizing.fixed(400, 40),
    });
  return {
    view: (): View<Msg> =>
      element(new Column({ gap: 10 }), {
        sizing: Sizing.FILL,
        children: [
          ...Array.from({ length: count }, band),
          element(
            new Button<Msg>(
              "More",
              {
                background: hex(0x2f6fed),
                pressedBackground: hex(0x1f4fb5),
                text: hex(0xffffff),
              },
              { onTap: "more" },
            ),
            { sizing: Sizing.fixed(100, 40) },
          ),
        ],
      }),
    update: () => {
      count += 1;
    },
  };
}

test("bands built at different times sweep together", () => {
  const bench = new Bench(bands());
  /** Where each band's gradient starts across its field, at a time. */
  const centers = (time: number): number[] => {
    bench.now = time;
    return bench
      .draw()
      .filter((one) => one.blend === "add" && one.stops === 5)
      .map((one) => one.shape?.start?.[0] ?? NaN);
  };
  const course = shineCourse(400, 40);
  // Out of sight until its delay, long past the field since the last
  // period, and crossing the field after it.
  const [before = NaN] = centers(DELAY_MS - 1);
  expect(before - course.halfWidth).toBeGreaterThan(1);
  const [crossing = NaN] = centers(DELAY_MS + SHINE_SWEEP_MS / 2);
  expect(crossing + course.halfWidth).toBeCloseTo(0.5, 2);
  // A second band, built later, part way through the period.
  bench.now = LATER_MS;
  // The column is centered across: the button is below the band.
  bench.tap(400, 40 + 10 + 20);
  const middle = SHINE_PERIOD_MS + DELAY_MS + SHINE_SWEEP_MS / 2;
  const both = centers(middle);
  expect(both.length).toBe(2);
  expect(both[1] ?? NaN).toBeCloseTo(both[0] ?? NaN, 6);
  expect(both[0] ?? NaN).toBeCloseTo(crossing, 6);
});
