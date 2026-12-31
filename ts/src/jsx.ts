// The components that TSX writes views with: one for each widget of the
// library, and `Widget` for any other, each taking the options of
// `element` as props too.
//
//   const { Button, Column, Label } = views<Msg>();
//
//   view(): View<Msg> {
//     return (
//       <Column gap={8} sizing={Sizing.FILL}>
//         <Label>{this.title}</Label>
//         <Button style={STYLE} onTap={{ kind: "save" }}>Save</Button>
//       </Column>
//     );
//   }
//
// The components that `views<Msg>()` returns take only `Msg` where a
// message goes, which is how TSX checks the messages: a TSX expression
// is of one type whatever it sends.

import type { Transition } from "./animation.ts";
import type { Font } from "./text.ts";
import { Button as ButtonWidget, type ButtonStyle } from "./widgets/button.ts";
import { type Cell, Grid as GridWidget } from "./widgets/grid.ts";
import { Image as ImageWidget } from "./widgets/image.ts";
import { Keys as KeysWidget } from "./widgets/keys.ts";
import { Label as LabelWidget, type LabelOptions } from "./widgets/label.ts";
import type { Insets, Sizing } from "./widgets/layout.ts";
import {
  Column as ColumnWidget,
  type LinearOptions,
  Row as RowWidget,
} from "./widgets/linear.ts";
import { ScrollView, type ScrollOptions } from "./widgets/scroll.ts";
import { Slider as SliderWidget, type SliderStyle } from "./widgets/slider.ts";
import { Stack as StackWidget, type StackOptions } from "./widgets/stack.ts";
import type { Style } from "./widgets/style.ts";
import {
  TextField as TextFieldWidget,
  type TextFieldOptions,
} from "./widgets/text-field.ts";
import { Toggle as ToggleWidget, type ToggleStyle } from "./widgets/toggle.ts";
import {
  type ElementOptions,
  InCell,
  type View,
  element,
} from "./widgets/view.ts";
import type { WidgetView } from "./widgets/widget.ts";
import type { KeyEvent } from "./app.ts";

/** What every component takes besides its own props: the options of
 * `element` but its children, and the cell of a grid the view goes in.
 * A widget with colors of its own, such as a button, takes them as
 * `colors`, and `style` is its element's. */
export interface Placement {
  readonly sizing?: Sizing;
  readonly style?: Style;
  readonly animate?: Transition;
  readonly enterFrom?: Style;
  readonly itemsEnterFrom?: Style;
  readonly itemsExitTo?: Style;
  /** The cell of a `Grid` the view goes in, as `Cell.with` gives it. */
  readonly cell?: Cell;
}

/** What a component with children takes besides its own props. */
export interface ElementProps<Msg> extends Placement {
  readonly children?: View<Msg> | View<Msg>[];
}

/** The children of a component as one view. */
function childrenOf<Msg>(
  children: View<Msg> | View<Msg>[] | undefined,
): View<Msg> | undefined {
  return children;
}

/** The view of `widget` with the element's props of `props`. */
function viewOf<Msg>(
  widget: WidgetView<Msg>,
  props: Placement & { readonly children?: unknown },
): View<Msg> {
  const { sizing, style, animate, enterFrom, itemsEnterFrom, itemsExitTo } =
    props;
  const options: ElementOptions<Msg> = definedOnly({
    sizing,
    style,
    animate,
    enterFrom,
    itemsEnterFrom,
    itemsExitTo,
    children: childrenOf(props.children as View<Msg> | undefined),
  });
  const view = element<Msg>(widget, options);
  return props.cell === undefined ? view : new InCell(props.cell, view);
}

/** `options` without the fields that are present but undefined. */
function definedOnly<T extends object>(options: T): T {
  return Object.fromEntries(
    Object.entries(options).filter(([, value]) => value !== undefined),
  ) as T;
}

/** The text of a label or a button: its `text`, or else its children,
 * which are strings. */
function textOf(text: string | undefined, children: unknown): string {
  if (text !== undefined) {
    return text;
  }
  const parts = Array.isArray(children) ? children.flat(8) : [children];
  return parts
    .filter((part) => typeof part === "string" || typeof part === "number")
    .join("");
}

export type LinearProps<Msg> = ElementProps<Msg> & LinearOptions;
export type StackProps<Msg> = ElementProps<Msg> & StackOptions;
export interface GridProps<Msg> extends ElementProps<Msg> {
  readonly rows: number;
  readonly columns: number;
  readonly gap?: number;
  readonly padding?: Insets;
}
export interface ScrollProps<Msg>
  extends ElementProps<Msg>, ScrollOptions<Msg> {
  readonly axis?: "vertical" | "horizontal";
}
/** A label's text is its `text`, or else its children. */
export interface LabelProps extends LabelOptions, Placement {
  readonly text?: string;
  readonly children?: string | number | (string | number)[];
}
export interface ButtonProps<Msg> extends Placement {
  readonly colors: ButtonStyle;
  readonly text?: string;
  readonly font?: Font;
  readonly padding?: Insets;
  readonly cornerRadius?: number;
  readonly onTap?: Msg;
  /** Puts the button under glass; at most one button on a screen. */
  readonly gloss?: boolean;
  /** How long after every band of light's moment the glass's band
   * crosses the button. */
  readonly shineDelayMs?: number;
  readonly children?: string | number | (string | number)[];
}
export interface ToggleProps<Msg> extends Placement {
  readonly on: boolean;
  readonly colors: ToggleStyle;
  readonly onChange?: (on: boolean) => Msg;
}
export interface SliderProps<Msg> extends Placement {
  readonly value: number;
  readonly colors: SliderStyle;
  readonly onChange?: (value: number) => Msg;
}
export interface KeysProps<Msg> extends ElementProps<Msg> {
  readonly onKey: (event: KeyEvent) => Msg;
  readonly autofocus?: boolean;
}
export interface TextFieldProps<Msg> extends Placement, TextFieldOptions<Msg> {
  /** The text, which the app keeps. */
  readonly text: string;
}
export interface ImageProps extends Placement {
  readonly path: string;
}
export interface WidgetProps<Msg> extends ElementProps<Msg> {
  /** The widget, for one this file has no component of. */
  readonly widget: WidgetView<Msg>;
}

export function Column<Msg>(props: LinearProps<Msg>): View<Msg> {
  return viewOf(new ColumnWidget(props), props);
}

export function Row<Msg>(props: LinearProps<Msg>): View<Msg> {
  return viewOf(new RowWidget(props), props);
}

export function Stack<Msg>(props: StackProps<Msg>): View<Msg> {
  return viewOf(new StackWidget(props), props);
}

export function Grid<Msg>(props: GridProps<Msg>): View<Msg> {
  const { rows, columns, gap = 0, padding } = props;
  const options = padding === undefined ? {} : { padding };
  return viewOf(new GridWidget(rows, columns, gap, options), props);
}

/** A `ScrollView`, vertical unless `axis` says otherwise. */
export function Scroll<Msg>(props: ScrollProps<Msg>): View<Msg> {
  const { id, held, onScroll } = props;
  const options = {
    ...(id === undefined ? {} : { id }),
    ...(held === undefined ? {} : { held }),
    ...(onScroll === undefined ? {} : { onScroll }),
  };
  return viewOf(new ScrollView(props.axis ?? "vertical", options), props);
}

export function Label(props: LabelProps): View<never> {
  const { font, alignment, color } = props;
  const options = definedOnly({ font, alignment, color });
  const label = new LabelWidget(textOf(props.text, props.children), options);
  return viewOf(label, { ...props, children: undefined });
}

export function Button<Msg>(props: ButtonProps<Msg>): View<Msg> {
  const { font, padding, cornerRadius, gloss, shineDelayMs } = props;
  const options = {
    ...definedOnly({ font, padding, cornerRadius, gloss, shineDelayMs }),
    ...("onTap" in props ? { onTap: props.onTap as Msg } : {}),
  };
  const text = textOf(props.text, props.children);
  const button = new ButtonWidget<Msg>(text, props.colors, options);
  return viewOf<Msg>(button, { ...props, children: undefined });
}

export function Toggle<Msg>(props: ToggleProps<Msg>): View<Msg> {
  const options = definedOnly({ onChange: props.onChange });
  const toggle = new ToggleWidget<Msg>(props.on, props.colors, options);
  return viewOf<Msg>(toggle, props);
}

export function Slider<Msg>(props: SliderProps<Msg>): View<Msg> {
  const options = definedOnly({ onChange: props.onChange });
  const slider = new SliderWidget<Msg>(props.value, props.colors, options);
  return viewOf<Msg>(slider, props);
}

export function Keys<Msg>(props: KeysProps<Msg>): View<Msg> {
  const { onKey, autofocus } = props;
  const keys = new KeysWidget<Msg>(definedOnly({ onKey, autofocus }));
  return viewOf(keys, props);
}

export function TextField<Msg>(props: TextFieldProps<Msg>): View<Msg> {
  const { text, sizing, style, animate, enterFrom, cell, ...rest } = props;
  const { itemsEnterFrom, itemsExitTo, ...options } = rest;
  const field = new TextFieldWidget<Msg>(text, definedOnly(options));
  return viewOf<Msg>(field, props);
}

export function Image(props: ImageProps): View<never> {
  return viewOf(new ImageWidget(props.path), props);
}

/** Any widget, with the props of an element. */
export function Widget<Msg>(props: WidgetProps<Msg>): View<Msg> {
  return viewOf(props.widget, props);
}

/** The components, with `Msg` as the only message their props take. */
export interface Views<Msg> {
  readonly Column: (props: LinearProps<Msg>) => View<Msg>;
  readonly Row: (props: LinearProps<Msg>) => View<Msg>;
  readonly Stack: (props: StackProps<Msg>) => View<Msg>;
  readonly Grid: (props: GridProps<Msg>) => View<Msg>;
  readonly Scroll: (props: ScrollProps<Msg>) => View<Msg>;
  readonly Label: (props: LabelProps) => View<Msg>;
  readonly Button: (props: ButtonProps<Msg>) => View<Msg>;
  readonly Toggle: (props: ToggleProps<Msg>) => View<Msg>;
  readonly Slider: (props: SliderProps<Msg>) => View<Msg>;
  readonly Keys: (props: KeysProps<Msg>) => View<Msg>;
  readonly TextField: (props: TextFieldProps<Msg>) => View<Msg>;
  readonly Image: (props: ImageProps) => View<Msg>;
  readonly Widget: (props: WidgetProps<Msg>) => View<Msg>;
}

const COMPONENTS = {
  Column,
  Row,
  Stack,
  Grid,
  Scroll,
  Label,
  Button,
  Toggle,
  Slider,
  Keys,
  TextField,
  Image,
  Widget,
};

/**
 * The components for an app whose messages are `Msg`: each takes `Msg`
 * and nothing else where its props name a message, so that TSX checks
 * what a view sends. They are the functions above, typed again.
 */
export function views<Msg>(): Views<Msg> {
  return COMPONENTS as Views<Msg>;
}
