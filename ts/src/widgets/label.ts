// Labels: one line of text.

import { type Transition, checkTransition } from "../animation.ts";
import type { TextSizeEvent } from "../app.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import {
  DEFAULT_FONT,
  type Font,
  HorizontalAlignment,
  type Text,
} from "../text.ts";
import { type Color, hex, sameColor } from "../values.ts";
import { type Size, size } from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** The width of an average character, as a share of the font size. The
 * app cannot measure text, since only the display has the fonts, so a
 * label's width is estimated with it (see `docs/widgets.md`). */
const AVERAGE_ADVANCE = 0.55;
/** The height of a line, as a share of the font size: near what browsers
 * draw for a sans-serif font's `normal`, about 1.15 to 1.3. */
const LINE_HEIGHT = 1.25;

/** The estimated size of one line of `text` in `font`. */
export function estimate(text: string, font: Font): Size {
  // In single precision, as the widgets computed when they were
  // written in Rust, so that an estimate is the same whole number of
  // pixels as it was then, and the layouts made with it stay.
  const scaled = (share: number, by: number) =>
    Math.ceil(Math.fround(Math.fround(by) * Math.fround(share)));
  const fontSize = Math.fround(font.size ?? DEFAULT_FONT.size);
  const characters = [...text].length;
  return size(
    scaled(AVERAGE_ADVANCE, characters * fontSize),
    scaled(LINE_HEIGHT, fontSize),
  );
}

/**
 * The size of a widget's line of text: the estimate until the display
 * reports the size it laid the text out at, and the last report after
 * that.
 *
 * The last report is right once the display has applied what the app
 * sent, since the display reports again whenever the size differs from
 * the last report (see `TextSizeEvent`). So it is kept when the text
 * changes, and a report that describes text replaced since is followed
 * by one for the new text, if its size differs. Between a change and
 * its report, the size is that of the text before. Only the width is
 * taken whole, rounded up to a whole pixel as an estimate is; the
 * height stays the estimated line, unless the display's is taller, so
 * that rows do not move by a fraction of a pixel when reports come.
 */
export class MeasuredText {
  private reported: Size | undefined;

  /** The size of `text` in `font`. */
  size(text: string, font: Font): Size {
    const estimated = estimate(text, font);
    const { reported } = this;
    if (!reported) {
      return estimated;
    }
    return size(reported.width, Math.max(estimated.height, reported.height));
  }

  /** Takes a report of the text's size, and returns whether the size
   * changed, so that the widget is laid out again. */
  heard(event: TextSizeEvent): boolean {
    const width = Math.ceil(event.width);
    const height = Math.ceil(event.height);
    const { reported } = this;
    if (reported?.width === width && reported.height === height) {
      return false;
    }
    this.reported = size(width, height);
    return true;
  }
}

/** Whether two fonts ask for the same font, with what they leave out
 * filled in. */
export function sameFont(a: Font, b: Font): boolean {
  const keys = ["family", "size", "weight", "italic"] as const;
  return keys.every(
    (key) => (a[key] ?? DEFAULT_FONT[key]) === (b[key] ?? DEFAULT_FONT[key]),
  );
}

/** What a label is made with; what is left out gives black text in the
 * default font, aligned to the left. */
export interface LabelOptions {
  readonly font?: Font;
  readonly alignment?: HorizontalAlignment;
  readonly color?: Color;
}

/**
 * One line of text.
 *
 * The display lays the text out in the label's frame with its own fonts.
 * Its height fits one line. Its width, when it fits its content, is an
 * estimate at first; the label asks the display for the size of its
 * text, and once the display reports it the label is as wide as the
 * text is, and laid out again. A display that does not report leaves
 * the estimate.
 */
export class Label implements WidgetView<never> {
  readonly text: string;
  readonly font: Font;
  readonly alignment: HorizontalAlignment;
  readonly color: Color;
  /** The size of the text, once the label is in a tree. */
  private readonly measured = new MeasuredText();

  /** Black text in the default font, aligned to the left, unless
   * `options` say otherwise. */
  constructor(text: string, options: LabelOptions = {}) {
    this.text = text;
    this.font = options.font ?? DEFAULT_FONT;
    this.alignment = options.alignment ?? HorizontalAlignment.LEFT;
    this.color = options.color ?? hex(0x000000);
  }

  /** The text as the label's layer shows it. */
  get content(): Text {
    const { text, font, alignment } = this;
    const horizontalAlignment = alignment;
    return { content: text, font, horizontalAlignment, reportSize: true };
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { text: this.content, textColor: this.color });
  }

  measure(): Size {
    return this.measured.size(this.text, this.font);
  }

  textSize(cx: EventCx<never>, event: TextSizeEvent): void {
    if (event.layer === cx.layer && this.measured.heard(event)) {
      cx.requestLayout();
    }
  }

  edit(borrowed: Borrowed<Label>): LabelMut {
    return new LabelMut(borrowed);
  }

  makeWidget(): Label {
    const { font, alignment, color } = this;
    return new Label(this.text, { font, alignment, color });
  }

  /** The text's color changes with the transition, if there is one. */
  reconcileWidget(
    previous: Label,
    widget: LabelMut,
    transition: Transition | undefined,
  ): void {
    widget.setText(this.text);
    widget.setFont(this.font);
    widget.setAlignment(this.alignment);
    if (sameColor(this.color, previous.color)) {
      return;
    }
    if (transition) {
      widget.animateColor(this.color, transition);
    } else {
      widget.setColor(this.color);
    }
  }
}

/** A label borrowed from its tree, to change it. */
export class LabelMut extends WidgetMut<Label> {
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

  setAlignment(alignment: HorizontalAlignment): void {
    if (this.widget.alignment !== alignment) {
      this.state.alignment = alignment;
      this.ui.set(this.layer, { text: this.widget.content });
    }
  }

  setColor(color: Color): void {
    this.state.color = color;
    this.ui.set(this.layer, { textColor: color });
  }

  animateColor(color: Color, transition: Transition): void {
    checkTransition(transition);
    this.state.color = color;
    this.ui.animate(this.layer, { textColor: color }, transition);
  }

  /** Sends the text and lays the label out again, since its size may
   * have changed. */
  private showText(): void {
    this.ui.set(this.layer, { text: this.widget.content });
    this.requestLayout();
  }
}
