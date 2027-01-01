// Draggable views: content that a pointer moves anywhere in an area.

import { type Transition, checkTransition } from "../animation.ts";
import type { GestureEvent } from "../app.ts";
import { GestureValue, gestureTransition } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { Props } from "../props.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { rect } from "../values.ts";
import { Constraints, type Size, larger, size } from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** How finely a dropped place is reported: to a hundredth of a logical
 * pixel, finer than any screen shows. The display carries the place in
 * single precision; rounded, a place that the app set reads back as the
 * same number, and 300 is not heard as 300.0000238. Picked. */
const PLACES_PER_PIXEL = 100;

/** What a draggable view is made with. */
export interface DraggableOptions<Msg> {
  /** Where the content's top left corner is, in the area's coordinates.
   * Kept within the area, so that all of the content stays in it. */
  readonly x: number;
  readonly y: number;
  /** Makes the message sent when the content is dropped somewhere else,
   * with where its top left corner is now. Left out, it sends none. */
  readonly onDrop?: (x: number, y: number) => Msg;
}

/** The layers of a draggable view, each as large as the area. */
interface Parts {
  /** The root layer, which holds the value along x and stays put. */
  readonly root: LayerId;
  /** Holds the value along y, and moves along x. */
  readonly acrossX: LayerId;
  /** Moves along y, and holds the content. */
  readonly acrossY: LayerId;
}

/** `value` brought within 0 to `range`; 0 where it is not a number. */
function within(value: number, range: number): number {
  return Number.isNaN(value) ? 0 : Math.min(Math.max(value, 0), range);
}

/** The props of a layer moved by `x` and `y`. */
function moved(x: number, y: number): Props {
  return { transform: { translate: [x, y, 0] } };
}

/**
 * Content that a pointer drags anywhere in an area: a card on a board, a
 * piece on a table. The view fills the space its parent gives it, which
 * is the area, and shows its children, on top of each other, with their
 * top left corner at `x`, `y`. A press anywhere on them and a move drags
 * them, within the area; when they are dropped, the view sends the
 * message `onDrop` makes with where they are now, which the app keeps,
 * so that they stay there when it describes them again.
 *
 * The display moves the content with the pointer by itself, with two
 * paired gesture values, one along each axis, without waiting for the
 * app: dragging is as smooth on a slow network as on a fast one, and the
 * app hears of it only when the content is dropped. The area itself lets
 * presses through, so several draggable views can share one, in a stack,
 * and the one drawn last is on top.
 */
export class Draggable<Msg> implements WidgetView<Msg> {
  readonly onDrop: ((x: number, y: number) => Msg) | undefined;
  private at: readonly [x: number, y: number];
  /** How far the content can move along each axis. */
  private range: readonly [x: number, y: number] = [0, 0];
  /** How the content moves to a place the app sets, if it glides. */
  private transition: Transition | undefined;
  private layers: Parts | undefined;
  /** The handles whose gestures are in progress, and where the content
   * was when the first began. */
  private readonly moving = new Set<LayerId>();
  private from: readonly [x: number, y: number] | undefined;

  constructor(options: DraggableOptions<Msg>) {
    this.at = [options.x, options.y];
    this.onDrop = options.onDrop;
  }

  /** Where the content's top left corner is, as the app set it or it was
   * last dropped, within the area. */
  get x(): number {
    return within(this.at[0], this.range[0]);
  }

  get y(): number {
    return within(this.at[1], this.range[1]);
  }

  /** Whether a pointer is dragging the content. */
  get isDragging(): boolean {
    return this.moving.size > 0;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    // The area lets presses through to what is beneath it; only the
    // content takes them.
    const through = { pointerTransparent: true };
    ui.set(layer, through);
    const acrossX = ui.createLayer(through);
    const acrossY = ui.createLayer(through);
    ui.setChildren(layer, [acrossX]);
    ui.setChildren(acrossX, [acrossY]);
    this.layers = { root: layer, acrossX, acrossY };
  }

  contentLayer(): LayerId {
    if (!this.layers) {
      throw new Error("a draggable view is mounted before it has children");
    }
    return this.layers.acrossY;
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const loose = Constraints.loosen(constraints);
    let [width, height] = [0, 0];
    for (const child of cx.children) {
      const measured = cx.measure(child, loose);
      width = larger(width, measured.width);
      height = larger(height, measured.height);
    }
    // The area is all the space there is; where that is unbounded, as in
    // a scroll view, as far as the content reaches.
    const { max } = constraints;
    return size(
      Number.isFinite(max.width) ? max.width : this.at[0] + width,
      Number.isFinite(max.height) ? max.height : this.at[1] + height,
    );
  }

  place(cx: LayoutCx, area: Size): void {
    let [width, height] = [0, 0];
    for (const child of cx.children) {
      const measured = cx.size(child);
      width = larger(width, measured.width);
      height = larger(height, measured.height);
      cx.place(child, 0, 0);
    }
    const parts = this.layers;
    if (parts) {
      const whole = rect(0, 0, area.width, area.height);
      cx.setFrame(parts.acrossX, whole);
      cx.setFrame(parts.acrossY, whole);
    }
    this.range = [
      larger(area.width - width, 0),
      larger(area.height - height, 0),
    ];
    this.arrange(cx.ui);
  }

  /** Gives the root layer the value along x, which moves the layer that
   * holds the value along y, which moves the content. */
  private arrange(ui: SceneProxy): void {
    const parts = this.layers;
    if (!parts) {
      return;
    }
    const [rangeX, rangeY] = this.range;
    // A value needs two different ends, even where the content cannot
    // move: it then moves 0 pixels over 1.
    const alongX = GestureValue.horizontal(
      0,
      larger(rangeX, 1),
      rangeX > 0 ? this.x / rangeX : 0,
    )
      .relative()
      .paired()
      .bind(parts.acrossX, moved(0, 0), moved(rangeX, 0));
    const alongY = GestureValue.vertical(
      0,
      larger(rangeY, 1),
      rangeY > 0 ? this.y / rangeY : 0,
    )
      .relative()
      .paired()
      .bind(parts.acrossY, moved(0, 0), moved(0, rangeY));
    const { transition } = this;
    const glide = (value: GestureValue) =>
      transition ? value.transition(transition) : value;
    ui.setGestureValue(parts.root, glide(alongX));
    ui.setGestureValue(parts.acrossX, glide(alongY));
  }

  gesture(cx: EventCx<Msg>, event: GestureEvent): void {
    const parts = this.layers;
    if (!parts) {
      return;
    }
    const horizontal = event.layer === parts.root;
    if (!horizontal && event.layer !== parts.acrossX) {
      return;
    }
    if (event.phase === "began" && this.moving.size === 0) {
      this.from = [this.x, this.y];
    }
    // How far from the start the value is stays true if the range
    // changed on the way: see `GestureEvent.span`.
    const at =
      Math.round(event.value * event.span * PLACES_PER_PIXEL) /
      PLACES_PER_PIXEL;
    this.at = horizontal ? [at, this.at[1]] : [this.at[0], at];
    if (event.phase === "ended") {
      this.moving.delete(event.layer);
    } else {
      this.moving.add(event.layer);
    }
    const from = this.from;
    if (this.moving.size > 0 || from === undefined) {
      return;
    }
    this.from = undefined;
    const [x, y] = [this.x, this.y];
    if (this.onDrop && (x !== from[0] || y !== from[1])) {
      cx.send(this.onDrop(x, y));
    }
  }

  /** Moves the content to `x`, `y`, at once or with `transition`. Only
   * for the library's own use: see `DraggableMut`. */
  moveTo(
    ui: SceneProxy,
    x: number,
    y: number,
    transition: Transition | undefined,
  ): void {
    if (this.at[0] !== x || this.at[1] !== y) {
      this.at = [x, y];
      this.transition = transition;
      this.arrange(ui);
    }
  }

  edit(borrowed: Borrowed<Draggable<Msg>>): DraggableMut<Msg> {
    return new DraggableMut(borrowed);
  }

  makeWidget(): Draggable<Msg> {
    const [x, y] = this.at;
    return new Draggable({ x, y, onDrop: this.onDrop });
  }

  /** The widget's content moves to the description's place, with the
   * view's transition if it has one, unless a pointer drags it, when it
   * stays under the pointer. After a drop, the app's new place is where
   * the content already is, and nothing moves. */
  reconcileWidget(
    _previous: Draggable<Msg>,
    widget: DraggableMut<Msg>,
    transition: Transition | undefined,
  ): void {
    const [x, y] = this.at;
    if (transition) {
      widget.animatePlace(x, y, transition);
    } else {
      widget.setPlace(x, y);
    }
    widget.setOnDrop(this.onDrop);
  }
}

/** A draggable view borrowed from its tree, to change it. */
export class DraggableMut<Msg> extends WidgetMut<Draggable<Msg>> {
  /** Moves the content's top left corner to `x`, `y`, without sending a
   * message. While a pointer drags it, it stays under the pointer. */
  setPlace(x: number, y: number): void {
    this.widget.moveTo(this.ui, x, y, undefined);
  }

  /** Glides the content to `x`, `y` with `transition`. Only the
   * transition's duration and easing are used. */
  animatePlace(x: number, y: number, transition: Transition): void {
    checkTransition(transition);
    this.widget.moveTo(this.ui, x, y, gestureTransition(transition));
  }

  /** Sets what makes the message sent when the content is dropped, or
   * makes it send none. */
  setOnDrop(onDrop: ((x: number, y: number) => Msg) | undefined): void {
    this.state.onDrop = onDrop;
  }
}
