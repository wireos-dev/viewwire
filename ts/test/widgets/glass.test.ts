// Frosted glass, gloss, and glossy buttons.

import { expect, test } from "bun:test";
import {
  type App,
  FROSTED_BLUR,
  FROSTED_TINT,
  GLOSS_LENS_STRENGTH,
  GLOSS_REST_LIGHT,
  Gloss,
  Label,
  SHINE_PERIOD_MS,
  type SceneGraphApp,
  Sizing,
  Stack,
  type View,
  element,
  frosted,
  glossReflection,
  hex,
  rect,
  rgba,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

test("frosted glass blurs what lies behind under a tint", () => {
  expect(frosted()).toEqual({
    backdropBlur: FROSTED_BLUR,
    backgroundColor: FROSTED_TINT,
  });
  const tint = rgba(1, 1, 1, 0.3);
  expect(frosted({ blur: 12, tint })).toEqual({
    backdropBlur: 12,
    backgroundColor: tint,
  });
  const app: App<never> = {
    view: (): View<never> =>
      element(new Stack(), {
        sizing: Sizing.FILL,
        style: { backgroundColor: hex(0x204060) },
        children: element(
          new Stack({ padding: { left: 20, top: 10, right: 20, bottom: 10 } }),
          {
            style: { ...frosted(), cornerRadius: 12 },
            children: new Label("Menu"),
          },
        ),
      }),
    update: () => {},
  };
  const bench = new Bench(app);
  const drawn = bench.draw();
  const backdrop = drawn.findIndex((one) => one.kind === "backdrop");
  // Half the radius, over the background and under the panel's tint.
  expect(drawn[backdrop]?.sigma).toBe(FROSTED_BLUR / 2);
  expect(drawn[backdrop]?.cornerRadius).toBe(12);
  expect(drawn[backdrop - 1]?.color?.[2]).toBeCloseTo(0x60 / 255, 5);
  expect(drawn[backdrop + 1]?.kind).toBe("fill");
});

/** Two tiles under gloss, the second's band of light 80 ms later. */
const tiles: SceneGraphApp = {
  start(ui) {
    const root = ui.createLayer({ frame: rect(0, 0, 800, 600) });
    const color = hex(0xff9f0a);
    const first = new Gloss(ui, { color, cornerRadius: 20 }, [100, 100]);
    const later = { color, cornerRadius: 20, shineDelayMs: 80 };
    const second = new Gloss(ui, later, [100, 100]);
    ui.set(second.tile, { frame: rect(200, 0, 100, 100) });
    ui.setChildren(root, [first.tile, second.tile]);
    ui.setRoot(root);
  },
};

test("gloss puts a face under a lens and sweeps a band of light across", () => {
  const { display } = new Bench(tiles);
  const faces = display.offscreens(0);
  expect(faces.map((one) => one.lens)).toEqual([
    GLOSS_LENS_STRENGTH,
    GLOSS_LENS_STRENGTH,
  ]);
  const shines = (time: number): number[] =>
    display
      .draw(time)
      .filter((one) => one.blend === "add" && one.stops === 5)
      .map((one) => one.shape?.start?.[0] ?? NaN);
  const [first = NaN, second = NaN] = shines(100);
  expect(first).not.toBe(shines(0)[0]);
  expect(shines(100 + 3 * SHINE_PERIOD_MS)[0]).toBeCloseTo(first, 3);
  expect(shines(180)[1]).toBeCloseTo(first, 3);
  expect(second).toBeLessThan(first);
});

test("a dome reflects the light on the pointer's side", () => {
  const middle = glossReflection(0.5, 0.5);
  expect(middle[0]).toBeCloseTo(0.5, 6);
  expect(middle[1]).toBeCloseTo(0.5, 6);
  const [near] = glossReflection(0.6, 0.5);
  const [far] = glossReflection(1, 0.5);
  expect(near).toBeGreaterThan(0.5);
  expect(far).toBeGreaterThan(near);
  expect(far).toBeLessThan(1);
  expect(glossReflection(0, 0.5)[0]).toBeCloseTo(1 - far, 6);
  expect(GLOSS_REST_LIGHT[0] < 0.5 && GLOSS_REST_LIGHT[1] < 0.5).toBe(true);
});
