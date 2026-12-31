// The band of light that sweeps across glass now and then: one clock for
// every app, and a widget that any widget can put over itself.
//
// Every band sweeps at the same moments: its animation repeats every
// `SHINE_PERIOD_MS` in step with the display's clock (the protocol's
// `in_step`), so bands made by different apps, or made again after a
// widget is rebuilt, cross together without the apps knowing of each
// other. A delay puts one band later than the others, so that bands cross
// things one after another. The display runs all of it; the app sends
// nothing while a band plays.

import { BlendMode } from "../../gen/viewwire/v1/viewwire_pb.js";
import type { Transition } from "../animation.ts";
import { LINEAR } from "../easing.ts";
import { type Gradient, linearGradient } from "../effects.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { brighter, rgba } from "../values.ts";
import { filling } from "./image.ts";
import type { Constraints, Size } from "./layout.ts";
import type { LayoutCx, WidgetView } from "./widget.ts";

/** How often a band of light sweeps across, the same for every band:
 * rarely enough not to distract. Picked on the launcher's icons, first
 * at 30 seconds, then halved by the owner on 2027-01-01 so that the
 * light is seen more often. */
export const SHINE_PERIOD_MS = 15_000;
/** How long a band takes to cross a tile, unless told otherwise: a
 * glint, not a motion to follow. Picked on the launcher's icons. */
export const SHINE_SWEEP_MS = 350;
/** Where the band's center starts and ends crossing, beyond each side,
 * in fractions of the height: just outside, for the band, which leans,
 * to be out of sight. Picked on a square tile. */
const SHINE_MARGIN = 0.3;
/** Half the band's width across, and how far it leans from the top to
 * the bottom, in fractions of the height: picked by eye on a square
 * tile. */
const SHINE_HALF_WIDTH = 0.25;
const SHINE_SLANT = 0.25;
/** How bright the band's middle is, as a multiple of SDR white, for HDR
 * screens; others show it as white. Picked by eye. */
const SHINE_INTENSITY = 2.5;

/** The timing of a band of light that sweeps `delayMs` after the shared
 * moment, a whole number of milliseconds: an animation of the whole
 * period, repeated forever in step with the display's clock. */
export function shineTransition(delayMs = 0): Transition {
  return {
    durationMs: SHINE_PERIOD_MS,
    easing: LINEAR,
    delayMs,
    plays: "forever",
    inStep: true,
  };
}

/** Where a band of light starts and ends crossing a layer, and how wide
 * it is and how far it leans, all in fractions of the layer's width but
 * the lean, in fractions of its height. */
export interface ShineCourse {
  readonly enter: number;
  readonly exit: number;
  readonly halfWidth: number;
  readonly slant: number;
}

/** The course of a band across a layer `width` by `height`: as on a
 * square tile as tall, so that a band looks the same on a tile and on a
 * wide field. */
export function shineCourse(width: number, height: number): ShineCourse {
  const share = width > 0 ? height / width : 1;
  return {
    enter: -SHINE_MARGIN * share,
    exit: 1 + SHINE_MARGIN * share,
    halfWidth: SHINE_HALF_WIDTH * share,
    slant: SHINE_SLANT,
  };
}

/** A diagonal band of light centered `center` across the layer, in
 * fractions of its width, on `course`. */
export function shineGradient(center: number, course: ShineCourse): Gradient {
  // A bright middle of a third of the band: picked by eye.
  const clear = rgba(1, 1, 1, 0);
  const { halfWidth, slant } = course;
  return linearGradient(
    [center - halfWidth, 0.5 - slant / 2],
    [center + halfWidth, 0.5 + slant / 2],
    [0, clear],
    [0.35, clear],
    [0.5, brighter(rgba(1, 1, 1, 0.4), SHINE_INTENSITY)],
    [0.65, clear],
    [1, clear],
  );
}

/**
 * Sweeps a band of light across `layer` on `course`, in `sweepMs`,
 * every `SHINE_PERIOD_MS`, `delayMs` after the shared moment. Calling it
 * again, for a new course, keeps the band in step.
 */
export function sweepShine(
  ui: SceneProxy,
  layer: LayerId,
  course: ShineCourse,
  delayMs = 0,
  sweepMs = SHINE_SWEEP_MS,
): void {
  // The band moves on at the same speed long after it has left the
  // layer, so that it crosses the layer once per period.
  const travel = ((course.exit - course.enter) * SHINE_PERIOD_MS) / sweepMs;
  ui.animateFrom(
    layer,
    { backgroundGradient: shineGradient(course.enter, course) },
    { backgroundGradient: shineGradient(course.enter + travel, course) },
    shineTransition(delayMs),
  );
}

/** What a `Shine` is made with. */
export interface ShineOptions {
  /** How long after the shared moment the band crosses, a whole number
   * of milliseconds; 0 if left out. */
  readonly delayMs?: number;
  /** How long the band takes to cross; `SHINE_SWEEP_MS` if left out. */
  readonly sweepMs?: number;
}

/**
 * A band of light that sweeps across the widget every `SHINE_PERIOD_MS`,
 * together with every other band, such as a `Gloss`'s: put it over
 * something, in a stack, to make it glint. Like an image, it fills the
 * space it is given unless its sizing says otherwise; clip it to rounded
 * corners with the stack that holds it.
 *
 * It is decoration: presses pass through it.
 */
export class Shine implements WidgetView<never> {
  readonly delayMs: number;
  readonly sweepMs: number;
  /** Made when the widget is mounted. */
  private layer: LayerId | undefined;
  /** The size it was last laid out at. */
  private laidOut: readonly [width: number, height: number] = [0, 0];

  constructor(options: ShineOptions = {}) {
    this.delayMs = options.delayMs ?? 0;
    this.sweepMs = options.sweepMs ?? SHINE_SWEEP_MS;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    this.layer = layer;
    ui.set(layer, { blendMode: BlendMode.ADD, pointerTransparent: true });
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    return filling(constraints);
  }

  /** Sets the band on its course across the widget's new size. */
  place(cx: LayoutCx, size: Size): void {
    const [width, height] = this.laidOut;
    if (!this.layer || (size.width === width && size.height === height)) {
      return;
    }
    this.laidOut = [size.width, size.height];
    const course = shineCourse(size.width, size.height);
    sweepShine(cx.ui, this.layer, course, this.delayMs, this.sweepMs);
  }

  makeWidget(): Shine {
    return new Shine(this);
  }

  /** A band keeps its timing for as long as it is shown: give the view
   * a new key for other timing. */
  reconcileWidget(): void {}
}
