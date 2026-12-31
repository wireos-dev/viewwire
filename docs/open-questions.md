# ViewWire Open Questions

This document lists design questions that have been raised but not decided.
When a question is settled, record the outcome in
[design-decisions.md](design-decisions.md) and remove the question from this
file.

Each question is numbered and dated with the day it was raised.

## 1. How does an app describe custom drawing inside a layer?

**Raised:** 2026-12-20

### Question

The protocol can fill a layer with a solid color or a gradient
([design decision 3](design-decisions.md#3-gradients-and-additive-blending-are-layer-properties))
and draw a line of text in it. Real UIs need arbitrary vector content:
paths, strokes, icons, and gradients along them. How should an app describe
what is drawn inside a layer?

One idea is a small functional drawing language in the spirit of PostScript,
sent to the display and evaluated there. It must be much less powerful than
JavaScript, so that it cannot become a security problem.

### Why this is hard

The philosophy states that the display treats the layer stream as data to
draw, never as code to execute (principle 6), and lists executing
app-supplied code on the device as a non-goal. A drawing language sits
exactly on that line. The question is how much expressiveness can be added
before "data" becomes "code".

Properties any answer needs:

- **Bounded cost.** The display must be able to bound the time and memory a
  piece of content can consume before or while evaluating it. A hostile or
  buggy app must not be able to hang or exhaust the display.
- **No ambient capability.** Content can produce drawing output and nothing
  else: no network, no storage, no access to other layers, no clock.
- **Small and auditable.** The evaluator is part of the display's trusted
  code, so it must stay small (principle 6).
- **Portable.** It must be practical to implement in each display, including a
  future Rattle implementation (principle 8).
- **Resolution independent.** Output must stay sharp at any pixel density
  (principle 3).

### Options

1. **Display list.** A flat sequence of drawing commands from a fixed
   vocabulary (move, line, curve, fill, stroke, set color, draw text). No
   variables, no control flow. Cost is proportional to message size. PDF
   content streams take this approach: they keep PostScript's imaging model
   and drop its programming language.
2. **Restricted language.** A display list plus limited abstraction, such as
   named reusable procedures and parameters, with no loops and no recursion,
   so that evaluation always terminates and its cost can be computed in
   advance.
3. **General-purpose language.** A full PostScript-like language with loops
   and recursion. Most expressive and most compact, but termination cannot be
   guaranteed, so it needs step and memory limits enforced at run time, and
   it is the largest attack surface.
4. **Rasterize in the app.** The app renders content to bitmaps and sends
   them as images. Simple for the display, but it requires a rasterizer on the
   app side, loses resolution independence, and moves back toward sending
   pixels.

5. **SVG.** A layer whose content is an SVG document, raised on
   2026-12-28 as a flexible way to put icons, charts, and diagrams in a
   layer. Its draw is that SVG is a format every design tool exports
   and many models write. Its cost is the size of the format: CSS,
   scripts, `<foreignObject>`, filters, text, fonts, and references to
   external resources. The web display could hand it to the browser as
   an image, which runs no script and fetches nothing, but a native
   display would need a rasterizer of its own, such as resvg, and two
   displays would not draw the same pixels. A subset (SVG Tiny, or
   static SVG with no script, no external reference, and no
   `<foreignObject>`) narrows that, at the cost of telling an app which
   SVG it may send.
6. **A canvas the app draws into each frame.** Rejected as stated: it
   is X11's drawing commands again, and every animation would cost
   messages. A display list that the display keeps and redraws, option
   1, is the retained form of the same idea.

**Tentative decision (2026-12-28):** option 1, as a shape layer: a path
of move, line, quadratic and cubic curve, arc, and close, with a fill, a
stroke, and a gradient, as properties of a layer. SVG becomes an import
format: the SDK parses the subset it supports into shape layers in the
app. The reasons:

- **The content stays data.** A path is a list of points and verbs, with
  no styles, scripts, references, or fonts, which keeps the display on
  the right side of principle 6 and its evaluator small.
- **Bounded cost.** The display can bound the number of segments of a
  path and of the layers that hold them, as it bounds layers today.
- **Animatable.** The display can animate the end of a stroke and
  interpolate between two paths of the same structure on its own clock,
  as it animates every other property. An SVG document is opaque to the
  display and could only be replaced whole.
- **The same pixels on every display.** The shape is drawn by the
  display's own renderer, not by a browser's SVG engine on one display
  and a library such as resvg on another.
- **A parser's defects stay in the app.** An SVG parser in the SDK runs
  in the app's sandbox; a defect there costs the app, not the display,
  which is trusted code on the user's device.
- **SVG is still welcome.** Design tools and models keep producing SVG,
  and the SDK turns what it supports into shapes; what it does not
  support is reported to the app's developer at build time, not
  ignored on the user's screen.

An image layer from bytes, option 4, is needed anyway, for ports of
software that draws pixels and for a web browser, and covers what
neither a path nor its import can express.

### Related questions

- Should parameters of the drawing content be animatable by the display (for
  example a path that morphs), or is content static between transactions?
- Can content be defined once and shared by many layers, to keep the cost of
  a large number of layers low?
- Plain text is sent as strings and shaped by the display, using its own
  fonts (see [protocol.md](protocol.md)). Should drawing content be able to
  include text too, and should apps ever be able to supply fonts?

## 2. How does the display download large content over HTTP?

**Raised:** 2026-12-20\
**Partly answered:** 2026-12-21, by
[design decision 9](design-decisions.md): background images are named by
their path on the session's origin and downloaded with HTTP GET. Private
content, content IDs, video, fonts, and reporting loads to the app are
still open.

### Question

Images, video, and other large content (blobs) should not travel in the
session. The intended direction is for the display to download them over
HTTP, while the session carries only references to them. Sending them as
binary data in the session is acceptable for prototyping only. How should
a layer refer to such content, and what may a display download?

### Why HTTP

- **Caching.** Browsers and proxies cache HTTP responses, and a CDN can
  serve them close to the user. Content shared by many sessions is
  downloaded once.
- **The session stays light.** A large download would delay the
  transactions queued behind it on the same connection, and with them the
  UI's responsiveness.
- **Streaming.** Range requests and adaptive streaming formats exist for
  HTTP, which video needs.
- **Platform decoders.** A browser decodes images and video from HTTP
  responses with its own, hardened decoders.

### Why this is hard

- **Trust (principle 6).** If an app can make the display fetch any URL, it
  can make the user's device contact third parties, which exposes the
  user's address and allows tracking, and it can probe the user's local
  network. The display needs a rule for which origins it may fetch from,
  for example only the origin the session came from.
- **Authentication.** Content may be private to the user. The display must
  prove that it may fetch it, for example with short-lived URLs signed by
  the app, without the app's credentials reaching the device.
- **Bounded cost.** A display must limit how much it downloads, decodes,
  and keeps in memory, and should accept only formats it can decode
  safely.
- **Transport independence (principle 7).** HTTP becomes a second channel
  beside the session transport. It must stay replaceable, and a display
  should know what to do when content cannot be downloaded.
- **Video.** Playback adds state that the layer model does not have yet:
  playing, paused, position, looping, audio, and how playback relates to
  the display's animation clock.

### Options

1. **URLs in the protocol.** A layer names its content by URL, and the
   display fetches only from allowed origins.
2. **Content IDs resolved by the display.** A layer names content by an ID,
   for example a hash of its bytes, and the display resolves it to a URL
   against a base the session gives it. Hashes make caching and
   deduplication exact, and the display can verify what it received.
3. **Binary data in the session.** Simplest, needs no second channel, and
   works on any transport. For prototyping only.

### Related questions

- Should font files come the same way? The protocol currently does not let
  apps send fonts (see [protocol.md](protocol.md)), so that untrusted font
  data never reaches the display's text engine.
- Should drawing content (open question 1) be downloadable and shared by
  many layers the same way?
- Should the display tell the app when content has loaded or failed to load?

## 3. How does the protocol express wide-gamut color?

**Raised:** 2026-12-20

### Question

Colors in the protocol are sRGB, so nothing can be more saturated than
sRGB, though many displays can show wider gamuts such as Display P3. How
should colors carry that, and what should a display on an sRGB screen do
with it?

Brightness above SDR white (HDR), which this question first covered too,
is decided:
[design decision 5](design-decisions.md#5-hdr-colors-are-extended-range-srgb)
lets red, green, and blue go above 1.

### Why now

Negative components are invalid today. Once the protocol is public,
allowing them, or adding a color space, must stay backward compatible, and
an older display must still show something reasonable.

### Considerations

- **Extended range already exists upward.** Extended-range sRGB, which HDR
  uses, also expresses colors outside the sRGB gamut, with components below
  0. That would need no new field, but such values are hard to write by
  hand.
- **Narrow screens.** A display on an sRGB screen must map such colors
  into its gamut: by clipping, or by a gamut mapping that keeps hue.
- **Interpolation and blending.** Animations and gradients interpolate
  color components, so the color space they work in affects how everything
  looks, not only the extreme values.
- **Display support.** WebGL can draw in Display P3
  (`drawingBufferColorSpace`), and WebGPU canvases can be configured for it;
  native displays, such as one for macOS with Metal, support wide gamuts well.

### Options

1. **Extended-range sRGB, downward too.** Allow components below 0 for
   colors outside the sRGB gamut. One color type, no color space field.
2. **A color space per color.** Each color names its space (sRGB, Display
   P3, and so on).
3. **A color space per session.** The app declares once which space all its
   colors use, and the display converts.

## 4. Should the display respond to input without a round trip?

**Raised:** 2026-12-20

### Question

Everything the user does goes to the app, and the app's response comes back
over the network. A hover effect that follows the pointer, such as light on
an icon's glass, therefore lags it by one round trip
([design decision 7](design-decisions.md#7-pointer-movement-is-reported-coalesced-to-one-per-frame)).
Should an app be able to tell the display how to respond to some input
itself, so that the response is immediate?

### Why this is hard

Principle 5 already moves animation to the display so that it does not
depend on the network, and immediate input response is the same argument
applied to input. But principle 6 and the non-goals say the display does not
execute app-supplied code. Any answer must stay on the data side of that
line, with the same properties as content in question 1: bounded cost, no
ambient capability, small and auditable, portable.

### Options

1. **Round trip only.** Apps smooth the lag by animating toward each
   position they receive. Simplest, and enough when latency is low.
2. **Declarative bindings.** An app binds an input to a property, for
   example "while the pointer is over layer A, set the center of B's
   gradient to the pointer's position in A, mapped linearly", or "while
   layer A is pressed, use these properties". A fixed vocabulary of
   bindings, like CSS `:hover` and scroll-linked animations, is data, not
   code.
3. **Restricted expressions.** Bindings whose mapping is a small expression
   language without loops, sharing its evaluator with option 2 of question
   1.
4. **General scripting on the display.** Most expressive, but it is
   executing app-supplied code, which the philosophy rules out.

[direct-manipulation.md](direct-manipulation.md) (2026-12-23) develops
option 2 for dragging and scrolling: gesture values, numbers on the display
that gestures drive, with bounds, clamping or rubber banding at the edges,
momentum, snap points, and layer properties bound to them by linear maps.
A slider's knob, a toggle, and a scroll view built on them follow the
finger without a round trip. It raises more that is hard:

- **Rubber banding and momentum** are defined by formulas and springs
  whose feel depends on several parameters together; it is not clear that
  a fixed set of parametric models covers every widget apps need.
- **Competing gestures**, such as a slider inside a scroll view, must be
  resolved on the display within the first few pixels of movement.
- **The app's state** must follow what the display did, and lazy content
  must arrive before it is scrolled into view.

### Related questions

- How does the app learn what the display did on its own, if it needs to?
- Would declarative press feedback (option 2) remove the round trip from
  button presses too? It does: hover and pressed looks (design decision
  11) are option 2 for presses and hovers.

## 5. How does the app ask the display what it has?

**Raised:** 2026-12-21\
**Partly answered:** 2026-12-28

### Question

Some facts only the display knows: which fonts it has and how large text
set in them is, its largest texture, whether it shows HDR, what input it
has (touch, mouse, keyboard), and which protocol features it supports.
Displays differ, the web display from a native one, and so does one display on
different devices. How does the app learn these facts?

**What is decided.** The facts every app needs come unasked:
[design decision 26](design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)
has the display send its features, its device pixel ratio, its
physical density if it knows it, and metrics of its generic families
right after the first viewport, and again when they change. Text sizes
come as reports for text that asks
([design decision 28](design-decisions.md#28-the-display-reports-the-size-of-text-that-asks-for-it)).
See [fonts and text measurement](font-rendering.md).

**What is left** is facts that only some apps need: the largest
texture, HDR, the input devices, whether a named font exists, and
limits such as the most layers. Do they join the capabilities, or does
the app query for them?

### Why this is hard

- **Answers come a round trip later.** A query delays whatever waits on
  it; a fact in the capabilities costs every session bytes, whether the
  app needs it or not.
- **Answers are untrusted input (principle 6).** The app must validate
  and bound every answer. A display that lies can spoil only its own
  screen.
- **Privacy.** A list of installed fonts helps fingerprint a device, which
  is why browsers limit font enumeration. Asking whether the display has a
  given font reveals less than asking for all of them, and the display may
  decline to answer.
- **Bounded cost.** A query must not make the display do unbounded work, so
  each kind has limits (design decision 10).

### Options

1. **Everything in the capabilities.** Each new fact is a new field of
   the message the display sends unasked.
2. **Queries.** The app sends a query with an ID and one of a fixed list of
   kinds, and the display answers with the same ID.
3. **Both.** Small facts every app may use go in the capabilities; the
   rest, such as whether a font exists, are queries.

### Related questions

- Should the app be able to send fonts after all (open question 2), so
  that a font it needs is one the display has? See
  [option D](font-rendering.md#d-a-font-file-the-app-names).

## 6. How does the display show editable text?

**Raised:** 2026-12-22

**Answered:** 2026-12-29, by option 1: the display's own controls, over
the canvas
([design decision 31](design-decisions.md#31-text-fields-are-edited-by-the-displays-own-controls)).
Accessibility of the rest of the scene is still open.

### Question

Text fields and editors need what the display's renderers cannot draw:
input method composition, spell checking, selection, copy and paste,
context menus, and accessibility. The platform has controls that do all
this, such as a `<textarea>` in a browser or an `NSTextView` on a Mac, but
neither WebGPU nor WebGL can draw a live DOM element into a canvas, and
Metal cannot draw an `NSView` into a texture. How should the display show
editable text, and how should the protocol describe it?

### Why this is hard

- **Editing must happen on the display.** Typing that waits for a round
  trip to the app lags visibly. As with animation (principle 5), the
  display must apply keystrokes itself and report the result, the text and
  the selection, to the app, which question 4 also touches.
- **Compositing.** A platform control is composited by the platform, not
  drawn by the renderer. It cannot take part in tree order, so a layer
  that comes after it in the scene graph cannot cover it, and subtree
  effects, lighting, and blending do not apply to it.
- **Drawing it ourselves is a lot of work.** Line breaking, bidirectional
  text, selection, the position of the input method's candidate window,
  scrolling, and accessibility all fall to the display, in every display
  (principle 8).
- **Same pixels.** Platform controls look different on each platform and
  browser, while the rest of the scene graph looks the same everywhere.

### Options

1. **A platform control over the canvas.** The display places a real
   control at the layer's position, with a CSS `matrix3d` transform that
   follows the layer's matrix, so it can rotate in 3D too. Simplest, and
   input, accessibility, and clipboard are the platform's. But the control
   is always above (or below) the whole canvas.
2. **Split canvases.** As option 1, but the scene graph is split at each
   control and drawn on several stacked canvases, so layers after the
   control can cover it. Tree order is kept, at the cost of more canvases
   and more complex rendering. Subtree effects still do not apply to the
   control.
3. **Draw the text with layers, take only input from the platform.** The
   display draws text, caret, and selection itself, and a hidden platform
   control, or `NSTextInputClient` on a Mac, receives keys, input method
   composition, and accessibility queries. Everything fits into the scene
   graph, but it is the most work.
4. **Draw the platform control into a texture.** The experimental
   HTML-in-Canvas proposal (WICG) would let a canvas draw its DOM children
   while keeping them interactive. It would combine the advantages of
   options 1 and 3, but it cannot be relied on yet.

Whichever option a display uses, the protocol can describe only what is
editable, such as a layer marked as a text field with its text and
selection, and not how the display implements it. A web display could then
start with option 1 and move to option 3 later without changing apps.

### Related questions

- Is a full editor, such as a code editor or rich text, in scope, or only
  single-line and plain multi-line fields?
- Should other platform controls, such as video players or maps, be
  embedded the same way?
- Keys reach the layer with the keyboard focus
  ([design decision 25](design-decisions.md#25-keys-are-reported-with-their-w3c-names-and-their-text-to-the-layer-with-the-keyboard-focus)),
  which is enough for a field that the app edits itself, a round trip for
  each key. Does a field edited on the display take the same focus?
- Text that is not a key press is
  [open question 11](#11-how-does-text-from-an-input-method-editor-reach-the-app).

## 7. Should the web display keep drawing the same pixels with WebGL 2?

**Raised:** 2026-12-23

### Question

The web display renders with WebGPU, and with WebGL 2 where WebGPU is
missing, and both renderers must draw the same pixels
([design decision 4](design-decisions.md#4-the-web-display-renders-with-webgpu-and-with-webgl-2-as-a-fallback)).
Is that still worth what it costs, and for how long?

### Where WebGL 2 is still needed

As of mid-2026, and to be checked again before deciding:

- iPhones and iPads that cannot run iOS 26, since Safari offers WebGPU
  from version 26 and every browser on iOS uses Safari's engine. This is
  probably the largest group.
- Firefox on Linux and Android, where WebGPU had not shipped yet.
- Chrome on Linux, where WebGPU shipped later and only for some GPUs and
  drivers.
- Older Android devices and GPUs whose drivers browsers block.
- Some embedded browsers, such as web views, TVs, and cars, and managed
  computers where policy disables WebGPU.

A machine without a GPU does not need WebGL 2: Chrome runs WebGPU in
software, as `scripts/screenshots.py` in the `wireos` repository does.

### What it costs

- Two shaders to keep in sync. The vertices are built once for both, so
  what is duplicated is the shaders and the GPU setup, about a thousand
  lines. Differences still slip in: rounded corners narrower than a pixel
  were antialiased differently until the slider scene showed it.
- Every change to what the display draws is checked with both renderers.
- Features WebGL 2 cannot provide hold back the rule: HDR output already
  works only with WebGPU.

### What it gives

- ViewWire's promise is that any device can be a display. The devices that
  lack WebGPU, such as older iPhones, are those that gain most from an app
  that runs elsewhere.
- More places to test the display, such as Firefox.

### Options

1. **Keep the rule**: both renderers draw the same pixels, for every
   feature.
2. **Degrade on WebGL 2**: the core, such as layers, text, transforms,
   shadows, and gradients, still draws the same pixels, but new features
   may come to WebGPU first or only, and show a simpler form on WebGL 2,
   as HDR does. The screenshots compare the renderers only on the core.
3. **Drop WebGL 2** once few enough displays lack WebGPU, for example when
   nearly all iPhones run iOS 26 or later.

Option 2 now, and option 3 later, seems the best balance: it keeps old
devices working without letting them shape new features.

### Related questions

- What share of displays is "few enough" for option 3, and how would it be
  measured without tracking users?
- Should a display tell the app which renderer it uses, so that an app can
  avoid a feature that would only degrade? This ties into open question 5.

## 11. How does text from an input method editor reach the app?

**Raised:** 2026-12-27

**Answered:** 2026-12-29: through a text field, whose control is the
platform's, which reports the text
([design decision 31](design-decisions.md#31-text-fields-are-edited-by-the-displays-own-controls)).
An app that takes keys itself, such as a terminal, still gets no
composition in progress: the web display sends what an input method or
a soft keyboard commits as a key for each character
([protocol](protocol.md#the-web-displays-keys)).

### Question

A `KeyEvent` carries the text of one key press
([design decision 25](design-decisions.md#25-keys-are-reported-with-their-w3c-names-and-their-text-to-the-layer-with-the-keyboard-focus)).
Much text is not a key press: Chinese, Japanese, and Korean are composed
by an input method editor (IME) over several keys, with a candidate
window; text is pasted from the clipboard; a phone's soft keyboard
commits whole words, corrects them afterwards, and has no keys to report.
How does such text reach the app, and how does an app copy text out?

### Why this is hard

- **Composition needs a place.** The platform draws the candidate window
  next to the caret, and the text being composed inside the field, so the
  display must know where the caret is, which today only the app knows.
- **The web gives composition only to an editable element.** A canvas
  receives `keydown`, and no `compositionstart` or `beforeinput`. The web
  display would need a hidden `<textarea>` that holds the DOM focus, which
  is also the only way to raise a soft keyboard, and the canvas has none.
  Until then the web display sends nothing while an input method
  composes, and nothing can be typed on a phone.
- **A soft keyboard edits text it was shown.** Autocorrect replaces the
  word before the caret, so the platform needs the surrounding text, as
  `InputConnection` on Android and `UITextInput` on iOS ask for it.
- **The clipboard is a permission.** A page may read it only in a user
  gesture or with a prompt, and an app that can read the clipboard at any
  time is a risk WireOS has to decide on.

### Options

1. **A text event next to the key event**: committed text, to the layer
   with the keyboard focus, for an IME's result and for a paste, bounded
   as `Text` is. Composition in progress is not shown, or shown by the
   display in a platform control.
2. **Composition events**: start, update with the composing text and its
   caret, and end, so that the app draws the composing text itself, and
   the app reports the caret's rectangle for the candidate window.
3. **Editing on the display**
   ([open question 6](#6-how-does-the-display-show-editable-text)): the
   field is the display's, with the platform's input method, clipboard,
   and soft keyboard, and the app hears the text and the selection. A
   terminal emulator, which is no text field, still needs option 1 or 2.

### Related questions

- Does the app say what kind of text it expects, such as a number or a
  password, so that the soft keyboard fits and a password is not learned
  by autocorrect?
- Is copying an operation the app sends with the text, which the display
  performs only during a user gesture?
- Key-ups on focus loss: should the display send an up for each key it
  reported down when the focus moves or the window loses the keyboard,
  instead of leaving downs unpaired?

## 12. How does a color get brighter on an HDR screen and stay as it is on an SDR one?

**Raised:** 2026-12-31

### Question

A band of light or a gradient through text should be brighter on an HDR
screen than on an SDR one, and look exactly as it does today on an SDR
screen. How does an app say so?

### What there is

- Colors are extended-range sRGB
  ([design decision 5](design-decisions.md#5-hdr-colors-are-extended-range-srgb)):
  a component above 1 is brighter than SDR white, and a display that
  cannot show it shows 1, after blending. The web display shows HDR with
  WebGPU on a screen that matches `(dynamic-range: high)`, on a half-float
  canvas with extended tone mapping, and only there, since the canvas
  takes twice the memory. WebGL 2 has no extended range in browsers, and
  clips.
- `Shine`'s band, which `Gloss` sweeps, is already 2.5 times SDR white at
  its middle (`SHINE_INTENSITY`): neutral, so on SDR it clips to the white
  it was.
- A light's `highlight_brightness` is the one value that a display
  without HDR treats as 1 instead of clipping, so that an SDR highlight is
  unchanged.

### Why this is hard

- Clipping after blending changes SDR pixels. A saturated color above 1,
  such as a rainbow's red at 1.6 times, shifts toward white as its
  components clip one by one; an additive band twice as bright covers a
  wider part of the layer with white.
- The app does not know whether the screen is HDR, so it cannot send
  brighter colors only to an HDR display. Nor should it: the scene is the
  same for every display.
- Headless screenshots draw SDR only, so a change for HDR cannot be
  compared between the two renderers there.

### Options

1. **A brightness for a layer's fills and text**, 1 to 16, as a light's
   `highlight_brightness`: the display multiplies the layer's colors by
   it on an HDR screen and ignores it elsewhere. SDR pixels stay exact; a
   new property, with a feature name, that a display without it ignores.
2. **Scale a color down to SDR before blending**, keeping its hue,
   instead of clipping after. A rainbow at 1.6 times on SDR is then
   today's rainbow, but every existing color above 1, `Shine`'s band
   included, gets dimmer on SDR: a change of decision 5.
3. **A capability that says the screen is HDR**, so that the app sends
   other colors. The scene then differs by display, and a window moved
   to another screen keeps the first.
4. **Raise `SHINE_INTENSITY`** only: the band, which is neutral, is
   brighter on HDR, and on SDR a little wider in white. Does nothing for
   saturated colors such as a rainbow through text.

### Related questions

- [Open question 3](#3-how-does-the-protocol-express-wide-gamut-color):
  wide-gamut color, which would carry brightness the same way.

## 13. What do a heading and code do with a style and a list?

**Raised:** 2027-01-01

### Question

A rich text field follows Apple Notes, where a line is one block
([what the commands do](rich-text-commands.md)), but its value is
Markdown, which cannot say all that Apple Notes can. Three choices were
made, and each could go another way.

### What was chosen, and the alternatives

1. **A list on a heading makes the line an item of body text.** The
   checklist on a title line gives `- [ ] a`. Apple Notes shows Title,
   Heading, Subheading, Body, Monospaced, and the lists as one choice of
   a paragraph's style, so as far as is known it does the same; not
   checked on a device for every combination. The alternative, an item
   that keeps the heading's size, has no Markdown in this subset, and
   CommonMark's `- # a` is a heading in a list, which no other editor of
   the notes would draw as Notes does.
2. **Bold does nothing in a heading, and bold kept from body text is
   drawn as the heading is.** A heading is bold, and the browser's Bold
   takes bold away from it with `font-weight: normal`, which Markdown
   cannot say. Apple Notes lets a title be made normal weight.
   Alternatives: draw headings at a weight under 600, which the
   browsers' Bold does not take for bold, so that `**` in a heading
   draws heavier and Bold toggles it, at the cost of headings lighter
   than Apple's; or say "not bold" in the Markdown with HTML, as
   underline does with `<u>`, which no other Markdown reader shows.
3. **Code holds no style.** A style does nothing in code, and text made
   monospaced loses its styles, since a fenced code block shows its
   text as it is. Apple Notes keeps bold and italic in monospaced text.
   Alternative: write a monospaced line as inline code, `` `a` `` with
   `**` around parts, which keeps the styles but is no code block for
   other Markdown readers, and loses the lines' indentation.

### Related questions

- [Open question 6](#6-how-does-the-display-show-editable-text): how
  the display shows editable text, and whether a full editor is in
  scope.
