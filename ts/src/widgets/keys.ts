// Keys: the keyboard, for an app made of views.

import type { KeyEvent } from "../app.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import type { Constraints, Size } from "./layout.ts";
import { Stack } from "./stack.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
} from "./widget.ts";

/** What `Keys` is made with. */
export interface KeysOptions<Msg> {
  /** The message for a key event, which `Keys` sends for every key that
   * goes down or up while it has the keyboard focus. */
  readonly onKey: (event: KeyEvent) => Msg;
  /** Whether it takes the keyboard focus when it joins the tree, and
   * not only when it is pressed; true if left out. */
  readonly autofocus?: boolean;
}

/**
 * Takes the keyboard focus, and sends the app a message for each key.
 *
 * It lays its children out as a `Stack` without options does. It takes
 * the focus when it joins the tree, unless `autofocus` is false, and
 * whenever it or one of its descendants is pressed; the press goes on to
 * whatever it was for. It keeps the focus until another widget takes
 * it, or it is removed. While no widget has the focus, the display sends
 * the app no key, and a browser keeps its shortcuts.
 */
export class Keys<Msg> implements WidgetView<Msg> {
  readonly onKey: (event: KeyEvent) => Msg;
  readonly autofocus: boolean;
  private readonly stack = new Stack();

  constructor(options: KeysOptions<Msg>) {
    this.onKey = options.onKey;
    this.autofocus = options.autofocus ?? true;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    if (this.autofocus) {
      ui.setKeyboardFocus(layer);
    }
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    return this.stack.measure(cx, constraints);
  }

  place(cx: LayoutCx, size: Size): void {
    this.stack.place(cx, size);
  }

  /** Takes the focus on a press, and leaves the press to the widget it
   * is for. */
  intercept(cx: EventCx<Msg>, event: WidgetPointer): boolean {
    if (event.phase === "down") {
      cx.ui.setKeyboardFocus(cx.layer);
    }
    return false;
  }

  key(cx: EventCx<Msg>, event: KeyEvent): void {
    cx.send(this.onKey(event));
  }

  edit(borrowed: Borrowed<Keys<Msg>>): KeysMut<Msg> {
    return new KeysMut(borrowed);
  }

  makeWidget(): Keys<Msg> {
    const { onKey, autofocus } = this;
    return new Keys({ onKey, autofocus });
  }

  reconcileWidget(_previous: Keys<Msg>, widget: KeysMut<Msg>): void {
    widget.setOnKey(this.onKey);
  }
}

/** A `Keys` borrowed from its tree, to change it. */
export class KeysMut<Msg> extends WidgetMut<Keys<Msg>> {
  /** Sets the message a key event is sent as. */
  setOnKey(onKey: (event: KeyEvent) => Msg): void {
    this.state.onKey = onKey;
  }

  /** Gives the widget the keyboard focus. */
  focus(): void {
    this.ui.setKeyboardFocus(this.layer);
  }
}
