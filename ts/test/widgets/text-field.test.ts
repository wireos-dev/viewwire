// A text field is the display's control: the field describes it, and
// keeps the app's text as the display reports edits.

import { expect, test } from "bun:test";
import {
  type App,
  type Commands,
  Column,
  FieldId,
  Insets,
  Sizing,
  TextField,
  type View,
  element,
  hex,
} from "../../src/index.ts";
import { Bench } from "../bench.ts";

type Msg =
  | { readonly kind: "changed"; readonly text: string }
  | { readonly kind: "submitted"; readonly text: string }
  | { readonly kind: "focused"; readonly focused: boolean };

/** A title and a rich note, whose text the app keeps; a submit clears
 * the title. */
class Form implements App<Msg> {
  title = "";
  submitted: string[] = [];
  focused: boolean[] = [];
  readonly note = FieldId.create();
  readonly titleId = FieldId.create();

  update(message: Msg, commands: Commands<Msg>): void {
    switch (message.kind) {
      case "changed":
        // Typed commands, for the tests.
        if (message.text === "!bold") {
          commands.editField(this.note, "bold");
        } else if (message.text === "!focus") {
          commands.focusField(this.titleId);
        } else {
          this.title = message.text;
        }
        break;
      case "submitted":
        this.submitted.push(message.text);
        this.title = "";
        break;
      case "focused":
        this.focused.push(message.focused);
        break;
    }
  }

  view(): View<Msg> {
    return element(new Column({ padding: Insets.all(20), gap: 10 }), {
      sizing: Sizing.FILL,
      children: [
        element(
          new TextField<Msg>(this.title, {
            id: this.titleId,
            placeholder: "Title",
            onChange: (text) => ({ kind: "changed", text }),
            onSubmit: (text) => ({ kind: "submitted", text }),
            onFocus: (focused) => ({ kind: "focused", focused }),
          }),
          { sizing: { width: 300, height: "fit" } },
        ),
        element(
          new TextField<Msg>("# Notes", {
            id: this.note,
            kind: "rich",
            placeholder: "Note",
            accent: hex(0xff9500),
          }),
          { sizing: { width: "fill", height: "fit" } },
        ),
      ],
    });
  }
}

test("a field is a control of the display's, where the field is", () => {
  const bench = new Bench(new Form());
  const [title, note] = bench.fields();
  expect(title).toMatchObject({
    kind: "SingleLine",
    value: "",
    placeholder: "Title",
    rect: [250, 20, 300, 36],
  });
  expect(note).toMatchObject({ kind: "Rich", value: "# Notes" });
  // Four lines of 20, and the padding.
  expect(note?.rect[3]).toBe(96);
});

test("a field's accent is the app's, or the system's", () => {
  const [title, note] = new Bench(new Form()).fields();
  // The display keeps 32-bit floats.
  const near = (got: readonly number[] | undefined, want: number[]) =>
    want.forEach((value, i) => expect(got?.[i]).toBeCloseTo(value, 6));
  // Apple's systemBlue, SYSTEM_ACCENT of the display's text_field.rs.
  near(title?.accent, [0, 122 / 255, 1, 1]);
  near(note?.accent, [1, 149 / 255, 0, 1]);
});

test("the app keeps what is typed, and its own text replaces it", () => {
  const app = new Form();
  const bench = new Bench(app);
  bench.typeInto("Title", "Groceries");
  expect(app.title).toBe("Groceries");
  expect(app.focused).toEqual([true]);
  expect(bench.display.keyboardFocus).toBe(bench.field("Title").layer);
  // The app's text is what it heard: nothing is sent back, and the
  // control keeps what was typed.
  expect(bench.field("Groceries").revision).toBe(1);
  bench.submit();
  expect(app.submitted).toEqual(["Groceries"]);
  // The app cleared it: a new revision, which the display shows.
  const cleared = bench.field("Title");
  expect(cleared).toMatchObject({ value: "", revision: 2 });
  bench.blurField();
  expect(app.focused).toEqual([true, false]);
  expect(bench.display.keyboardFocus).toBe(0);
});

test("typing into text the app has replaced is dropped", () => {
  const app = new Form();
  const bench = new Bench(app);
  bench.typeInto("Title", "a");
  bench.submit();
  // The display had not shown revision 2 yet when the user typed.
  bench.typeInto("Title", "ab", { revision: 1 });
  expect(app.title).toBe("");
});

test("commands focus a field and format rich text", () => {
  const app = new Form();
  const bench = new Bench(app);
  bench.typeInto("Title", "!bold");
  const note = bench.field("# Notes").layer;
  expect(bench.fieldCommands()).toEqual([[note, "Bold"]]);
  bench.blurField();
  bench.typeInto("Title", "!focus");
  expect(bench.display.keyboardFocus).toBe(bench.field("Title").layer);
});

test("a field that becomes another kind is shown as that kind", () => {
  let rich = false;
  const app: App<never> = {
    update() {},
    view: () =>
      element(new Column(), {
        children: [
          element(
            new TextField<never>(rich ? "# Note" : "", {
              kind: rich ? "rich" : "singleLine",
            }),
          ),
        ],
      }),
  };
  const bench = new Bench(app);
  expect(bench.fields().map((field) => field.kind)).toEqual(["SingleLine"]);
  rich = true;
  bench.resize(800, 500);
  expect(bench.fields().map((field) => [field.kind, field.value])).toEqual([
    ["Rich", "# Note"],
  ]);
});
