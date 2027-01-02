# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/). Before
1.0, a minor version may contain breaking changes. Each version opens with
a one-line summary.

## [Unreleased]

### Added

- `Draggable`, a view that a pointer drags anywhere in an area, such as
  a card on a board: the display moves it with the pointer, without a
  round trip, and the app hears one message with the new place when it
  is dropped ([design decision 40](docs/design-decisions.md#40-a-view-is-dragged-in-two-dimensions-by-two-paired-gesture-values)).
- `SetGestureValue.paired`: a pointer that takes a paired gesture value
  also drags the nearest paired value above it along the other axis, so
  that two values move a layer in two dimensions. `GestureValue.paired()`
  in both SDKs.
- `Widget.contentLayer`: a widget may keep layers of its own between its
  root layer and its children's.
- A layer may be a link: `link`, an `https:` address, which a tap on the
  layer or a layer within it opens in a new window of the browser, as
  HTML's `<a>` does, with no opener and no referrer
  ([Links](docs/protocol.md#links),
  [design decision 41](docs/design-decisions.md#41-a-layer-may-be-a-link-which-the-display-opens-in-the-browser)).
  Only an address with a host and no user name, of printable ASCII, at
  most 2048 bytes; the press still reaches the app. The web display
  names the feature `links`. `Props::link` in the Rust SDK, `link` in
  the TypeScript SDK's props and styles, and `Bench.linkAt` for tests.

### Changed

- Three fingers on the screen at once go from no debug overlay, to the
  overlay, to the viewport diagnostic, and back; they turned only the
  diagnostic on or off. The diagnostic is shown in place of the
  overlay's other lines, not under them, so that the box covers less of
  the screen. `?debug=off` now hides the overlay, `?debug=on` shows it
  as by default, and `?debug=viewport` shows the diagnostic; the choice
  is kept in `localStorage` as before.

### Fixed

- The WebGL 2 renderer draws the mipmaps of text and pictures with the
  2D canvas, as the WebGPU renderer does, not with `generateMipmap`,
  whose filter is left to the driver: on an NVIDIA GPU, small and
  tilted text drew unlike WebGPU's, by up to 85.
- A rich text field's commands keep each line one block, as Apple Notes
  does, and what is drawn what its Markdown says
  ([what the commands do](docs/rich-text-commands.md)). A list on a
  heading or code makes the line an item of body text: the browser put
  the list inside the heading, drawn as large and bold as it, after an
  empty heading in the Markdown. A block on one line of several made a
  heading or code at once is that line's alone: the browser nested the
  block in the heading, drawn bold while its Markdown said body text,
  and Bold could not take the bold away. A line break in a span the
  browser makes is read as one. A list on lines of two lists of other
  markers makes them all its items: WebKit took them out of the first.
  A block on lines of several blocks takes every one out of its list,
  not only one where the selection started, and keeps their order: the
  browser put a list in a title, and code before body text.
- A style does nothing in code, and text made monospaced loses its
  styles, which the Markdown of code cannot hold: they were drawn and
  lost when the note was opened again. Bold does nothing in a heading,
  which is bold already: the browser set the text normal weight there,
  which the Markdown cannot say. Bold kept from body text that becomes
  a heading is drawn as the heading is, and shows again in body text.

## [0.9.2] - 2027-01-01

The display tells an app how far a pointer may move and still tap, and
keeps its input thresholds in one module.

### Added

- The display says how far a pointer may move and still be a tap:
  `Capabilities.tap_slop` for any pointer, 4 logical pixels in the web
  display, and `Capabilities.touch_tap_slop` for a finger or a pen, whose
  tap brings up the soft keyboard, 10 CSS pixels in logical pixels, so
  that an app that drags on its own draws the line where the display
  does. The Rust SDK gives them as `Capabilities::tap_slop` and
  `touch_tap_slop`, the TypeScript one as `capabilities.tapSlops`
  (design decision 39).

### Changed

- The display's input thresholds, the slops of a tap, the speed of a
  fling, and the rest of a wheel, are kept in one module,
  `viewwire_display::input_thresholds`, each with its source. The
  TypeScript SDK exports `TAP_SLOP` and `TOUCH_TAP_SLOP`, mirrored from
  it and pinned by a test; `DRAG_SLOP` is `TAP_SLOP`.

## [0.9.1] - 2027-01-01

Text can be filled with a gradient, and a band of light plays in step
with every other; the display tells an app when a soft keyboard is
shown, and on an iPad the canvas ends above it; a wheel settles a value
on a snap point; a checklist item's box is drawn as Apple Notes draws
it.

### Added

- A viewport diagnostic in the web display's debug overlay, off by
  default: with `?debug=viewport`, or three fingers on the screen at
  once, it shows the layout and visual viewports, the canvas and its
  limit for the on-screen keyboard, whether the hidden control has the
  focus, whether the page runs from the home screen, and the last ten
  focus, blur, resize, and scroll events with their times, for a
  screenshot from a device whose keyboard covers the app
  ([troubleshooting](docs/troubleshooting.md#the-on-screen-keyboard-covers-the-app-or-goes-away-at-once)).
- The display tells the app when a soft keyboard is shown or hidden:
  `Viewport.soft_keyboard` says whether one that the display shows for
  keys is up just below the drawing area, and
  `Viewport.soft_keyboard_height` how many logical pixels it covers, so
  that an app may draw the keys it lacks above it, as a terminal's Esc,
  Ctrl, and arrows. The web display sets them while its hidden control
  has the focus and the visual viewport ends well above the page; the
  Rust SDK gives them as `SceneProxy::soft_keyboard`, the TypeScript
  one as `ui.softKeyboard`, the keyboard's height or none, and a change
  is a `viewport_changed` (design decision 37).

- An animation that repeats forever can play in step with the display's
  clock, with `in_step` in the protocol, `inStep` in a TypeScript
  transition, and `Transition::in_step` in Rust: it is shown as though
  it had started at its delay past a whole multiple of its period, so
  that animations sent at different times, or by different apps, play
  together (design decision 35).
- `Shine`, a widget that is a band of light sweeping across whatever it
  is put over, every `SHINE_PERIOD_MS`, at the same moments as every
  other band; `sweepShine` puts one on a layer of a widget's own.
- Text filled with a gradient, with `text_gradient` in the protocol,
  `textGradient` in TypeScript, and `Props::text_gradient` in Rust: the
  glyphs are a window onto a gradient laid out across the layer's frame,
  which animates as a background gradient does (design decision 36). A
  display names the feature `text-gradients`; one without it draws the
  text in its color.
- `ShineLabel`, a label whose letters let a band of colors through every
  `SHINE_PERIOD_MS`, at the moments every band of light sweeps;
  `sweepTextShine` slides one through the text of a widget's own layer.
- `shineDelayMs` of a glossy `Button`, and of its JSX: how long after
  every band of light's moment the band of its glass crosses it, so that
  it follows other bands on the screen.
- `TextField.accent`, the color of what a text field draws to show a
  state, such as a checked checklist item's box; Apple's systemBlue if
  the app sets none. The TypeScript library's text field takes it as
  `accent`.

### Changed

- A band of light sweeps every 15 seconds, not 30 (`SHINE_PERIOD_MS`).
- A wheel settles a gesture value with snap points on one of them once
  it has not turned for half a second, with the transition, as a release
  does, instead of leaving it between them: on the first snap point the
  way it last moved the value, so that a notch shorter than half a page
  still turns the page. The app hears such a wheel as one gesture that
  ends with the snap point, and a press takes it over (design decision
  38). The display calls `Scene::settle_wheels` every frame, and `Bench`
  has `frame` for tests.
- A tap on the layer with the keyboard focus, while the web display's
  soft keyboard is up, leaves its hidden control focused, rather than
  blurring and focusing it again, so that keys an app draws above the
  keyboard do not make it go away and come back.
- The band of light of `Gloss` plays in step with the display's clock,
  together with every other band: `shineDelayMs` is now how long after
  every band's moment it crosses, not after the tile was made, and a
  tile made again goes on where its band was.

- A checklist item's box in a rich text field is drawn as Apple Notes
  draws it, in every rich text field: a thin gray ring 1.3em wide, a
  little taller than a capital, and, checked, a disc of the field's
  accent with a white check beside gray text, instead of the characters
  ○ and ◉ at the text's size. The ring is centered on the item's first
  line, and the text of every line starts after it. On a touch screen
  the place a tap checks an item is 2.75em wide and high, 44 pixels at
  text of 16, the least touch target of Apple's Human Interface
  Guidelines.

- While a tap where keys go has brought up the on-screen keyboard, the
  web display's drawing area ends above the keyboard, where the visual
  viewport ends, and the app is sent the smaller viewport, so that a
  terminal keeps its cursor line in view on an iPad; the area fills
  the page again when the keyboard goes away. Safari on iOS draws its
  keyboard over the page and shrinks only the visual viewport.

### Fixed

- On an iPad, the canvas ends above the on-screen keyboard that keys
  brought up in a web app on the home screen whose page Safari zooms,
  and the keyboard stays up in Chrome: a page zoom, whose visual
  viewport is as wide as the page, is no longer taken for a pinch, and
  the `mousedown` after the tap that brings the keyboard up no longer
  takes the focus from the hidden control, which it did in Chrome once
  the canvas was made smaller. One tap brings the keyboard up: cancelling
  the tap's `touchend` instead left it down for several taps (design
  decision 34).
- Rich text that read back from its Markdown as something else now
  survives: italic text that turns bold too, which lost its bold; a
  dashed item whose text starts with `[ ] ` or `[x] `, which became a
  checklist's; italic text at the start of a paragraph that starts with
  a space, which became a bulleted item; and a line of code that is
  only backquotes, which ended the code. Such a code block is fenced
  with more backquotes than its longest such line.

## [0.9.0] - 2026-12-31

Keys typed while the focus moves after a press are typed where it lands;
a rich text field shows its last selection grayed out without the
focus; the on-screen keyboard comes up for a layer that takes keys; a
text field in a clipping layer takes a tap.

### Changed

- A rich text field without the focus keeps showing its last selection,
  in gray, as macOS shows the selection of a window that is not in
  front: a selected range keeps a light gray background (a dark gray
  under light text), and a caret stays as a gray line that does not
  blink. An editing command sent to such a field applies there, and an
  iPad draws no selection outside the field with the focus, so a tool
  of Notes' toolbar acted where nothing was shown. The range is drawn
  with the CSS Custom Highlight API (Safari 17.2, Chrome 105); a browser
  without it draws the caret only.
- An editing command, such as bold or a heading, sent to a rich text
  field that has not the focus applies at the selection it last had and
  leaves the focus where it was, without a focus or blur event to the
  app: formatting needs no keyboard, and the focus brought up an iPad's
  on-screen one. An app that wants the field focused after the command
  focuses it with `Commands.focusField`, as Notes does when a tool is
  tapped while the note is edited. `Commands.focusField` now always
  reaches the display, even when the app believes the field focused:
  the display may have taken the focus to a press before the app heard
  of it. `SceneProxy.setKeyboardFocus` takes `again` for that.
- The page's icons are WireOS's new logo, the same as wireos.dev's,
  with a `favicon.ico` beside the SVG for browsers that want one.
  `scripts/make-touch-icon.py`, which drew only rectangles, is gone:
  the touch icon is drawn with the logo.
- The debug overlay is narrower: it no longer shows the device pixel
  ratio, and a build ID longer than 20 characters is shown without the
  commit hash that `git describe` puts after the count of commits, as
  `v0.8.2-101-…-local.111329Z`.
- The web display keeps the scene inside the safe area: the page is laid
  out over the whole screen (`viewport-fit=cover`), and padded by the
  `safe-area-inset-*` environment variables, so that on an iPhone, and
  in a web app added to its home screen, nothing is drawn under the
  notch or the home indicator. The page's background shows around the
  scene there. Apps need no change: their viewport is the safe area.
- The web display draws at 3 device pixels per logical pixel on a phone,
  and at 2 elsewhere, so that nothing on a phone, whose screen has 3
  device pixels per CSS pixel, is drawn at two thirds of its size. It
  chooses once, when the page loads, from the device: a coarse pointer
  that cannot hover and a screen whose shorter side is under 600 CSS
  pixels. `screen_pixels_per_logical_pixel` says which, and `?scale=2`
  or `?scale=3` in the page's query overrides it.

### Added

- A tap with a finger or a pen on the layer that has the keyboard
  focus, or inside it, brings up the on-screen keyboard when that layer
  is no text field, as a terminal's is: the display gives a hidden
  `<textarea>` the browser's focus, and sends what is typed into it as
  the keys a physical keyboard sends. Text from autocorrect, dictation,
  or an input method's composition comes as a key for each character,
  Return as Enter, and delete as Backspace. A tap elsewhere puts the
  keyboard away, and a mouse never brings it up.
  `Scene::takes_keys_at` says where such a tap lands.
- `ScrollView`'s `onScroll` option sends a message with the offset and
  the range, a `ScrollPosition`, when either changes: after a layout,
  and when a drag, a fling, or the wheel moves the content, where the
  display says it will stop. While the content moves it is sent at most
  once a second, `SCROLL_REPORT_INTERVAL`, and where it stops 150 ms
  after a drag ends or the wheel stops, `SCROLL_SETTLE_DELAY`.
- `scrollFades` lays a fade over each edge of a scroll view beyond which
  there is more to scroll to, from the position its `onScroll` sent: a
  layer whose gradient goes from clear to a color the app gives, which
  takes no pointer and fades in and out.

### Fixed

- Keys typed right after a press that takes the focus from a text
  field, before the app gives it back, are no longer lost: tapping
  Bold in Notes and typing on dropped the first letter, and an Enter
  typed before a heading's command arrived joined the lines. The web
  display holds such keys and types them, in order, into what the app
  focuses next, after the commands that came with the focus.
- A text field inside a clipping layer, such as one in a scrolled view,
  takes a tap. Its clip's CSS transform dropped z, which left it
  with no inverse, and a browser hit-tests nothing through such a
  transform: the tap went to the canvas, so on an iPad it brought up no
  on-screen keyboard and a long press offered no Paste, as in the
  Settings app's field for an OpenRouter API key. The column of z of a
  control's transform is now the identity's, which moves nothing of a
  flat element.
- A host passes an embedded app's request for the keyboard focus on
  even while it believes the layer focused: `Embedded::take_focus_request`
  says that the app asked, and `SceneProxy::set_keyboard_focus_again`
  tells the display all the same. WireOS's launcher service dropped
  Notes' request for the editor's focus when a tool was tapped and the
  display had taken the focus to the tap before the service heard, so
  what was typed next went nowhere.
- The web display applies an app's request for the keyboard focus that
  comes after a field's control lost the focus to a press, but before
  the next frame reported the blur, instead of letting that blur undo
  it.
- A rich text field that the app gives the focus takes up the selection
  it had, where a command that follows applies, such as a heading from
  Notes' toolbar. WebKit put the caret at the start of the field, and
  the command changed the first line.
- On an iPad, a tap on the Terminal brings up the on-screen keyboard:
  the hidden control is focused in the `touchend` that follows the
  tap's `pointerup`, which iOS's Safari may not count as a gesture that
  may show the keyboard. A tap after the keyboard's own key hid it,
  which leaves the focus in place, brings it back: the control is
  blurred and focused again.
- On an iPad, text typed with the on-screen keyboard shows where it is
  typed: when Safari scrolls the page to show the focused field, the
  fields' controls move with the canvas, placed in the page rather than
  fixed to the window. They stayed behind until the scene was drawn
  again, over another part of it or out of sight, until the keyboard
  was dismissed.
- WebGPU and WebGL 2 draw the same pixels at an edge of a fill with
  square corners that falls in the middle of a device pixel, which half
  a logical pixel does at 3 device pixels per logical pixel and a
  quarter at 2: on a layer that is only moved, such a fill's edges are
  moved to the nearest boundaries between device pixels, as text is,
  instead of leaving the tie to each rasterizer.
- On an iPhone, focusing a text field whose font is under 16 CSS pixels
  no longer zooms the page and leaves it zoomed after the keyboard is
  dismissed, clipping the scene on every side until the page, or the
  web app on the home screen, is opened again. The viewport meta tag
  says `maximum-scale=1`; each field's control is laid out with a font
  of at least 16 CSS pixels and scaled down to look the same; and a
  zoom that happens anyway is undone when a field loses the focus.

## [0.8.2] - 2026-12-30

`Label` and `Button` as wide as the display measures their text, with
its text size reports.

### Fixed

- `Label` and `Button` are as wide as the display measures their text,
  not as an estimate of 0.55 em a character, which cut off text in
  wider fonts, such as `⌘0` in a Mac's: each asks with `reportSize`,
  keeps the last `TextSizeEvent` of its layer, and is laid out again
  when it changes, with the estimate until the first report and on a
  display that does not report
  ([widgets](docs/widgets.md#text-is-measured-by-the-display)).

### Added

- `Bench.advance(cluster, ems)` gives a grapheme cluster an advance of
  its own in the bench's fonts, as another display's may, and
  `Bench.reportsTextSizes` stands for a display that does not report,
  so that apps' tests can check layout by measured text.

## [0.8.1] - 2026-12-29

The round-trip time, measured with a ping of the protocol, and a text
field's last edit sent before the press or key that follows it.

### Added

- `Ping` and `Pong`, with which the display measures the round-trip
  time to the app on its own clock
  ([design decision 33](docs/design-decisions.md#33-the-display-measures-the-round-trip-time-with-a-ping-of-the-protocol)).
  The sessions of both SDKs answer every ping themselves, ahead of
  their transactions, and never pass one on to an embedded app; the
  web display pings as a connection opens and after that only beside
  another message, at most every 2 seconds, never on an idle
  connection, to spare a mobile network's radio, and its debug overlay
  shows the
  latest round trip and the median of the last 5, as `RTT: 42 ms
  (median 40 ms)`, or `RTT: —` for an app that does not answer.
  `Session::take_message` and `takeMessage` may now return more than
  one message in a row: call them until they return none.

### Fixed

- The web display reports an edit of a text field before a press or a
  key that comes after it, which it sends at once, rather than at its
  next frame, after them. A tap that closed a note right after typing
  removed the field before its last change arrived, and the characters
  typed last were lost.

## [0.8.0] - 2026-12-29

No change to the library: released with WireOS 0.8.0, whose apps have
unified settings.

## [0.7.2] - 2026-12-29

Frosted glass, with a backdrop blur, and gloss as widgets; a rich text
field keeps its selection while a toolbar is tapped, in WebKit too.

### Added

- `backdrop_blur`, a layer property for frosted glass: the display
  blurs what is drawn beneath the layer, other apps' layers included,
  and shows it inside the layer's frame, under its background. The
  radius goes up to 100 logical pixels and animates; the display
  shrinks the region before blurring it, so a large radius costs no
  more than a small one, and blurs at most 16 backdrops a frame. Both
  renderers draw it, and the web display names the feature
  `backdrop-blur` ([design decision 32](docs/design-decisions.md#32-frosted-glass-blurs-the-backdrop-not-the-subtree),
  [backdrop-blur.md](docs/backdrop-blur.md)).
- `frosted()`, the style of frosted glass: a backdrop blur under a
  translucent tint, for panels and menus over other content.
- `Gloss`, the glass of WireOS's launcher icons in the library: a face
  under a lens, a lighter edge, a dome whose highlight follows a
  hovering pointer, and a band of light that sweeps across every half
  minute, lit from straight above at rest so that a centered glyph looks
  centered. A `Button` made with `gloss`, also in TSX, is under it. The
  widget reference says to use gloss on at most one widget on a screen.

### Fixed

- A rich text field keeps its selection while a toolbar on the canvas
  is tapped, in WebKit too: there a tap took the selection out of the
  field before the field lost the focus, until the field had been
  touched once, and the command went to the start of the text, as on
  an iPad. The field keeps the selection as it changes, and puts it
  back for a command whenever it is not in the field.
- A list item that a rich text field nests or takes out of a nested
  list keeps its kind, dashed or checklist, and a checklist item its
  check; the browser made it bulleted and unchecked.
- A rich text field reports a list it marks anew, such as a dashed list
  made bulleted with the toolbar or a shortcut: no input event did, and
  the app kept the list as it was.
- In TypeScript, an app made of views makes its widgets follow its view
  once the messages of an event are handled, not after each: a button
  that one message hid and the next showed again lost its press, as in
  Notes, where a second tap on the toolbar did nothing while the note
  had not the focus back. An `ImperativeApp` may handle them all with
  `updateAll`.

## [0.7.1] - 2026-12-29

A scroll view can be held where it is.

### Added

- `ScrollView`'s `held`, and `held` on `Scroll` in TSX: a held view
  keeps its content where it is, and leaves a drag over it, even one
  that began before the hold, to the content's widgets, as a long
  press that starts a selection needs.

## [0.7.0] - 2026-12-29

Text fields, plain and rich, that the display edits with its own
controls; views in TSX; where the user is, in the capabilities; and
rounded buttons.

### Added

- Apple Notes' keyboard shortcuts in a rich text field of the web
  display, with Command on Apple's platforms and Control elsewhere:
  bold, italic, underline, title, heading, subheading, body,
  monospaced, the three lists and the checklist, checking an item,
  indenting and outdenting, also with Tab in a list, and moving a list
  item up or down. The display handles them itself, and the app is not
  sent their keys.
- A line of rich text on which `- `, `* `, or `1. ` is typed at the
  start becomes a dashed, bulleted, or numbered list, as in Apple
  Notes.
- TSX in the TypeScript library: `viewwire/jsx-runtime`, for
  `"jsxImportSource": "viewwire"`, and `viewwire/jsx`, a component for
  each widget and `Widget` for any other, which take the options of
  `element` and a grid's `cell` as props. `views<Msg>()` gives them
  typed with an app's messages, so that TSX checks what a view sends.
- Text fields in the protocol: the layer property `text_field` makes a
  layer a field that the display edits with its platform's own
  control, single line, multi-line, or rich text in Markdown, with the
  value the app sets in a revision; `TextFieldEvent` reports changes,
  focus, and submits, and `EditTextField` applies a format or undo
  command to rich text. Displays that do it name the feature
  `text-fields`. Rust code that builds `LayerProperties` must give the
  new field.
- Text fields in the Rust SDK: `Props::text_field`,
  `SceneGraphApp::text_field` with a `TextFieldEvent`,
  `SceneProxy::edit_text_field`, and `Embedded::text_field`, which
  passes an event on to an embedded app that owns the field and keeps
  the focus where the display put it. `RemoteApp` passes events and
  commands on for its process's layers only.
- The web display edits text fields with the browser's own controls,
  an `<input>` for a single line and a `<textarea>` for more, placed
  over each field's layer with its transform, clipped to the layer
  that clips it, and styled with the field's font, color, alignment,
  and padding, so that input methods, the clipboard, spell checking,
  right-to-left text, and soft keyboards work as they do in any page.
  It sends a change at most once a frame. Keys typed into a control
  are its own, but for Escape, Tab, and shortcuts it does not use.
- `TextField` in the TypeScript library: text that the user edits in
  the display's own control, in one line, in lines that wrap, or as
  rich text in Markdown, which sends `onChange`, `onSubmit`, and
  `onFocus`, keeps the app's text, and drops typing into text the app
  has replaced. `Commands.focusField` and `Commands.editField`, with a
  `FieldId`, focus a field and format rich text. `Props.textField`,
  `SceneGraphApp.textField`, `SceneProxy.editTextField`, and
  `TextField` in `viewwire/jsx` too. `Bench` types into fields with
  `typeInto`, `submit`, and `blurField`.
- Rich text fields in the web display: a `contenteditable` element
  that the display builds from the field's Markdown with
  `createElement` and text nodes only, reads back into Markdown after
  each edit, and changes with the browser's own editing commands, of
  a fixed list that inserts no markup, for `EditTextField`. Each line
  of the Markdown is a block: titles, headings, code, bulleted (`*`),
  dashed (`-`), and numbered lists, checklists, whose box a press
  checks, and bold, italic, strikethrough, and `<u>` underline. Pasted
  and dropped content comes in as plain text. A list made next to one
  of another marker keeps its marker, a list item made a heading
  leaves its list, and a checklist item that Enter starts is
  unchecked.
- Design decision 31: text fields are edited by the display's own
  controls, which answers open questions 6 and 11.
- A `TextField` whose view changes its kind is shown as that kind.
- An app made of views hears the capabilities, where the user is
  among them, through its `capabilitiesChanged`.
- Where the user is, in the capabilities: the display's IANA time
  zone, the user's locale as a BCP 47 tag, the first day of the week,
  and the hour cycle, 12 or 24, each left empty when the display does
  not know it. The web display reads them from `Intl`.
  `Capabilities.region` in TypeScript, and the fields of the same names
  in Rust, where code that builds `Capabilities` must give them.

### Changed

- A `Button` is a rounded rectangle by default, with corners of
  `BUTTON_CORNER_RADIUS`, 8; the option and prop `cornerRadius` and
  `ButtonMut.setCornerRadius` change it, 0 for square corners, and a
  style that names a corner radius still wins.

## [0.6.0] - 2026-12-29

Pointer events carry every button, the modifiers, and the wheel, the
display draws box drawing to the cell, and it names the modifier of the
platform's shortcuts.

### Added

- The modifier of the platform's shortcuts: `Capabilities` carry
  `shortcut_modifier`, Meta (Command) on macOS, iOS, and iPadOS and
  Control elsewhere, so that an app can offer Cmd++ on a Mac and Ctrl++
  elsewhere. A display that does not say has Control.
  `Capabilities::shortcut_modifier` in the Rust SDK and
  `shortcutModifier` in the TypeScript library read it. Rust code that
  builds `Capabilities` must give the new field.
- The web display says Meta for shortcuts on macOS, iOS, and iPadOS,
  and sends Cmd with `+`, `=`, `-`, `_`, and `0` to the app instead of
  leaving it to the browser; it still keeps the browser from zooming
  on them.

- The height of a cell of fixed-pitch text: a `Text` with a cell width
  may give `cell_height`, the line box of its cells, with the font
  centered in it. The field is new; an older display ignores it and
  uses the font's line box. `Text::cell_height` in the Rust SDK and
  `cellHeight` in the TypeScript library set it, and the feature
  `box-drawing` says that a display honors it.
- Box drawing (U+2500 to U+257F), block elements (U+2580 to U+259F), and
  Braille patterns (U+2800 to U+28FF) in fixed-pitch text are drawn by
  the display
  ([design decision 29](docs/design-decisions.md#29-the-display-draws-box-drawing-blocks-and-braille-to-the-cells-edges)) as shapes that fill the cell, so that the lines of a box
  meet across rows and columns, where the font's glyphs left gaps of a
  pixel or two between rows. The geometry, in the display core
  (`viewwire_display::box_drawing`) for every display to share, follows
  Ghostty's. An older display draws the font's glyphs, as before. The web
  display names the feature `box-drawing`.
- Pointer buttons, modifiers, and the wheel in the protocol. A
  `PointerEvent` now carries `button`, the button that went down or up,
  numbered as the W3C numbers them; `buttons`, those held; and `shift`,
  `control`, `alt`, and `meta`. The primary button still goes down and
  up with `PHASE_DOWN` and `PHASE_UP`; any other button with the new
  phases `PHASE_BUTTON_DOWN` and `PHASE_BUTTON_UP`, so that an app built
  before them, which ignores phases it does not know, does not take a
  right click for a press. A layer that sets `wheel_events` is sent
  `WheelEvent`s, a new message of the `oneof`, with the deltas, their
  unit, and the modifiers, instead of the display moving gesture values
  with the wheel; one that sets `suppress_context_menu` keeps the
  display's platform from showing its context menu over it. An older
  display ignores both properties and sends none of the new fields; an
  older app ignores the fields and the message. The features are
  `pointer-buttons` and `wheel-events`. `Props::suppress_context_menu`
  and `Props::wheel_events` in the Rust SDK and `suppressContextMenu`
  and `wheelEvents` in the TypeScript library set the properties.
- The web display reports every mouse button, the buttons held, and the
  modifiers with each pointer event; cancels the default action of a
  button that goes down, so that the middle button does not start
  autoscrolling; sends wheel events, added up to one a frame and held
  back while the connection is backed up, to layers that ask, Control
  with the wheel, a trackpad's pinch, included; and keeps the browser's
  context menu away over layers that suppress it.
- The Rust SDK passes on pointer buttons, modifiers, and wheels. A
  `PointerEvent` has `button`, `buttons`, `shift`, `control`, `alt`, and
  `meta`, and the phases `ButtonDown` and `ButtonUp`; `button` names the
  buttons. `SceneGraphApp::wheel` receives a `WheelEvent`.
  `Embedded::wheel` passes one to an embedded app only if the layer that
  asked is the app's, and `RemoteApp` passes buttons, modifiers, and
  wheels over its app's layers on to its process. Code that builds a
  `PointerEvent` itself can use `PointerEvent::new`.
- The TypeScript library passes on pointer buttons, modifiers, and
  wheels. A `PointerEvent` has `button`, `buttons`, and the modifiers,
  and the phases `"buttonDown"` and `"buttonUp"`; `PointerButton` names
  the buttons. `SceneGraphApp.wheel` receives a `WheelEvent`, and a
  widget's `wheel` method one over its layers that set `wheelEvents`, in
  its own coordinates. A `WidgetPointer` has `buttons` and the
  modifiers; widgets hear the primary button only, as before. Code that
  builds a `PointerEvent` itself must now give the new fields.
  `Bench.button` presses other buttons, `Bench.wheel` turns a wheel as
  the display does, sending it to a layer that asks or moving gesture
  values, and `Bench.contextMenuSuppressed` says where the menu is the
  app's; `Bench.pointer` takes the modifiers.
- [Design decision 30](docs/design-decisions.md#30-pointer-events-carry-every-button-and-the-modifiers-and-a-layer-may-take-the-wheel)
  records how buttons, modifiers, the wheel, and the context menu reach
  the app, and why.
- A pointer event's button is checked against its phase only for the
  phases the receiver knows, so a newer display may give a button to a
  phase it adds.

## [0.5.1] - 2026-12-28

The display says what it has when a session opens, with the metrics of
its fonts; text can be laid out on a grid of cells for terminals; and a
text's size can be reported to its app.

### Added

- The display's capabilities in the protocol
  ([design decision 26](docs/design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)):
  right after the first `Viewport`, and again when any of it changes, the
  display sends `Capabilities`: the features it supports, by name, its
  pixels of the screen per logical pixel, the physical density of its
  screen if it knows it,
  and the metrics of its fonts for the generic families. Named features
  are how the protocol is versioned, with no version number, which
  settles open question 10.
- [Fonts and text measurement](docs/font-rendering.md): the problem,
  the options considered, which were adopted and why the others were
  not, and measurements of the web display.
  The message is a new field of a `oneof`, which an older app ignores;
  an app that hears none from an older display assumes no feature.
- Fixed-pitch text
  ([design decision 27](docs/design-decisions.md#27-monospaced-text-is-placed-on-a-grid-of-cells-by-the-display)):
  a `Text` may give `cell_width`, and the display then places each
  grapheme cluster at a multiple of it, two cells for a wide character,
  whatever font each glyph comes from, centering a narrower glyph and
  condensing a wider one, so that box drawing and CJK from fallback fonts
  stay on a terminal's grid. The field is new, and an older display
  ignores it and lays the text out with the font's own advances; the
  feature `fixed-pitch-text` says that a display has it. `Text::cell_width`
  in the Rust SDK and `cellWidth` in the TypeScript library set it.
- Text size reports
  ([design decision 28](docs/design-decisions.md#28-the-display-reports-the-size-of-text-that-asks-for-it)):
  text that sets `report_size` asks the display for the size it takes,
  and the display sends a `TextSizeEvent` with the width, the height, and
  the baseline once it has laid the text out and again whenever that size
  changes. Other text costs no traffic back. Both additions are new
  fields, which an older display or app ignores; the feature
  `text-size-reports` says that a display has them.
- Capabilities from the web display: the feature names it supports, a
  ratio of 2 pixels of the screen to a logical pixel, which it always
  draws at, whatever the browser's devicePixelRatio, no physical density,
  since a browser does not expose one and a CSS inch is 96 CSS pixels
  whatever the screen, and the metrics of `sans-serif`, `serif`, and
  `monospace`, measured with a 2D canvas. It sends them again when its
  window is resized, if they changed.
- Fixed-pitch text in the web display: each grapheme cluster is drawn in
  its cells with a `fillText` of its own, centered, or condensed if it is
  wider, so that box drawing, block elements, arrows, and CJK from
  fallback fonts stay on the grid.
- Text size reports from the web display: in each frame it measures the
  text that asks and changed with a 2D canvas, as it rasterizes it, and
  reports the sizes that differ; after a change of capabilities it
  measures all of it again.
- The capabilities and text sizes in the Rust SDK:
  `SceneProxy::capabilities`, with `Capabilities::has` for a feature
  named in `feature`, `font`, and `logical_pixels_per_inch`;
  `SceneGraphApp::capabilities_changed`; `Text::report_size` and
  `SceneGraphApp::text_size`, with a `TextSizeEvent`. `Embedded` tells
  its app of a change of capabilities with `capabilities_changed` and
  passes it the sizes of its own text with `text_size`; `RemoteApp`
  sends the capabilities right after the viewport, again when they
  change, and the sizes of the remote app's layers only.
- The capabilities and text sizes in the TypeScript library:
  `SceneProxy.capabilities`, a `Capabilities` with `has`, `font`, and
  `logicalPixelsPerInch`, the names in `Feature`, and
  `SceneGraphApp.capabilitiesChanged`; `reportSize` on a text and
  `SceneGraphApp.textSize`. A widget hears the size of its own layers'
  text in its `textSize` method; `Cx.capabilities` and
  `ImperativeApp.capabilitiesChanged` give an app the capabilities, and
  a change of them has every widget measured again. `Bench` tells the
  app it has every feature and simple fonts, reports text sizes as it
  syncs, and has `capabilities` to try other ones.

## [0.5.0] - 2026-12-27

Apps get keyboard input: key events with W3C names and the text they
enter, sent to the layer that has the keyboard focus.

### Added

- Keyboard input in the protocol
  ([design decision 25](docs/design-decisions.md#25-keys-are-reported-with-their-w3c-names-and-their-text-to-the-layer-with-the-keyboard-focus)):
  the operation `SetKeyboardFocus` gives a layer the keyboard focus, and
  while a layer has it the display sends a `KeyEvent` for each key that
  goes down or up, with the W3C `code` and `key`, the modifiers, `repeat`,
  and the text the press enters. The protocol has no version number to
  raise (open question 10, since settled by
  [design decision 26](docs/design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)):
  both additions are new fields of a `oneof`, which an older display or
  app ignores, so an app that asks for the focus gets no keys from an
  older display, and an older app never asks.
- Keys in the web display: while a layer has the keyboard focus, keys
  pressed on the page are sent to the app and their default action in the
  browser is cancelled. Keys pressed with Meta, F5, F11, F12, and keys an
  input method composes with stay the browser's; without the focus, all
  do ([protocol](docs/protocol.md#the-web-displays-keys)).
- Keys in the TypeScript library: `SceneProxy.setKeyboardFocus` and
  `SceneGraphApp.key` at the layer level, a `key` method for widgets,
  and the widget `Keys`, which takes the focus and sends an app made of
  views a message for each key. `Bench` has `key` and `type`, which send
  keys only while a layer has the focus, as the display does
  ([The SDK](docs/sdk.md#keys)).
- Keys at the layer level, in `viewwire-sdk`:
  `SceneProxy::set_keyboard_focus`, `SceneGraphApp::key`, and `KeyEvent`,
  which a `Session` validates and whose `Debug` output leaves out what
  was typed. An app embedded in another only asks for the focus: its
  host reads `Embedded::keyboard_focus`, gives the focus to the app it
  lets the user type into, and passes the keys on with `Embedded::key`;
  `RemoteApp` forwards both for an app in another process, for its own
  layers only.

### Changed

- Open question 1, on drawing inside a layer, leans to a shape layer,
  with SVG parsed into shapes by the SDK.

## [0.4.0] - 2026-12-27

Widgets and everything above them are written in TypeScript, in `ts/`;
the Rust library ends at the layer level.

### Added

- The layer level of the app-side library in TypeScript, in `ts/`, ported
  from `viewwire-sdk`: `SceneProxy` with properties, animations, looks,
  and gesture values, `Session`, `SceneGraphApp`, and `serveOnStdin`,
  which runs an app on the socket that is its standard input, on Bun or
  Node.
- The core of the widgets in TypeScript, ported from `viewwire-sdk`: the
  widget tree `Widgets` with layout, layout transitions, item effects,
  and pointer input, `Stack`, `Row`, `Column`, `Spacer`, `Label`, and
  `Button`, `Press`, `Commands`, and `ImperativeApp` with
  `ImperativeAdapter`.
- The other widgets in TypeScript: `Grid` with `Cell`, `Image`, `Slider`,
  `Toggle`, `ScrollView`, `Layers`, and `Particles`, and `Drag`. Only
  `AppView`, `Embed`, and the widgets of remote apps are not ported.
- Views in TypeScript: an `App` has an `update` and a `view`, and
  `serveOnStdin(app)` runs it. A widget's constructor is its view, and
  `element` gives it children, a sizing, a style, and transitions; an
  array of views, `undefined`, and `false` are views too, `Keyed` keeps
  widgets by key, and `Cell.with` puts a view in a cell of a grid. A
  view that would send a message its app does not take is a type error,
  and `unreachable` makes a `switch` that misses a kind of message one.
- The scene that the TypeScript tests draw with describes a gradient by
  the color of its first stop, by how it is blended, by where it runs,
  and by how many stops it has, and describes the images drawn
  offscreen, each with its opacity and its lens. The pointer of the
  `Bench` can be cancelled, can leave, and can be one of several, and
  its viewport can change size.
- `connectDescriptor` in TypeScript opens a stream on any socket the
  process inherited, on Bun or Node, as `serveOnStdin` does on standard
  input, so that a library with a connection of its own needs no
  runtime's modules.
- An app in TypeScript can show what happens outside the display, such
  as a message on a connection of its own, without waiting for input:
  `App.connect` gives an app made of views a function that sends it a
  message at any time, and `SceneGraphApp.onWake` gives an app of layers
  one that has it ticked immediately. The `Bench` of `viewwire/testing`
  shows such a message as soon as it is sent.
- [The SDK: writing an app](docs/sdk.md), the guide to the TypeScript
  library, and the [widget reference](docs/widget-reference.md)
  rewritten for it; a test fails unless every TypeScript code block they
  show is an example in `ts/test/docs` that compiles.

### Changed

- `scripts/build-web.sh` uses `VIEWWIRE_BUILD_ID` from the environment
  as the display's build ID when it is set, so that a system the display
  is built into can have it show the system's version.

### Fixed

- In TypeScript, an app made of views that has a property called `start`
  is run as one, not as an app of layers; an object that could be either,
  and an `ImperativeApp` without its `ImperativeAdapter`, are refused with
  an error that says so.
- In TypeScript, `Widgets.add` refuses a widget that is in a tree already,
  where it made a second node that shared the state and the layers of the
  first.
- In TypeScript, `Widgets.setChildren` refuses a cycle before it changes
  anything, where it left parent links that looped and the next layout
  never ended.
- In TypeScript, a transition is validated when it is given, wherever it
  is kept for later: `Widgets.setLayoutTransition`, the `animate` of
  `element`, `Commands.glideTo`, and the methods of sliders, toggles,
  scroll views, buttons, and labels that take one. A bad one used to fail
  in a later layout, or after the widget had already changed.
- In TypeScript, a widget that was removed while a pointer left others is
  not notified that the pointer left it, which threw.
- In TypeScript, a widget that is laid out or given an event from inside
  one of its own methods throws "a widget is laid out inside itself" or "a
  widget handles an event inside itself", as the Rust library panics,
  where it was called again with its state half changed.
- In TypeScript, a widget that is laid out or given an event from inside
  one of its own methods throws "a widget is laid out inside itself" or "a
  widget handles an event inside itself", as the Rust library panics,
  where it was called again with its state half changed.
- In TypeScript, an interval from `tickInterval` that is NaN, negative, or
  infinite is an error, which ends an app that is served, and one longer
  than a timer can wait is shortened to that: each used to become a timer
  that fired every millisecond.
- In TypeScript, `serve` sends the first transaction also when the stream
  delivers the viewport before `connect` has returned; it was taken and
  never written.
- In TypeScript, a message from the display in which a known field carries
  another wire type than the protocol declares is dropped as a decode
  error, as prost drops it; protobuf-es read the field by its declared
  type and the rest from the wrong place. Unknown fields are still
  skipped, and groups are refused.
- In TypeScript, an app made of views receives its viewport before
  `connect` and so before the messages sent while it connects, and what
  those messages asked to scroll is scrolled in the first view. A message
  from outside the display that is still queued is handled before a later
  message of a widget and before a change of the viewport, and without
  anything to wake, `ViewAdapter.tickInterval` requests a tick immediately
  while one is queued.
- In TypeScript, a `WidgetView` whose `makeWidget` makes a widget of
  another class than its own is reconciled with that widget, where the
  first reconciliation threw.
- In TypeScript, what `element`, `Keyed`, and `Cell.with` return is
  frozen, with the options and the arrays of views given to them: an app
  that mutated a view it had already returned, such as by appending to an
  array of children it kept, broke reconciliation silently, and now gets a
  `TypeError`. The guide says that a view is immutable.
- In TypeScript, a slider keeps and compares its value in single
  precision, as the protocol carries it, so setting the value the display
  just reported, such as 0.3, sends nothing; `Slider.value` returns that
  number. A scroll view computes its offset from a gesture in single
  precision, which gives 210 where it gave 209.9999964.
- In TypeScript, a `Layers` widget whose described layers the app replaced
  by hand throws when a view describes other layers, as the Rust library
  panics; it restyled or removed the app's own layers instead.
- In TypeScript, a `Look`, the bindings, snap points, and transition of a
  `GestureValue`, and `Keyframes` keep frozen copies of what they are made
  of, so that mutating the objects afterwards cannot bypass the validation
  done when they were given.
- In TypeScript, `Particles` computes where its particles rest, drift, and
  burst to step by step in single precision, which gives the numbers of
  the Rust library; computed in double precision, they could differ by one
  step.

### Removed

- The Rust widgets: the module `viewwire_sdk::widgets`, with the widget
  tree `Widgets`, layout, `Style`, every widget, `Press`, `Drag`,
  `GridLayout`, views, `App`, `ImperativeApp`, their adapters, `Commands`,
  and `AppView`, and `viewwire_sdk::App` at the crate's root. Widgets and
  everything above them are in the TypeScript package `viewwire`, which
  the Rust ones were ported to and audited against. `viewwire-sdk` keeps
  the layer level: `SceneProxy`, `SceneGraphApp`, `Session`, `serve`,
  `stream`, `Embedded`, and `RemoteApp`. `AppView` has no replacement: a
  host embeds an app in a layer with `Embedded`.
- `viewwire_sdk::IntoSceneGraphApp`: `Session::new`, `Embedded::start`,
  `serve::serve`, and `serve::serve_on_stdin` take a
  `Box<dyn SceneGraphApp>`, which is what a caller without widgets
  already passed.

## [0.3.0] - 2026-12-26

Apps can run as processes of their own, and the demo server, its
launcher, and the example apps moved to repositories of their own. From
this version on, ViewWire carries the version of the whole system
([WireOS's design decision 13](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)),
which is why this is not 0.2.4.

### Changed

- `AppView` takes the type of its host's messages, `AppView<M>`.
- The demo server, its launcher, and the example apps moved out of this
  repository, each app now running as a process of its own: the server and
  the launcher to [wireos](https://github.com/wireos-dev/wireos), the calculator to
  [builtin-apps](https://github.com/wireos-dev/builtin-apps), and the
  cards, the controls, and the list to
  [demo-apps](https://github.com/wireos-dev/demo-apps).
  `scripts/screenshots.py` moved to `wireos` with them.

### Added

- An app can end by itself (`SceneGraphApp::finished`), and
  `AppView::on_exit` tells its host.
- `viewwire_sdk::stream` carries the protocol over a byte stream, such as
  a Unix domain socket, with length-prefixed messages.
- `viewwire_sdk::serve` runs an app as a process of its own, for a host
  at the other end of its standard input.
- `RemoteApp` shows an app that runs in another process, embedded like
  any other app, and confines it to the layers it created (design
  decision 24).

## [0.2.3] - 2026-12-24

Layout widgets animate their children, scroll views stretch at their
ends, and every widget has a view.

### Added

- A layout widget slides its children: `.animate(transition)` on the
  view of a column, a row, a grid, or a stack makes the frames of the
  children it places change with that transition when one is added,
  removed, or resized, and widgets inside it without a transition of
  their own do the same. `Widgets::set_layout_transition` sets it for an
  app that changes its widgets itself. A child's first frame, and every
  frame when the viewport changes, is still set at once
  (design decision 20).
- A layout widget lets its children enter and leave:
  `.items_enter_from(style)` and `.items_exit_to(style)` on its view,
  or `Widgets::set_item_effects`, make a child added later fade or grow
  in, and a removed child leave before its layers go, on an item layer
  that the layout widget keeps around each child.
- `Image` and `Layers` are views, so every widget is: an app made of
  views describes an image by its path, and the layers of a `Layers`
  widget by their properties, `Layers::new().layer(props)`.
- An app made of views scrolls a scroll view with a command:
  `commands.scroll_to(id, offset)`, or
  `commands.glide_to(id, offset, transition)`, which lets the display
  move the content there. The command names the view by a `ScrollId`
  that the app made and gave it with `ScrollView::id`. The widget has
  `glide_to` too, and `Widgets::find` finds a widget by what it holds.
- A widget's own layers can keep up with its frame when a layout widget
  animates it: `LayoutCx::set_frame` changes a layer's frame the way the
  widget's own frame changes in the layout pass, and
  `LayoutCx::transition` tells how.
- Rubber banding on the display: a gesture value with `rubber_band`, a
  new field of `SetGestureValue`, can be pulled beyond its ends, ever
  less the further the pointer goes, and springs back when released; a
  fling that reaches an end bounces. The app still hears only values
  from 0 to 1 (design decision 23).
- A scroll view stretches at its ends: content dragged beyond one
  follows ever less and springs back, and a fling that reaches an end
  bounces, as long as there is something to scroll.
- The List demo shows animated layout: a tap removes a row, which
  shrinks away while the rows below slide up, and Add puts a new row at
  the top, which grows in, and glides the list back to the top to show
  it.
- The launcher keeps the cards, the controls, and the list in a folder,
  Demo, as on a tablet: tapping its icon opens a panel with their icons
  over the dimmed home screen, and a tap outside closes it. The
  calculator's icon shows the four operators.
- The web display shows a message over the scene while its connection
  is lost, and dims the scene, which stays on screen but does not
  respond; the message goes when the display has connected again.

### Changed

- The glass over the launcher's icons bulges less: its lens magnifies
  the middle of an icon by a quarter instead of two thirds.
- A `GestureEvent` also carries `span`, the length of the value's track
  in logical pixels when the display computed the value. This breaks the
  protocol.

### Fixed

- A child that leaves a layout widget is drawn where it was among its
  siblings while its exit plays, instead of under all of them.
- A scroll view whose content grows or shrinks while a gesture event is
  on its way keeps its place: it used to read the event's value along
  the new range, and the content jumped at the next change.

## [0.2.2] - 2026-12-24

The viewer is renamed the display, in the code, the protocol, and the
documents.

### Changed

- The program on the user's device is now called the **display**, not
  the viewer (design decision 22): the crate `viewwire-viewer` is
  `viewwire-display`, the protocol's envelopes are `AppToDisplay` and
  `DisplayToApp`, and `web/viewer.css` is `web/display.css`. The
  hardware is called a screen. Entries below keep the old name.

## [0.2.1] - 2026-12-24

Views: apps describe their widgets for their state, and the framework
changes only what differs; updates ask for commands such as timers, and
animated views glide knobs and colors on the viewer.

### Added

- Views: an app that implements `App` describes its widgets for its
  state in `view`, and after every message the widgets are reconciled
  with the new description, changing only what differs (design decision
  16). Labels, buttons, sliders, toggles, scroll views, stacks, rows,
  columns, grids, and spacers are views; tuples, `Vec`, `Option`, and `AnyView` combine
  them, and `Cell::with` puts a view in a cell of a grid. `Keyed` keeps
  each view's widgets by key when views are reordered, and `.animate`
  animates the changes of a view's style.
- Relative gesture values, snap points, and taps: a value that moves with
  the pointer from where it is, settles on the nearest snap point when
  released, or moves to the next on a tap, with a transition (design
  decision 13). The SDK sets them with `GestureValue::relative`,
  `snap_points`, `tap_to_next_snap_point`, and `transition`.
- `clips_children` on a layer clips its descendants to its frame and
  rounded corners, in drawing and in hit testing, and flattens them into
  its plane (design decision 14). The SDK sets it with
  `Props::clips_children` and `Style::clips_children`.
- Momentum and the wheel for gesture values: a value released while it
  moves coasts on, slowing down at a deceleration rate, and a wheel over
  its handle moves it (design decision 15). The SDK sets them with
  `GestureValue::momentum` and `GestureValue::wheel`.
- `ScrollView`, which clips its child and scrolls it along one axis on the
  viewer, with a drag, a fling, or the wheel.
- A List demo app: a long list of rows in a scroll view.

### Changed

- `Toggle` flips on the viewer as soon as it is tapped, and its knob can
  be dragged across; the app hears where it settled.
- The Controls app has a toggle that inverts the color.
- The launcher, calculator, 3D cards, Controls, and List apps are
  written as views of their state.
- The functions given to `Slider::on_change` and `Toggle::on_change` must
  be `Sync`, since a slider or a toggle is now also a view, which is
  copied into its widget.
- `AppView::running(start)` is a view that runs an app while it is
  shown, and `Particles` is a view whose particles burst and gather back
  as `scattered` changes.
- The Controls app has a Reset button: the knobs glide back to where they
  started, and the swatch's color with them.
- `.animate` on a slider's view glides its knob to a value the app sets,
  through `WidgetView::reconcile_widget_animated`, which a widget with
  values of its own can implement. Labels, buttons, toggles, and sliders
  change their own colors with it too, and a toggle's knob slides with
  it.
- `.enter_from(style)` on a view: a widget that is built animates from
  `style` to its own, so that it can grow or fade in.
- Commands: an `App`'s `update` is given `Commands`, with which it asks
  for work outside its state; `commands.after(delay, message)` sends the
  app a message later (design decision 18). `App::viewport_changed`
  tells an app its viewport, and a test can set the viewport with
  `SceneProxy::set_viewport`.
- The app traits are named after how an app is written (design decision
  17): `App` is now `SceneGraphApp`, the lowest level, written with
  layers; `WidgetApp` is `ImperativeApp`, and `AppAdapter` is
  `ImperativeAdapter`; and `App` is the trait for apps written as views.
  `Session::new`, `Embedded::start`, and `AppView::start` take an `App`
  directly.

## [0.2.0] - 2026-12-24

Basic widgets: apps are built from a widget tree with layout and input,
and the viewer responds to presses and drags by itself, without a round
trip to the app.

### Added

- `SetLooks`, hover and pressed looks: values a layer shows by itself
  while a pointer is over it or pressing it, faded in and out by the
  viewer without a round trip to the app (design decision 11). The SDK
  sets them with `SceneProxy::set_looks` and `Look`, and `Button` shows
  its pressed background through one.
- `SetGestureValue`, gesture values: numbers from 0 to 1 that the viewer
  drags by itself while a pointer drags on a layer, with bindings that
  make other layers follow, reported to the app with `GestureEvent`
  (design decision 12). The SDK sets them with
  `SceneProxy::set_gesture_value` and `GestureValue`, and hears them with
  `App::gesture` and `Widget::gesture`; `Slider`'s knob follows the finger
  through one.
- The web viewer reloads its page when it connects to a server that
  offers another build of it, so that a page left open across an update
  does not keep running a viewer that ignores what the app now sends.
  The debug overlay and the console show which build runs.
- A Controls app in the demo launcher, whose sliders mix a color: the
  knobs follow the finger on the viewer, and the swatch follows a round
  trip later.
- Widgets, which apps are built from instead of layers
  (`docs/widgets.md`). `Widgets` holds an app's widgets as a tree that is
  part of the scene graph, lays them out in one pass, passes pointer
  events to them with capture, interception, and hover, and returns the
  messages they send. The first widgets are `Stack`, `Row`, `Column`,
  `Grid`, `Spacer`, `Label`, `Image`, `Button`, `AppView`, which runs
  another app, and `Layers`, whose layers the app makes itself; every
  widget has a `Style`. Widgets can be ticked and hear when they are
  removed. An app made of widgets implements `WidgetApp`, which
  `AppAdapter` runs as an `App`.
- `pointer_transparent`, a layer property that lets presses pass through
  the layer itself to the layers beneath it, while its children are still
  hit.
- `Slider`, a widget for choosing a value by dragging a knob, and `Drag`,
  which follows a drag past a small slop for any widget that can be
  dragged.
- `Toggle`, a switch that flips when tapped.
- `cargo run --release -p viewwire-sdk --example perf` measures what
  scenes of 100 to 10,000 layers cost: the size of the messages, and the
  time the app and the viewer core take for each step.
- `scripts/screenshots.py` draws scenes of the demo in headless Chrome
  with a clock that moves only when told, so the pixels are the same
  every time, and compares WebGPU with WebGL 2, and a baseline revision
  with the working tree.

### Changed

- When the GPU is reset, the web viewer sets its renderer up again on the
  same canvas, with the same API, and draws again, instead of asking for
  the page to be reloaded.
- The `viewwire-app` crate is renamed `viewwire-sdk`: it is the framework
  that apps are written with, not an app.
- `Ui` in `viewwire-sdk` is renamed `SceneProxy`, after its role: the
  app's stand-in for the viewer's scene graph.
- The calculator, the 3D cards, and the launcher are built from widgets.
- `Particles` is a widget, and presses pass through its particles.
- The web viewer always draws two device pixels per logical pixel,
  whatever the display's density or the browser's zoom, so zooming the
  page no longer changes the viewport or the size of anything on screen.
  The debug overlay shows the scale and the device pixel ratio.
- The web viewer keeps the browser from zooming the page with Ctrl and the
  mouse wheel, a trackpad pinch, or Ctrl or Cmd with plus, minus, or zero.

### Removed

- The layer-based `widgets::Button`; the widget tree's `Button` replaces
  it.

### Fixed

- WebGL 2 antialiased rounded corners narrower than a pixel, as on a
  layer scaled down, differently from WebGPU: it now measures the edge
  the same way.

### Security

- The web viewer's page sets a Content Security Policy: scripts, styles,
  and images only from the page's origin, no inline script, and Trusted
  Types. Its style and script move from `index.html` to `viewer.css` and
  `main.js`.
- The demo server refuses a WebSocket upgrade whose `Origin` is not the
  host it was sent to, so that another site cannot open a session in the
  user's name.

## [0.1.7] - 2026-12-21

Hardening from a review of the whole codebase: the viewer bounds and
clamps what an app sends, and many small fixes and tests.

### Added

- In debug builds, the app framework panics where an app sets a value the
  viewer would reject, naming it, instead of sending a transaction the
  viewer drops whole.
- When the GPU is reset, the web viewer says in its status line that the
  page must be reloaded; it used to stop drawing without a word.
- `build-web.sh` checks the wasm-bindgen CLI's version before building.

### Changed

- The viewer clamps every animated value to its valid range, so an easing
  curve that overshoots or extreme keyframes can no longer display an
  invalid opacity, color, radius, or lens. Design decision 10.
- Every number in a message must be at most 1,000,000 in magnitude, a
  viewer holds at most 50,000 layers, and setting the children of a layer
  with more than 256 ancestors is invalid. Breaking: such messages were
  accepted before.
- A layer with a subtree effect that hides its whole subtree also keeps it
  from being hit; the docs now say so.
- The demo server ends a session whose viewer stops reading for 30
  seconds, and prepares the launcher's photo with a third less memory.
- The web viewer downloads a background image that failed again, after 5
  seconds and then twice as long each time, up to 5 minutes. The demo
  server tries a failed photo download again only after 30 seconds, and
  answers at once in between.
- `Session` calls `viewport_changed` only when the size changes, as
  `Embedded` does.

### Fixed

- WebGPU stopped drawing, and WebGL left out the inner image, when a
  subtree effect was inside another.
- WebGL drew a picture larger than the GPU's texture limit as a black
  rectangle; it is now skipped.
- A light animated to face the other way made everything it lit flash
  unlit halfway.
- On phones, the canvas was taller than the visible area.
- `Ui` sent animations and children lists the viewer rejects: keyframes
  with a background image, animations with no target, and a child listed
  twice. `GridLayout` could compute negative sizes.
- On the calculator, ± before the first digit lost its sign.
- With another mouse button held, the web viewer did not report presses
  of the primary button.
- On the launcher, tapping an icon again while its app was still closing
  did nothing.

## [0.1.6] - 2026-12-21

Glass lenses through subtree effects, timelines, pointer movement, and
background images downloaded over HTTP.

### Added

- The debug overlay shows the bytes downloaded from and uploaded to the
  app per second. WebSocket framing is not counted.
- Subtree effects: a layer's `subtree_effect` draws it and its descendants
  into an offscreen image on the viewer, flattened and clipped to its frame,
  then draws the image through the effect with group opacity. The first
  effect is a lens that magnifies like a glass dome. Both web renderers draw
  images in passes of their own. Design in `docs/offscreen-subtrees.md` and
  design decision 6.
- The launcher's icons are under glass: a lens over each face, a lighter
  rim, and a band of light that sweeps across every 30 seconds, brighter
  than white on HDR displays. A mouse over an icon shines a light on it,
  coming in from the pointer's side of the icon's center: a sharp
  reflection and light focused on the far side move with it. Icons are 80%
  opaque, so the particles behind them show through.
- Timelines: `Animate` has `keyframes`, values an animation passes through
  on its way to its target, and `keyframe_easings`, a curve for each
  segment. Apps use `Keyframes` with `Ui::animate_through`. Design decision
  8.
- A launcher icon swells by a tenth and wobbles back like jelly when the
  mouse enters it.
- Opening an app bursts the launcher's particles: they fly off the screen
  over the opening app along curved paths, growing and fading, and gather
  back when the app closes. A breathing particle now fades as it grows.
- Pointer movement: `PointerEvent` has `PHASE_MOVE`, reported while a
  pointer is down or hovering, at most once per pointer per frame, and
  `PHASE_LEAVE`, when a hovering pointer leaves the drawing area. Apps see
  them as `PointerPhase::Move` and `PointerPhase::Leave`. Design decision 7;
  open question 4 asks whether the viewer should respond to input without a
  round trip.
- `DrawCommand::flatten_offscreen` places what offscreen images hold on
  screen, for tests.
- Background images: a layer's `background_image` names an image by its
  path on the origin the session came from, and the viewer downloads it
  with HTTP GET and draws it over the background color, scaled to cover the
  frame. Apps set it with `Props::background_image`. Design decision 9,
  which partly answers open question 2.
- The launcher's background is the Andromeda galaxy, darkened toward the
  edges. The demo server downloads the photo (CC0, from Wikimedia Commons)
  when it starts, scales it to 6016 pixels wide, enough for a 6K display,
  and serves it to viewers; the repository does not hold it.
- Viewers draw background images up to 8192 pixels on a side.

## [0.1.5] - 2026-12-20

A WebGPU renderer, HDR colors and highlights, and a debug overlay.

### Added

- The web viewer renders with WebGPU when the browser supports it, and
  with WebGL 2 otherwise. Both draw the same vertices with ports of the same
  shader. `renderer=webgpu` or `renderer=webgl` in the page's query string
  forces one. The console says which one draws.
- A translucent debug overlay in the web page's bottom right corner shows
  which renderer draws, why WebGPU is not used (for example, a page served
  over plain HTTP is not a secure context, and browsers offer WebGPU only to
  secure contexts), the viewport, and the frames drawn per second.
- `docs/troubleshooting.md`: why WebGPU may not be used, how to get it on
  a page served over plain HTTP, and why HDR may be off.
- HDR in the protocol: red, green, and blue may go above 1, up to 16, for
  colors brighter than SDR white; viewers that cannot show them clip to 1.
  Light no longer clamps such colors to 1. The WebGPU renderer shows them on
  HDR displays with a half-float canvas and extended tone mapping, and the
  debug overlay says whether HDR is on and, if not, why. `brighter` in
  `viewwire-sdk` scales a color's brightness.
- A light's `highlight_brightness` lets its highlight get brighter than SDR
  white on HDR displays; SDR displays draw the highlight as before.
  `Light::highlight_brightness` in `viewwire-sdk`.
- The centers of the launcher's particles are three times as bright as SDR
  white, and the cards demo's highlight four times, so they shine on HDR
  displays.

### Fixed

- The WebGL renderer multiplied gradient colors by their alpha twice, so
  translucent gradients, such as the launcher's particle halos, were drawn
  too faint.

### Changed

- CI caches the Rust build between runs, and builds the web viewer with the
  wasm-bindgen CLI as well.
- README: what ViewWire is, compared to X11.

## [0.1.4] - 2026-12-20

Gradients, additive blending, repeating animations, and glowing particles
on the launcher.

### Added

- The web page is titled "ViewWire demo" and has a favicon: three stacked
  layers. An `apple-touch-icon` PNG for iOS home screens is generated from it
  by `scripts/make-touch-icon.py`.
- Repeating animations in the protocol: `Animate` can repeat a number of
  times or forever, and autoreverse, ending at its start value. In
  `viewwire-sdk`, `Transition::plays`, `forever`, and `autoreverse`.
- Gradients in the protocol: `background_gradient`, linear or radial with up
  to 8 stops, drawn over the background color and interpolated in
  premultiplied alpha; it animates between gradients of the same form. The
  web viewer computes it per pixel, with the stops in a float texture.
  `Gradient` in `viewwire-sdk`.
- Additive blending in the protocol: `blend_mode` `add` adds a layer's own
  content to what is beneath it. `BlendMode` in `viewwire-sdk`.
- `Particles` widget in `viewwire-sdk`: glowing particles that drift and
  breathe, entirely with animations that repeat on the viewer.
- The launcher's home screen has particles behind the icons.
- `rgba` in `viewwire-sdk` builds a color with alpha.

### Changed

- `Transition`'s builders are `const fn`, so constant transitions can use
  them.

## [0.1.3] - 2026-12-20

A launcher that opens apps with a zoom transition, and rounded corners.

### Added

- `Embedded` in `viewwire-sdk` runs an app inside a layer of another app:
  the embedded app sees the layer's size as its viewport, its root goes into
  the layer, and stopping it removes every layer it created.
- Launcher app: a home screen with a grid of app icons, and a bar with a
  Home button while an app runs.
- `corner_radius` in the protocol: rounds a layer's background, text clip,
  shadow, and hit area with circular corners, limited to half the shorter
  side. The web viewer draws the corners antialiased from a signed distance
  and blurs rounded shadows in the fragment shader. `Props::corner_radius`
  in `viewwire-sdk`; the launcher icons, cards, and calculator are rounded.
- `Ui::animate_from` in `viewwire-sdk` animates from explicit start values.
- Launcher transitions: an app grows out of its icon as the home screen
  zooms past, and shrinks back into the icon on Home before it is removed.

### Changed

- The demo server always runs the launcher at `/`; the `app` query
  parameter is gone.
- The demo server checks the app's tick interval after every event, so it
  can change while the session runs.

### Removed

- The animation demo app.

## [0.1.2] - 2026-12-20

3D transforms, shadows, lighting with highlights, and a cards example.

### Added

- 3D transforms in the protocol: a layer's `transform` translates, rotates,
  and scales it in 3D about an anchor point, animated per component;
  `child_perspective` gives a layer's children a shared perspective; and
  `backface_visible` hides a layer's content when its back faces the viewer.
  Transforms compose down the tree without flattening.
- Viewer core composes transforms into 4 by 4 matrices and hit-tests by
  mapping the pointer back onto each layer's plane.
- Web viewer draws transformed layers with perspective-correct texturing,
  clips text in the fragment shader, and mipmaps text textures.
- `Transform` and the new properties in `viewwire-sdk`.
- Cards example app at `/?app=cards`: a cover flow of cards that flip over.
- Shadows and light in the protocol: a layer's `shadow` draws a blurred
  copy of its frame beneath it, in its own plane; `child_light` lights a
  layer's descendants with a directional light, shading each layer flat by
  its angle to the light. Both can be animated.
- Web viewer draws shadows analytically in the fragment shader, without a
  blur pass.
- Specular highlights: a light's `specular` and `shininess` add a white
  Blinn-Phong highlight, computed per pixel by the web viewer from the
  perspective eye, so it slides across a layer as it turns.
- A shadow is drawn only outside its layer's frame, so it does not show
  through a translucent background.
- `Shadow` and `Light` in `viewwire-sdk`. The cards example is lit, casts
  shadows, flashes a highlight as a card turns toward the light, and has
  glass cards that the cards behind show through.

## [0.1.1] - 2026-12-20

Text, pointer input, the app framework, and a calculator example.

### Added

- Text in the protocol: a layer can show a single line of text, with a font
  request (family, size, weight, italic) and horizontal and vertical
  alignment, laid out and rasterized by the viewer inside the frame. The text
  color is a separate, animatable property.
- Web viewer draws text with the browser's font rendering, cached as
  textures and tinted in the shader, sharp at the device pixel ratio.
- Viewer-to-app direction of the protocol: `ViewerToApp`, carrying `Viewport`
  (the size of the drawing area) and `PointerEvent` (pointer down, up, and
  cancel). The viewer hit-tests each pointer event against what it displays
  and reports the topmost layer.
- Web viewer reports its viewport size and pointer presses, and passes the
  page's query string on to the WebSocket URL.
- `viewwire-sdk` crate, the app-side framework: `Ui` for building and
  changing the layer tree, a transport-independent `Session` that validates
  input from the viewer, an `App` trait, `Text` and `Font`, and widgets:
  `Button` and `GridLayout`.
- Calculator example app, served at `/` by default.
- `scripts/check.sh`, which runs rustfmt, clippy for the native and
  WebAssembly targets, and all tests; a GitHub Actions workflow that runs it;
  and workspace lint settings.
- This changelog.

### Changed

- The demo server runs apps through `viewwire-sdk` sessions and selects the
  app with the `app` query parameter. The animation demo moved to
  `/?app=demo`.

## [0.1.0] - 2026-12-20

First version: the protocol, a viewer core, and a WebGL web viewer.

### Added

- Design documents: philosophy, design decisions (proto3 as the IDL), open
  questions, and the protocol description.
- Protocol version 1 schema: layers with frame, opacity, and background
  color; a layer tree built from children lists; atomic transactions; and
  property animations with delay and cubic Bezier easing.
- `viewwire-viewer`: platform-independent viewer core with validation and
  animation.
- `viewwire-web`: WebAssembly viewer rendering with WebGL 2 over a
  WebSocket, reconnecting when the connection drops.
- `viewwire-demo-server`: serves the viewer and runs an animation demo.

[Unreleased]: https://github.com/wireos-dev/viewwire/compare/v0.9.2...HEAD
[0.9.2]: https://github.com/wireos-dev/viewwire/compare/v0.9.1...v0.9.2
[0.9.1]: https://github.com/wireos-dev/viewwire/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/wireos-dev/viewwire/compare/v0.8.2...v0.9.0
[0.8.2]: https://github.com/wireos-dev/viewwire/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/wireos-dev/viewwire/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/wireos-dev/viewwire/compare/v0.7.2...v0.8.0
[0.7.2]: https://github.com/wireos-dev/viewwire/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/wireos-dev/viewwire/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/wireos-dev/viewwire/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/wireos-dev/viewwire/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/wireos-dev/viewwire/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/wireos-dev/viewwire/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/wireos-dev/viewwire/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/wireos-dev/viewwire/compare/v0.2.3...v0.3.0
[0.2.3]: https://github.com/wireos-dev/viewwire/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/wireos-dev/viewwire/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/wireos-dev/viewwire/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/wireos-dev/viewwire/compare/v0.1.7...v0.2.0
[0.1.7]: https://github.com/wireos-dev/viewwire/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/wireos-dev/viewwire/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/wireos-dev/viewwire/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/wireos-dev/viewwire/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/wireos-dev/viewwire/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/wireos-dev/viewwire/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/wireos-dev/viewwire/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/wireos-dev/viewwire/releases/tag/v0.1.0
