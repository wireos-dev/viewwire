// Glass: frosted panels, and the gloss of a glass tile.
//
// Frosted glass blurs what lies behind a widget, under a translucent
// tint; it is a style, for any widget. Gloss is a tile under glass: its
// face magnified by a lens, an edge that reflects more light, a dome that
// reflects a hovering pointer's light, and a band of light that sweeps
// across it now and then. The display runs all of it; the app sends
// nothing while the band plays.

import type { Transition } from "../animation.ts";
import { EASE_OUT, LINEAR } from "../easing.ts";
import {
  type Gradient,
  lens,
  linearGradient,
  radialGradient,
} from "../effects.ts";
import type { LayerId } from "../layer-id.ts";
import type { Props } from "../props.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { BlendMode } from "../../gen/viewwire/v1/viewwire_pb.js";
import { type Color, type Rect, brighter, rect, rgba } from "../values.ts";
import type { Style } from "./style.ts";

/** What frosted glass is made with. */
export interface FrostedOptions {
  /** The radius of the blur of what lies behind, in logical pixels, from
   * 0 to 100; `FROSTED_BLUR` if left out. */
  readonly blur?: number;
  /** The tint over the blur; `FROSTED_TINT` if left out. */
  readonly tint?: Color;
}

/** How much frosted glass blurs what lies behind it, unless told
 * otherwise, in logical pixels: picked so that text behind it cannot be
 * read, as behind macOS's menus. */
export const FROSTED_BLUR = 30;
/** The tint of frosted glass, unless told otherwise: a dark gray, opaque
 * enough that text on it stays readable where the display does not blur. */
export const FROSTED_TINT: Color = rgba(0.11, 0.12, 0.15, 0.62);

/**
 * The style of frosted glass: what lies behind the widget shows through,
 * blurred, under a translucent tint. Give it to a panel, such as a
 * `Stack` with padding, with a corner radius and a shadow if it floats.
 * A display without the feature `backdrop-blur` shows only the tint.
 */
export function frosted(options: FrostedOptions = {}): Style {
  return {
    backdropBlur: options.blur ?? FROSTED_BLUR,
    backgroundColor: options.tint ?? FROSTED_TINT,
  };
}

// The measures of gloss below were picked by eye on the launcher's icons,
// unless a comment says otherwise; none was measured.

/** How much gloss magnifies the middle of its face: 1 / (1 - strength),
 * a quarter larger. */
export const GLOSS_LENS_STRENGTH = 0.2;
/** How often the band of light sweeps across a glossy tile: rarely
 * enough not to distract. */
export const SHINE_PERIOD_MS = 30_000;
/** How long the band takes to cross a tile: a glint, not a motion to
 * follow. */
const SHINE_SWEEP_MS = 350;
/** Where the band's center starts and ends crossing a tile, in fractions
 * of its width: just outside it on either side. */
const SHINE_ENTER = -0.3;
const SHINE_EXIT = 1.3;
/** How bright the band's middle is, as a multiple of SDR white, for HDR
 * screens; others show it as white. */
const SHINE_INTENSITY = 2.5;
/** How high above the tile a pointer's light is, in tile sizes: the
 * lower, the lower the angle its light comes in at near the edges, and
 * the further out the highlight moves. */
const HOVER_LIGHT_HEIGHT = 0.25;
/** Where the dome's highlight is when nothing hovers, in fractions of
 * the tile's size: lit from straight above, so that the highlight and
 * the light the dome focuses opposite it are on the tile's vertical
 * axis, and a centered glyph looks centered. */
export const GLOSS_REST_LIGHT: readonly [number, number] = [0.5, 0.25];
/** How much further from the center than the highlight, on the other
 * side, the light that the dome focuses gathers. */
const CAUSTIC_REACH = 1.4;
/** How long the highlight takes to glide to a pointer's latest position:
 * about the time between two reports, so that it keeps moving between
 * them. */
export const GLOSS_FOLLOW: Transition = { durationMs: 120, easing: EASE_OUT };
/** How long the highlight takes to settle back when the pointer goes:
 * slower than it follows, so that it is seen to go. */
export const GLOSS_RELEASE: Transition = { durationMs: 400, easing: EASE_OUT };

type Point = readonly [x: number, y: number];

/**
 * Where a glass dome over a tile reflects a pointer's light toward the
 * display, in fractions of the tile's size, with the pointer at (`u`,
 * `v`).
 *
 * The light shines from `HOVER_LIGHT_HEIGHT` above the pointer, so its
 * direction from the tile's center leans toward the pointer, the more
 * the further the pointer is from the center. The display looks straight
 * down, so the highlight is where the dome's normal is halfway between
 * the light and the display; on a dome as wide as the tile, that point
 * lies the half vector's sideways part times the radius from the center.
 */
export function glossReflection(u: number, v: number): [number, number] {
  const light = normalize([u - 0.5, v - 0.5, HOVER_LIGHT_HEIGHT]);
  const half = normalize([light[0], light[1], light[2] + 1]);
  return [0.5 + 0.5 * half[0], 0.5 + 0.5 * half[1]];
}

function normalize([x, y, z]: readonly [number, number, number]) {
  const length = Math.hypot(x, y, z);
  return [x / length, y / length, z / length] as const;
}

/** What gloss is made with. */
export interface GlossOptions {
  /** The face's color, which the dome also focuses light in. */
  readonly color: Color;
  /** The radius of the tile's corners; 0 if left out. */
  readonly cornerRadius?: number;
  /** How much the lens magnifies the face; `GLOSS_LENS_STRENGTH` if left
   * out. */
  readonly lens?: number;
  /** How long after the tile is made the band of light first crosses
   * it, so that the bands of tiles shown together cross them one after
   * another; 0 if left out. */
  readonly shineDelayMs?: number;
}

/**
 * The layers of a tile under glass: the tile, which holds the rest; its
 * face, in the tile's color and under a lens, which holds what the tile
 * shows; the edge, lighter, as glass reflects more at a low angle; the
 * light the dome focuses on the far side, which only a pointer's light
 * shows; the dome's reflection of that light; and the band of light,
 * which sweeps across every `SHINE_PERIOD_MS`.
 *
 * Gloss is for one thing on a screen that should stand out, such as the
 * button that does what the screen is for, or for the icons of a home
 * screen; on many things it is busy. A widget that draws itself with
 * gloss gives its content to `face`, sizes it with `setSize`, and lights
 * it with `lightFrom` and `rest` as a pointer moves over it.
 */
export class Gloss {
  /** The tile, which holds the other layers. */
  readonly tile: LayerId;
  /** The face, under the lens: the place for what the tile shows. */
  readonly face: LayerId;
  private readonly overlays: readonly LayerId[];
  private readonly caustic: LayerId;
  private readonly dome: LayerId;
  private color: Color;
  private lit = false;
  /** Where the dome's highlight is, in fractions of the tile's size. */
  private highlight: Point = GLOSS_REST_LIGHT;

  /** Makes the layers of gloss, `width` by `height`, in `tile` if given,
   * or in a new layer. */
  constructor(
    ui: SceneProxy,
    options: GlossOptions,
    size: readonly [width: number, height: number] = [0, 0],
    tile?: LayerId,
  ) {
    this.color = options.color;
    const whole: Props = {
      frame: rect(0, 0, size[0], size[1]),
      cornerRadius: options.cornerRadius ?? 0,
    };
    this.face = ui.createLayer({
      ...whole,
      backgroundColor: options.color,
      subtreeEffect: lens(options.lens ?? GLOSS_LENS_STRENGTH),
    });
    const rim = ui.createLayer({
      ...whole,
      backgroundGradient: rimGradient(),
      pointerTransparent: true,
    });
    const rest = GLOSS_REST_LIGHT;
    this.caustic = ui.createLayer({
      ...whole,
      backgroundGradient: causticGradient(rest, options.color, false),
      blendMode: BlendMode.ADD,
      pointerTransparent: true,
    });
    this.dome = ui.createLayer({
      ...whole,
      backgroundGradient: domeGradient(rest, false),
      pointerTransparent: true,
    });
    const shine = ui.createLayer({
      ...whole,
      backgroundGradient: shineGradient(SHINE_ENTER),
      blendMode: BlendMode.ADD,
      pointerTransparent: true,
    });
    // The band moves on at the same speed long after it has left the
    // tile, so that it crosses the tile once per period.
    const travel =
      ((SHINE_EXIT - SHINE_ENTER) * SHINE_PERIOD_MS) / SHINE_SWEEP_MS;
    ui.animate(
      shine,
      { backgroundGradient: shineGradient(SHINE_ENTER + travel) },
      {
        durationMs: SHINE_PERIOD_MS,
        easing: LINEAR,
        delayMs: options.shineDelayMs ?? 0,
        plays: "forever",
      },
    );
    this.overlays = [rim, this.caustic, this.dome, shine];
    this.tile = tile ?? ui.createLayer(whole);
    ui.setChildren(this.tile, [this.face, ...this.overlays]);
  }

  /** Whether a pointer's light is on the glass. */
  get isLit(): boolean {
    return this.lit;
  }

  /** Gives the face and the glass over it the size `width` by `height`,
   * each frame set by `setFrame`, such as `LayoutCx.setFrame`, which
   * moves them as the widget's own frame moves. The tile's own frame is
   * the widget's. */
  setSize(
    width: number,
    height: number,
    setFrame: (layer: LayerId, frame: Rect) => void,
  ): void {
    for (const layer of [this.face, ...this.overlays]) {
      setFrame(layer, rect(0, 0, width, height));
    }
  }

  /** Sets the radius of the corners of the face and the glass. */
  setCornerRadius(ui: SceneProxy, cornerRadius: number): void {
    for (const layer of [this.face, ...this.overlays]) {
      ui.set(layer, { cornerRadius });
    }
  }

  /** Changes the color of the light the dome focuses, with
   * `transition`, for a face whose color changes with it. */
  setColor(ui: SceneProxy, color: Color, transition: Transition): void {
    this.color = color;
    this.showLight(ui, undefined, transition);
  }

  /** Lights the glass from a pointer at (`u`, `v`), in fractions of the
   * tile's size: the dome's highlight glides to where it reflects the
   * light, and the light it focuses to the far side. */
  lightFrom(ui: SceneProxy, u: number, v: number): void {
    this.lit = true;
    this.showLight(ui, glossReflection(u, v), GLOSS_FOLLOW);
  }

  /** Lets the light settle back, if a pointer lit the glass. */
  rest(ui: SceneProxy): void {
    if (this.lit) {
      this.lit = false;
      this.showLight(ui, GLOSS_REST_LIGHT, GLOSS_RELEASE);
    }
  }

  /** Moves the dome's highlight to `highlight`, or keeps it where it is
   * if `undefined`, with `transition`. */
  private showLight(
    ui: SceneProxy,
    highlight: Point | undefined,
    transition: Transition,
  ): void {
    if (highlight) {
      this.highlight = highlight;
    }
    const { lit, color } = this;
    const at = this.highlight;
    ui.animate(
      this.dome,
      { backgroundGradient: domeGradient(at, lit) },
      transition,
    );
    ui.animate(
      this.caustic,
      { backgroundGradient: causticGradient(at, color, lit) },
      transition,
    );
  }
}

/**
 * The glass dome's reflection of the light: a small, sharp highlight at
 * `light`, in fractions of the tile's size, with a faint halo, and a
 * darker far rim. Only under a pointer's light, if `lit`, is there a
 * highlight, brighter than white on HDR screens. A broad, soft highlight
 * would look like plastic; glass reflects the light source itself.
 */
function domeGradient(light: Point, lit: boolean): Gradient {
  // The highlight's opacity and brightness, and the halo's opacity, and
  // the stops below: picked by eye.
  const [alpha, intensity, halo] = lit ? [0.9, 2.4, 0.12] : [0, 1, 0];
  const core = brighter(rgba(1, 1, 1, alpha), intensity);
  return radialGradient(
    light,
    [0.95, 0.95],
    [0, core],
    [0.03, core],
    [0.1, rgba(1, 1, 1, halo)],
    [0.5, rgba(1, 1, 1, 0)],
    [0.75, rgba(0, 0, 0, 0)],
    [1, rgba(0, 0, 0, 0.3)],
  );
}

/** The light a dome focuses: a glow in the face's own `color`,
 * lightened, on the far side of the center from the highlight at
 * `highlight`, near the rim, only under a pointer's light, if `lit`.
 * Drawn additively. */
function causticGradient(
  highlight: Point,
  color: Color,
  lit: boolean,
): Gradient {
  // The glow's opacity and brightness, how near the rim it may go, and
  // its size: picked by eye.
  const [alpha, intensity] = lit ? [0.27, 1.5] : [0, 1];
  const toward = (h: number) =>
    Math.min(Math.max(0.5 + (0.5 - h) * CAUSTIC_REACH, 0.1), 0.9);
  const light = (c: number) => ((c + 1) / 2) * intensity;
  const glow = (alpha: number) =>
    rgba(light(color.red), light(color.green), light(color.blue), alpha);
  return radialGradient(
    [toward(highlight[0]), toward(highlight[1])],
    [0.45, 0.45],
    [0, glow(alpha)],
    [1, glow(0)],
  );
}

/** Glass reflects more light where it is seen at a low angle, so the
 * dome's edge is lighter than its middle. */
function rimGradient(): Gradient {
  // Corners are furthest from the center, at a radius of 1: the radii
  // are about 1/√2. The stops, where the rim begins to lighten and how
  // much, were picked by eye.
  return radialGradient(
    [0.5, 0.5],
    [0.71, 0.71],
    [0, rgba(1, 1, 1, 0)],
    [0.6, rgba(1, 1, 1, 0)],
    [0.72, rgba(1, 1, 1, 0.12)],
    [1, rgba(1, 1, 1, 0.3)],
  );
}

/** A diagonal band of light centered `center` across the tile, in
 * fractions of its width. */
function shineGradient(center: number): Gradient {
  // Half a tile wide, at a slope of a half, with a bright middle of a
  // third of it: picked by eye.
  const clear = rgba(1, 1, 1, 0);
  return linearGradient(
    [center - 0.25, 0.375],
    [center + 0.25, 0.625],
    [0, clear],
    [0.35, clear],
    [0.5, brighter(rgba(1, 1, 1, 0.4), SHINE_INTENSITY)],
    [0.65, clear],
    [1, clear],
  );
}
