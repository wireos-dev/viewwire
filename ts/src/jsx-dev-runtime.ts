// The runtime of TSX in development builds, which the compiler calls
// `jsxDEV`; it is the same as the one of ./jsx-runtime.ts.

import { type Component, jsx } from "./jsx-runtime.ts";

export { Fragment, type JSX } from "./jsx-runtime.ts";

/** Makes the view of one tag, as `jsx` does. */
export function jsxDEV<P>(
  type: Component<P>,
  props: P,
  key?: unknown,
): ReturnType<typeof jsx> {
  return jsx(type, props, key);
}
