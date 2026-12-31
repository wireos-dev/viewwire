// Fades at the edges of a scroll view, beyond which there is more.

import type { Transition } from "../animation.ts";
import { linearGradient } from "../effects.ts";
import type { Color } from "../values.ts";
import type { Sizing } from "./layout.ts";
import type { ScrollPosition } from "./scroll.ts";
import { Stack } from "./stack.ts";
import type { Style } from "./style.ts";
import { type View, element } from "./view.ts";

/** How long a fade is along the axis, unless told otherwise, in logical
 * pixels: picked, about a line of text. */
export const SCROLL_FADE_LENGTH = 32;
/** How a fade comes and goes, unless told otherwise: picked quick, with
 * the easing of a thing thrown into place, as the launcher's. */
export const SCROLL_FADE_TRANSITION: Transition = {
  durationMs: 160,
  easing: { x1: 0.2, y1: 0.9, x2: 0.3, y2: 1 },
};

/** What `scrollFades` draws. */
export interface ScrollFadeOptions {
  /** The color the content fades into at the edge, as a rule what lies
   * behind it, such as the scroll view's background. */
  readonly color: Color;
  /** The scroll view's axis; `"vertical"`. */
  readonly axis?: "vertical" | "horizontal";
  /** How long a fade is along the axis; `SCROLL_FADE_LENGTH`. */
  readonly length?: number;
  /** How a fade comes and goes; `SCROLL_FADE_TRANSITION`. */
  readonly transition?: Transition;
  /** The sizing of what holds the scroll view and its fades: as long as
   * the scroll view along the axis, and as wide as it is allowed across
   * it, unless told otherwise. */
  readonly sizing?: Sizing;
  /** The style of what holds them, such as a background and a corner
   * radius, with `clipsChildren` to round the fades' corners too. */
  readonly style?: Style;
}

/**
 * Lays a fade over each edge of `scroll`, a `ScrollView` along
 * `options.axis`, beyond which there is more to scroll to, as `position`
 * says, which the app heard from the scroll view's `onScroll`: the
 * content fades into `options.color` there. A fade is a layer whose
 * gradient goes from clear to that color, and which takes no pointer,
 * so what is under it is still pressed. It fades in and out as the
 * position changes; with no position yet, neither shows.
 */
export function scrollFades<Msg>(
  scroll: View<Msg>,
  position: ScrollPosition | undefined,
  options: ScrollFadeOptions,
): View<Msg> {
  const vertical = (options.axis ?? "vertical") === "vertical";
  const length = options.length ?? SCROLL_FADE_LENGTH;
  const clear = { ...options.color, alpha: 0 };
  const offset = position?.offset ?? 0;
  const range = position?.range ?? 0;
  const fade = (shown: boolean, from: number, to: number): View<Msg> => {
    const [start, end] = vertical
      ? ([
          [0, from],
          [0, to],
        ] as const)
      : ([
          [from, 0],
          [to, 0],
        ] as const);
    return element(new Stack(), {
      sizing: vertical
        ? { width: "fill", height: length }
        : { width: length, height: "fill" },
      style: {
        backgroundGradient: linearGradient(
          start,
          end,
          [0, clear],
          [1, options.color],
        ),
        opacity: shown ? 1 : 0,
        pointerTransparent: true,
      },
      animate: options.transition ?? SCROLL_FADE_TRANSITION,
    });
  };
  // As long as the scroll view along the axis, and as wide as allowed
  // across it, as the fades are.
  const fit: Sizing = vertical
    ? { width: "fill", height: "fit" }
    : { width: "fit", height: "fill" };
  const align = (at: "start" | "end") =>
    vertical ? { vertical: at } : { horizontal: at };
  const inner = element<Msg>(new Stack(align("start")), {
    sizing: fit,
    children: [scroll, fade(offset > 0, 1, 0)],
  });
  return element<Msg>(new Stack(align("end")), {
    sizing: options.sizing ?? fit,
    ...(options.style === undefined ? {} : { style: options.style }),
    children: [inner, fade(offset < range, 0, 1)],
  });
}
