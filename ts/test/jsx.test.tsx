// Views written in TSX are the views written with `element`.

import { expect, test } from "bun:test";
import {
  type App,
  Button as ButtonWidget,
  Cell,
  Element,
  Keyed,
  Label as LabelWidget,
  ScrollView,
  Sizing,
  type View,
  hex,
} from "../src/index.ts";
import { Column, Label, views } from "../src/jsx.ts";
import { Bench } from "./bench.ts";

type Msg = "add" | "reset";

const { Button, Grid, Row, Scroll } = views<Msg>();

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

class Counter implements App<Msg> {
  count = 0;

  update(message: Msg): void {
    this.count = message === "add" ? this.count + 1 : 0;
  }

  view(): View<Msg> {
    return (
      <Column gap={8} sizing={Sizing.FILL}>
        <Label>Count {this.count}</Label>
        <Row gap={4}>
          <Button colors={STYLE} onTap="add">
            Add
          </Button>
          {this.count > 0 && (
            <Button colors={STYLE} onTap="reset" text="Reset" />
          )}
        </Row>
        <Grid rows={1} columns={2}>
          <Label cell={Cell.at(0, 1)} text="right" />
          <Label cell={Cell.at(0, 0)} text="left" />
        </Grid>
        <>
          {new Keyed([[1, new LabelWidget("keyed")]])}
          <Label text="last" />
        </>
      </Column>
    );
  }
}

test("a view in TSX draws and sends its messages", () => {
  const app = new Counter();
  const bench = new Bench(app);
  expect(bench.texts()).toEqual([
    "Count 0",
    "Add",
    // In drawing order: the grid places them by their cells.
    "right",
    "left",
    "keyed",
    "last",
  ]);
  bench.tapText("Add");
  bench.tapText("Add");
  expect(app.count).toBe(2);
  expect(bench.texts()).toContain("Reset");
  bench.tapText("Reset");
  expect(app.count).toBe(0);
  expect(bench.rectOf("right")[0]).toBeGreaterThan(bench.rectOf("left")[0]);
});

test("the components of views<Msg>() take only Msg", () => {
  const wrong = () => (
    // @ts-expect-error: "save" is not a message of this app.
    <Button colors={STYLE} onTap="save">
      Save
    </Button>
  );
  expect(wrong).toBeDefined();
});

test("a button in TSX can be glossy", () => {
  const buttonOf = (view: View<Msg>) =>
    (view as Element<Msg>).widget as ButtonWidget<Msg>;
  const glossy = <Button colors={STYLE} onTap="add" gloss text="+" />;
  expect(buttonOf(glossy).gloss).toBe(true);
  expect(buttonOf(<Button colors={STYLE} text="-" />).gloss).toBe(false);
});

test("a key on a tag is refused", () => {
  expect(() => <Label key="a" text="x" />).toThrow("Keyed");
});

test("a scroll view in TSX takes its options", () => {
  const scrollOf = (view: View<Msg>) =>
    (view as Element<Msg>).widget as ScrollView;
  expect(scrollOf(<Scroll held />).held).toBe(true);
  expect(scrollOf(<Scroll />).held).toBe(false);
  expect(scrollOf(<Scroll axis="horizontal" />).axis).toBe("horizontal");
});
