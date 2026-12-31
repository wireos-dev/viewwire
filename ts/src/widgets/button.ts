// Buttons: text that sends a message when tapped.

import { type Transition, checkTransition } from "../animation.ts";
import type { TextSizeEvent } from "../app.ts";
import { EASE_IN_OUT, EASE_OUT } from "../easing.ts";
import type { LayerId } from "../layer-id.ts";
import { Look } from "../look.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Font, HorizontalAlignment, type Text } from "../text.ts";
import { type Color, sameColor } from "../values.ts";
import { Gloss } from "./glass.ts";
import { MeasuredText, sameFont } from "./label.ts";
import { Insets, type Size, size } from "./layout.ts";
import { Press } from "./press.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  type Response,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
} from "./widget.ts";

/** Colors of a button. */
export interface ButtonStyle {
  readonly background: Color;
  /** Background while the button is held down. */
  readonly pressedBackground: Color;
  readonly text: Color;
}

// The times and measures below were picked for the feel, near iOS's
// buttons; none was measured.

/** Darkens quickly on press so the response feels immediate. */
const PRESS: Transition = { durationMs: 50, easing: EASE_OUT };
/** Fades back more slowly on release. */
const RELEASE: Transition = { durationMs: 250, easing: EASE_OUT };
/** Changing style, for example to show a selected state. */
const RESTYLE: Transition = { durationMs: 150, easing: EASE_IN_OUT };
/** Space between the text and the edges, unless set otherwise. */
const PADDING = Insets.symmetric(16, 8);
/** The radius of the corners, unless set otherwise: a rounded rectangle. */
export const BUTTON_CORNER_RADIUS = 8;

/** What a button is made with, besides its text and its colors. */
export interface ButtonOptions<Msg> {
  readonly font?: Font;
  /** Space between the text and the edges; 16 at the sides and 8 above
   * and below if left out. */
  readonly padding?: Insets;
  /** The radius of the corners; `BUTTON_CORNER_RADIUS` if left out, and 0
   * for square corners. A style that names a corner radius wins over it. */
  readonly cornerRadius?: number;
  /** The message the button sends when tapped. Left out, it sends
   * none; present, it is sent whatever it is, `undefined` included. */
  readonly onTap?: Msg;
  /** Whether the button is under glass, a `Gloss` in its background
   * color, which a hovering pointer lights: for the one button on a
   * screen that does what the screen is for, and never for more than one.
   * Set when the button is made: a later view cannot change it. False if
   * left out. */
  readonly gloss?: boolean;
  /** How long after the moment every band of light sweeps (see `Shine`)
   * the band of a glossy button's glass crosses it, a whole number of
   * milliseconds, so that it follows other bands on the screen. Set
   * when the button is made. 0 if left out. */
  readonly shineDelayMs?: number;
}

/** Gives the layer the pressed background as a look. */
function setLooks(ui: SceneProxy, layer: LayerId, style: ButtonStyle): void {
  const pressed = { backgroundColor: style.pressedBackground };
  ui.setLooks(layer, undefined, new Look(pressed, PRESS, RELEASE));
}

/**
 * Shows centered text, and sends a message when tapped.
 *
 * The whole button is one layer, so a screen of buttons stays light. It
 * is a rounded rectangle unless its corner radius is set otherwise. Its pressed
 * background is a look, which the display shows as soon as the button is
 * pressed, without waiting for the app. A glossy button draws its text
 * and background on the face of its gloss instead, five more layers.
 */
export class Button<Msg> implements WidgetView<Msg> {
  readonly text: string;
  readonly font: Font;
  readonly style: ButtonStyle;
  readonly padding: Insets;
  readonly cornerRadius: number;
  /** What the button sends when tapped, if anything: the message, in a
   * list of its own so that none differs from a message of `undefined`. */
  readonly onTap: readonly [] | readonly [message: Msg];
  readonly gloss: boolean;
  readonly shineDelayMs: number;
  private readonly press = new Press();
  /** The glass, once a glossy button is mounted. */
  glass: Gloss | undefined;
  /** The size the button was last placed at. */
  private placed: Size = size(0, 0);
  /** The size of the text, as the display reports it once it does. */
  private readonly measured = new MeasuredText();

  constructor(
    text: string,
    style: ButtonStyle,
    options: ButtonOptions<Msg> = {},
  ) {
    this.text = text;
    this.font = options.font ?? {};
    this.style = style;
    this.padding = options.padding ?? PADDING;
    this.cornerRadius = options.cornerRadius ?? BUTTON_CORNER_RADIUS;
    if (!(this.cornerRadius >= 0 && Number.isFinite(this.cornerRadius))) {
      throw new RangeError(
        "a button's corner radius is finite and not negative",
      );
    }
    this.onTap = "onTap" in options ? [options.onTap as Msg] : [];
    this.gloss = options.gloss ?? false;
    this.shineDelayMs = options.shineDelayMs ?? 0;
  }

  /** The layer that shows the text and the background: the root layer
   * `layer`, or the face of the glass. */
  surface(layer: LayerId): LayerId {
    return this.glass?.face ?? layer;
  }

  get isPressed(): boolean {
    return this.press.isPressed;
  }

  /** The text as the button's layer shows it. */
  get content(): Text {
    const horizontalAlignment = HorizontalAlignment.CENTER;
    const { text: content, font } = this;
    return { content, font, horizontalAlignment, reportSize: true };
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    const { background, text } = this.style;
    const content = { text: this.content, textColor: text };
    const { cornerRadius } = this;
    if (this.gloss) {
      const { shineDelayMs } = this;
      const options = { color: background, cornerRadius, shineDelayMs };
      this.glass = new Gloss(ui, options, [0, 0], layer);
    }
    const surface = this.surface(layer);
    ui.set(surface, { backgroundColor: background, cornerRadius, ...content });
    setLooks(ui, surface, this.style);
  }

  place(cx: LayoutCx, placed: Size): void {
    this.placed = placed;
    this.glass?.setSize(placed.width, placed.height, (layer, frame) =>
      cx.setFrame(layer, frame),
    );
  }

  measure(): Size {
    const text = this.measured.size(this.text, this.font);
    return size(
      text.width + Insets.horizontal(this.padding),
      text.height + Insets.vertical(this.padding),
    );
  }

  textSize(cx: EventCx<Msg>, event: TextSizeEvent): void {
    const surface = this.surface(cx.layer);
    if (event.layer === surface && this.measured.heard(event)) {
      cx.requestLayout();
    }
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    const { glass, placed } = this;
    if (glass && event.phase === "move" && !this.isPressed) {
      // A hovering mouse lights the glass.
      const [u, v] = [event.x / placed.width, event.y / placed.height];
      if (event.inside && u >= 0 && u <= 1 && v >= 0 && v <= 1) {
        glass.lightFrom(cx.ui, u, v);
      } else {
        glass.rest(cx.ui);
      }
      return "handled";
    }
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released" && change.tapped) {
      for (const message of this.onTap) {
        cx.send(message);
      }
    }
    return change || this.isPressed ? "handled" : "ignored";
  }

  hover(cx: EventCx<Msg>, inside: boolean): void {
    if (!inside) {
      this.glass?.rest(cx.ui);
    }
  }

  edit(borrowed: Borrowed<Button<Msg>>): ButtonMut<Msg> {
    return new ButtonMut(borrowed);
  }

  makeWidget(): Button<Msg> {
    const { font, padding, cornerRadius, gloss, shineDelayMs } = this;
    const [onTap] = this.onTap;
    const sends = this.onTap.length > 0 ? { onTap } : {};
    const glass = { gloss, shineDelayMs };
    const options = { font, padding, cornerRadius, ...glass, ...sends };
    return new Button(this.text, this.style, options);
  }

  /** With a transition, the colors change with it, instead of the
   * button's own short one. */
  reconcileWidget(
    _previous: Button<Msg>,
    widget: ButtonMut<Msg>,
    transition: Transition | undefined,
  ): void {
    widget.setText(this.text);
    widget.setFont(this.font);
    widget.setPadding(this.padding);
    widget.setCornerRadius(this.cornerRadius);
    widget.animateStyle(this.style, transition ?? RESTYLE);
    if (this.onTap.length > 0) {
      widget.setOnTap(this.onTap[0] as Msg);
    } else {
      widget.clearOnTap();
    }
  }
}

/** A button borrowed from its tree, to change it. */
export class ButtonMut<Msg> extends WidgetMut<Button<Msg>> {
  /** Changes the colors with a short animation. */
  setStyle(style: ButtonStyle): void {
    this.animateStyle(style, RESTYLE);
  }

  /** Changes the colors with `transition`. */
  animateStyle(style: ButtonStyle, transition: Transition): void {
    checkTransition(transition);
    const old = this.widget.style;
    const keys = ["background", "pressedBackground", "text"] as const;
    if (keys.every((key) => sameColor(old[key], style[key]))) {
      return;
    }
    this.state.style = style;
    const props = { backgroundColor: style.background, textColor: style.text };
    this.ui.animate(this.surface, props, transition);
    setLooks(this.ui, this.surface, style);
    this.widget.glass?.setColor(this.ui, style.background, transition);
  }

  setText(text: string): void {
    if (this.widget.text !== text) {
      this.state.text = text;
      this.showText();
    }
  }

  setFont(font: Font): void {
    if (!sameFont(this.widget.font, font)) {
      this.state.font = font;
      this.showText();
    }
  }

  setPadding(padding: Insets): void {
    if (!Insets.same(this.widget.padding, padding)) {
      this.state.padding = padding;
      this.requestLayout();
    }
  }

  /** Sets the radius of the corners at once. */
  setCornerRadius(cornerRadius: number): void {
    if (this.widget.cornerRadius !== cornerRadius) {
      this.state.cornerRadius = cornerRadius;
      this.ui.set(this.surface, { cornerRadius });
      this.widget.glass?.setCornerRadius(this.ui, cornerRadius);
    }
  }

  /** Sets the message the button sends when tapped. */
  setOnTap(message: Msg): void {
    this.state.onTap = [message];
  }

  /** Makes the button send nothing when tapped. */
  clearOnTap(): void {
    this.state.onTap = [];
  }

  /** Sends the text and lays the button out again, since its size may
   * have changed. */
  private showText(): void {
    this.ui.set(this.surface, { text: this.widget.content });
    this.requestLayout();
  }

  /** The layer that shows the text and the background. */
  private get surface(): LayerId {
    return this.widget.surface(this.layer);
  }
}
