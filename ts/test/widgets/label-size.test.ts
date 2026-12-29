// A label and a button take the width of their text from the size the
// display reports, and keep the estimate until it does.

import { expect, test } from "bun:test";
import { type App, Button, Label, Row, element, hex } from "../../src/index.ts";
import { Bench } from "../bench.ts";

const font = { family: "sans-serif", size: 20 };
const style = {
  background: hex(0xdddddd),
  pressedBackground: hex(0xbbbbbb),
  text: hex(0x000000),
};

/** A row of a label with `text`, which a button changes to the next of
 * `texts`, and a label after it. */
function labels(texts: string[]): App<"next"> {
  let shown = 0;
  return {
    update() {
      shown = (shown + 1) % texts.length;
    },
    view: () =>
      element(new Row(), {
        children: [
          new Label(texts[shown] ?? "", { font }),
          new Label("after", { font }),
          new Button("next", style, { font, onTap: "next" }),
        ],
      }),
  };
}

test("a label is as wide as the display measures its text", () => {
  const bench = new Bench(labels(["⌘0"]));
  // The bench's fonts advance half an em for each cluster: 20 pixels,
  // where the estimate was 22.
  expect(bench.rectOf("⌘0")[2]).toBe(20);
  expect(bench.rectOf("after")[0]).toBe(20);
  // On a display whose ⌘ is nearly an em wide, as a Mac's is, the label
  // widens and what follows it moves.
  bench.advance("⌘", 0.95);
  expect(bench.rectOf("⌘0")[2]).toBe(29);
  expect(bench.rectOf("after")[0]).toBe(29);
});

test("wide characters are measured, not estimated", () => {
  const bench = new Bench(labels(["世界"]));
  // Estimated 22 pixels; two ideographs of an em each.
  expect(bench.rectOf("世界")[2]).toBe(40);
});

test("a label keeps the estimate on a display that does not report", () => {
  let more = false;
  const app: App<"more"> = {
    update() {
      more = true;
    },
    view: () =>
      element(new Row(), {
        children: [
          new Button("more", style, { font, onTap: "more" }),
          ...(more ? [new Label("⌘10", { font })] : []),
        ],
      }),
  };
  const bench = new Bench(app);
  bench.reportsTextSizes = false;
  bench.tapText("more");
  // Three clusters at an estimated 0.55 em.
  expect(bench.rectOf("⌘10")[2]).toBe(33);
  // The report comes late, and the label takes it.
  bench.reportsTextSizes = true;
  bench.sync();
  expect(bench.rectOf("⌘10")[2]).toBe(30);
});

test("new text keeps the size reported until its own report", () => {
  const bench = new Bench(labels(["ab", "cd", "abc"]));
  bench.advance("a", 1);
  bench.advance("c", 1);
  expect(bench.rectOf("ab")[2]).toBe(30);
  // "cd" measures 30 as well, so the display reports nothing, and the
  // label keeps the size it was told.
  bench.tapText("next");
  expect(bench.rectOf("cd")[2]).toBe(30);
  // "abc" measures 50, which differs, and is reported.
  bench.tapText("next");
  expect(bench.rectOf("abc")[2]).toBe(50);
});

test("a button is as wide as its measured text and its padding", () => {
  const bench = new Bench(labels(["x"]));
  const before = bench.rectOf("next")[2];
  bench.advance("n", 2);
  // Its text is drawn in the whole button, so the button widens by
  // what the text does: two ems for "n" instead of half of one.
  expect(bench.rectOf("next")[2]).toBe(before + 30);
});

test("reports settle: laying out again reports nothing new", () => {
  const bench = new Bench(labels(["⌘0"]));
  const operations = bench.operationCount;
  bench.resize(800, 600);
  bench.resize(640, 480);
  expect(bench.rectOf("⌘0")[2]).toBe(20);
  // Only the layout of the new viewport was sent, no text.
  expect(bench.operationCount - operations).toBeLessThan(20);
});
