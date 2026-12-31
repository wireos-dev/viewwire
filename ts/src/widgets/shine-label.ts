// A label whose letters let a band of colors through now and then, at
// the moments every band of light sweeps (see shine.ts).
//
// The text is filled with a gradient (the protocol's `text_gradient`)
// that is the text's own color but for a band of colors, which slides
// across the label in step with the display's clock: the letters are a
// window onto the band as it passes behind them, and the text keeps its
// shape and its color everywhere else, so that it reads all along. The
// display runs all of it; the app sends nothing while the band slides.

import type { Transition } from "../animation.ts";
import {
  type Gradient,
  type GradientStop,
  linearGradient,
} from "../effects.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Color, sameColor } from "../values.ts";
import { Label, type LabelMut, type LabelOptions } from "./label.ts";
import { SHINE_PERIOD_MS, shineTransition } from "./shine.ts";

/** How wide the band of colors is, unless told otherwise, as a share of
 * the label's width: wider than the text, so that at the middle of its
 * sweep every letter shows a color of it, and its ends blend into the
 * text's color softly. Picked by eye on WireOS's placeholders. */
export const TEXT_SHINE_BAND = 1.5;
/** How long the band takes to cross a label, unless told otherwise:
 * slower than a band of light across a tile, so that the colors are
 * seen to move through the letters. Picked by eye. */
export const TEXT_SHINE_SWEEP_MS = 1200;
/** The most colors in a band: a gradient has at most 8 stops, and the
 * text's color takes one at each end. */
export const MAX_SHINE_COLORS = 6;

/** What a `ShineLabel` is made with, besides what a label is. */
export interface ShineLabelOptions extends LabelOptions {
  /** The colors of the band, from left to right, 1 to
   * `MAX_SHINE_COLORS` of them; the text's color fades into the first
   * and out of the last. */
  readonly colors: readonly Color[];
  /** How wide the band is, as a share of the label's width;
   * `TEXT_SHINE_BAND` if left out. */
  readonly band?: number;
  /** How long after the moment every band of light sweeps this band
   * crosses, a whole number of milliseconds; 0 if left out. */
  readonly delayMs?: number;
  /** How long the band takes to cross; `TEXT_SHINE_SWEEP_MS` if left
   * out. */
  readonly sweepMs?: number;
}

/** The text's `color`, but for a band of `colors` `band` wide centered
 * at `center`, in fractions of the label's width. */
export function textShineGradient(
  color: Color,
  colors: readonly Color[],
  band: number,
  center: number,
): Gradient {
  const between = colors.map((stop, i): GradientStop => [
    (i + 1) / (colors.length + 1),
    stop,
  ]);
  return linearGradient(
    [center - band / 2, 0.5],
    [center + band / 2, 0.5],
    [0, color],
    ...between,
    [1, color],
  );
}

/**
 * Slides a band of `colors`, `band` wide in fractions of the layer's
 * width, through the text of `layer`, whose color is `color`, in
 * `sweepMs`, every `SHINE_PERIOD_MS`, `delayMs` after the moment every
 * band of light sweeps. Calling it again keeps the band in step.
 */
export function sweepTextShine(
  ui: SceneProxy,
  layer: LayerId,
  color: Color,
  colors: readonly Color[],
  band: number,
  delayMs = 0,
  sweepMs = TEXT_SHINE_SWEEP_MS,
): void {
  // From wholly left of the text to wholly right of it, and on at the
  // same speed for the rest of the period, far out of sight.
  const enter = -band / 2;
  const across = 1 + band;
  const travel = (across * SHINE_PERIOD_MS) / sweepMs;
  ui.animateFrom(
    layer,
    { textGradient: textShineGradient(color, colors, band, enter) },
    { textGradient: textShineGradient(color, colors, band, enter + travel) },
    shineTransition(delayMs),
  );
}

/**
 * One line of text, as a `Label`, whose letters let a band of colors
 * through every `SHINE_PERIOD_MS`, together with every band of light,
 * such as a `Shine`'s: the colors slide behind the letters from left to
 * right, and the text is in its color before and after. Its width is a
 * label's, so the band crosses the text, not the space beside it.
 *
 * A display without the feature `text-gradients` shows the text in its
 * color, never moving.
 */
export class ShineLabel extends Label {
  readonly colors: readonly Color[];
  readonly band: number;
  readonly delayMs: number;
  readonly sweepMs: number;

  constructor(text: string, options: ShineLabelOptions) {
    super(text, options);
    const count = options.colors.length;
    if (count < 1 || count > MAX_SHINE_COLORS) {
      throw new RangeError(
        `a band has 1 to ${MAX_SHINE_COLORS} colors, not ${count}`,
      );
    }
    this.colors = options.colors;
    this.band = options.band ?? TEXT_SHINE_BAND;
    this.delayMs = options.delayMs ?? 0;
    this.sweepMs = options.sweepMs ?? TEXT_SHINE_SWEEP_MS;
  }

  override mount(ui: SceneProxy, layer: LayerId): void {
    super.mount(ui, layer);
    this.sweep(ui, layer);
  }

  override makeWidget(): ShineLabel {
    const { font, alignment, color, colors, band, delayMs, sweepMs } = this;
    const options = { font, alignment, color, colors, band, delayMs, sweepMs };
    return new ShineLabel(this.text, options);
  }

  /** The text changes as a label's does; a band of other colors or
   * timing, or for text of another color, starts again in step, and the
   * transition does not apply to it. */
  override reconcileWidget(
    previous: ShineLabel,
    widget: LabelMut,
    transition: Transition | undefined,
  ): void {
    super.reconcileWidget(previous, widget, transition);
    const changed =
      !sameColor(this.color, previous.color) ||
      this.colors.length !== previous.colors.length ||
      this.colors.some((color, i) => {
        const before = previous.colors[i];
        return before === undefined || !sameColor(color, before);
      }) ||
      this.band !== previous.band ||
      this.delayMs !== previous.delayMs ||
      this.sweepMs !== previous.sweepMs;
    if (changed) {
      const shown = widget.widget as ShineLabel;
      Object.assign(shown, {
        colors: this.colors,
        band: this.band,
        delayMs: this.delayMs,
        sweepMs: this.sweepMs,
      });
      shown.sweep(widget.ui, widget.layer);
    }
  }

  private sweep(ui: SceneProxy, layer: LayerId): void {
    const { color, colors, band, delayMs, sweepMs } = this;
    sweepTextShine(ui, layer, color, colors, band, delayMs, sweepMs);
  }
}
