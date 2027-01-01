# Widget reference

The widgets of the `viewwire` package, from the most general to the most
specialized, and how an app uses each one in its view. To write an app,
start with [the SDK](sdk.md); for the rationale of their design, see
[Widgets](widgets.md). Every code block here is an example in
[`ts/test/docs`](../ts/test/docs), which the compiler checks and a test
renders.

A widget is constructed with `new`, from its required arguments and an
options object for the rest: `new Column({ gap: 8 })`. Every option is
optional, and so is the object. The tables give each option with its
default, what the widget sends, and the setters of its editor, the
`…Mut` class that an app that
[changes widgets by hand](#changing-widgets-by-hand) gets from `cx.get`.
An app made of views never calls them: its views are diffed, and the
library calls them.

## What every widget can be given

A widget in a view is its own description, such as `new Label("Hi")`.
[`element(widget, options)`](sdk.md#views) gives any of them more:

| Option | Default | Effect |
|---|---|---|
| `children` | None | The widget's children: one view, an array of views, `undefined` or `false` for none, a `Keyed`, or a view in a cell |
| `sizing` | `Sizing.FIT` | How large the widget is along each axis: `"fit"` its content, `"fill"` the space it is given, or a number of pixels; `Sizing.FIT` and `Sizing.FILL` for both, `Sizing.fixed(width, height)` |
| `style` | `{}` | Its root layer's look: opacity, background color, gradient, or image, corner radius, shadow, transform, and [more](sdk.md#style). A property a later view no longer names keeps its value |
| `animate` | None | A `Transition`: changes to its style, to its own colors and values listed below, and to its children's frames animate on the display instead of immediately |
| `enterFrom` | None | When the widget is built, the properties this style names start from its values and animate to those of `style`; give the view a new key to make it enter again |
| `itemsEnterFrom` | None | Each child added later enters from this style's opacity and transform, with the transition given as `animate`; see [Layout](#layout) |
| `itemsExitTo` | None | Each child removed exits to this style's opacity and transform before its layers are removed |

```ts
const badge = element(new Label("New", { color: hex(0xffffff) }), {
  sizing: { width: 64, height: "fit" },
  style: { backgroundColor: hex(0xd7263d), cornerRadius: 8, opacity: 1 },
  animate: { durationMs: 250, easing: easing.EASE_OUT },
  enterFrom: { opacity: 0 },
});
```

Lists of views: an array matches its views to the widgets by index, and
`new Keyed([[key, view], ...])` by key, so that a row keeps its widget,
and its state, when rows are inserted or reordered. `Cell.with` places a
view in a cell of a grid.

## Layout

Widgets that lay out their children. A layout widget owns its children's
frames
([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)):
with `animate` on its view, its children slide to their new positions
when one is added, removed, or resized, and the layout widgets inside it
slide theirs the same way unless they have a transition of their own.
Without it, frames change immediately. A child's first frame is always
set immediately, and so is every frame when the viewport changes. To
make rows slide when they are reordered, give them keys with `Keyed`.

A layout widget also decides how its children enter and exit. With
`itemsEnterFrom`, a child added after the widget was built starts at the
style's opacity and transform, such as faded and shrunk, and animates to
its own look; with `itemsExitTo`, a removed child animates to the style
before its layers are removed, while the others already slide into its
place. Both use the transition given as `animate`, and play on an item
layer that the layout widget keeps around each child, so the child's own
style is free to animate too. A child that is exiting no longer receives
presses.

```ts
const list: View<Msg> = element(new Column({ gap: 8 }), {
  animate: { durationMs: 250, easing: easing.EASE_OUT },
  itemsEnterFrom: { opacity: 0 },
  itemsExitTo: { opacity: 0 },
  children: new Keyed(rows),
});
```

An `Align` is `"start"`, `"center"`, or `"end"`. `Insets` are
`Insets.all(space)`, `Insets.symmetric(horizontal, vertical)`,
`Insets.ZERO`, or `{ left, top, right, bottom }`.

### Stack

Shows its children on top of each other, the last on top, each aligned
within its padding. It fits the largest child and the padding. With a
background in its style, a stack is also a panel.

| | |
|---|---|
| View | `new Stack(options)` |
| `padding` | `Insets`; `Insets.ZERO` |
| `horizontal`, `vertical` | `Align`, where each child goes; `"center"` for both |
| Editor | `StackMut`: `setPadding(padding)`, `setAlign(horizontal, vertical)` |

```ts
const panel = element(
  new Stack({
    padding: Insets.all(16),
    horizontal: "start",
    vertical: "end",
  }),
  {
    sizing: Sizing.fixed(320, 180),
    style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
    children: [
      new Image("/images/photo.jpg"),
      new Label("Caption", { color: hex(0xffffff) }),
    ],
  },
);
```

### Row and Column

Lay their children out, left to right or top to bottom, with a gap
between them. A child that fills along the axis, or a `Spacer`, takes an
equal share of the remaining space. A row or column fits its children,
or fills along its axis if one of them does.

| | |
|---|---|
| View | `new Row(options)`, `new Column(options)` |
| `gap` | Space between neighboring children; 0 |
| `padding` | `Insets`; `Insets.ZERO` |
| `horizontal` | `Align`. In a row, where the children go as a group when width remains; `"start"`. In a column, where each child goes on the cross axis; `"center"` |
| `vertical` | `Align`. In a row, where each child goes on the cross axis; `"center"`. In a column, where the children go as a group when height remains; `"start"` |
| Editor | `LinearMut`: `setGap(gap)`, `setPadding(padding)`, `setAlign(horizontal, vertical)` |

```ts
const toolbar: View<Msg> = element(
  new Row({ gap: 8, padding: Insets.symmetric(12, 8) }),
  {
    sizing: { width: "fill", height: "fit" },
    children: [
      new Label("Draft"),
      new Spacer(),
      new Button("Save", BUTTON, { onTap: { kind: "save" } }),
    ],
  },
);
```

### Spacer

Empty space that takes a share of the remaining space in a row or a
column, pushing its neighbors apart.

| | |
|---|---|
| View | `new Spacer()`; it has no options and no editor |

### Grid

Places its children in cells of equal rows and columns, each centered in
its cell. Children fill the cells in order, a row at a time, unless a
view specifies a cell: `Cell.with(Cell.at(row, column), view)`, or
`Cell.with(Cell.span(Cell.at(row, column), rows, columns), view)` for
one that spans several. A grid that fills its space divides it; one that
fits its content makes every row as high, and every column as wide, as
the largest child.

| | |
|---|---|
| View | `new Grid(rows, columns, gap, options)` |
| `padding` | `Insets`; `Insets.ZERO` |
| Throws | If `rows` or `columns` is not a positive integer, and if a cell is outside the grid or spans less than one row or column |
| Editor | `GridMut`: `setCell(child, cell)`, `setLayout(layout, padding)` with a `GridLayout` |

```ts
const grid = element(new Grid(2, 2, 8, { padding: Insets.all(8) }), {
  sizing: Sizing.fixed(200, 120),
  children: [
    new Label("A"),
    new Label("B"),
    Cell.with(Cell.span(Cell.at(1, 0), 1, 2), new Label("Below both")),
  ],
});
```

`GridLayout` is the grid's geometry alone, for code that places layers
itself. It holds no layers.

```ts
const layout = new GridLayout(2, 2, 8);
const frame = layout.frame(rect(0, 0, 208, 108), Cell.at(1, 1));
// frame is { x: 108, y: 58, width: 100, height: 50 }
```

## Content

### Label

One line of text.

| | |
|---|---|
| View | `new Label(text, options)` |
| `font` | A `Font`, `{ family, size, weight, italic }`, each optional; `DEFAULT_FONT`: `"sans-serif"`, 16, 400, upright |
| `alignment` | `HorizontalAlignment.LEFT`, `CENTER`, or `RIGHT`, within the label's frame; `LEFT` |
| `color` | A `Color`; black, `hex(0x000000)` |
| `animate` | The text color is animated; text, font, and alignment change immediately |
| Editor | `LabelMut`: `setText(text)`, `setFont(font)`, `setAlignment(alignment)`, `setColor(color)`, `animateColor(color, transition)` |

Its height fits one line, 1.25 times the font size. Its width, when it
fits its content, is the width the display reports for its text, which
it measures with its own fonts
([widgets](widgets.md#text-is-measured-by-the-display)): until the
report comes, and on a display that does not report, it is estimated
from the number of characters, and the label is laid out again when the
report arrives. The text is centered vertically and clipped to the
frame.

```ts
const total = element(
  new Label("Total", {
    font: { size: 22, weight: 600 },
    alignment: HorizontalAlignment.RIGHT,
    color: hex(0xe8ecf3),
  }),
  { sizing: { width: "fill", height: "fit" } },
);
```

### Image

An image that the display downloads over HTTP from the server the
session came from, and stretches over the widget. It fills the space it
is given unless its sizing says otherwise, since the app does not know
the image's size.

| | |
|---|---|
| View | `new Image(path)`, such as `new Image("/images/photo.jpg")`; a view with another path shows the other image |
| Editor | `ImageMut`: `setPath(path)` |

```ts
const photo = element(new Image("/images/photo.jpg"), {
  sizing: Sizing.fixed(160, 90),
  style: { cornerRadius: 12 },
});
```

## Controls

Widgets that the user presses or drags. The display shows the pressed
look, and moves a knob with the finger, locally, without a round trip to
the app
([design decisions 11 to 13](design-decisions.md#11-the-display-shows-hover-and-pressed-looks-by-itself)).

### Button

Centered text on a background, which sends a message when tapped. It is
as wide as its text, as a label is, and its padding. It is
one layer, a rounded rectangle unless its `cornerRadius` says otherwise;
a style that names a corner radius wins over it.

| | |
|---|---|
| View | `new Button(text, style, options)` |
| `style` | A `ButtonStyle`, required: `{ background, pressedBackground, text }`, three colors |
| `font` | A `Font`; `DEFAULT_FONT` |
| `padding` | Space between the text and the edges; `Insets.symmetric(16, 8)` |
| `cornerRadius` | The radius of the corners; `BUTTON_CORNER_RADIUS`, 8, and 0 for square corners |
| `onTap` | The message to send; if omitted, the button sends none |
| `gloss` | Whether the button is under glass, a [gloss](#gloss) in its background color; `false`. At most one button on a screen. Set when the button is made |
| `shineDelayMs` | How long after every band's moment the glass's band crosses a glossy button, so that it follows other bands on the screen; 0. Set when the button is made |
| Sends | The `onTap` message, when a press is released over it |
| `animate` | New colors change with the view's transition; without it, with the button's own of 150 ms |
| Editor | `ButtonMut`: `setText(text)`, `setFont(font)`, `setPadding(padding)`, `setCornerRadius(radius)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnTap(message)`, `clearOnTap()` |

```ts
const style: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};
const save: View<Msg> = element(
  new Button("Save", style, {
    font: { size: 17, weight: 600 },
    padding: Insets.symmetric(24, 12),
    onTap: { kind: "save" },
  }),
  { style: { cornerRadius: 12 } },
);
```

### Slider

Chooses a value from 0 to 1 by dragging a knob along a track, or by
pressing the track where the value should be. It is 200 wide unless its
sizing says otherwise, and 28 high, `KNOB_SIZE`.

| | |
|---|---|
| View | `new Slider(value, style, options)`; a value outside 0 to 1 is clamped |
| `style` | A `SliderStyle`, required: `{ track, fill, knob }`, the colors of the track right of the knob, the track left of it, and the knob |
| `onChange` | `(value: number) => Msg`, which builds the message; if omitted, the slider sends none |
| Sends | `onChange(value)` each time the value changes |
| `animate` | The knob glides to a value the app sets, and new colors are animated; a drag still moves the knob immediately |
| Editor | `SliderMut`: `setValue(value)`, `animateValue(value, transition)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnChange(onChange)`; none of them sends a message |

The view always takes the value in the app's state, which follows the
display with each message.

```ts
const colors = {
  track: hex(0x3a4254),
  fill: hex(0x2f6fed),
  knob: hex(0xffffff),
};
const slider: View<Msg> = element(
  new Slider(volume, colors, {
    onChange: (value) => ({ kind: "volume", value }),
  }),
  { sizing: { width: "fill", height: "fit" }, animate: GLIDE },
);
```

### TextField

Text that the user edits, in the display's own control, placed over the
field: on the web, an `<input>`, a `<textarea>`, or for rich text a
`contenteditable` element, with the browser's caret, selection, input
methods, clipboard, spell checking, and soft keyboard. The field draws
nothing itself: give it a background with the element's style. One line
is one line high; more lines are `lines` high when the sizing lets the
field choose; either fills its width if its sizing says so, or else is
220 wide.

| | |
|---|---|
| View | `new TextField(text, options)` |
| `text` | The text, which the app keeps: it gives back what `onChange` sent. Other text replaces what the user typed, as when the app clears the field after a submit |
| `kind` | `"singleLine"`, the default, where Enter submits; `"multiLine"`, lines that wrap; `"rich"`, rich text whose text is Markdown ([Rich text](protocol.md#rich-text)) |
| `onChange` | `(text, selection) => Msg`, after each edit, with the selection in Unicode scalar values |
| `onSubmit` | `(text) => Msg`, for Enter in one line |
| `onFocus` | `(focused) => Msg`, when the field takes the keyboard focus or loses it |
| `placeholder`, `purpose`, `font`, `color`, `alignment`, `padding`, `lines` | What the control shows: the placeholder while it is empty; `"text"`, `"number"`, `"search"`, `"email"`, or `"url"`, which chooses a soft keyboard; the text's font, color, and alignment; the space around it, `{ x: 10, y: 8 }` if left out; and how many lines a field of more is, 4 if left out |
| `id` | A `FieldId`, for `Commands.focusField(id)` and `Commands.editField(id, command)`, which formats rich text with a command such as `"bold"`, `"checklist"`, `"indent"`, or `"undo"` |
| Sends | `onChange`, `onSubmit`, `onFocus` |
| Editor | `TextFieldMut`: `focus()`, `command(command)`, `follow(description)` |
| Notes | The control is above every layer: a layer drawn over the field does not cover its text. Typing into text that the app has replaced since is dropped. See [design decision 31](design-decisions.md#31-text-fields-are-edited-by-the-displays-own-controls) |

```ts
const field = element<Msg>(
  new TextField<Msg>(title, {
    placeholder: "Title",
    onChange: (text) => ({ kind: "title", text }),
    onSubmit: () => ({ kind: "save" }),
  }),
  {
    sizing: { width: "fill", height: "fit" },
    style: { backgroundColor: hex(0xf2f2f7), cornerRadius: 8 },
  },
);
```

### Toggle

A switch that is on or off, which flips when tapped, and whose knob can
be dragged across. It is 52 by 32.

| | |
|---|---|
| View | `new Toggle(on, style, options)` |
| `style` | A `ToggleStyle`, required: `{ off, on, knob }`, the colors of the track when off and when on, and of the knob |
| `onChange` | `(on: boolean) => Msg`, which builds the message; if omitted, the toggle sends none |
| Sends | `onChange(on)` each time it flips |
| `animate` | The knob slides with the view's transition instead of the toggle's own 200 ms, for taps as well as values the app sets, and the knob's color is animated; the track's colors change immediately |
| Editor | `ToggleMut`: `setOn(on)`, `animateOn(on, transition)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnChange(onChange)`; none of them sends a message |

```ts
const colors = { off: hex(0x3a4254), on: hex(0x32d74b), knob: hex(0xffffff) };
const toggle: View<Msg> = new Toggle(muted, colors, {
  onChange: (on) => ({ kind: "mute", on }),
});
```

## Glass

Two materials, each for a few places only. Frosted glass is for what
floats over other content, such as a menu, a sheet, or a panel. Gloss
is for the one thing on a screen that should stand out, such as the
button that does what the screen is for, and for the icons of a home
screen: **at most one glossy widget on a screen** outside a home
screen. On every button, gloss is noise, and the eye no longer finds
the one that matters.

### Frosted glass

`frosted(options)` is a [style](sdk.md#style): what lies behind the
widget shows through, blurred, under a translucent tint. It sets
`backdropBlur`, which blurs what the display has drawn beneath the
widget, other apps' layers included, and `backgroundColor`. Spread it
into the style of a panel, with a corner radius and a shadow if the
panel floats. The blur costs the display a copy and three small passes
of the area beneath, so it suits a few panels, not every row of a list.

| | |
|---|---|
| `blur` | The blur's radius, from 0 to 100; `FROSTED_BLUR`, 30 |
| `tint` | The color over the blur; `FROSTED_TINT`, a dark gray at 62% opacity, which keeps text readable on a display without the feature `backdrop-blur`, which shows only the tint |

```ts
const menu: View<Msg> = element(
  new Column({ gap: 4, padding: Insets.all(12) }),
  {
    style: {
      ...frosted({ blur: 30 }),
      cornerRadius: 14,
      shadow: shadow(rgba(0, 0, 0, 0.35), 0, 8, 24),
    },
    children: [
      new Label("New Window", { color: hex(0xffffff) }),
      new Label("Close", { color: hex(0xffffff) }),
    ],
  },
);
```

### Gloss

A tile under glass: its face, in the tile's color, magnified toward the
middle by a lens; an edge that reflects more light, as glass does at a
low angle; a dome whose highlight follows a hovering pointer, with the
light it focuses gathering on the far side; and a band of light that
sweeps across every 15 seconds, `SHINE_PERIOD_MS`, together with every
other band (see [Shine](#shine)). The display plays the band by itself. A glossy button is `new Button(text, style, { gloss:
true })`:

```ts
const create = new Button<Msg>("New Note", BUTTON, {
  gloss: true,
  onTap: { kind: "save" },
});
```

A widget that draws itself makes a `Gloss` from its layers, as WireOS's
launcher does for its icons:

| | |
|---|---|
| Made | `new Gloss(ui, options, [width, height], tile)`: the layers in `tile`, the widget's own layer, or in a new layer if it is left out |
| `color` | The face's color, required |
| `cornerRadius` | The radius of the corners; 0 |
| `lens` | How much the face is magnified, 1 / (1 - lens) in the middle; `GLOSS_LENS_STRENGTH`, 0.2 |
| `shineDelayMs` | How long after every band's moment this tile's band crosses, so that it crosses tiles shown together one after another; 0 |
| Layers | `tile`, which holds the rest; `face`, under the lens, for what the tile shows |
| Methods | `setSize(width, height, setFrame)`, with `LayoutCx.setFrame`; `lightFrom(ui, u, v)`, a pointer at fractions of the tile's size; `rest(ui)`, when it leaves; `setColor(ui, color, transition)`, for the light the dome focuses; `setCornerRadius(ui, radius)` |

### Shine

A band of light that sweeps across the widget every 15 seconds,
`SHINE_PERIOD_MS`, at the same moments as every other band, a
`Gloss`'s included, whichever app made it and whenever: its animation
plays in step with the display's clock
([design decision 35](design-decisions.md#35-an-animation-that-repeats-forever-can-play-in-step-with-the-displays-clock)).
Put it over something in a `Stack` to make it glint; clip it with the
stack. On a wide widget the band looks as on a square tile as tall.

| | |
|---|---|
| View | `new Shine(options)`, which fills the space it is given, like an image; presses pass through it |
| `delayMs` | How long after every band's moment this one crosses, so that it follows others; 0 |
| `sweepMs` | How long it takes to cross; `SHINE_SWEEP_MS`, 350 ms |
| Notes | A widget that draws itself sweeps a band across one of its layers with `sweepShine(ui, layer, shineCourse(width, height), delayMs, sweepMs)`, and again when its size changes; it stays in step. `shineTransition(delayMs)` is the timing alone |

```ts
return element(new Stack(), {
  style: { clipsChildren: true, cornerRadius: 18 },
  children: [
    field,
    element(new Shine({ delayMs: 1000 }), { sizing: Sizing.FILL }),
  ],
});
```

### ShineLabel

A label whose letters let a band of colors through every 15 seconds,
`SHINE_PERIOD_MS`, at the moments every band of light sweeps: the
colors slide behind the letters from left to right, as through a
window, and the text is in its color before and after, and around the
band. It fills its text with a gradient, the protocol's
`text_gradient`
([design decision 36](design-decisions.md#36-text-can-be-filled-with-a-gradient)).
A display without the feature `text-gradients` shows the text in its
color, never moving.

| | |
|---|---|
| View | `new ShineLabel(text, options)`, a `Label` with the options below too |
| `colors` | The colors of the band, from left to right, 1 to `MAX_SHINE_COLORS`, 6; the text's color fades into the first and out of the last |
| `band` | How wide the band is, as a share of the label's width; `TEXT_SHINE_BAND`, 1.5 |
| `delayMs` | How long after every band's moment it crosses; 0 |
| `sweepMs` | How long it takes to cross; `TEXT_SHINE_SWEEP_MS`, 1200 ms |
| Notes | Pick colors that read on the background as well as the text's color does. `sweepTextShine(ui, layer, color, colors, band, delayMs, sweepMs)` slides a band through the text of a layer of a widget's own |

```ts
const placeholder = new ShineLabel("Ask Calendar\u2026", {
  font: { size: 16 },
  color: hex(0x8b93a1),
  colors: [hex(0xff8a80), hex(0xffe082), hex(0x80d8ff), hex(0xb388ff)],
  delayMs: 800,
});
return element(placeholder);
```

## Containers with behavior

### ScrollView

Shows a part of its one child, which touch, a mouse, or a wheel scrolls
along one axis, with momentum after a fling. Dragged or flung beyond an
end, the child rubber-bands and springs back, all on the display. It
clips the child to its frame.

| | |
|---|---|
| View | `new ScrollView(axis, options)`, with `"vertical"` or `"horizontal"`, and one child |
| `id` | A `ScrollId` from `ScrollId.create()`, which identifies the view for commands; none |
| `held` | Whether the content is held where it is: a drag over it scrolls nothing and stays with the content's widgets, even one that began before the hold, and the wheel scrolls nothing, as when a long press on the content starts a selection that the pointer then drags; false |
| `onScroll` | A function from a `ScrollPosition`, `{ offset, range }` in logical pixels, to the message to send when either changes: after a layout that changes the range, and when a drag, a fling, or the wheel moves the content. It is sent at once if none was sent for `SCROLL_REPORT_INTERVAL`, a second, and else when that has passed, so at most once a second while the content moves, though the display reports every movement of a drag; and `SCROLL_SETTLE_DELAY`, 150 ms, after a drag ends or the wheel stops, if that is sooner, so that the last position is not heard late. A message that waits is sent at a tick, which the view asks for. The offset is where the display says the content will stop, so after a fling it is heard as the fling starts, not as the content glides; none |
| Throws | If it has more than one child |
| Editor | `ScrollViewMut`: `scrollTo(offset)`, `glideTo(offset, transition)` |
| Notes | The view describes only the axis, the ID, the hold, and `onScroll`. The scroll offset is the display's state, not the app's, so the app changes it with a command: `commands.scrollTo(id, offset)` immediately, or `commands.glideTo(id, offset, transition)`, with a `ScrollId` the app created, keeps in its state, and passed to the view ([design decision 18](design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). A view with another axis scrolls back to the start. With `onScroll`, a view can show what the offset says, such as a fade at an edge with more to scroll to |

```ts
// In the app's state: const scroll = ScrollId.create();
const feed = element<Msg>(
  new ScrollView<Msg>("vertical", {
    id: scroll,
    onScroll: ({ offset, range }) => ({ kind: "scrolled", offset, range }),
  }),
  {
    sizing: Sizing.FILL,
    children: element(new Column({ gap: 8 }), {
      sizing: { width: "fill", height: "fit" },
      children: lines.map((line) => new Label(line)),
    }),
  },
);
// In update, at once or with a transition:
commands.scrollTo(scroll, 0);
commands.glideTo(scroll, 0, GLIDE);
```

### scrollFades

Lays a fade over each edge of a scroll view beyond which there is more
to scroll to, as the position that the scroll view's `onScroll` sent
says: the content fades into a color there. A fade is a layer whose
gradient goes from clear to that color and which takes no pointer, so
what is under it is still pressed, and it fades in and out as the
position changes. A function that returns a view, not a widget: the app
keeps the position in its state.

| | |
|---|---|
| Made | `scrollFades(scroll, position, options)`, with the scroll view's view and the last `ScrollPosition` it sent, or `undefined`, which shows no fade |
| `color` | The color the content fades into, as a rule what lies behind it, such as the scroll view's background; required |
| `axis` | The scroll view's axis; `"vertical"` |
| `length` | How long a fade is along the axis; `SCROLL_FADE_LENGTH`, 32 |
| `transition` | How a fade comes and goes; `SCROLL_FADE_TRANSITION`, 160 ms |
| `sizing` | The sizing of the stack that holds the scroll view and its fades; as long as the scroll view along the axis, and filling across it |
| `style` | The style of that stack, such as a background and a corner radius, with `clipsChildren` to clip the fades to the corners too; none |
| Notes | Over a translucent background, such as frosted glass, no color matches the background exactly: choose one that hides the content at the edge without a visible band |

```ts
// In the app's state: position, from the scroll view's onScroll.
const faded = scrollFades(feed, position, {
  color: hex(0x1a1f29),
  sizing: Sizing.FILL,
  style: {
    backgroundColor: hex(0x1a1f29),
    cornerRadius: 16,
    clipsChildren: true,
  },
});
```

### Draggable

Content that a pointer drags anywhere in an area, such as a card on a
board. It fills the space its parent gives it, which is the area, and
shows its children on top of each other with their top left corner at
`x`, `y`. A press on them and a move drags them, within the area; the
display moves them with the pointer by itself, with two paired gesture
values, one along each axis ([Gesture values](protocol.md#gesture-values)),
so dragging does not wait for the network. When they are dropped
somewhere else, the view sends one message with where they are now,
which the app keeps, so that they stay there.

| | |
|---|---|
| View | `new Draggable(options)`, with the content as its children, as a rule one |
| `x`, `y` | Where the content's top left corner is, in the area's coordinates, as the app keeps it; brought within the area, so that all of the content stays in it; required |
| `onDrop` | A function from the new `x` and `y`, to a hundredth of a logical pixel, to the message to send when the content is dropped somewhere else; not sent for a tap; none |
| Editor | `DraggableMut`: `setPlace(x, y)`, `animatePlace(x, y, transition)`, `setOnDrop(onDrop)` |
| Notes | Give it `Sizing.FILL` in the area, a `Stack`, and give the content a size of its own. The area lets presses through, so several draggable views can share one stack, the one drawn last on top; to bring a dropped card to the top, the app puts it last, with `Keyed` so that it keeps its widgets. A press on a button in the content still taps it. A text field in the content takes the presses on it, as the platform's own control does, so leave part of the content, such as a header, to drag it by. With `animate`, content that the app moves elsewhere glides there. The content's own style, a tilt included, is kept: the view moves layers of its own around it |

```ts
// In the app's state: x and y, where the card was last dropped.
const card = element<Moved>(
  new Draggable({ x, y, onDrop: (x, y) => ({ kind: "moved", x, y }) }),
  {
    sizing: Sizing.FILL,
    children: element(new Stack(), {
      sizing: Sizing.fixed(160, 120),
      style: { backgroundColor: hex(0xf3a712), cornerRadius: 12 },
      children: new Label("Drag me"),
    }),
  },
);
```

### Keys

Takes the keyboard focus and sends a message for each key that goes down
or up while it has it. It lays its children out as a `Stack` without
options does. The display sends an app keys only while a widget has
asked for the focus, so an app without `Keys`, or another widget that
takes keys, receives none.

| | |
|---|---|
| View | `new Keys(options)`, with any number of children |
| `onKey` | A function from the `KeyEvent` to the message; required |
| `autofocus` | Whether it takes the focus when it joins the tree; true. It always takes it when it, or a widget inside it, is pressed, and the press still reaches that widget |
| Sends | `onKey(event)` for each key |
| Editor | `KeysMut`: `focus()`, `setOnKey(onKey)` |
| Notes | A key goes to the widget that owns the focused layer or else to its nearest ancestor that takes keys, so a `Keys` hears nothing while a widget inside it has taken the focus and handles keys itself. See [Keys](sdk.md#keys) for the fields of a `KeyEvent` and for what the web display keeps for the browser |

```ts
const typing = element<KeyEvent>(new Keys({ onKey: (event) => event }), {
  sizing: Sizing.FILL,
  children: new Label(typed),
});
```

## Specialized

### Particles

Glowing particles that drift and breathe over the widget's area, for a
background; presses pass through them. They can burst off the area and
gather back. The widget fills the space it is given unless its sizing
says otherwise.

| | |
|---|---|
| View | `new Particles(count, palette, seed, options)`: `count` particles, whose halos take the colors of `palette` in turn; `seed`, an integer, determines their sizes, positions, and timing, deterministically |
| `scattered` | Whether they are scattered off the area; `false`. They burst when it becomes true, and gather back when it becomes false |
| `gatherMs` | The duration of the fade-in when they gather back; 400 |
| Throws | If `palette` is empty |
| Editor | `ParticlesMut`: `burst()`, `gather(fadeMs)` |
| Notes | A later view changes only `scattered`: for another count, palette, or seed, give the view a new key |

```ts
const palette = [hex(0x2f6fed), hex(0xd7263d), hex(0xf3a712)];
const sparks = element(
  new Particles(24, palette, 7, { scattered, gatherMs: 600 }),
  { sizing: Sizing.FILL },
);
```

### AppView

There is no widget that runs another app. The Rust widgets had one,
`AppView`, which was removed with them: embedding apps is done with
layers, in Rust, by WireOS's launcher service
([Apps inside apps](scene-graph.md#apps-inside-apps)).

### Layers

The escape hatch: a widget whose layers the app makes itself, for what
no widget offers. It has no widget children, and fills the space it is
given unless its sizing says otherwise.

| | |
|---|---|
| View | `new Layers(described)`, with the `Props` of one layer each, the last on top: the widget makes one layer for each, with frames in its own coordinates. defaults to `[]` |
| `animate` | A later view changes the properties that differ, with the transition if there is one, and adds or removes layers at the end. A property a later view no longer names keeps its value |
| Throws | If it is given widget children |
| Editor | `LayersMut`: `addLayer(props)`, which returns the new layer, and `setLayers(layers)` with layers the app created with `cx.ui.createLayer` |

```ts
const rule = element(
  new Layers([
    { frame: rect(0, 0, 200, 1), backgroundColor: hex(0x3a4254) },
    { frame: rect(0, 0, 40, 1), backgroundColor: hex(0x2f6fed) },
  ]),
  { sizing: Sizing.fixed(200, 1) },
);
```

## Changing widgets by hand

An app that implements `ImperativeApp<Msg>` instead of `App<Msg>` builds
its widgets in `start` and changes them itself in `update`. It is for
what views cannot describe; whatever such an app forgets to update stays
stale in the UI. `cx.add(widget)` adds a widget and returns a
`WidgetRef`, which carries the widget's class as its type, and
`cx.get(ref)` returns the widget's editor.

```ts
/** An app that changes its widgets by hand. Its one message is "greet". */
export class Greeter implements ImperativeApp<"greet"> {
  private label: WidgetRef<Label> | undefined;

  start(cx: Cx<"greet">): WidgetId {
    this.label = cx.add(new Label("Hello"));
    const button = cx.add(
      new Button<"greet">("Greet", BUTTON, { onTap: "greet" }),
    );
    const column = cx.add(new Column({ gap: 8 }));
    cx.setChildren(column, [this.label, button]);
    return column;
  }

  update(cx: Cx<"greet">): void {
    if (this.label !== undefined) {
      // A LabelMut: the label, borrowed from the tree.
      cx.get(this.label).setText("Hello again");
    }
  }
}
```

| `Cx` | Effect |
|---|---|
| `add(widget)` | Adds a widget, with no parent, and returns its `WidgetRef` |
| `get(ref)` | The widget's editor; `.widget` on it is the widget, to read |
| `setChildren(parent, children)` | Gives a widget its children, in drawing order |
| `setRoot(id)`, `remove(id)` | Makes a widget the one that fills the viewport; removes a widget and its descendants |
| `setSizing(id, sizing)`, `setStyle(id, style)` | What `element` gives a view |
| `animate(id, to, transition)`, `animateFrom(id, from, to, transition)` | Animates a widget's style |
| `setItemEffects(id, enter, exit)` | What `itemsEnterFrom` and `itemsExitTo` give a view |
| `frame(id)`, `viewport` | The frame layout last gave a widget; the size of the drawing area |
| `ui` | The `SceneProxy`, for the layers beneath the widgets |
| `widgets` | The widget tree, a `Widgets`, for the rest, such as `cx.widgets.setLayoutTransition(id, transition)`, which is what `animate` gives a layout widget |

Such an app is not a `SceneGraphApp` by itself: run it as
`serveOnStdin(new ImperativeAdapter(new Greeter()))`.

## Writing a widget

A new widget implements `WidgetView<Msg>`: it measures and places
itself, handles its input, makes the instance that joins the tree, and
reconciles one with a newer description. See
[Writing a widget](sdk.md#writing-a-widget), which builds one. The demo
apps' own widgets, such as the cards, are examples.

A widget that makes layers of its own inside its root layer gives them
their frames in `place` with `cx.setFrame(layer, frame)`: when the
widget's own frame slides or grows with its parent's layout transition,
its layers animate with it, and otherwise change immediately.
`cx.transition` is that transition, for what `setFrame` does not cover.
