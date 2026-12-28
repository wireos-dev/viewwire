// Runs the example of docs/sdk.md about TSX on the display's real scene.

import { expect, test } from "bun:test";
import { Bench } from "viewwire/testing";
import { Tally } from "./tsx.tsx";

test("the tally in TSX counts and clears", () => {
  const app = new Tally();
  const bench = new Bench(app);
  bench.tapText("Add");
  bench.tapText("Add");
  expect(bench.texts()).toEqual(["Count: 2", "Add", "Clear"]);
  bench.tapText("Clear");
  expect(bench.texts()).toEqual(["Count: 0", "Add"]);
});
