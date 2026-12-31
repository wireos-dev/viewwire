// The SDK's copy of the display's input thresholds agrees with the one
// place the display keeps them.

import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { MAX_TAP_SLOP } from "../src/capabilities.ts";
import { TAP_SLOP, TOUCH_TAP_SLOP } from "../src/input-thresholds.ts";
import { DRAG_SLOP } from "../src/widgets/drag.ts";

const THRESHOLDS = new URL(
  "../../crates/viewwire-display/src/input_thresholds.rs",
  import.meta.url,
);
const PROTOCOL = new URL(
  "../../crates/viewwire-protocol/src/capabilities.rs",
  import.meta.url,
);

/** The value of the Rust constant `name` in the file at `url`. */
function rust(name: string, url = THRESHOLDS): number {
  const source = readFileSync(url, "utf8");
  const found = new RegExp(`pub const ${name}: f(?:32|64) = ([0-9.]+);`).exec(
    source,
  );
  if (found === null) {
    throw new Error(`no constant ${name} in ${url.pathname}`);
  }
  return Number(found[1]);
}

test("the thresholds are the display's", () => {
  expect(TAP_SLOP).toBe(rust("TAP_SLOP"));
  expect(TOUCH_TAP_SLOP).toBe(rust("TOUCH_TAP_SLOP"));
  // A widget's drag begins where the display's own does.
  expect(DRAG_SLOP).toBe(TAP_SLOP);
});

test("the limit of a slop is the protocol's", () => {
  expect(MAX_TAP_SLOP).toBe(rust("MAX_TAP_SLOP", PROTOCOL));
});
