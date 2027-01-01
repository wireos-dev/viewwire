# TODO

Planned work, grouped by area. `[x]` marks a done item, `[ ]` an open one.
Priorities: `(P1)` next, `(P2)` later, `(P3)` only if time allows.

## Input

- [x] Pointer movement events, coalesced to one per frame, and leaving the
  drawing area. (P1)
- [x] Dragging and scrolling, built on pointer movement (`Drag`,
  `ScrollView`). (P1)
- [ ] Swipes and long presses. (P2)
- [x] Dragging in two dimensions on the display, with paired gesture
  values (`Draggable`, design decision 40). (P1)
- [ ] A mouse pressed on a text field and moved onto the canvas is taken
  as a press where it enters the canvas, since a button held during a
  move is read as pressed there: a drag begun in a field moves what lies
  beside it, as a draggable view, by the rest of the way. Start presses
  only from a `pointerdown` on the canvas. (P2)
- [x] Keyboard input: key down and up with the text a press enters, to
  the layer with the keyboard focus (design decision 25). (P1)
- [x] Text fields edited by the display's own controls, single line,
  multi-line, and rich text in Markdown, with input methods, the
  clipboard, and soft keyboards (design decision 31). (P1)
- [ ] Try text fields on a phone, and in Safari and Firefox. (P1)
- [ ] Text input for an app that takes keys itself, such as a terminal:
  compositions without a text field. (P2)
- [ ] Tell an app which styles a rich text field's selection has, so
  that a toolbar shows them. (P2)
- [x] Every block command of a rich text field on every kind of line,
  with a style across, keeps each line one block and draws what the
  Markdown says ([what the commands do](docs/rich-text-commands.md)).
  (P1)
- [ ] Undo after a rich text command that split a block of several
  lines or took a weight out of a heading: those are changes of the
  page's own, outside the browser's undo history. Test and fix. (P2)
- [ ] Decide what a heading and code do with a style and a list
  ([open question 13](docs/open-questions.md#13-what-do-a-heading-and-code-do-with-a-style-and-a-list)). (P2)
- [x] A checklist item made with Enter after a checked one starts
  unchecked. (P3)
- [ ] In WebKit, undo after a list made from typed Markdown takes back
  the typing on its line, and redo then leaves both the list and the
  Markdown: make the list one step of the browser's undo, which gives
  back what was typed, as in Apple Notes. (P2)
- [x] A wheel settles a gesture value with snap points on one of them
  once it stops turning, as a paged scroll view does on a Mac, instead
  of resting between them (design decision 38). (P2)
- [x] Hover, reported as movement while no pointer is down. (P2)
- [ ] Cursor shape. (P2)
- [x] Every pointer button, the buttons held, and the modifiers on
  pointer events; wheel events to layers that ask; the context menu
  suppressed over layers that ask (design decision 30). (P1)
- [ ] Let widgets hear buttons other than the primary, for context
  menus in widgets. (P3)
- [ ] Pinching with two fingers on a touch screen, as a gesture event
  apart from Control with the wheel. (P3)
- [x] Hover and pressed looks that the display shows by itself
  (`SetLooks`), used by `Button`. (P1)
- [x] Gesture values that the display drags by itself
  (`SetGestureValue`), used by `Slider`. (P1)
- [x] Snap points and taps on gesture values, used by `Toggle`. (P1)
- [x] Respond to more input on the display without a round trip, so that
  scrolling follows the finger: steps 1 to 4 of the
  [direct manipulation proposal](docs/direct-manipulation.md). (P1)

## Rendering

- [x] Clipping: a layer clips its children to its frame, following its
  rounded corners (design decision 14). (P1)
- [x] Background images downloaded by the display with HTTP GET from the
  session's own origin (design decision 9). (P2)
- [ ] The rest of large content over HTTP: private content, content IDs,
  video, fonts, and reporting loads to the app, which open question 2
  still leaves open. (P2)
- [x] Timelines: animations through keyframes, for wobbles and bounces.
  (P1)
- [x] Linear and radial gradient fills, additive blending, and repeating
  animations. (P1)
- [ ] Custom drawing (paths, strokes, icons): decide open question 1
  first. (P2)
- [ ] Multi-line text. (P2)
- [x] Text measurement reported to the app, fixed-pitch text, and the
  display's capabilities
  ([fonts and text measurement](docs/font-rendering.md)). (P1)
- [x] Box drawing, block elements, and Braille drawn as shapes that fill
  the cells of fixed-pitch text, and the cell's height
  (design decision 29). (P1)
- [ ] Sextants and other Symbols for Legacy Computing (U+1FB00 to
  U+1FBFF), and the triangles U+25E2 to U+25FF, drawn as shapes like
  block elements. (P3)
- [ ] Borders. (P2)
- [x] Subtree effects rendered offscreen
  ([design](docs/offscreen-subtrees.md)): the lens effect first, used for
  glass app icons with a shine that sweeps across and a highlight that
  follows the mouse. (P1)
- [x] Frosted glass: a blur of what is drawn beneath a layer
  ([backdrop blur](docs/backdrop-blur.md)), not of its subtree. (P2)
- [ ] A blurred backdrop that did not change since the last frame
  reuses its image, instead of being copied and blurred again. (P3)
- [ ] Glass that bends what lies behind it, such as the launcher's
  background photo under an icon, and not only its own subtree. A subtree
  effect reads only the subtree's own image, so this needs a way to read
  the backdrop. Not to be done while Apple's patents on such materials
  stand: US 12,112,008 B2 simulates physical materials and their light in
  a user interface, and an application filed on 2025-09-26, "Devices,
  Methods, and Graphical User Interfaces Based on User Interface
  Materials", covers controls that refract what is behind them, as
  Liquid Glass does. (P3)
- [x] WebGPU renderer, with WebGL 2 where WebGPU is not available. (P2)
- [x] HDR: colors brighter than SDR white, shown by the WebGPU renderer on
  HDR screens. (P2)
- [x] Recover from a lost WebGPU device or WebGL context (for example
  after a GPU driver restart) by setting up the renderer again. (P2)
- [ ] Wide-gamut color (Display P3) in the web display; depends on open
  question 3. (P2)
- [ ] Switch the WebGPU canvas between HDR and SDR when the window moves to
  a screen with a different range, without a reload. (P2)
- [x] Draw at a fixed two device pixels per logical pixel, whatever the
  browser's zoom, and keep the browser from zooming the page. (P1)
- [ ] Choose the web display's scale for the screen instead of always two
  device pixels per logical pixel, so that a low-density screen does not
  show everything at half size; the protocol does not report pixel
  density to the app yet. (P2)
- [ ] A text field in the web display is covered by no layer: its
  control, an `<input>`, a `<textarea>`, or a `contenteditable`
  element, lies over the whole canvas, so a card dragged over another
  shows the lower card's text through it. Draw a field that is not
  being edited on the canvas, in its place among the layers, and put
  the browser's control over it only while it is edited; the two must
  lay the text out alike, or it moves when the field is tapped. (P2)

## Widgets

- [x] Widgets ([design](docs/widgets.md)): a widget tree with layout,
  pointer capture, hover, and messages; stacks, rows, columns, grids,
  labels, images, buttons, particles, app views, and layers. (P1)
- [x] Dragging (`Drag`), with `Slider` and `Toggle`. (P1)
- [x] `Label` and `Button` lay out by text size reports instead of
  estimates
  ([design decision 28](docs/design-decisions.md#28-the-display-reports-the-size-of-text-that-asks-for-it)). (P1)
- [ ] The jump from estimate to report is smoothed, for example by
  hiding a label's text until its first report. (P2)
- [ ] Decide which widgets let presses through by default: today each
  widget that covers others sets `pointer_transparent` itself
  ([open points](docs/scene-graph.md#open-points)). (P1)
- [x] Scroll view, after clipping, with momentum and the wheel on the
  display ([direct manipulation](docs/direct-manipulation.md)). (P1)
- [x] Rubber banding at a scroll view's ends, with springs
  ([direct manipulation](docs/direct-manipulation.md), step 5). (P1)
- [ ] A test harness in the SDK that runs widgets against a display
  `Scene`, with taps, drags, and finders
  ([widget roadmap](docs/widget-roadmap.md), item 1). (P1)
- [x] Views: an app describes its widgets for its state, and the widgets
  are reconciled with the description
  ([design decision 16](docs/design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)). (P1)
- [x] Views for particles and app views. (P1)
- [x] Views for the remaining widgets: images and layers. (P1)
- [x] Keys for lists of views, so that a row keeps its widget when rows
  are inserted or reordered (`Keyed`). (P1)
- [x] Animate the changes of a view's style (`.animate`). (P1)
- [x] Animations that start from a given value (`.enter_from`), commands
  from `update` (`Commands::after`), and effects described as state,
  such as a burst of particles, which the launcher needed
  ([design decision 18](docs/design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). (P2)
- [ ] Skip reconciling a view whose inputs did not change. (P2)
- [x] A `scroll_to` command, with which an app made of views scrolls a
  scroll view, for example back to the top, gliding there on the display,
  as `WidgetMut::scroll_to` does for an app that changes widgets by hand. Where it is
  scrolled stays the display's, not the app's state, which would take a
  message for every frame of a scroll
  ([design decision 18](docs/design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). (P2)
- [ ] Split an app into parts, each with its own state, messages,
  `update`, and `view`: a view that maps the messages of its widgets to
  the app's, such as `part.view().map(Msg::Part)`, as Elm's `Html.map`
  does. `update` is already a reducer and needs nothing new
  ([widgets](docs/widgets.md#compared-with-reducers)). (P2)
- [x] Write the launcher as views, as the calculator, 3D cards, Controls,
  and List apps are. (P2)
- [ ] Drop property sets that repeat what was sent, and stop layout
  changes at widgets whose size is fixed (widget roadmap, item 3). (P2)
- [ ] Lazy lists: rows the app supplies as they come into view (widget
  roadmap, item 4). (P2)
- [ ] Semantics on widgets, for accessibility, tests, and focus (widget
  roadmap, item 6). (P2)
- [x] Layout widgets that own their children's frames: they slide them
  with their view's transition, and let them enter and leave on item
  layers of their own; `Style` still sets no frame
  ([design decision 20](docs/design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)). (P2)

## Apps

- [x] Build the calculator, the cards, and the launcher from widgets. (P1)

Work on the launcher is planned in
[WireOS's TODO](https://github.com/wireos-dev/wireos/blob/main/TODO.md#launcher), where the launcher lives.

## Languages

Which language apps and widgets are written in is decided for the whole
system, in
[WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript):
TypeScript, with the protocol as the boundary between the two languages.
That document is the one to follow; what is planned here comes from it.

- [ ] Write the widgets, layout, and views again in TypeScript, as one
  library that runs on any JavaScript runtime and depends on nothing but
  the runtime of Protocol Buffers. The experiments that come first are in
  [WireOS's TODO](https://github.com/wireos-dev/wireos/blob/main/TODO.md#typescript-apps). (P1)
- [ ] Test that library against the display's scene, with
  `viewwire-display` compiled to WebAssembly. (P1)
- [x] Remove the Rust widgets once the TypeScript ones replace them, so
  that `viewwire-sdk` ends at `SceneGraphApp`. (P2)

## Protocol, before public release

- [x] Version negotiation: the display names the features it supports
  in its capabilities when a connection opens
  ([design decision 26](docs/design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)). (P1)
- [x] The display's fonts and text sizes, for widget layout: metrics in
  the capabilities, and text size reports
  ([design decision 28](docs/design-decisions.md#28-the-display-reports-the-size-of-text-that-asks-for-it)). (P1)
- [ ] Queries for what only some apps need, such as the largest texture
  or HDR ([open question 5](docs/open-questions.md#5-how-does-the-app-ask-the-display-what-it-has)). (P2)
- [ ] Define what happens on reconnection: whether the app starts over or
  resumes the session. (P1)
- [x] Decide whether the app should be told when an animation finishes:
  it is not (design decision 20). (P2)

## Transport and deployment

- [x] Support WSS (WebSocket Secure): serve the demo over HTTPS and WSS
  behind a reverse proxy that terminates TLS, documented in
  [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md#serving-it-over-https).
  (P2)
- [x] Move the demo server and its launcher to the
  [wireos](https://github.com/wireos-dev/wireos) repository, and the
  example apps to `builtin-apps` and `demo-apps`, each app running as a
  process of its own. (P1)
- [x] Carry the protocol over a byte stream, such as a Unix domain socket,
  with a length before each message. (P1)
- [x] Embed an app that runs in another process (`RemoteApp`). (P1)
- [ ] Wake an app when a message for it arrives from outside, so that
  `RemoteApp` need not look for messages every few milliseconds. (P2)
- [ ] An embedded app's root that has a parent in the app's own tree
  is moved into the slot, so the host's tree is no longer the app's:
  after `set 1`, `set 2 [1]`, `root 1`, `remove 2`, the app's display
  has no layer, but its host keeps layer 1, which `RemoteApp` still
  maps, and an app that repeats this grows its host's layers beyond
  its own. Decide whether a display refuses a root with a parent, or
  `RemoteApp` keeps the app's tree and removes what the app's display
  would. The random test of `RemoteApp` sets only roots without a
  parent until then. (P1)

## Native displays and bundled apps

- [ ] macOS display: a native display written in Swift with the macOS SDK,
  rendering with Metal, implementing the protocol from the `.proto`
  file. (P2)
- [ ] Bundled app: an app shipped together with the macOS display and run on
  the same Mac, still as two processes: the display and the headless app.
  They connect over a Unix domain socket instead of a network port, so
  nothing else on the network can reach the app. The socket is a byte
  stream, so each message gets a length prefix. The socket lives in a
  directory only the user can open, and each end can check the other's
  user with `getpeereid`. (P2)

## Quality

- [x] Show an overlay on the web display while it cannot reach the
  server, saying so and that it is trying again: the old scene stays on
  screen but nothing responds, so it looks broken
  ([robustness](docs/robustness.md#losing-the-connection)). (P1)
- [x] Screenshots of the web display from a headless browser, for visual
  checks and regression tests (`scripts/screenshots.py`, now in the
  `wireos` repository). (P2)
- [x] Tests of rich text fields end to end, in Chromium and WebKit,
  with the pointer, touch, the keyboard, and a slow network
  (`scripts/test-rich-text.py` in the `wireos` repository). (P1)
- [ ] An example app in this repository, so that the display can be
  drawn and its two renderers compared without the other repositories,
  and the comparison run in this repository's CI. (P2)
- [x] Measure performance with many layers: message sizes and the display
  core's time ([performance](docs/performance.md)). (P2)
- [ ] Measure the web display's frame time in the browser on real GPUs,
  with a demo app of many layers and the frame time split by step in the
  debug overlay. (P2)
- [ ] Skip layers outside the viewport, or clipped away, in the draw walk
  and the hit test. (P2)
- [ ] Find why applying 1,000 layers costs more per layer than applying
  10,000 ([performance](docs/performance.md#findings)). (P3)
- [ ] Accessibility: carry enough meaning in the scene graph for screen
  readers. (P2)
