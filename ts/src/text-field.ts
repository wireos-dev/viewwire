// Text fields: layers that the display edits with its platform's own
// controls, the events it sends of them, and the commands that change
// rich text.

import type { MessageInitShape } from "@bufbuild/protobuf";
import {
  EditTextField_Command,
  type TextFieldEvent as TextFieldEventMessage,
  TextField_Kind,
  TextField_Purpose,
  type TextFieldSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { LayerId } from "./layer-id.ts";
import { DEFAULT_FONT, type Font, HorizontalAlignment } from "./text.ts";
import type { Color } from "./values.ts";

/** The most bytes of a field's value, as the app sets it and as the
 * display reports it. */
export const MAX_FIELD_VALUE_BYTES = 1 << 20;
/** The most bytes of a field's placeholder. */
export const MAX_PLACEHOLDER_BYTES = 1024;
/** The largest padding of a field, in logical pixels. */
export const MAX_FIELD_PADDING = 10_000;

/** What a field holds: one line, where Enter submits; lines that wrap;
 * or rich text, whose value is Markdown. */
export type TextFieldKind = "singleLine" | "multiLine" | "rich";

/** What the text is, which chooses a soft keyboard. */
export type TextFieldPurpose = "text" | "number" | "search" | "email" | "url";

/** A layer's text field: see `Props.textField`. */
export interface TextField {
  readonly kind: TextFieldKind;
  readonly purpose?: TextFieldPurpose;
  /** The text the app sets, and the revision it sets it in. The display
   * shows it only when the revision is greater than any it has shown, so
   * that an app sending back what it heard never takes back what the
   * user typed since. Raise it to change the text. */
  readonly value: string;
  readonly revision: number;
  readonly placeholder?: string;
  readonly font?: Font;
  /** Black if left out. */
  readonly color?: Color;
  readonly alignment?: HorizontalAlignment;
  /** The space between the layer's edges and the text. */
  readonly paddingX?: number;
  readonly paddingY?: number;
  /** The color of what the field draws to show a state, such as a
   * checked checklist item's box; the system's accent if left out. */
  readonly accent?: Color;
}

const KINDS = {
  singleLine: TextField_Kind.SINGLE_LINE,
  multiLine: TextField_Kind.MULTI_LINE,
  rich: TextField_Kind.RICH,
} as const;

const PURPOSES = {
  text: TextField_Purpose.TEXT,
  number: TextField_Purpose.NUMBER,
  search: TextField_Purpose.SEARCH,
  email: TextField_Purpose.EMAIL,
  url: TextField_Purpose.URL,
} as const;

/** The field as the protocol carries it. */
export function textFieldMessage(
  field: TextField,
): MessageInitShape<typeof TextFieldSchema> {
  return {
    kind: KINDS[field.kind],
    purpose: PURPOSES[field.purpose ?? "text"],
    value: field.value,
    revision: BigInt(field.revision),
    placeholder: field.placeholder ?? "",
    font: { ...DEFAULT_FONT, ...field.font },
    color: field.color ?? { red: 0, green: 0, blue: 0, alpha: 1 },
    alignment: field.alignment ?? HorizontalAlignment.LEFT,
    paddingX: field.paddingX ?? 0,
    paddingY: field.paddingY ?? 0,
    ...(field.accent === undefined ? {} : { accent: field.accent }),
  };
}

/** What happened in a text field: the user changed its text or
 * selection, it took or lost the keyboard focus, or Enter was pressed in
 * a single line. */
export type TextFieldEventKind = "change" | "focus" | "blur" | "submit";

/** A validated event of a text field. */
export interface TextFieldEvent {
  /** The field. It may name a layer that no longer exists. */
  readonly layer: LayerId;
  readonly kind: TextFieldEventKind;
  /** The text now: Markdown in a rich text field. */
  readonly value: string;
  /** The last revision of the app's that the display had shown. */
  readonly revision: number;
  /** The selection, in Unicode scalar values of `value`; 0 and 0 in a
   * rich text field. */
  readonly selection: readonly [number, number];
}

export const TEXT_FIELD_EVENT_KINDS: Partial<
  Record<number, TextFieldEventKind>
> = { 1: "change", 2: "focus", 3: "blur", 4: "submit" };

/** A command that changes a rich text field at its selection, as the
 * platform's own would, in its undo history. */
export type EditCommand =
  | "undo"
  | "redo"
  | "bold"
  | "italic"
  | "underline"
  | "strikethrough"
  | "title"
  | "heading"
  | "subheading"
  | "body"
  | "monospaced"
  | "bulletedList"
  | "dashedList"
  | "numberedList"
  | "checklist"
  | "indent"
  | "outdent";

export const EDIT_COMMANDS: Record<EditCommand, EditTextField_Command> = {
  undo: EditTextField_Command.UNDO,
  redo: EditTextField_Command.REDO,
  bold: EditTextField_Command.BOLD,
  italic: EditTextField_Command.ITALIC,
  underline: EditTextField_Command.UNDERLINE,
  strikethrough: EditTextField_Command.STRIKETHROUGH,
  title: EditTextField_Command.TITLE,
  heading: EditTextField_Command.HEADING,
  subheading: EditTextField_Command.SUBHEADING,
  body: EditTextField_Command.BODY,
  monospaced: EditTextField_Command.MONOSPACED,
  bulletedList: EditTextField_Command.BULLETED_LIST,
  dashedList: EditTextField_Command.DASHED_LIST,
  numberedList: EditTextField_Command.NUMBERED_LIST,
  checklist: EditTextField_Command.CHECKLIST,
  indent: EditTextField_Command.INDENT,
  outdent: EditTextField_Command.OUTDENT,
};

const encoder = new TextEncoder();

/** The number of Unicode scalar values in `text`. */
function scalars(text: string): number {
  let count = 0;
  for (const _ of text) {
    count += 1;
  }
  return count;
}

/** What is wrong with `event`, if it breaks a limit of the protocol, or
 * `undefined`. The answer names the field and never quotes it. */
export function textFieldError(
  event: TextFieldEventMessage,
): string | undefined {
  if (event.layerId === 0) {
    return "text field layer";
  }
  if (
    event.value.length > MAX_FIELD_VALUE_BYTES ||
    encoder.encode(event.value).length > MAX_FIELD_VALUE_BYTES
  ) {
    return "text field value";
  }
  const { selectionStart, selectionEnd } = event;
  if (selectionStart > selectionEnd || selectionEnd > scalars(event.value)) {
    return "text field selection";
  }
  return undefined;
}

/** What is wrong with a field the app sets, if it breaks a limit the
 * display keeps, or `undefined`. */
export function fieldPropsError(field: TextField): string | undefined {
  if (encoder.encode(field.value).length > MAX_FIELD_VALUE_BYTES) {
    return "text field value";
  }
  if (encoder.encode(field.placeholder ?? "").length > MAX_PLACEHOLDER_BYTES) {
    return "text field placeholder";
  }
  const padding = [field.paddingX ?? 0, field.paddingY ?? 0];
  if (!padding.every((value) => value >= 0 && value <= MAX_FIELD_PADDING)) {
    return "text field padding";
  }
  if (!Number.isSafeInteger(field.revision) || field.revision < 0) {
    return "text field revision";
  }
  return undefined;
}
