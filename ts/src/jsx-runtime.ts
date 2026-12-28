// The runtime of TSX, which writes views as markup: what the compiler
// turns `<Column gap={8}>...</Column>` into, with `jsxImportSource` set to
// "viewwire". See ./jsx.ts for the components.
//
// A tag names a component, a function from its props to a view; there
// are no tags in lower case, and no React. The type of every TSX
// expression is `JSX.Element`, a view of any message, so TSX alone does
// not check that a view sends the app's messages: the components that
// `views<Msg>()` gives are the type-checked way.

import type { View } from "./widgets/view.ts";

/** A view of any message: what a TSX expression is. */
// One type for every message, which a view of `Msg` is assignable both
// to and from: only `any` is.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type AnyView = View<any>;

/** A component: what a tag names. */
export type Component<P> = (props: P) => AnyView;

/** The children of a fragment, `<>...</>`, as an array of views. */
export function Fragment(props: { readonly children?: unknown }): AnyView {
  const { children } = props;
  return (Array.isArray(children) ? children : [children]) as AnyView;
}

/** Makes the view of one tag. A `key` is refused: a list whose items
 * move is a `Keyed`, which says what tells them apart. */
export function jsx<P>(type: Component<P>, props: P, key?: unknown): AnyView {
  if (key !== undefined) {
    throw new Error("a key is given to a Keyed, not to a tag");
  }
  if (typeof type !== "function") {
    throw new Error("a tag names a component of viewwire/jsx or a function");
  }
  return type(props);
}

/** The same as `jsx`, for a tag with several children. */
export const jsxs = jsx;

export declare namespace JSX {
  /** What a TSX expression is: a view, whose messages are unchecked. */
  type Element = AnyView;
  /** No tag in lower case. */
  type IntrinsicElements = Record<never, never>;
  /** What every tag may have besides its props: a key, which `jsx`
   * refuses. */
  interface IntrinsicAttributes {
    key?: unknown;
  }
  /** The props of a component are those of its function. */
  interface ElementChildrenAttribute {
    children: unknown;
  }
}
