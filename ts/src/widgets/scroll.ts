// Scroll views: a part of some content, which the display scrolls.

import { type Transition, checkTransition } from "../animation.ts";
import type { GestureEvent } from "../app.ts";
import { Deceleration, GestureValue, gestureTransition } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { DRAG_SLOP } from "./drag.ts";
import {
  Constraints,
  type Size,
  Size as Sizes,
  larger,
  size,
} from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  type Response,
  type WidgetPointer,
  type WidgetView,
  WidgetMut,
} from "./widget.ts";

declare const brand: unique symbol;

/** Names a scroll view, so that an app made of views can scroll it with
 * a command: the app makes one, keeps it in its state, gives it to the
 * view as its `id`, and to `Commands.scrollTo`. No two are equal. */
export type ScrollId = number & { readonly [brand]: "ScrollId" };

let nextScrollId = 1;

export const ScrollId = {
  /** Makes an ID that no other scroll view has. */
  create(): ScrollId {
    const id = nextScrollId as ScrollId;
    nextScrollId += 1;
    return id;
  },
};

/** Where a scroll view is scrolled, as `ScrollOptions.onScroll` tells
 * it. */
export interface ScrollPosition {
  /** How far the content is scrolled, in logical pixels: see
   * `ScrollView.offset`. */
  readonly offset: number;
  /** How far the content can be scrolled, in logical pixels: see
   * `ScrollView.range`. */
  readonly range: number;
}

/** What a scroll view is made with, besides its axis. */
export interface ScrollOptions<Msg = never> {
  /** Names the view, for `Commands.scrollTo`. */
  readonly id?: ScrollId;
  /** Whether the view holds its content where it is: see
   * `ScrollView.held`. */
  readonly held?: boolean;
  /** The message to send when the offset or the range changes: see
   * `ScrollView.onScroll`. */
  readonly onScroll?: (position: ScrollPosition) => Msg;
}

/** How often, at most, a scroll view tells `onScroll` where it is while
 * it moves, in milliseconds: often enough for what a view shows of it,
 * such as a fade at an edge, and seldom enough that a drag, which the
 * display reports at every movement, does not render the app's view
 * again at every frame. */
export const SCROLL_REPORT_INTERVAL = 1000;
/** How long after a drag ends, or the wheel stops, a scroll view tells
 * `onScroll` where the content stops, if it has not yet, in
 * milliseconds. The display reports each turn of the wheel as a gesture
 * that began and ended, so the last of them is the one followed by this
 * long without another. */
export const SCROLL_SETTLE_DELAY = 150;

/** `value` brought within 0 to `most`. */
function within(value: number, most: number): number {
  return Math.min(Math.max(value, 0), most);
}

/**
 * Shows a part of its child, the content, which a finger, a mouse, or a
 * wheel scrolls along one axis.
 *
 * The view clips the content to its frame. Across the axis, the content
 * is measured within the view's constraints; along it, it takes the
 * length it needs, and the view takes as much of that as its constraints
 * allow.
 *
 * The offset is a gesture value: the display scrolls the content by
 * itself, with momentum after a fling, without waiting for the app, and
 * tells the app where it will stop. Content dragged or flung beyond an
 * end follows on a rubber band and springs back, unless it all fits in
 * the view. The content's transform is the offset, so its own transform
 * is not shown. A press on the content goes to it as usual, unless the
 * pointer moves beyond `DRAG_SLOP` along the axis, which makes it a
 * scroll: the content's widgets then get a cancellation.
 *
 * A held view keeps its content where it is: a drag over it scrolls
 * nothing and stays with the content's widgets, even one that began
 * before the hold, as when a long press on the content starts a
 * selection that the pointer then drags.
 *
 * As a view, it describes only the axis, its ID, the hold, and
 * `onScroll`: where the content is scrolled is the widget's, moved by
 * the display, and stays when the view is reconciled. The app scrolls
 * it with a command, `Commands.scrollTo`, which finds it by the ID
 * given as `id`, and hears where it is with `onScroll`.
 */
export class ScrollView<Msg = never> implements WidgetView<Msg> {
  /** `"vertical"` for a view that scrolls up and down, `"horizontal"`
   * for one that scrolls left and right. */
  readonly axis: "vertical" | "horizontal";
  /** The ID the view was given, if any. */
  readonly scrollId: ScrollId | undefined;
  /** Whether the content is held where it is: the display scrolls it
   * neither with a drag nor with the wheel, and the content's widgets
   * keep a press that moves. The offset stays where it was held. */
  readonly held: boolean;
  /** Makes the message sent when the offset or the range changes, if
   * any: after the first layout, after a layout that changed the range or
   * moved the offset into it, and when the display says where a drag,
   * a fling, or the wheel moves it. It is sent at once if it was not
   * sent for `SCROLL_REPORT_INTERVAL`, else when that has passed, so at
   * most once every interval while the content moves; and
   * `SCROLL_SETTLE_DELAY` after a drag ends or the wheel stops, if that
   * is sooner, with where the display says the content will stop, so
   * after a fling it is heard as the fling starts. A change that waits
   * is sent at a tick, which the view asks for when it is due. */
  readonly onScroll: ((position: ScrollPosition) => Msg) | undefined;
  /** The offset and the range last sent with `onScroll`, and when, in
   * milliseconds as `performance.now` counts them. */
  private told: [offset: number, range: number, at: number] | undefined;
  /** Whether the view changed since `onScroll` was last told. */
  private untold = false;
  /** When the display said a drag ended, or the wheel turned, with no
   * movement since, in milliseconds as `performance.now` counts them. */
  private settledAt: number | undefined;
  /** Where the app asked to scroll to, and how, until the next layout,
   * which knows how far the content can be scrolled. */
  private target: [offset: number, glide: Transition | undefined] | undefined;
  /** How the offset sent next moves there, if not at once. */
  private glide: Transition | undefined;
  private scrolled = 0;
  private reach = 0;
  private layer: LayerId | undefined;
  /** The view's length along its axis: how far its rubber band
   * stretches. */
  private length = 0;
  /** The content's layer and the range, offset, and length last sent
   * with it. */
  private sent: [LayerId, number, number, number, boolean] | undefined;
  /** Where each pointer that may start a scroll went down. */
  private readonly presses = new Map<number, readonly [number, number]>();
  /** Whether the display has said a drag began and not yet that it
   * ended. */
  private dragged = false;
  /** Whether what the display says of the drag in progress is ignored,
   * since the hold froze it: until it ends. */
  private ignoring = false;

  constructor(
    axis: "vertical" | "horizontal",
    options: ScrollOptions<Msg> = {},
  ) {
    this.axis = axis;
    this.scrollId = options.id;
    this.held = options.held ?? false;
    this.onScroll = options.onScroll;
  }

  /** How far the content is scrolled, in logical pixels, as the app
   * last heard: where the display said it will stop. */
  get offset(): number {
    return this.scrolled;
  }

  /** How far the content can be scrolled, in logical pixels: the
   * content's length less the view's. */
  get range(): number {
    return this.reach;
  }

  private along(size: Size): number {
    return this.axis === "vertical" ? size.height : size.width;
  }

  /** Gives the view's layer the gesture value that moves `content`, if
   * it changed since it was last sent. */
  private send(ui: SceneProxy, content: LayerId): void {
    const { layer, reach, scrolled, length, held } = this;
    const sent = [content, reach, scrolled, length, held] as const;
    const same = this.sent?.every((value, index) => value === sent[index]);
    if (layer === undefined || same) {
      return;
    }
    this.sent = [...sent];
    const vertical = this.axis === "vertical";
    const shift = (by: number) => {
      const translate = vertical
        ? ([0, by, 0] as const)
        : ([by, 0, 0] as const);
      return { transform: { translate } };
    };
    // Dragging toward the start scrolls toward the end. Content that
    // fits does not move, but the range must not be empty.
    const end = -larger(reach, 1);
    const value = reach > 0 ? scrolled / reach : 0;
    const relative = (
      vertical
        ? GestureValue.vertical(0, end, value)
        : GestureValue.horizontal(0, end, value)
    ).relative();
    // Held, the content stays where it is, whatever the value does.
    const gesture = held
      ? relative.bind(content, shift(-scrolled), shift(-scrolled))
      : relative
          .momentum(Deceleration.NORMAL)
          .wheel()
          .rubberBand(length)
          .bind(content, shift(0), shift(-reach));
    const { glide } = this;
    ui.setGestureValue(layer, glide ? gesture.transition(glide) : gesture);
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { clipsChildren: true });
    this.layer = layer;
  }

  /** Throws if the view has more than one child. */
  measure(cx: LayoutCx, constraints: Constraints): Size {
    const [content, ...others] = cx.children;
    if (others.length > 0) {
      throw new Error("a scroll view has one child");
    }
    if (content === undefined) {
      return Constraints.constrain(constraints, Sizes.ZERO);
    }
    const { max } = constraints;
    const unbounded =
      this.axis === "vertical"
        ? size(max.width, Infinity)
        : size(Infinity, max.height);
    const measured = cx.measure(content, Constraints.loose(unbounded));
    return Constraints.constrain(constraints, measured);
  }

  place(cx: LayoutCx, size: Size): void {
    const [content] = cx.children;
    if (content === undefined) {
      return;
    }
    cx.place(content, 0, 0);
    this.length = this.along(size);
    this.reach = larger(this.along(cx.size(content)) - this.length, 0);
    if (this.target) {
      [this.scrolled, this.glide] = this.target;
      this.target = undefined;
    }
    this.scrolled = within(this.scrolled, this.reach);
    this.send(cx.ui, cx.childLayer(content));
    // Only the offset asked for glides, not a later one.
    this.glide = undefined;
    this.untold ||= this.onScroll !== undefined && !this.toldNow();
  }

  /** Whether `onScroll` was last told the offset and the range as they
   * are. */
  private toldNow(): boolean {
    const { told } = this;
    return told?.[0] === this.scrolled && told[1] === this.reach;
  }

  /** How long until `onScroll` is due to be told what changed, in
   * milliseconds: 0 if it is now. */
  private wait(): number {
    const now = performance.now();
    const at = this.told?.[2];
    const due = at === undefined ? now : at + SCROLL_REPORT_INTERVAL;
    const settled =
      this.settledAt === undefined
        ? Infinity
        : this.settledAt + SCROLL_SETTLE_DELAY;
    return larger(Math.min(due, settled) - now, 0);
  }

  /** Tells `onScroll` the offset and the range, if they changed since it
   * was last told and it is due; else it is told at the tick it asks
   * for. */
  private tell(cx: EventCx<Msg>): void {
    if (this.onScroll === undefined || this.toldNow()) {
      this.untold = false;
      return;
    }
    this.untold = true;
    if (this.wait() > 0) {
      return;
    }
    this.untold = false;
    this.told = [this.scrolled, this.reach, performance.now()];
    cx.send(this.onScroll({ offset: this.scrolled, range: this.reach }));
  }

  /** When `onScroll` is due to be told what changed, if anything did. */
  tickInterval(): number | undefined {
    return this.untold ? this.wait() : undefined;
  }

  tick(cx: EventCx<Msg>): void {
    if (this.untold) {
      this.tell(cx);
    }
  }

  intercept(_cx: EventCx<Msg>, event: WidgetPointer): boolean {
    if (this.held) {
      this.presses.delete(event.pointerId);
      return false;
    }
    const press = this.presses.get(event.pointerId);
    if (event.phase === "down") {
      this.presses.set(event.pointerId, [event.x, event.y]);
      return false;
    }
    if (event.phase !== "move") {
      this.presses.delete(event.pointerId);
      return false;
    }
    if (!press) {
      return false;
    }
    const vertical = this.axis === "vertical";
    const moved = vertical ? event.y - press[1] : event.x - press[0];
    // The display is scrolling: the content's press is over.
    const scrolls = Math.abs(moved) > DRAG_SLOP;
    if (scrolls) {
      this.presses.delete(event.pointerId);
    }
    return scrolls;
  }

  pointer(_cx: EventCx<Msg>, event: WidgetPointer): Response {
    // The display scrolls; the view only keeps the pointer from reaching
    // the widgets around it.
    return event.phase === "down" ? "capture" : "handled";
  }

  gesture(cx: EventCx<Msg>, event: GestureEvent): void {
    const ended = event.phase === "ended";
    this.dragged = !ended;
    if (this.held || this.ignoring) {
      if (ended && this.ignoring) {
        this.ignoring = false;
        // The display ended the drag where the pointer left the value:
        // it is sent where the app holds it again.
        this.sent = undefined;
        cx.requestLayout();
      }
      return;
    }
    // In pixels, as the display measured it: the range may have changed
    // since, when the content did.
    // In single precision, which the value and the span came in:
    // seven tenths of 300 is 210, not 209.9999964.
    const offset = Math.fround(event.value * event.span);
    this.scrolled = within(offset, this.reach);
    if (this.sent) {
      // What the display has already: no need to send it back.
      this.sent[2] = this.scrolled;
    }
    // Where a drag or the wheel leaves the content is told soon, so
    // that what the app shows of it is not left behind for long.
    this.settledAt = ended ? performance.now() : undefined;
    this.tell(cx);
  }

  /** Asks to scroll to `offset` at the next layout. Only for the
   * library's own use: see `ScrollViewMut`. */
  aim(offset: number, glide: Transition | undefined): void {
    this.target = [offset, glide];
  }

  /** Holds the content where it is, or lets it go. Only for the
   * library's own use: a view does it when it is reconciled. */
  hold(held: boolean): void {
    (this as { held: boolean }).held = held;
    // A drag that the hold froze is ignored until it ends, even if the
    // hold ends first.
    this.ignoring ||= held && this.dragged;
  }

  /** Sends `onScroll`'s messages from now on, or stops. Only for the
   * library's own use: a view does it when it is reconciled. */
  listen(onScroll: ((position: ScrollPosition) => Msg) | undefined): void {
    const before = this.onScroll;
    (this as { onScroll: typeof onScroll }).onScroll = onScroll;
    if (onScroll === undefined) {
      this.told = undefined;
      this.untold = false;
    } else if (before === undefined) {
      // A view that begins to listen hears where the content is.
      this.untold = true;
    }
  }

  /** Scrolls back to the start along another axis. Only for the
   * library's own use: a view does it when it is reconciled. */
  turn(axis: "vertical" | "horizontal"): void {
    (this as { axis: string }).axis = axis;
    this.scrolled = 0;
    this.sent = undefined;
    this.presses.clear();
  }

  edit(borrowed: Borrowed<ScrollView<Msg>>): ScrollViewMut<Msg> {
    return new ScrollViewMut(borrowed);
  }

  makeWidget(): ScrollView<Msg> {
    const { scrollId: id, held } = this;
    const onScroll = this.onScroll;
    return new ScrollView<Msg>(this.axis, {
      id,
      held,
      ...(onScroll === undefined ? {} : { onScroll }),
    });
  }

  /** Keeps the offset, unless the axis changed, which scrolls back to
   * the start, holds the content or lets it go, and takes `onScroll`. */
  reconcileWidget(
    _previous: ScrollView<Msg>,
    widget: ScrollViewMut<Msg>,
  ): void {
    widget.follow(this);
  }
}

/** A scroll view borrowed from its tree, to change it. */
export class ScrollViewMut<Msg = never> extends WidgetMut<ScrollView<Msg>> {
  /** Scrolls to `offset` logical pixels from the start, within the
   * range, unless a finger holds the content. It happens at the next
   * layout, so that the offset can lie in content added just before. */
  scrollTo(offset: number): void {
    this.widget.aim(offset, undefined);
    this.requestLayout();
  }

  /** Like `scrollTo`, but the display moves the content there with
   * `transition`, from wherever it is. Only the transition's duration
   * and easing are used. */
  glideTo(offset: number, transition: Transition): void {
    // Checked now: the transition is used by the next layout.
    checkTransition(transition);
    this.widget.aim(offset, gestureTransition(transition));
    this.requestLayout();
  }

  /** Takes the ID, the axis, the hold, and `onScroll` of `view`, a
   * description. Only for the library's own use. */
  follow(view: ScrollView<Msg>): void {
    this.state.scrollId = view.scrollId;
    this.widget.listen(view.onScroll);
    if (this.widget.held !== view.held) {
      this.widget.hold(view.held);
      this.requestLayout();
    }
    if (this.widget.axis !== view.axis) {
      this.widget.turn(view.axis);
      this.requestLayout();
    }
  }
}
