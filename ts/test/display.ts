// The display's real scene, compiled to WebAssembly by
// ../scripts/build-test-scene.sh: what a test sends is applied by the
// code the display runs, and the test reads back what would be drawn.

import type { PointerPhase } from "../src/app.ts";
import { TestScene } from "./scene/viewwire_test_scene.js";

/** One thing the display draws, where it ends up on the screen. */
export interface Drawn {
  kind:
    | "shadow"
    | "fill"
    | "gradient"
    | "image"
    | "text"
    | "beginOffscreen"
    | "endOffscreen"
    | "backdrop";
  /** `[x, y, width, height]` on the screen. */
  rect?: [number, number, number, number];
  cornerRadius?: number;
  /** Red, green, blue, and alpha; of a gradient, those of its first
   * stop. */
  color?: [number, number, number, number];
  /** Of a fill that a light gives a highlight: the highlight at its
   * center, before it is multiplied by `brightness`, which is how bright
   * it gets on HDR screens, as a multiple of SDR white. */
  highlight?: { center: number; brightness: number };
  /** How a gradient is blended. */
  blend?: "normal" | "add";
  /** Where a gradient runs, in fractions of its rectangle: a linear one
   * from `start` to `end`, a radial one out from `center` to `radius`. */
  shape?: {
    start?: [number, number];
    end?: [number, number];
    center?: [number, number];
    radius?: [number, number];
  };
  /** How many stops a gradient has. */
  stops?: number;
  /** Of an image drawn offscreen: the strength of the lens it is drawn
   * through, 0 without one. */
  lens?: number;
  text?: string;
  fontSize?: number;
  url?: string;
  opacity?: number;
  /** Of a blurred backdrop: the standard deviation of the blur, in
   * logical pixels on the screen. */
  sigma?: number;
  /** Of a text filled with a gradient: where it runs, as `shape` says,
   * and its stops, each a position and red, green, blue, and alpha. */
  gradient?: {
    shape: NonNullable<Drawn["shape"]>;
    stops: [number, [number, number, number, number]][];
  };
}

/** A gesture value that a pointer or a wheel changed on the display, as
 * the display would report it to the app. */
export interface DisplayGestureEvent {
  phase: "began" | "changed" | "ended";
  /** The ID of the handle. */
  layer: number;
  value: number;
  span: number;
}

/** The size of a layer's text, as the display would report it. */
export interface DisplayTextSize {
  layer: number;
  width: number;
  height: number;
  baseline: number;
}

export class Display {
  private readonly scene = new TestScene();

  /** Applies one `AppToDisplay` message at `now`, in milliseconds. Throws
   * if the display would reject it, leaving the scene as it was. */
  apply(message: Uint8Array, now: number): void {
    this.scene.apply(message, now);
  }

  /** Measures the text that asks for its size and changed, as the
   * display does in a frame, and returns the sizes it would report. Its
   * fonts are simple: every grapheme cluster advances half an em, or a
   * whole one if it is wide, and a line is 1.25 ems high, with the
   * baseline 1 em down. */
  measureTexts(): DisplayTextSize[] {
    return JSON.parse(this.scene.measureTexts()) as DisplayTextSize[];
  }

  /** Gives a grapheme cluster an advance of `ems` of its own in the
   * display's fonts, and has all text measured again. */
  setAdvance(cluster: string, ems: number): void {
    this.scene.setAdvance(cluster, ems);
  }

  /** The text fields the scene shows at `now`, in drawing order. */
  textFields(now: number): DisplayTextField[] {
    return JSON.parse(this.scene.textFields(now)) as DisplayTextField[];
  }

  /** Gives text field `layer` the keyboard focus, as a press on its
   * control does; whether it is one. */
  focusTextField(layer: number): boolean {
    return this.scene.focusTextField(layer);
  }

  /** Takes the focus from text field `layer`; whether it had it. */
  blurTextField(layer: number): boolean {
    return this.scene.blurTextField(layer);
  }

  /** The commands the app sent rich text fields since the last call. */
  takeTextFieldCommands(): [number, string][] {
    return JSON.parse(this.scene.takeTextFieldCommands()) as [number, string][];
  }

  /** The ID of the topmost layer at a point, or 0 if there is none. */
  hitTest(x: number, y: number, now: number): number {
    return this.scene.hitTest(x, y, now);
  }

  get layerCount(): number {
    return this.scene.layerCount();
  }

  /** What the display draws at `now`, in drawing order. */
  draw(now: number): Drawn[] {
    return JSON.parse(this.scene.draw(now)) as Drawn[];
  }

  /** How many images are drawn offscreen at `now`, one for each layer
   * with a subtree effect or the like. `draw` gives what is in them where
   * it ends up on the screen, and not the images. */
  offscreenCount(now: number): number {
    return this.scene.offscreenCount(now);
  }

  /** The images drawn offscreen at `now`, in drawing order: each of the
   * kind `"endOffscreen"`, with where it is drawn, its opacity, and its
   * lens. */
  offscreens(now: number): Drawn[] {
    return JSON.parse(this.scene.offscreens(now)) as Drawn[];
  }

  /** Whether what is drawn at `now` is still changing by itself. */
  isAnimating(now: number): boolean {
    return this.scene.isAnimating(now);
  }

  /** Turns a wheel over a layer, or over none if `layer` is 0, by `x` and
   * `y` logical pixels. Returns whether a gesture value moved. */
  wheel(layer: number, x: number, y: number, now: number): boolean {
    return this.scene.wheel(layer, x, y, now);
  }

  /** Settles on a snap point each gesture value that a wheel turned and
   * has not turned for a while at `now`, as the display does every frame.
   * Returns whether one began to settle. */
  settleWheels(now: number): boolean {
    return this.scene.settleWheels(now);
  }

  /** The layer a wheel over `layer`, or over none if it is 0, is sent
   * to as wheel events, or 0 if the display moves gesture values with it
   * instead. */
  wheelEventsLayer(layer: number, control: boolean): number {
    return this.scene.wheelEventsLayer(layer, control);
  }

  /** Whether the display keeps the platform's context menu away over a
   * layer, or over none if it is 0. */
  contextMenuSuppressed(layer: number): boolean {
    return this.scene.contextMenuSuppressed(layer);
  }

  /** The link that a tap on a layer, or on none if it is 0, opens, or
   * the empty string for none. */
  linkAt(layer: number): string {
    return this.scene.linkAt(layer);
  }

  /** Follows a pointer event at `now`, as the display does before it
   * reports the event to the app: looks begin and end, and gesture
   * values are dragged. `layer` is the layer under the pointer, or 0.
   * Buttons other than the primary change nothing. Returns whether
   * anything displayed changed. */
  pointer(
    phase: PointerPhase,
    pointerId: number,
    layer: number,
    x: number,
    y: number,
    now: number,
  ): boolean {
    if (phase === "buttonDown" || phase === "buttonUp") {
      return false;
    }
    return this.scene.pointer(phase, pointerId, layer, x, y, now);
  }

  /** The ID of the layer that has the keyboard focus, or 0 if none has:
   * the display sends the app keys only while one has it. */
  get keyboardFocus(): number {
    return this.scene.keyboardFocus();
  }

  /** Takes the gesture events the display would send to the app. */
  takeGestureEvents(): DisplayGestureEvent[] {
    return JSON.parse(this.scene.takeGestureEvents()) as DisplayGestureEvent[];
  }

  /** The texts drawn at `now`. */
  texts(now: number): string[] {
    return this.draw(now).flatMap((drawn) =>
      drawn.kind === "text" ? [drawn.text ?? ""] : [],
    );
  }
}

/** A text field as the display shows it. */
export interface DisplayTextField {
  readonly layer: number;
  /** `"SingleLine"`, `"MultiLine"`, or `"Rich"`. */
  readonly kind: string;
  readonly value: string;
  readonly revision: number;
  readonly placeholder: string;
  /** The color of what the field draws to show a state: red, green,
   * blue, and alpha. */
  readonly accent: [number, number, number, number];
  /** The smallest rectangle on screen that holds the field. */
  readonly rect: [number, number, number, number];
}
