// Draggable views, moved by the display and dropped back into the app's
// state.

import { expect, test } from "bun:test";
import {
  type App,
  Button,
  type ButtonStyle,
  Draggable,
  Keyed,
  Label,
  Sizing,
  Stack,
  type View,
  element,
  hex,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

type Msg = {
  readonly kind: "dropped";
  readonly name: string;
  readonly x: number;
  readonly y: number;
};

const STYLE: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

/** The size of a card: picked, small beside the board. */
const CARD = { width: 100, height: 80 } as const;
/** The bench's viewport, which the board fills. */
const BOARD = { width: 800, height: 600 } as const;

/** Cards on a board, each where it was last dropped. */
class Board implements App<Msg> {
  readonly places = new Map<string, readonly [number, number]>([
    ["A", [0, 0]],
    ["B", [300, 200]],
  ]);
  readonly dropped: Msg[] = [];

  update(message: Msg): void {
    this.dropped.push(message);
    this.places.set(message.name, [message.x, message.y]);
  }

  view(): View<Msg> {
    const cards = [...this.places].map(([name, [x, y]]) => {
      const card = element<Msg>(new Stack(), {
        sizing: Sizing.fixed(CARD.width, CARD.height),
        style: { backgroundColor: hex(0xffd84d) },
        children: new Label(name),
      });
      const onDrop = (x: number, y: number): Msg => {
        return { kind: "dropped", name, x, y };
      };
      const view = element<Msg>(new Draggable({ x, y, onDrop }), {
        sizing: Sizing.FILL,
        children: card,
      });
      return [name, view] as const;
    });
    return element<Msg>(new Stack(), {
      sizing: Sizing.FILL,
      children: new Keyed(cards),
    });
  }
}

/** The middle of the card that shows `name`. */
function middle(bench: Bench, name: string): [number, number] {
  const [x, y, width, height] = bench.rectOf(name);
  return [x + width / 2, y + height / 2];
}

test("a card follows the pointer on the display and is dropped into the state", () => {
  const board = new Board();
  const bench = new Bench(board, BOARD.width, BOARD.height);
  const [x, y] = middle(bench, "A");
  const before = bench.operationCount;
  bench.pointer("down", x, y);
  for (let step = 1; step <= 10; step += 1) {
    bench.now += 16;
    bench.pointer("move", x + 12 * step, y + 5 * step);
    // The display moves the card by itself: the app changes nothing.
    expect(middle(bench, "A")).toEqual([x + 12 * step, y + 5 * step]);
  }
  expect(bench.operationCount).toBe(before);
  expect(board.dropped).toEqual([]);
  bench.pointer("up", x + 120, y + 50);
  expect(board.dropped).toEqual([
    { kind: "dropped", name: "A", x: 120, y: 50 },
  ]);
  // It stays where it was dropped, and the other card did not move.
  expect(middle(bench, "A")).toEqual([x + 120, y + 50]);
  bench.now += 1000;
  expect(middle(bench, "A")).toEqual([x + 120, y + 50]);
  expect(board.places.get("B")).toEqual([300, 200]);
});

test("a card stays within the board", () => {
  const board = new Board();
  const bench = new Bench(board, BOARD.width, BOARD.height);
  bench.drag(middle(bench, "B"), [5000, -5000]);
  expect(board.places.get("B")).toEqual([BOARD.width - CARD.width, 0]);
});

test("a tap on a card drops nothing, and a press beside it moves nothing", () => {
  const board = new Board();
  const bench = new Bench(board, BOARD.width, BOARD.height);
  bench.tap(...middle(bench, "B"));
  // The empty board lets the press through: no card is taken.
  bench.drag([700, 500], [600, 400]);
  expect(board.dropped).toEqual([]);
  expect(board.places.get("A")).toEqual([0, 0]);
});

test("a button on a card still takes a tap", () => {
  let tapped = 0;
  const app: App<"tap"> = {
    update(): void {
      tapped += 1;
    },
    view(): View<"tap"> {
      const button = new Button<"tap">("Delete", STYLE, { onTap: "tap" });
      return element<"tap">(new Stack(), {
        sizing: Sizing.FILL,
        children: element<"tap">(new Draggable({ x: 10, y: 10 }), {
          sizing: Sizing.FILL,
          children: button,
        }),
      });
    },
  };
  const bench = new Bench(app, BOARD.width, BOARD.height);
  bench.tapText("Delete");
  expect(tapped).toBe(1);
});
