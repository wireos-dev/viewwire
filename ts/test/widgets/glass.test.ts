// Frosted glass, gloss, and glossy buttons.

import { expect, test } from "bun:test";
import {
  type App,
  Button,
  type ButtonStyle,
  FROSTED_BLUR,
  FROSTED_TINT,
  GLOSS_LENS_STRENGTH,
  GLOSS_REST_LIGHT,
  Gloss,
  Label,
  SHINE_PERIOD_MS,
  SHINE_SWEEP_MS,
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
  // At rest the light is straight above: centered across, high up.
  expect(GLOSS_REST_LIGHT[0]).toBe(0.5);
  expect(GLOSS_REST_LIGHT[1]).toBeLessThan(0.5);
});

const STYLE: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

type Msg = "go";

/** A glossy button, alone in the middle. */
function glossyApp(sent: Msg[]): App<Msg> {
  return {
    view: (): View<Msg> =>
      element(new Stack(), {
        sizing: Sizing.FILL,
        children: element(
          new Button<Msg>("Go", STYLE, { onTap: "go", gloss: true }),
          { sizing: Sizing.fixed(120, 40) },
        ),
      }),
    update: (message) => {
      sent.push(message);
    },
  };
}

test("a glossy button shows its text on a face under glass", () => {
  const sent: Msg[] = [];
  const bench = new Bench(glossyApp(sent));
  const [face] = bench.display.offscreens(0);
  expect(face?.lens).toBe(GLOSS_LENS_STRENGTH);
  // The face and the glass over it are as large as the button.
  expect(face?.rect).toEqual([340, 280, 120, 40]);
  expect(bench.texts()).toEqual(["Go"]);
  // The edge, the dome, and the band of light; the light the dome
  // focuses shows only under a pointer.
  const glass = bench.draw().filter((one) => one.kind === "gradient");
  expect(glass.length).toBe(3);
  for (const one of glass) {
    expect(one.rect).toEqual([340, 280, 120, 40]);
    expect(one.cornerRadius).toBe(8);
  }
  bench.tap(400, 300);
  expect(sent).toEqual(["go"]);
});

test("a glossy button's band crosses it after its delay", () => {
  const delayed = (shineDelayMs?: number): App<Msg> => ({
    view: (): View<Msg> =>
      element(new Stack(), {
        sizing: Sizing.FILL,
        children: element(
          new Button<Msg>("+", STYLE, { gloss: true, shineDelayMs }),
          { sizing: Sizing.fixed(40, 40) },
        ),
      }),
    update: () => {},
  });
  /** Where the band is across the button at `time`. */
  const band = (bench: Bench, time: number): number => {
    bench.now = time;
    const [shine] = bench
      .draw()
      .filter((one) => one.blend === "add" && one.stops === 5);
    return shine?.shape?.start?.[0] ?? NaN;
  };
  const DELAY_MS = 800;
  const at = SHINE_SWEEP_MS / 2;
  const prompt = new Bench(delayed());
  const later = new Bench(delayed(DELAY_MS));
  expect(band(later, DELAY_MS + at)).toBeCloseTo(band(prompt, at), 3);
  // Before its delay it is out of sight, past the button's right side.
  expect(band(later, at)).toBeGreaterThan(1);
});

test("a pointer over a glossy button lights its glass", () => {
  const bench = new Bench(glossyApp([]));
  const highlight = () =>
    bench
      .draw()
      .filter((one) => one.kind === "gradient" && one.stops === 6)
      .map((one) => one.shape?.center?.[0] ?? NaN)[0] ?? NaN;
  expect(highlight()).toBeCloseTo(GLOSS_REST_LIGHT[0], 3);
  bench.pointer("move", 450, 300);
  bench.now += 1000;
  expect(highlight()).toBeCloseTo(glossReflection(110 / 120, 0.5)[0], 3);
  bench.pointer("leave", 0, 0);
  bench.now += 1000;
  expect(highlight()).toBeCloseTo(GLOSS_REST_LIGHT[0], 3);
});
