// A widget that is a link, which the display opens when it is tapped.

import { expect, test } from "bun:test";
import {
  type App,
  Column,
  Label,
  type View,
  element,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

const GITHUB = "https://github.com/wireos-dev/wireos";

/** A label that links to GitHub, until it hears "unlink", above one
 * that links nowhere. */
class Links implements App<"unlink"> {
  private linked = true;
  send: (message: "unlink") => void = () => {};

  connect(send: (message: "unlink") => void): void {
    this.send = send;
  }

  update(): void {
    this.linked = false;
  }

  view(): View<"unlink"> {
    const label = new Label("GitHub");
    return element(new Column(), {
      children: [
        element(label, { style: { link: this.linked ? GITHUB : "" } }),
        new Label("plain"),
      ],
    });
  }
}

test("a tap on a widget with a link opens it, and the link can be removed", () => {
  const app = new Links();
  const bench = new Bench(app, 200, 200);
  const [x, y, width, height] = bench.rectOf("GitHub");
  expect(bench.linkAt(x + width / 2, y + height / 2)).toBe(GITHUB);
  const [px, py] = bench.rectOf("plain");
  expect(bench.linkAt(px + 1, py + 1)).toBeUndefined();
  app.send("unlink");
  bench.sync();
  expect(bench.linkAt(x + width / 2, y + height / 2)).toBeUndefined();
});
