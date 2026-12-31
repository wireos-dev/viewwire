// Text fields: text that the user edits, in the display's own control.

import type { Transition } from "../animation.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { DEFAULT_FONT, type Font, HorizontalAlignment } from "../text.ts";
import type {
  EditCommand,
  TextFieldEvent,
  TextFieldKind,
  TextFieldPurpose,
} from "../text-field.ts";
import { type Color, hex } from "../values.ts";
import { Constraints, type Size, size } from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  type Response,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

declare const brand: unique symbol;

/** Names a text field, so that an app made of views can focus it or
 * send it a command: the app makes one, keeps it in its state, and
 * gives it to the view as its `id` and to `Commands.focusField` or
 * `Commands.editField`. No two are equal. */
export type FieldId = number & { readonly [brand]: "FieldId" };

let nextFieldId = 1;

export const FieldId = {
  /** Makes an ID that no other text field has. */
  create(): FieldId {
    const id = nextFieldId as FieldId;
    nextFieldId += 1;
    return id;
  },
};

/** What a text field is made with, besides its text. */
export interface TextFieldOptions<Msg> {
  /** One line, the default; lines that wrap; or rich text, whose text is
   * Markdown. */
  readonly kind?: TextFieldKind;
  /** Makes the message to send with the text after each edit, and the
   * selection, in Unicode scalar values. */
  readonly onChange?: (
    text: string,
    selection: readonly [number, number],
  ) => Msg;
  /** Makes the message to send when Enter is pressed in one line. */
  readonly onSubmit?: (text: string) => Msg;
  /** Makes the message to send when the field takes the keyboard focus,
   * with true, or loses it. */
  readonly onFocus?: (focused: boolean) => Msg;
  readonly placeholder?: string;
  readonly purpose?: TextFieldPurpose;
  readonly font?: Font;
  /** The text's color; black if left out. */
  readonly color?: Color;
  /** The color of what the field draws to show a state, such as a
   * checked checklist item's box; the system's accent if left out. */
  readonly accent?: Color;
  readonly alignment?: HorizontalAlignment;
  /** The space between the edges and the text: 10 at the sides and 8
   * above and below if left out. */
  readonly padding?: { readonly x: number; readonly y: number };
  /** How many lines high a field of more than one line is, when its
   * sizing lets it choose; 4 if left out. */
  readonly lines?: number;
  /** Names the field, for `Commands.focusField` and
   * `Commands.editField`. */
  readonly id?: FieldId;
}

/** The width of a field whose sizing lets it choose, in logical pixels:
 * picked, room for a name or a short phrase. */
const FIT_WIDTH = 220;
/** A line's height, in ems: as `LINE_HEIGHT` of `label.ts`, near what
 * browsers draw for a sans-serif font's `normal`. */
const LINE = 1.25;
/** The space between the edges and the text, unless set otherwise:
 * picked near iOS's text fields. */
const PADDING = { x: 10, y: 8 } as const;
/** How many lines high a field of more than one line is, unless set
 * otherwise: picked, a short paragraph. */
const FIT_LINES = 4;

/**
 * Text that the user edits. The display edits it with its platform's own
 * control, placed over the field: the browser's input or textarea, with
 * its caret, selection, input methods, clipboard, spell checking, and
 * soft keyboard. The field draws nothing of its own; give it a
 * background and a border with the element's style.
 *
 * The text is the app's state: the field sends it after each edit with
 * `onChange`, and the app gives it back in its next view. Text that the
 * app gives other than what the field last sent replaces what the user
 * typed, as when the app clears a field after a submit.
 */
export class TextField<Msg> implements WidgetView<Msg> {
  readonly options: TextFieldOptions<Msg>;
  /** The text, as the app last gave it or the display last sent it. */
  private value: string;
  /** The revision the field last gave the display. */
  private revision = 1;
  private layer: LayerId | undefined;

  constructor(text: string, options: TextFieldOptions<Msg> = {}) {
    this.value = text;
    this.options = options;
  }

  /** What the field is; a field that becomes another kind as the app's
   * view changes is shown as that kind. */
  get kind(): TextFieldKind {
    return this.options.kind ?? "singleLine";
  }

  /** The text, as the app last gave it or the user last typed it. */
  get text(): string {
    return this.value;
  }

  get fieldId(): FieldId | undefined {
    return this.options.id;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    this.layer = layer;
    this.show(ui);
  }

  measure(_cx: unknown, constraints: Constraints): Size {
    const font = { ...DEFAULT_FONT, ...this.options.font };
    const padding = this.options.padding ?? PADDING;
    const lines =
      this.kind === "singleLine" ? 1 : (this.options.lines ?? FIT_LINES);
    const height = lines * font.size * LINE + 2 * padding.y;
    const width = Number.isFinite(constraints.max.width)
      ? constraints.max.width
      : FIT_WIDTH;
    return Constraints.constrain(constraints, size(width, height));
  }

  pointer(): Response {
    // The control over the field takes the presses; the canvas under it
    // sees none but where the control does not reach.
    return "handled";
  }

  textField(cx: EventCx<Msg>, event: TextFieldEvent): void {
    const { onChange, onSubmit, onFocus } = this.options;
    switch (event.kind) {
      case "change":
        // Typing into text the app has replaced since is lost with it.
        if (event.revision < this.revision) {
          return;
        }
        this.value = event.value;
        if (onChange) {
          cx.send(onChange(event.value, event.selection));
        }
        break;
      case "submit":
        if (onSubmit) {
          cx.send(onSubmit(event.value));
        }
        break;
      case "focus":
      case "blur":
        if (onFocus) {
          cx.send(onFocus(event.kind === "focus"));
        }
        break;
    }
  }

  /** Describes the field to the display. */
  private show(ui: SceneProxy): void {
    if (this.layer === undefined) {
      return;
    }
    const { options } = this;
    const padding = options.padding ?? PADDING;
    ui.set(this.layer, {
      textField: {
        kind: this.kind,
        purpose: options.purpose ?? "text",
        value: this.value,
        revision: this.revision,
        placeholder: options.placeholder ?? "",
        font: { ...DEFAULT_FONT, ...options.font },
        color: options.color ?? hex(0x000000),
        alignment: options.alignment ?? HorizontalAlignment.LEFT,
        paddingX: padding.x,
        paddingY: padding.y,
        ...(options.accent === undefined ? {} : { accent: options.accent }),
      },
    });
  }

  /** Takes another description's text and options: other text than the
   * field's raises the revision, so that the display shows it. Only for
   * the library's own use: see `TextFieldMut`. */
  follow(ui: SceneProxy, description: TextField<Msg>): void {
    const changed = description.value !== this.value;
    if (changed) {
      this.value = description.value;
      this.revision += 1;
    }
    const same =
      JSON.stringify(sameShape(description)) ===
      JSON.stringify(sameShape(this));
    (this as { options: TextFieldOptions<Msg> }).options = description.options;
    if (changed || !same) {
      this.show(ui);
    }
  }

  /** Gives the field the keyboard focus, telling the display even if it
   * was told already, since it may have taken the focus away since.
   * Only for the library's own use: see `TextFieldMut`. */
  focus(ui: SceneProxy): void {
    if (this.layer !== undefined) {
      ui.setKeyboardFocus(this.layer, true);
    }
  }

  /** Sends a rich text field a command. Only for the library's own use:
   * see `TextFieldMut`. */
  command(ui: SceneProxy, command: EditCommand): void {
    if (this.layer !== undefined && this.kind === "rich") {
      ui.editTextField(this.layer, command);
    }
  }

  edit(borrowed: Borrowed<TextField<Msg>>): TextFieldMut<Msg> {
    return new TextFieldMut(borrowed);
  }

  makeWidget(): TextField<Msg> {
    return new TextField(this.value, this.options);
  }

  reconcileWidget(
    _previous: TextField<Msg>,
    widget: TextFieldMut<Msg>,
    _transition: Transition | undefined,
  ): void {
    widget.follow(this);
  }
}

/** What of a field's options the display is told, to tell whether
 * they changed. */
function sameShape<Msg>(field: TextField<Msg>): unknown {
  const {
    kind,
    placeholder,
    purpose,
    font,
    color,
    accent,
    alignment,
    padding,
  } = field.options;
  return [kind, placeholder, purpose, font, color, accent, alignment, padding];
}

/** A text field borrowed from its tree, to change it. */
export class TextFieldMut<Msg> extends WidgetMut<TextField<Msg>> {
  /** Takes the text and options of `description`. */
  follow(description: TextField<Msg>): void {
    this.widget.follow(this.ui, description);
    this.requestLayout();
  }

  /** Gives the field the keyboard focus, and the display's control the
   * platform's. */
  focus(): void {
    this.widget.focus(this.ui);
  }

  /** Changes a rich text field at its selection, as the platform's own
   * command would; nothing for another kind. */
  command(command: EditCommand): void {
    this.widget.command(this.ui, command);
  }
}
