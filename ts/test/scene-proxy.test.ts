import { expect, test } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { LayerPropertiesSchema } from "../gen/viewwire/v1/viewwire_pb.js";
import { LayerId } from "../src/layer-id.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { brighter, hex, rect } from "../src/values.ts";
import { Display } from "./display.ts";
import { apply, encode, taken } from "./helpers.ts";

test("assigns distinct nonzero IDs", () => {
  const ui = new SceneProxy();
  const a = ui.createLayer();
  const b = ui.createLayer({});
  expect(a).not.toBe(b);
  expect(a).not.toBe(0 as LayerId);
});

test("take transaction drains", () => {
  const ui = new SceneProxy();
  expect(ui.takeTransaction()).toBeUndefined();
  ui.createLayer();
  expect(ui.takeTransaction()?.operations.length).toBe(1);
  expect(ui.takeTransaction()).toBeUndefined();
});

test("setting properties is one operation, in the order of the calls", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const layer = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.set(layer, { opacity: 0.5 });
  ui.setFrom(layer, create(LayerPropertiesSchema, { cornerRadius: 2 }));
  ui.pushOperation({ case: "setRoot", value: { id: layer } });
  const transaction = taken(ui);
  expect(transaction.operations.map((op) => op.kind.case)).toEqual([
    "setLayer",
    "setLayer",
    "setLayer",
    "setRoot",
  ]);
  const second = transaction.operations[1]?.kind;
  expect(second?.case === "setLayer" && second.value).toMatchObject({
    id: layer,
    properties: { opacity: 0.5 },
  });
  expect(second?.case === "setLayer" && second.value.children).toBeUndefined();
  display.apply(encode(transaction), 0);
  expect(display.layerCount).toBe(1);
  expect(ui.layerCount).toBe(1);
  expect(ui.exists(layer)).toBe(true);
});

test("a layer that does not exist is a bug in the app", () => {
  const ui = new SceneProxy();
  const missing = LayerId.fromWire(999) as LayerId;
  expect(ui.exists(missing)).toBe(false);
  expect(() => ui.set(missing, { opacity: 1 })).toThrow(
    "layer 999 does not exist",
  );
  expect(ui.takeTransaction()).toBeUndefined();
});

test("the viewport is 800 by 600 until it is set", () => {
  const ui = new SceneProxy();
  expect(ui.viewport).toEqual([800, 600]);
  ui.setViewport(320, 480);
  expect(ui.viewport).toEqual([320, 480]);
});

test("the display accepts colors brighter than SDR white", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer({
    frame: rect(0, 0, 10, 10),
    backgroundColor: brighter(hex(0xffffff), 4),
  });
  ui.setRoot(layer);
  apply(ui, new Display());
});

test("mirrors tree and display accepts it", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 100, 100) });
  const a = ui.createLayer({ backgroundColor: hex(0xff0000) });
  const b = ui.createLayer();
  ui.setChildren(root, [a, b]);
  ui.setChildren(a, [b]);
  ui.setRoot(root);
  apply(ui, display);

  expect(ui.isWithin(b, a)).toBe(true);
  expect(ui.isWithin(b, root)).toBe(true);
  expect(ui.isWithin(a, b)).toBe(false);
  expect(ui.parent(b)).toBe(a);
  expect(ui.parent(root)).toBeUndefined();
  expect(display.layerCount).toBe(3);

  ui.remove(a);
  apply(ui, display);
  expect(ui.exists(b)).toBe(false);
  expect(ui.layerCount).toBe(1);
  expect(display.layerCount).toBe(1);
});

test("is within tolerates unknown layers", () => {
  const ui = new SceneProxy();
  const root = ui.createLayer();
  expect(ui.isWithin(LayerId.fromWire(999) as LayerId, root)).toBe(false);
});

test("rejects a child listed twice", () => {
  const ui = new SceneProxy();
  const parent = ui.createLayer();
  const child = ui.createLayer();
  expect(ui.childrenError(parent, [child, child])).toContain("twice");
  expect(() => ui.setChildren(parent, [child, child])).toThrow("twice");
});

test("rejects cycles", () => {
  const ui = new SceneProxy();
  const a = ui.createLayer();
  const b = ui.createLayer();
  ui.setChildren(a, [b]);
  expect(ui.childrenError(a, [b])).toBeUndefined();
  expect(ui.childrenError(b, [a])).toContain("ancestor");
  expect(() => ui.setChildren(b, [a])).toThrow("cycle");
  expect(() => ui.setChildren(a, [a])).toThrow("cycle");
});

test("a child moved away survives its old parent", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const [a, b, c] = [ui.createLayer(), ui.createLayer(), ui.createLayer()];
  const root = ui.createLayer();
  ui.setChildren(root, [a, b]);
  ui.setRoot(root);
  ui.setChildren(a, [c]);
  ui.setChildren(b, [c]);
  ui.remove(a);
  apply(ui, display);
  expect(ui.exists(c)).toBe(true);
  expect(ui.isWithin(c, b)).toBe(true);
  expect(display.layerCount).toBe(ui.layerCount);
  // A child dropped from a list stays, without a parent.
  ui.setChildren(b, []);
  apply(ui, display);
  expect(ui.exists(c)).toBe(true);
  expect(ui.isWithin(c, b)).toBe(false);
});

test("the root can be taken away again", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.setRoot(root);
  apply(ui, display);
  expect(display.hitTest(5, 5, 0)).toBe(root);
  ui.clearRoot();
  apply(ui, display);
  expect(display.hitTest(5, 5, 0)).toBe(0);
  expect(display.layerCount).toBe(1);
});

test("an embedded app sees a layer of its host as the display", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
  const slot = ui.createLayer({ frame: rect(100, 100, 200, 100) });
  ui.setChildren(root, [slot]);
  ui.setRoot(root);

  const [result, created] = ui.embedded(slot, [200, 100], (inner) => {
    const [width, height] = inner.viewport;
    const own = inner.createLayer({ frame: rect(0, 0, width, height) });
    inner.setRoot(own);
    // An app embedded in the embedded app is given part of its layer.
    const [, nested] = inner.embedded(own, [50, 50], (innermost) => {
      expect(innermost.viewport).toEqual([50, 50]);
      innermost.setRoot(innermost.createLayer({ frame: rect(0, 0, 50, 50) }));
    });
    expect(inner.viewport).toEqual([200, 100]);
    return [own, ...nested];
  });
  expect(created).toEqual(result);
  expect(ui.viewport).toEqual([800, 600]);
  const [own, nested] = created as [LayerId, LayerId];
  expect(ui.parent(own)).toBe(slot);
  expect(ui.parent(nested)).toBe(own);

  // The host's root is still the display's.
  apply(ui, display);
  expect(display.hitTest(10, 10, 0)).toBe(root);
  expect(display.hitTest(110, 110, 0)).toBe(nested);
  expect(display.hitTest(250, 150, 0)).toBe(own);

  ui.embedded(slot, [200, 100], (inner) => inner.clearRoot());
  apply(ui, display);
  expect(ui.parent(own)).toBeUndefined();
  expect(display.hitTest(250, 150, 0)).toBe(slot);
});

test("the view of the host returns when an embedded app throws", () => {
  const ui = new SceneProxy();
  const slot = ui.createLayer();
  expect(() =>
    ui.embedded(slot, [1, 1], () => {
      throw new Error("a bug in the embedded app");
    }),
  ).toThrow("a bug");
  expect(ui.viewport).toEqual([800, 600]);
});

/** The layers that a transaction gives the keyboard focus, 0 for none. */
function focused(ui: SceneProxy): number[] {
  const operations = ui.takeTransaction()?.operations ?? [];
  return operations.flatMap(({ kind }) =>
    kind.case === "setKeyboardFocus" ? [kind.value.layerId] : [],
  );
}

test("the keyboard focus is sent when it changes", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const field = ui.createLayer();
  const other = ui.createLayer();
  ui.setKeyboardFocus(undefined);
  ui.setKeyboardFocus(field);
  ui.setKeyboardFocus(field);
  ui.setKeyboardFocus(other);
  expect(ui.keyboardFocus).toBe(other);
  apply(ui, display);
  expect(display.keyboardFocus).toBe(other);
  ui.setKeyboardFocus(field);
  ui.setKeyboardFocus(undefined);
  expect(focused(ui)).toEqual([field, 0]);
  expect(() => ui.setKeyboardFocus(99 as LayerId)).toThrow("does not exist");
});

test("the keyboard focus is sent again when asked to be", () => {
  // The display may have taken the focus from a field to a press on the
  // canvas, and the app not heard of it yet.
  const ui = new SceneProxy();
  const field = ui.createLayer();
  ui.setKeyboardFocus(field);
  ui.setKeyboardFocus(field);
  ui.setKeyboardFocus(field, true);
  expect(focused(ui)).toEqual([field, field]);
});

test("removing the focused layer removes the focus", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const parent = ui.createLayer();
  const field = ui.createLayer();
  ui.setChildren(parent, [field]);
  ui.setKeyboardFocus(field);
  apply(ui, display);
  expect(display.keyboardFocus).toBe(field);
  ui.remove(parent);
  expect(ui.keyboardFocus).toBeUndefined();
  // The display knows already, so it is not told again.
  ui.setKeyboardFocus(undefined);
  const again = ui.createLayer();
  apply(ui, display);
  expect(display.keyboardFocus).toBe(0);
  ui.setKeyboardFocus(again);
  expect(focused(ui)).toEqual([again]);
});

test("an embedded app only asks for the keyboard focus", () => {
  const ui = new SceneProxy();
  const slot = ui.createLayer();
  const [field, , asked] = ui.embedded(slot, [10, 10], (inner) => {
    const field = inner.createLayer();
    inner.setKeyboardFocus(field);
    return field;
  });
  expect(asked).toBe(field);
  expect(ui.keyboardFocus).toBeUndefined();
  expect(focused(ui)).toEqual([]);
  // An app that says nothing asks for nothing, and one can ask for none.
  expect(ui.embedded(slot, [10, 10], () => {})[2]).toBe("unasked");
  const none = ui.embedded(slot, [10, 10], (inner) =>
    inner.setKeyboardFocus(undefined),
  );
  expect(none[2]).toBeUndefined();
});
