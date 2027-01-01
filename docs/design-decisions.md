# ViewWire Design Decisions

This document records significant design decisions, the reasoning behind
them, and the alternatives that were rejected. The principles these decisions
are judged against are in [philosophy.md](philosophy.md).

Each decision is numbered and dated with the day it was made. A decision that is later reversed is not deleted;
it is marked as superseded and linked to the decision that replaces it.

Decisions 16 to 21 were made when the widgets were written in Rust, and
their code and names, such as `Label::new("Hi")`, `AnyView`, and
`AppView`, are the Rust of that time. The widgets are written in
TypeScript now
([WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)),
and the Rust ones were removed after version 0.3.0. The decisions stand;
for the API as it is, see [The SDK](sdk.md).

## 1. Protocol Buffers (proto3) as the IDL and wire format

**Status:** Accepted\
**Date:** 2026-12-20

### Context

The app and the display exchange messages that describe a scene graph (i.e.,
a tree of layers), changes to it, animations, and user input. The protocol
needs a schema language (IDL) to define those messages and an encoding to
put them on the wire.

The choice is constrained by the philosophy:

- One generic display shows any ViewWire app, so the two ends will routinely
  be built from different versions of the protocol.
- The wire protocol must be specified independently of any implementation
  language (principle 8).
- A rewrite in Rattle is a long-term goal, so the encoding must be practical
  to implement without an existing library.
- Dependencies should stay few.

### Decision

Define the protocol in proto3 `.proto` files and encode messages in the
Protocol Buffers binary wire format. The Rust implementation uses `prost`.

### Rationale

1. **Version skew is the normal case.** Every protobuf field carries a tag,
   and a decoder skips fields it does not recognize. New layer properties and
   animation types can be added without breaking older displays.
2. **The specification is language-neutral.** The `.proto` files are the
   protocol specification, readable without reference to the Rust code.
3. **The wire format is simple enough to implement by hand.** It consists of
   varints, field tags, and four wire types. A decoder is a few hundred lines,
   which keeps a Rattle port feasible without official Rattle support.
4. **Native displays get code generation for free.** A future Mac or mobile
   display written in Swift or Kotlin can use existing protobuf tooling.
5. **The encoding is compact.** A property change costs one or two bytes of
   tag plus the value, and repeated numeric fields are packed.

### Alternatives considered

| Option | Strength | Why it was rejected |
|---|---|---|
| `postcard` / `bincode` (Rust types as the schema) | Simplest to start with; no IDL or code generation | Fields are untagged, so adding a field breaks compatibility; the specification is tied to Rust |
| FlatBuffers / Cap'n Proto | Zero-copy decoding | More complex, less ergonomic in Rust, and costly to port by hand to Rattle |
| CBOR / MessagePack | No schema required | Self-describing encodings are larger, and without a schema the specification exists only in code |
| Custom binary format | Full control and the smallest possible decoder | Compatibility rules, code generation, and tooling would all have to be built in-house |

Zero-copy formats pay off only when decoding is a bottleneck. Because
animations run on the display, the message rate is low, and decoding is not
expected to become one.

### Usage rules

- **One transport message carries one protobuf envelope message**, for example
  a transaction. There is no additional framing layer. The protocol therefore
  assumes only a bidirectional message channel, and the transport stays
  replaceable (principle 7).
- **Large binary payloads are not modeled as protobuf structures.** Content
  such as images and glyph atlases travels in a `bytes` field or in a separate
  binary message, and is referenced by ID.\
  *Amended 2026-12-20:* sending large content over the session is meant only
  for prototyping. The intended direction is for the display to download
  large content, such as images and video, over HTTP; how is
  [open question 2](open-questions.md#2-how-does-the-display-download-large-content-over-http).
- **The build must not depend on a system-installed `protoc`.** Use a
  pure-Rust compiler such as `protox`, or check in the generated code.

### Consequences

- `prost` allocates while decoding; it is not zero-copy.
- proto3 scalar fields do not distinguish "unset" from "set to the default
  value" unless declared `optional`. Property updates that send only what
  changed must use `optional` fields, which is a natural fit for that design.
- Generated code adds to the size of the WebAssembly display. The increase is
  expected to be modest.

## 2. Apps run inside other apps on the app side

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A launcher shows a home screen and opens apps. Later it should animate
between them, for example by growing an app out of its icon, which needs the
home screen and the app on screen at the same time, in one scene graph.

### Decision

Embedding is an app-side feature of `viewwire-sdk`, not part of the protocol.
`Embedded` runs an app inside a layer of its host, the slot. While the
embedded app runs, its `SceneProxy` reports the slot's size as the
viewport, and its `set_root` makes its root the slot's only child. The host
decides which events the app receives, translates pointer positions into
the slot's coordinates, and removes every layer the app created when it
stops it.

### Rationale

- The display still sees one app and one scene graph, so the protocol needs
  no notion of apps, and transitions between apps are ordinary animations
  of the host's layers.
- Apps need no changes to be embedded: an app written for the whole display
  runs in a slot as it is.
- All apps share one `SceneProxy`, so layer IDs never collide.

### Alternatives considered

| Alternative | Why not |
|---|---|
| One session per app, switched by the server | Two apps can never be on screen together, so no transition can show both |
| Apps in the protocol (a display-side app or scene per app) | Adds a concept to every display for something the app side can do alone |

### Consequences

- An embedded app shares the host's layer ID space and must trust the host,
  which runs in the same process.
- The host translates pointer positions by the slot's origin only, so a
  transition may transform the slot but must end with no transform. Presses
  during the transition reach the app at the positions it will have.
- The display does not report finished animations, so a host that animates
  an app away removes the app after the animation's duration on its own
  clock.

## 3. Gradients and additive blending are layer properties

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A launcher background of glowing, breathing particles needs a soft radial
falloff, light that adds up where particles overlap, and animations that
keep running. Gradients were listed under custom drawing in
[open question 1](open-questions.md), which is not decided.

### Decision

- `background_gradient` is a property next to `background_color`: a linear
  or radial gradient with up to 8 stops, in fractions of the frame,
  interpolated in premultiplied alpha.
- `blend_mode` is a property with the values `normal` and `add`, applied to
  the layer's own content only.
- `Animate` can repeat a number of times or forever, and autoreverse.

### Rationale

- A gradient fill has a fixed size and is evaluated per pixel in one pass,
  so it is as safe and bounded as a color. It does not need the drawing
  language that open question 1 is about, and does not decide it.
- Blending each layer's own content, not a subtree, needs no offscreen
  buffer, in keeping with how opacity works.
- Repeating on the display is principle 5 applied: an endless animation must
  not need endless messages.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Wait for custom drawing (open question 1) | Blocks common shading on a hard, undecided question |
| Glow from a circle and its blurred shadow | Works today, but has no bright core, and cannot add light |
| Restart animations from the app on a timer | Costs messages forever, and stutters with the network |

### Consequences

- Open question 1 no longer needs to cover gradient fills, only drawing
  inside a layer.
- A display needs per-pixel gradients and a second blend function, both
  cheap on a GPU.
- A scene with an animation that repeats forever never stops redrawing
  while it is shown; apps should hide what is off screen.

## 4. The web display renders with WebGPU, and with WebGL 2 as a fallback

**Status:** Accepted\
**Date:** 2026-12-20

### Context

The web display rendered with WebGL 2 only. HDR output (see
design decision 5) is only possible on the web
with WebGPU, and WebGPU is the GPU API that browsers are developing. It is
not available in every browser yet.

### Decision

- The web display has two renderers, WebGPU and WebGL 2. It uses WebGPU when
  the browser offers it, and WebGL 2 otherwise. `renderer=webgpu` or
  `renderer=webgl` in the page's query string forces one.
- Both draw the same vertices and batches, built by code shared between
  them, with the same text rasterized by a 2D canvas. Their shaders are
  ports of each other, GLSL and WGSL, and must produce the same pixels.

### Rationale

- One set of draw commands, vertices, and batches keeps the renderers from
  drifting apart; only the GPU calls differ.
- Keeping WebGL 2 keeps the display working in browsers without WebGPU, and
  gives a second implementation to compare against: comparing the two
  found a bug in the WebGL renderer's gradients.
- Choosing the renderer from the query string makes either one easy to test
  in any browser.

### Alternatives considered

| Alternative | Why not |
|---|---|
| WebGPU only | Not yet in every browser |
| `wgpu`, which targets both APIs from one Rust API | A large dependency and a much larger WebAssembly binary for the two code paths this display needs |
| Translate one shader language into the other at build time | Another toolchain for about 300 lines of shader; the WGSL is validated in tests instead |

### Consequences

- Shader changes are made twice, in GLSL and in WGSL. Tests validate the
  WGSL and check that it agrees with the vertex layout.
- web-sys marks its WebGPU bindings unstable, so the workspace builds with
  `--cfg=web_sys_unstable_apis`, and a web-sys update may change them.
- The WebAssembly binary grows by about 100 KB.

## 5. HDR colors are extended-range sRGB

**Status:** Accepted\
**Date:** 2026-12-20

### Context

[Open question 3](open-questions.md) asked how colors express brightness
above the screen's standard (SDR) white, for HDR screens, and wider
gamuts. Glows and highlights look much better on HDR screens, and the web
display's WebGPU renderer can show HDR in browsers with extended tone
mapping.

### Decision

- Red, green, and blue may go above 1, up to 16. Up to 1 is SDR, 1 being
  SDR white; above 1 is brighter. Alpha stays from 0 to 1, and negative
  components stay invalid.
- A display that cannot show a component above 1 shows 1, after blending.
- Light does not make a component brighter than 1, or than it is unlit if
  it is above 1 already.
- A light's `highlight_brightness` (1 to 16, default 1) lets its highlight
  get brighter than SDR white. A display that cannot show HDR uses 1 for it,
  instead of clipping, because a highlight scaled up and then clipped would
  turn a larger spot white: on SDR screens highlights look as before.
- The web display shows HDR with WebGPU when the browser reports an HDR
  screen: a half-float canvas with extended tone mapping. Otherwise it
  draws as before and clips.
- Wide-gamut color is not decided; open question 3 keeps that part.

### Rationale

- One color type, no color space field: an app makes something brighter by
  going past 1, and every existing color keeps its meaning.
- The same scene works on every display. On SDR, clipping a white or gray
  keeps it neutral, so the HDR parts of a design degrade to what SDR
  screens showed before.
- It is how platforms already express HDR: extended-range sRGB on macOS and
  in the web's extended tone mapping.
- Light clamped to SDR white keeps the look of lit layers on SDR screens
  exactly as before, and does not dim HDR colors.
- 16 is far above what screens show today (a few times SDR white) and well
  within half floats.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A brightness field next to each color | Two values to animate and interpolate for one color |
| A color space per color or per session | More than HDR needs; left to the wide-gamut question |
| Tone mapping on SDR screens instead of clipping | Changes every SDR color near white; clipping leaves SDR colors exact |

### Consequences

- A saturated color above 1 shifts toward white on SDR screens, as its
  components clip one by one. Apps should make neutral parts, such as the
  core of a glow, brighter than 1, rather than saturated ones.
- An HDR canvas uses twice the memory of an 8-bit one, so the web display
  uses it only on HDR screens. A window moved to a screen with a
  different range keeps its canvas until the page is reloaded.

## 6. Effects that read pixels apply to a layer's subtree, rendered offscreen

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A glass dome over an app icon that magnifies it, and frosted glass that
blurs what it covers, read the pixels of a group of layers. Layers are
drawn one by one into the canvas, so no property can express them today.

### Decision

- A layer can have a subtree effect: its content and descendants are
  rendered into an offscreen texture on the display, then drawn through the
  effect. Pixels never leave the display.
- The effect applies to the layer's own subtree, not to what was drawn
  before it: the layer that distorts is the parent of what it distorts.
- The effects are a fixed list with bounded parameters, starting with a
  lens, with a blur planned; apps cannot send shaders.
- The details, including flattening, clipping, group opacity, and the
  draw commands, are in [offscreen-subtrees.md](offscreen-subtrees.md).

### Rationale

- Applying to the subtree makes the result depend only on the tree, not on
  drawing order or on unrelated layers behind it.
- Rendering a group into a texture and compositing it is a common
  technique in 3D UI, and the same mechanism later gives group opacity.
- A fixed list keeps every display able to draw every app, and keeps the
  cost of each effect known, as for gradients and shadows.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Backdrop effects on whatever was drawn before the layer | Depend on drawing order and on unrelated layers |
| Shaders sent by the app | Security, portability, and protocol stability |

### Consequences

- An effect layer flattens its subtree into its plane and clips it to its
  frame.
- Each effect layer costs a texture and a pass on the display; a display may
  skip effects when out of texture memory.
- Renderers draw nested ranges of the draw list into textures.

## 7. Pointer movement is reported, coalesced to one per frame

**Status:** Accepted\
**Date:** 2026-12-20

### Context

Hover effects, such as light on an icon's glass that follows the mouse,
and dragging need the pointer's position between presses. A mouse reports
movement far more often than a screen shows frames, and with ViewWire each
report crosses the network to the app.

### Decision

- `PointerEvent` gains two phases: `PHASE_MOVE`, while a pointer is down
  or not, and `PHASE_LEAVE`, when a pointer that is not down leaves the
  drawing area.
- The display sends at most one movement per pointer for each frame it
  shows, with the latest position, and may skip movements while earlier
  messages are still queued for sending.
- Movement is never reordered with presses.
- Every display reports movement to every app; there is no subscription.

### Rationale

- A position nobody sees on screen is worth nothing to the app, so one per
  frame loses no visible information. It bounds the traffic at about one
  small message per frame while the pointer moves, and none while it rests.
- Skipping movements under backpressure keeps a slow network from
  building a queue of stale positions, which would make the lag grow
  instead of staying at one round trip.
- Keeping order with presses lets an app trust that the last movement it
  saw before a release is where the pointer was.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Report every movement | Many times the traffic for positions no one sees |
| Apps subscribe to movement per layer | A new message and state on both sides; can be added later if traffic matters |
| Hover effects declared to the display | Needs logic on the display; see open question 4 |

### Consequences

- Hover effects lag the pointer by one round trip. Apps animate toward each
  new position over a short time to smooth it.
- The display's coalescing is a rule of the protocol, so apps must not rely
  on seeing every position.

## 8. Timelines are keyframes in an animation

**Status:** Accepted\
**Date:** 2026-12-21

### Context

An icon that wobbles like jelly when the mouse enters it overshoots its
size, comes back past it, and settles. One animation goes straight from a
start value to a target along one easing curve, so it cannot pass through
several values. Chaining animations by delay does not work either: a new
animation on a property replaces the one running on it.

### Decision

- `Animate` gains `keyframes`: values the animation passes through on its
  way to `to`, each at an offset between 0 and 1 of its progress, and
  `keyframe_easings`, an optional curve for each segment.
- Every keyframe sets exactly the properties that `to` sets.
- `easing`, repetition, autoreverse, replacement, and cancellation keep
  their meaning for the timeline as a whole.

### Rationale

- A wobble, a bounce, or a pulse is declared once and plays on the display,
  smooth whatever the network does (principle 5).
- Keeping a timeline one animation leaves the rules, and the lack of
  animation identity, unchanged.
- The same properties in every keyframe keep the display's work a plain
  interpolation per segment; properties that need other keyframes go in
  separate animations, which run side by side.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A spring with mass, stiffness, and damping | One kind of motion only; keyframes can approximate it and express others |
| Animations queued one after another | Needs identity or ordering rules that replacement does not have |
| Keyframes that each set any properties | Every property needs its own list of segments; little gain over separate animations |

### Consequences

- The app library offers `Keyframes` and `SceneProxy::animate_through`.
- A spring can be added later as an easing, if keyframes are not enough.

## 9. Images are downloaded over HTTP from the session's own origin

**Status:** Accepted\
**Date:** 2026-12-21

### Context

Glass shows only over something it can bend: over a dark, plain
background, the launcher's lensed icons look flat until a light moves
across them. A textured background needs an image, and the protocol had
none. [Open question 2](open-questions.md) asks how a display should get
large content without carrying it in the session.

### Decision

- A layer's `background_image` names an image by its path on the origin
  the session came from. The display downloads it with HTTP GET and draws
  it over the background color, scaled to cover the frame.
- A path must start with a single `/`, so it cannot name another host.
- Until the image has loaded, or if it cannot be, nothing is drawn for it,
  and the app is not notified.

### Rationale

- HTTP brings caching by browsers, proxies, and CDNs, and keeps large
  downloads from blocking the session's transactions.
- Allowing only the session's origin keeps the trust rule of principle 6:
  an app cannot make the user's device contact third parties or the local
  network. The app's server stays in control of what each path serves.
- A path is the smallest reference that works: a display resolves it
  against an origin it already knows.

### Alternatives considered

| Alternative | Why not yet |
|---|---|
| Any URL | Lets an app track users through third parties and probe their networks |
| Content IDs, such as hashes, resolved on a base the session gives | Exact caching and integrity checking, but needs a way to publish content by hash; can be added as another field |
| Image bytes sent in the session | Large transactions delay everything behind them, and nothing is cached |

### Consequences

- An app that shows images needs its server to serve them over HTTP. An
  image published elsewhere comes through that server, as the WireOS server
  does with the photo behind its launcher: it downloads the photo, scales
  it, and serves it at a path of its own.
- Images private to a user need authentication, which is still open, as
  are other kinds of content such as video.

## 10. The display bounds what an app can make it hold, draw, or compute

**Status:** Accepted\
**Date:** 2026-12-21

### Context

The display validated each value against its range, but a review found
three ways an app could still get past that. An easing curve may overshoot
and keyframes take any valid values, so an animation could show an opacity
of 19.5 or a lens stronger than 0.9. Numbers only had to be finite, so
interpolating between two near the float limit overflowed to infinity.
Nothing limited the number of layers, and one transaction that built a
chain of 40,000 layers blocked the display for almost a minute in its cycle
checks.

### Decision

- Every displayed value is clamped to the range its message is validated
  against, after interpolation.
- Every number in a message is at most 1,000,000 in magnitude.
- A display holds at most 50,000 layers, and setting the children of a
  layer with more than 256 ancestors is invalid.
- A light whose direction comes out as zero while it is drawn gives way to
  the light from above.

### Rationale

- Principle 6: the display cannot trust the app to keep its curves tame or
  its trees reasonable, so it must enforce every bound itself. Clamping
  keeps the expressive overshoots that make motion feel alive, and only
  cuts off values that would mean nothing to draw.
- The magnitude limit is far beyond any layout, and it makes overflow
  impossible rather than checked for.
- The depth limit bounds the walk up the tree that a cycle check needs,
  without the display having to keep depths up to date.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Rejecting easing curves that overshoot | Overshoots are wanted for bounces, and keyframes would still leave the range |
| Leaving range checks to the renderers | Each renderer would need them, and they would differ |
| Limiting the depth of the whole tree | Needs the depth of every subtree kept up to date on each move |

### Consequences

- A deep tree can still be built from the bottom up, but its walks are
  bounded, and drawing visits each layer once.
- The app framework checks the limits on values in debug builds, so an app
  finds its mistake where it makes it.

## 11. The display shows hover and pressed looks by itself

**Status:** Accepted\
**Date:** 2026-12-23

### Context

A button that darkens while pressed, or an icon that lights up while
hovered, waited a round trip for the app to answer the pointer event, so
on a slow connection a press looked unanswered. These are the simplest
case of [direct manipulation](direct-manipulation.md), and of option 2 of
open question 4: a fixed vocabulary of responses to input, sent as data.

### Decision

- A new operation, `SetLooks`, gives a layer a hover look and a pressed
  look: values of opacity, background color, text color, transform, and
  shadow, with a transition in and a transition out.
- The display tracks the pointers itself, and shows a look while its state
  holds: hover while a pointer that is not down is over the layer's
  subtree, pressed while a pointer that went down on it is down and over
  it. Pressed is applied after hover.
- A look is shown on top of the layer's values and never changes them; the
  app is not notified when one begins or ends.

### Rationale

- Principle 5: what the user must see immediately runs on the display,
  as animations do, and the network only carries what changes the app's
  state.
- Principle 6: a look is data within the same bounds as properties, and
  the display runs no app code.
- Keeping looks off the layer's own values means that the app's sets and
  animations need no special rules while a look is shown, and that a look
  fades back to whatever the layer is by then.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Looks as fields of `LayerProperties` | Looks would become animatable and could nest, and setting one would be confused with setting a value |
| Telling the app when a look begins and ends | The app already gets every pointer event; a second report would only be redundant |
| Every property in a look | Text, images, gradients, and effects either cannot be interpolated or only under conditions; five properties cover presses and hovers |
| Animations started by the display on the layer's own properties | A set or an animation by the app would cancel them, and the end value would overwrite the app's |

### Consequences

- `Button` shows its pressed background through a look, and no longer
  animates it when the app receives the press.
- The display core learns about pointers, which it did not before: a display
  must report each pointer event to its scene, as well as to the app.

## 12. Gesture values are dragged by the display and followed by bindings

**Status:** Accepted\
**Date:** 2026-12-23

### Context

A slider's knob followed the finger only after a round trip, since the
`Slider` widget runs in the app. [Direct manipulation](direct-manipulation.md)
proposes gesture values for this and lists open points; step 2 needs the
smallest set that makes a slider work, and must leave room for snap
points, momentum, and rubber banding.

### Decision

- `SetGestureValue` puts a value from 0 to 1 on a handle layer, with an
  axis and the positions along it where the value is 0 and 1.
- A pointer that goes down on the handle drags the value: the value is the
  pointer's position along the axis, clamped to 0 to 1, until it goes up.
- Bindings make up to 16 layers show, for some of the properties a look may
  set, values interpolated between one end and the other. They replace the
  layer's own values for those properties.
- The display reports the value to the app with `GestureEvent`, when the
  gesture begins, as it changes, at most once a frame, and when it ends.
  The app can set the value, except during a gesture.

### Rationale

- Principle 5, as for looks (decision 11): the knob must follow the
  finger immediately.
- Replacing values is the simplest rule for how a bound property combines
  with the layer's own, and wrapping a layer in another gives both when
  they are needed.
- An absolute value, set by the pointer's position, lets a press on a
  track move the knob there; relative values belong with momentum, which
  scrolling needs.
- Reporting at most once a frame keeps the app informed without sending
  more than movement already does.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Bindings added to the layer's own transform | Needs rules for combining every property, and for the order of transforms |
| Values in pixels instead of 0 to 1 | Every binding would need its own range; 0 to 1 keeps the handle's geometry in one place |
| Telling the app only when the gesture ends | The app could not show the value elsewhere while it changes, such as a percentage next to the slider |
| Expressions for bindings | Code on the display, which the philosophy rules out (open question 4) |

### Consequences

- `Slider` moves its knob and fill through bindings, and receives its
  value from the display rather than computing it from pointer events.
- Toggles, scroll views, and pagers will extend `SetGestureValue` with
  snap points, taps, relative values, and edges.

## 13. Toggles are relative gesture values with snap points and taps

**Status:** Accepted\
**Date:** 2026-12-24

### Context

`Toggle` flipped only when the app received the tap, a round trip later,
and its knob could not be dragged. Step 3 of
[direct manipulation](direct-manipulation.md) gives gesture values what a
toggle needs.

### Decision

- A **relative** gesture value starts where it is and moves as far as the
  pointer does, instead of jumping to the pointer.
- **Snap points**, up to 16, are values the gesture value settles on when
  released: the nearest of them.
- A **tap**, a press that goes up within 4 logical pixels of where it went
  down, can move the value to the next snap point instead, wrapping from
  the highest to the lowest.
- One **transition**, a duration and an easing, moves the value when no
  pointer drags it: to a snap point after a release, and to a value the
  app sets.
- The `GestureEvent` that ends a gesture carries the snap point, so the
  app knows the outcome immediately, while the value is still moving
  there.

### Rationale

- A toggle is a value from 0 to 1, snapping to either end, that a tap
  flips and a drag can move; with these three additions, it needs nothing
  of its own on the display.
- Relative values are what scrolling will need too.
- A duration and an easing are how every other transition in the
  protocol is described. Springs can come later with momentum, which
  needs them.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A toggle operation on the display | Each kind of control would need its own operation |
| Springs for settling now | A second way to describe motion, before anything needs it |
| Reporting the end only when the value arrives | The app would learn the outcome a transition later |
| Taps that toggle between two values only | Next snap point covers a toggle and also, for example, a three-way switch |

### Consequences

- `Toggle` flips on the display when tapped, and its knob follows a drag.
- The app can still turn a toggle on or off; the knob slides there with
  the transition.

## 14. Clipping flattens the descendants and clips them in the shader

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view must hide what is scrolled out of it, and an app that grows
out of a rounded icon must be clipped to the icon's corners. Layers are
drawn in tree order, one quad at a time, and until now only a subtree
effect clipped, by drawing into an offscreen image.

### Decision

- `clips_children` on a layer clips its descendants to its frame and its
  rounded corners. Its own content and shadow are not clipped.
- A clipping layer flattens its descendants into its plane, as a subtree
  effect does, but without an image.
- Each quad carries its clips: for each, a matrix from the quad's
  coordinates to the clipping layer's, and the clip's size and corner
  radius. The vertices carry their position in each clip, and the fragment
  shader multiplies the coverage by how much of the pixel is inside each
  clip, antialiased like rounded corners.
- A quad carries at most two clips, the innermost. A clip that contains a
  whole inner clip is dropped, since it clips nothing more, so only clips
  that cross, nested more than two deep, lose an outer one.
- Hit testing applies the same clips.

### Rationale

- Flattening makes clipping well defined: a descendant lifted toward the
  eye would otherwise be seen beside its clip rather than inside it. CSS
  flattens under `overflow: hidden` for the same reason.
- Clipping in the shader keeps drawing in one pass, in tree order, with
  exact rounded corners, under any transform and perspective, and costs
  nothing where nothing clips. An offscreen image per clip would cost
  memory and a pass for every scroll view.
- Two clips cover a scroll view inside a clipped window, and the common
  deeper nesting, a scroll view inside a scroll view inside a window,
  usually has inner clips inside outer ones.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A stencil buffer | Needs a stencil attachment on every pass and a draw per clip; antialiased rounded corners are hard |
| Scissor rectangles | Only axis-aligned rectangles on screen: no rounded corners, rotation, or perspective |
| An offscreen image per clip | A pass and memory per clip, and a blurrier image under some transforms |
| Clipping in 3D without flattening | A descendant out of the plane has no single place inside the clip |

### Consequences

- Each vertex grows by 12 floats.
- Descendants of a clipping layer lose their own depth; an app that wants
  3D inside a clip puts a layer with `child_perspective` inside it.
- Layers entirely outside their clips are still drawn, invisibly, until
  the draw walk skips them.

## 15. Momentum is an exponential decay known at release, and wheels drag

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view must keep moving after a fling, on the display, and a mouse
or trackpad user scrolls with the wheel rather than by dragging. Step 4 of
[direct manipulation](direct-manipulation.md) adds both to gesture values.

### Decision

- A gesture value with a `deceleration_rate` keeps the speed it had over
  the last 100 milliseconds of a drag when released, and loses a fixed
  fraction of it each millisecond. It stops when it is slower than 0.02
  logical pixels per millisecond, or at 0 or 1.
- With snap points, momentum chooses the snap point nearest where it
  would stop, and the value moves there with the transition.
- Where it stops is computed at release, and the app receives it in the
  `GestureEvent` that ends the gesture.
- An app that sets the value it already has does not interrupt the
  motion.
- A gesture value with `wheel` moves immediately with the wheel over its
  handle, as a drag the other way would. Each move is reported as a
  gesture that begins and ends, coalesced until the app receives them.

### Rationale

- The exponential decay is what native toolkits use; its rate per
  millisecond is the familiar parameter (0.998 and 0.99 on iOS), and its
  end is known in closed form, so the app learns immediately where
  content will rest, for loading what will be seen there.
- Snap points with momentum are how paging works: the fling picks the
  page.
- Not stopping on a value the app already has lets a widget send its
  state back without fighting the display.
- Moving immediately with the wheel follows trackpads exactly, which
  already send smoothed and decelerating deltas.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Springs for momentum | A spring is for settling on a target, which momentum does not have |
| Reporting only when the motion ends | The app would learn where content rests only after it gets there |
| Sending wheel events to the app | A round trip per wheel turn, the problem direct manipulation solves |
| Animating each wheel notch | Smoother for wheels with notches, but trackpads, which send small deltas, would lag |

### Consequences

- `ScrollView` scrolls on the display, with a finger, a mouse, or a wheel.
- A mouse wheel that moves in notches scrolls in steps. Easing notches is
  left for later.
- *Amended 2026-12-31:* a wheel leaves a value with snap points between
  them no longer; it settles on one once the wheel stops
  ([decision 38](#38-a-wheel-settles-a-value-with-snap-points-once-it-stops-turning)).
- Rubber banding and springs, step 5, will change what happens at 0 and
  1: momentum that reaches them will run on, slowed, and spring back.

## 16. Apps describe their widgets as views, reconciled with the widget tree

**Status:** Accepted\
**Date:** 2026-12-24

### Context

An app built its widget tree once and changed it by hand in `update`.
Building was verbose, and a change of state that `update` forgot to show
left the UI stale ([Improving the widgets](widget-roadmap.md)). The
question was what apps should write instead, given that a server runs
many sessions and pays for each one's memory and CPU.

### Decision

- An app may implement `ViewApp` (now `App`, after design decision 17):
  `update` changes its state, and `view`
  returns a description of its widgets for that state, a **view**.
- After every message, the new view is **reconciled** with the last: they
  are diffed, and only what differs changes in the retained widget tree,
  and so in the scene graph.
- A view is a short-lived value. The widgets it describes stay, with
  their layers, their state, and what the display does with them by
  itself, such as looks and gesture values.
- The widgets are their own descriptions: `Label::new("Hi")` is a view of
  a label. A view of one widget can be given children, a sizing, and a
  style. Tuples, `Vec`, and `Option` are views of several widgets, and
  `AnyView` holds views of different types.
- Events stay messages, which are plain values.
- Changing widgets by hand, with `WidgetApp` (now `ImperativeApp`), stays,
  as the layer beneath
  and the escape hatch.
- This is ViewWire's own code. It uses no code of the projects it learns
  from.

### Rationale

- A UI computed from the state cannot miss a change.
- Describing a subtree in one expression removes most of the code that
  built it, so separate builders are not needed.
- Reconciling against the retained tree keeps what ViewWire depends on:
  each change is the few operations it needs, and a widget keeps its
  layers, so the display's own response to input is not disturbed.
- A view costs memory only while it is diffed; what a session keeps is
  one view and the widget tree. The CPU time to build and diff a view
  per message is the price. Views of unchanged state can later be
  skipped.
- Messages as plain values need no shared ownership, and can be recorded
  and replayed.

### Credits

The architecture, a tree of views reconciled with a retained tree of
widgets, with sequences of views as children, follows
[Xilem](https://github.com/linebender/xilem) and its
[design](https://raphlinus.github.io/rust/gui/2022/05/07/ui-architecture.html).
An app as `update` and `view`, with messages as plain values, follows
[iced](https://github.com/iced-rs/iced) and
[Elm](https://guide.elm-lang.org/architecture/). The word "reconcile" is
[React](https://react.dev/learn/preserving-and-resetting-state)'s.

### Before and after

The calculator shows the difference. In
[version 0.2.0](https://github.com/wireos-dev/viewwire/blob/v0.2.0/crates/viewwire-demo-server/src/calculator/mod.rs)
it kept a reference to every widget that could change, and updated them
by hand after each key:

```rust
pub struct Calculator {
    engine: Engine,
    readout: Option<WidgetRef<Label>>,
    keys: Vec<(Key, WidgetRef<Button<Key>>)>,
}

fn refresh(&mut self, cx: &mut Cx<'_, Key>) {
    let text = self.engine.readout().to_owned();
    let mut readout = cx.get(self.readout.expect("started"));
    readout.set_text(&text);
    readout.set_font(readout_font(&text));

    let selected = self.engine.selected_operator();
    for &(key, button) in &self.keys {
        if let Key::Operator(operator) = key {
            let style = if selected == Some(operator) {
                SELECTED_OPERATOR_STYLE
            } else {
                OPERATOR_STYLE
            };
            cx.get(button).set_style(style);
        }
    }
}

fn update(&mut self, cx: &mut Cx<'_, Key>, key: Key) {
    self.engine.press(key);
    self.refresh(cx);
}
```

As a view, its state is the engine alone, `update` only changes it, and
what `refresh` did is part of describing the readout and each key:

```rust
pub struct Calculator {
    engine: Engine,
}

fn update(&mut self, key: Key, _: &mut Commands<Key>) {
    self.engine.press(key);
}

fn view(&self) -> impl View<Key> + use<> {
    let text = self.engine.readout();
    let readout = Label::new(text).font(readout_font(text));
    let selected = self.engine.selected_operator();
    let keys = KEYS.map(|(key, text, cell)| {
        cell.with(Button::new(text, style_for(key, selected)).on_tap(key))
    });
    // ...the screen, the grid, and the body that hold them.
}
```

The code of the app itself, without its constants and tests, went from
80 lines to 56, and that of the Controls app from 92 to 73. Either way,
a key or a move of a slider sends the display the same few operations.

### Compared with Elm

What an app author writes is close to the Elm architecture, which reached
ViewWire through iced; what happens beneath is not.

| | Elm | Here |
|---|---|---|
| Messages | Plain values | The same; widgets already sent messages before this decision |
| `update` | A pure function from a message and the model to a new model | Mutates the app in place (`&mut self`), as iced does |
| `view` | A pure function from the model to a description | The same: it only reads the app |
| Data flow | One way: state, view, message, state | The same |
| How the screen follows | A virtual DOM is built whole and diffed by a general algorithm | Typed views, each diffed against the view at its position, update a retained widget tree, as in Xilem |
| State of a component | None: everything is in the model | Widgets keep state, such as a press, a scroll offset, or a gesture value, and the display moves some of it before the app is notified. This is the opposite of Elm, and what a remote display needs |
| Effects and subscriptions | `Cmd` and `Sub` | Not designed at the time, when an app had only `tick`; [design decision 18](#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be) later added commands |

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keeping only the retained tree, with builders | Less code to build a screen, but keeping it in sync stays manual |
| Fine-grained signals, as in Leptos and Slint | The least CPU per message, but a reactive graph in every session, and ownership that is harder in Rust |
| Using iced or Masonry as the widgets | Their widgets decide how they look under the pointer in the app and draw every frame, which would put a round trip in every hover, press, drag, and animation |
| Depending on `xilem_core` for the views | It fits, but its generality costs heavy generic types; a version for one widget tree is small |
| Handlers as closures over the app's state | Messages already work, and stay values |

## 17. App, ImperativeApp, and SceneGraphApp name how an app is written

**Status:** Accepted\
**Date:** 2026-12-24

### Context

After design decision 16, an app could be written at three levels: with
views, by changing widgets itself, or with layers. Their traits were
`ViewApp`, `WidgetApp`, and `App`. Those names said what an app was made
of, but an app of views is made of widgets too, so `ViewApp` and
`WidgetApp` did not say how they differ. The shortest name, `App`, went
to the lowest level, which few apps should use. Starting an app of views
took two adapters and a box.

### Decision

| Trait | Was | The app writes |
|---|---|---|
| `App` | `ViewApp` | `update` and `view` |
| `ImperativeApp` | `WidgetApp` | `start` and `update`, changing its widgets itself |
| `SceneGraphApp` | `App` | Layers, through `SceneProxy` |

- The adapters are `ViewAdapter`, which runs an `App` as an
  `ImperativeApp`, and `ImperativeAdapter`, which runs an
  `ImperativeApp` as a `SceneGraphApp` and was `AppAdapter`.
- `Session::new`, `Embedded::start`, and `AppView::start` take anything
  that implements `IntoSceneGraphApp`: an `App`, an `ImperativeAdapter`,
  or a boxed `SceneGraphApp`.
- `App` is exported at the crate's root.

The names are the same in TypeScript, where `Session` and `serveOnStdin`
take an `App` or a `SceneGraphApp`. In Rust only `SceneGraphApp` is
left: with the widgets removed, `Session::new` and `Embedded::start`
take a boxed `SceneGraphApp`, and `IntoSceneGraphApp` and `AppView` are
gone.

### Rationale

- The way most apps should be written gets the shortest name, the one a
  newcomer finds first.
- `ImperativeApp` names the style, not a use: it is the escape hatch for
  whatever views cannot describe, not only animations, though animations
  were why the launcher used it until design decision 18.
- `SceneGraphApp` is long and plainly low level, so it is not chosen by
  accident, and it uses ViewWire's term for the tree of layers.
- Taking an `App` directly means an app author never meets the adapters.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keeping `App` for the layers, and `ImperativeApp` and `DeclarativeApp` for the others | Clear, but the way most apps should be written would have the longest name |
| A name about animation for `ImperativeApp` | Animation is only why the launcher needs it now; once views can start animations from given values, it may not |
| `Program` or `Component` | An app is ViewWire's term for the role, and a component sounds like part of an app |

## 18. An update asks for commands, and effects are state where they can be

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The launcher was the last demo app that changed its widgets by hand. Its
view needed what changing state alone did not give: an app that grows
out of the icon that was tapped, so an animation that starts from a
given value; particles that burst when an app opens, an effect that
happens once; an app that starts and stops in an app view; and the
removal of a closing app once its animation is over, so the passing of
time.

### Decision

- `App::update` is given `&mut Commands<M>`. A command is work outside
  the app that ends in a message to it. The first is
  `after(delay, message)`, a timer, which the `ViewAdapter` keeps and
  checks every 10 ms; a test fires the timers immediately with
  `expire_timers`.
- What looks like a one-off command is described as state when it can
  be:
  - `Particles::scattered(bool)`: the particles burst when it becomes
    true, and gather back when it becomes false.
  - `AppView::running(start)` runs its app from when its widget is built
    until it is removed.
  - `.enter_from(style)`: a widget that is built animates from `style`
    to its own; a new key makes it appear again.
- A message for something that can be cancelled first identifies which
  one it is for, such as the launcher's `Closed(opening)`, so that a
  stale one is ignored.
- What the display moves continuously by itself, such as a scroll view's
  offset, does not become the app's state: following it would take a
  message for every frame of a scroll. The app moves it with a command
  instead: `commands.scroll_to(id, offset)`, or `glide_to` to move there
  with a transition. The command names the scroll view by a `ScrollId`,
  a value that the app creates and passes to the view, as iced's
  `scrollable::Id` does, so the app still holds no widget. An app that
  changes its widgets by hand has `WidgetMut::scroll_to`.
- `App::viewport_changed` tells the app its viewport, for what it places
  by hand, such as the icon an app grows out of.

### Rationale

- State that describes an effect is reconciled like any other: a view
  that says the same again does nothing, a test reads it from the app,
  and nothing can be fired twice or forgotten. A command is kept for
  what no state can describe, such as time passing.
- As in Elm, where `update` returns a `Cmd`, the app performs no effect
  itself: it asks, and gets the result as a message, so `update` stays
  easy to test.
- A parameter, rather than a return value, means an app that asks for
  nothing writes nothing in each branch of `update`.
- The launcher's opening and closing are still the same choreography,
  and it draws the same pixels as before.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Returning commands from `update`, as Elm's `Cmd` and iced's `Task` | Every branch would have to return one, even where nothing is asked for |
| Handles to widgets in views, to call `burst` or `start` on them | Brings back the bookkeeping of changing widgets by hand that views remove |
| Removal transitions in the framework, keeping a removed widget until its animation ends | Not needed by the launcher; [design decision 20](#20-a-layout-widget-owns-its-childrens-frames-and-animates-them) later gave them to layout widgets |
| A transition per property of an element | The launcher fades its app on a stack around the app view instead, which needs nothing new |


## 19. The UI objects an app is built from are called widgets

**Status:** Accepted\
**Date:** 2026-12-24

### Context

"Widget" also names the small panels of a phone's home screen or a
desktop: iOS's WidgetKit, Android's app widgets, and the widgets of
macOS and Windows. Since a display can run on a phone, the SDK's widgets
could be taken for those. Other frameworks name their UI objects
differently, so the name was weighed against theirs.

| Framework | The short-lived description | The retained object, with state, layout, and input |
|---|---|---|
| ViewWire | View | Widget |
| Flutter | `Widget` | `Element`, with a `RenderObject` for layout |
| SwiftUI, UIKit | `View` | `UIView`, `UIControl` |
| Jetpack Compose, Android | `@Composable` functions | Layout nodes; `View` in the older Android toolkit |
| React | Element, component | DOM node |
| X11 toolkits (Xt, Athena, Motif), Tk, GTK, Qt, egui, iced, Xilem (Masonry) | | Widget |
| WPF, WinUI | | `Control`, `UIElement` |

### Decision

Keep the name: a **widget** is a UI object that an app's UI is built
from, kept in the app with its state, its layout, and its input, and
drawn with layers. A view describes widgets. A feature that shows
ViewWire on a phone's home screen, if one is ever made, takes the
platform's name, such as "home screen widget", and not this one.

### Rationale

- The meaning matches the toolkits that use the word. It spread from
  the X Toolkit Intrinsics (Xt) and MIT's Project Athena in the 1980s,
  where it stood for "window gadget", and Motif, Tk, GTK, Qt, and the
  Rust UI libraries kept it. Home screen widgets came more than twenty
  years later, and are a product feature for users, not a word for
  writing UIs.
- X11 is a remote UI as well, and its split is close to ViewWire's: the
  X display keeps the windows, which the app changes by ID over the
  network, as the display keeps the layers; and a toolkit's widgets live
  in the app and are drawn with windows, as ViewWire's widgets are drawn
  with layers. Motif's **gadgets**, widgets without a window of their
  own that draw in their parent's, are a precedent for widgets that cost
  no layer, a weakness listed in
  [improving the widgets](widget-roadmap.md).
- Every other name is taken by something nearby:

| Alternative | Why not |
|---|---|
| View | ViewWire's views are the short-lived descriptions of widgets |
| Element | Flutter's elements are retained objects like widgets, but React's are descriptions, the opposite; HTML has elements too, and `Element` is already a kind of view |
| Component | In React, a unit of the app's own, with its own state, which is closer to the parts an app may be split into |
| Control | Suggests something to interact with, which a label or a stack is not |
| Node | Would be confused with the layers of the scene graph |

- Renaming would touch the `widgets` module, `Widgets`, `WidgetId`,
  `WidgetRef`, `WidgetMut`, `WidgetView`, and most of the documents,
  for a confusion that the context of an SDK already clears up.

## 20. A layout widget owns its children's frames and animates them

**Status:** Accepted\
**Date:** 2026-12-24

### Context

Layout sets frames: after each message the app handles, one layout pass
places the widgets that changed, and each frame that moved is set
immediately. So when a row is inserted in a column, the rows below it
jump to make room, and a new row appears, and an old one is removed,
without transition. [Widgets](widgets.md#layout) planned a call,
`cx.animate_layout`, that would animate every frame of one pass, as
`UIView.animate` does around a layout change in UIKit. It is a command
given by hand, which views avoid, and it says nothing about who decides
how a widget moves.

The display's part is not in question: it plays the animations it is
given, faithfully, and decides none. The question is which part of the
app decides them, so that two parts never animate the same thing in
different ways.

### Decision

- **The layout widget that places a child owns the child's frame**, as
  [the scene graph](scene-graph.md) already assigns `frame` to layout.
  It alone decides how the frame changes: when a layout pass moves or
  resizes the child, the frame animates with the layout widget's
  transition, or changes immediately if it has none. The child has no
  say: `Style` sets no frame, as it already does not, so nothing else
  can animate one.
- In a view, `.animate(transition)` on a layout widget, such as a column, a row,
  a grid, or a stack, gives it its transition. A layout widget without one
  inherits the transition of its nearest ancestor layout widget that has one, so
  that what is inside a sliding row moves with it; the owner is still the widget
  that places the frame. `Widgets::set_layout_transition` sets it for an app
  that changes its widgets by hand. It replaces `cx.animate_layout`, which was
  never built.
- **A layout widget decides how its children enter and leave.** It puts
  each child in an **item layer** of its own, which it owns, between
  itself and the child's root layer. A child that is added enters from
  the layout widget's enter style, such as faded and shrunk, on its item
  layer; a child that is removed leaves to its exit style there, and is
  removed when the exit has played. The child's own style is untouched,
  so the child's and the container's animations never meet on one
  property.
- A child placed for the first time takes its frame immediately, so it
  enters where it belongs.
- A pass that the viewport caused moves every frame immediately, so that
  resizing a window is not followed by animations chasing it.
- To make rows slide when they are reordered, give their views keys: in
  a `Vec`, a view reuses the widget at its index, so the rows' contents
  change instead and nothing moves.

### Rationale

- One owner per property is what keeps animations from conflicting.
  The layout widget computes the frames, so it is the one that can say
  how they change; letting a child's own `.animate` decide where it
  moves, as a first draft of this decision did, would have given the
  frame two owners.
- Entering and leaving are effects of the container, so the container
  owns the layer they play on. An item layer costs one layer per child;
  the design starts simple and correct, and is optimized only if it
  proves slow.
- **When to change the scene is always the app's decision.** The app
  times what it removes so that the animations it set have played, as
  well as it can: it chose their durations, and the display starts them
  when it applies the transaction, which a later removal reaches with
  the same latency. That is best effort, not a guarantee, and it need
  not be: a layer may be removed before its animation ends, and the
  display simply draws the next frame without it. So the app needs no
  report that an animation ended, and the display needs no notion of
  one.
- The display animates frames already, and a new animation starts from
  where the old one is shown, so a list changed twice in quick
  succession moves smoothly; the app sends one operation per moved
  frame, as before, an animation instead of a set.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The transition of the nearest animated view, the widget itself included | Gives a child a say over a frame its layout widget owns |
| `cx.animate_layout(transition)` for one pass, as `UIView.animate` | A command given by hand, which views avoid; and it animates every frame on the screen, not the part that changed |
| Entering and leaving on the child's own layer, with `.enter_from` | Opacity and transform belong to the child's style, so the container's effect and the child's own animations would share properties |
| Entering and leaving with only what the container owns, such as a frame growing from nothing | Saves the item layers, but cannot fade or zoom; an optimization to consider if item layers prove costly |
| A command that animates everything one `update` changes, as SwiftUI's `withAnimation` | Would compete with each layout widget's own transition |
| Animating layout with transforms instead of frames, as the web's FLIP technique does | The style owns the transform, and an app animates it, as the cards do |
| Animating viewport changes too | A window being resized would be followed by animations that lag behind it |
| Letting the display lay out and animate widgets | See [design decision 21](#21-the-app-lays-out-widgets) |

## 21. The app lays out widgets

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The app lays out widgets and sends frames. It cannot measure text
exactly, since the fonts are on the display, and a resize or a rotation
waits a round trip before the layout follows. Open question 9 asked
whether the display should run layout instead, for some subtrees or for
all, given styles such as flexbox and grid, as React Native's new
architecture runs layout next to the platform.

### Decision

- **The app lays out every widget**, and the display draws the frames it
  is given. No subtree is laid out by the display, and the two are not
  mixed: a frame has one owner, the layout widget that places it
  ([design decision 20](#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)).
- **Text is measured with the display's help.** The app asks the display
  for the sizes of the text it lays out, a whole batch in one message,
  such as every label of a screen, rather than one query per round trip;
  how the protocol asks is
  [open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has).
  Until then, text sizes are estimated, as now. (Since
  [decision 28](#28-the-display-reports-the-size-of-text-that-asks-for-it),
  the app does not ask: the display reports the sizes of text that is
  marked for it.)
- A resize waits a round trip for the new layout, as now.

### Rationale

- That the display plays what it is told does not settle this by itself:
  the display already carries out rules the app declares, such as gesture
  values with snap points and momentum, and could lay out by declared
  rules too. What settles it is that the app needs frames: to hit-test
  in its widgets, to know which rows of a long list are in view, and to
  move a widget from one place to another. With layout on the display, it
  would have to wait for the display to report them.
- One layout engine, in the SDK, lays out the same way for every display.
  Layout on the display would need an identical engine in each, on every
  platform, or the same app would be laid out differently.
- Mixing layout on both sides would give frames two owners, the
  conflict that design decision 20 removes.
- Flutter lays out entirely on its own side, and measures text exactly
  because it knows the fonts; with sizes from the display, ViewWire's
  app can do the same.
- The round trip for text is paid once per batch, and a resize is rare
  next to the messages an app handles; both can be revisited if they
  prove slow, for example with a display that stretches the old layout
  until the new one arrives.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The display lays out subtrees the app sends as styles, with an engine such as Taffy | The app would not know frames when it needs them, and every display would need the same engine |
| The app lays out, but some flexbox rules run on the display | Two owners for frames; kept out to keep the design simple |
| The display stretches or lays out a provisional frame on resize until the app answers | Not needed yet; may come if resizing proves slow |

## 22. The program on the user's device is called the display

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The program that draws the scene graph on the user's device was called
the viewer. The name had three problems:

- It shares its root with **view**, which means something else on the
  app's side: `View`, `App::view`, `ViewAdapter`, `AppView`, and
  `ScrollView`. Two unrelated things were one letter apart.
- It is VNC's word, as in VNC Viewer, for a program that shows a remote
  framebuffer, which is what ViewWire is not (principle 3).
- It says the program only looks. It also reports input, shows pressed
  looks, follows drags, and scrolls, all by itself.

### Decision

- The program is the **display**: the web display, a native display.
  The crate with its core is `viewwire-display`, and the protocol's
  envelopes are `AppToDisplay` and `DisplayToApp`.
- The hardware is a **screen**, never a display: an HDR screen, the
  screen's refresh rate. Display P3 keeps its name, being a color
  space's.
- As a verb, prefer **show** and **draw** where the display is the
  subject: the display shows a value, not "the display displays".
- Released entries of the changelog keep the old name, since they
  record what those versions called it.

### Rationale

- It is the X Window System's word for the same role: the end at the
  user's desk that draws for programs running elsewhere, named by
  `DISPLAY` and opened with `XOpenDisplay`; Wayland's central object is
  `wl_display` too. ViewWire already keeps "widget" from that lineage
  ([design decision 19](#19-the-ui-objects-an-app-is-built-from-are-called-widgets)).
- It has no root in common with view, so `View` and `ScrollView` can
  keep the names every UI framework uses.
- A display is expected to respond to input in front of it, as a touch
  screen does, where a viewer is not.
- The cost is that the word also meant the hardware and the verb. Both
  have plain replacements, screen and show, and the rule above keeps
  them apart.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keep **viewer** | The three problems above |
| Rename `View` instead | View is the word of Elm, SwiftUI, iced, and Xilem for a description of UI; changing it would cost more and explain less |
| **Terminal**, as an X terminal | Accurate in history, but now means a command line; a "web terminal" suggests a shell in the browser |
| **Player**, as Flash Player | Suggests video, which ViewWire does not send |
| **Compositor**, as in Wayland | Accurate for drawing, but too technical for app authors, and a browser has a compositor of its own |
| **Receiver**, as in Google Cast | Suggests it only receives; it also reports input |
| **Client** | Says who connects, not what the end does; and in X11 the client was the app |


## 23. A rubber band is one length, with a fixed coefficient and spring

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view stopped dead at its ends, which reads as an unresponsive
display. Step 5 of [direct manipulation](direct-manipulation.md) lets a
gesture value go beyond its ends and come back, on the display. The
proposal listed three sets of parameters for an edge: the rubber band's
coefficient, the spring's stiffness and damping, and the deceleration
rate.

### Decision

- `SetGestureValue` gets one field, `rubber_band`: how far beyond 0 and
  1 a pointer can pull the value at most, in logical pixels. 0 clamps,
  as before. A scroll view sends its own length along its axis.
- The display follows the pointer beyond an end by
  `(1 - 1 / (0.55 * x / d + 1)) * d`. The coefficient, 0.55, is fixed.
- A value released beyond an end returns as a critically damped spring
  with an angular frequency of 0.015 per millisecond, also fixed. It
  starts with the speed of the release.
- Momentum that reaches an end continues as the same spring, from the
  end, with the speed it arrived with, limited so that it goes no
  further than the band's length.
- Bindings extend linearly beyond 0 and 1.
- The app receives values clamped to 0 to 1. A scroll view's offset
  stays within its range, and the app needs no change.
- A wheel still stops at the ends.

### Rationale

- One length is all a scroll view has to say, and the display cannot
  infer it: the handle of another widget need not be as long as what it
  scrolls.
- The coefficient and the spring are what makes every scroll view on a
  device feel the same. Fixing them in the display keeps apps from
  drifting apart, and a native display can later use its platform's own
  values without a protocol change.
- A critically damped spring returns fastest without passing the end
  again, has a closed form, and takes an initial speed, so a fling that
  hits the end keeps its speed instead of stopping and starting.
- Clamping what the app receives keeps the rule that the app learns
  where the value will rest (design decision 15), and no widget has to
  know about values outside its range.
- Trackpads and wheels already send smoothed deltas, and those of
  browsers stop at the ends of what they scroll; pulling beyond with
  them would need the end of the wheel gesture, which the web does not
  report.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A boolean, with the handle's length as the band's | Ties the band to the handle's frame, which is not always the scrolled length |
| Coefficient, stiffness, and damping in the message | No widget needs them yet, and each app choosing its own feel is what a platform avoids; they can be added as optional fields |
| A spring as a general transition | Wider than this step: every animation would take it. It can follow, with the same model |
| Reporting values beyond 0 and 1 to the app | Pull-to-refresh will need how far the content is pulled, but as its own event; widgets today would each have to clamp |


## 24. An app in another process is shown by an app that stands in for it

**Decided:** 2026-12-25

### Context

Apps embedded in a host ran in the host's process
([design decision 2](#2-apps-run-inside-other-apps-on-the-app-side)), so a
crash in one took all of them down, and all had to be written in Rust and
built together. The apps of the demo are to run as processes of their own,
started by the launcher
([WireOS: processes and sandboxes](https://github.com/wireos-dev/wireos/blob/main/docs/multiprocess-sandbox.md)).

### Decision

- An app in another process is an ordinary app: it runs in a `Session` and
  speaks the protocol, over a byte stream with length-prefixed messages
  (`viewwire_sdk::stream`). It does not know it is embedded.
  `viewwire_sdk::serve` runs it on a Unix domain socket that the host
  passed as its standard input.
- In the host, `RemoteApp` is its proxy: a `SceneGraphApp` that forwards
  the events it is given to the remote app, and applies the transactions
  that come back to the host's `SceneProxy`. It is embedded like any other
  app, with `Embedded` or `AppView`, which give it its slot, its viewport,
  and its cleanup. (`AppView`, a widget, was removed with the Rust
  widgets; `Embedded` is what hosts use.)
- The remote app assigns its own layer IDs. `RemoteApp` creates a layer of
  the host's for each and rewrites every ID in every operation, so a
  remote app can only name layers it created. An operation that names
  another layer, or children the display would reject, terminates the app:
  its later messages are ignored.
- `RemoteApp` does no I/O. The host gives it a `Link`, which sends and
  receives whole messages without blocking. Processes and sockets are the
  host's responsibility.
- `RemoteApp` does not validate the values in an operation. A host that
  does not trust the remote app validates its messages in its `Link`,
  with the display's own `Scene`.
- `RemoteApp` polls for messages on its tick, every 8 ms. A way to wake
  an app when a message arrives is to replace this.

### Rationale

- A proxy app reuses everything embedding already does, and needs no
  second kind of `AppView`.
- Rewriting IDs is needed anyway, since two apps both number their layers
  from 1, and it is also what keeps a remote app out of its host's layers.
- Keeping I/O out matches `Session`, and lets a host use threads, an
  event loop, or a test's queue.
- Validating values needs the display's code, which the SDK does not
  depend on, and only a host that runs untrusted apps needs it.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The display connects to each app and composites them | Application logic on the device, and the host can no longer see or check what its apps draw |
| Forwarding the remote app's transactions unchanged, in a reserved range of IDs | The remote app would have to know its range, so it could not be an ordinary app, and a wrong ID would reach the host's layers |
| Validation inside `RemoteApp` | Makes every app depend on the display's core |

## 25. Keys are reported with their W3C names and their text, to the layer with the keyboard focus

**Decided:** 2026-12-27

### Context

The protocol reported pointers and nothing of the keyboard. The first
app that needs keys is a terminal emulator, a port of `st`, which needs
what X11 gave it for each key press: which key, the modifiers, the text
the press produced, and auto-repeat. A text field widget and ports of
toolkits such as GTK follow. WireOS's launcher service composites several
apps into one scene graph and forwards each app its input, so whatever
names the target of a key must let it tell whose key it is, and an app in
the background must never receive what the user types.

### Decision

- **Events.** The display sends a `KeyEvent` when a key goes down or up:
  the physical key as a W3C UI Events `code`, its meaning as a W3C `key`,
  the modifiers Shift, Control, Alt, and Meta, `repeat`, and on a down the
  `text` the press enters, if any. Every string is bounded, the display
  sends nothing beyond the bounds, and the app drops what breaks them
  ([protocol](protocol.md#keys)).
- **Focus.** The operation `SetKeyboardFocus` gives one layer the
  keyboard focus, or none. The display sends key events only while a
  layer has it, names that layer in each, and otherwise leaves every key
  to its platform. Only the operation moves the focus: the display never
  focuses what the user presses. Removing the layer removes the focus.
- **Embedded apps ask, and their host decides.** When an app runs inside
  another ([design decision 2](#2-apps-run-inside-other-apps-on-the-app-side)),
  its `SetKeyboardFocus` does not reach the display. `Embedded` keeps it
  as what the app asks for, and the host gives the focus to the app it
  lets the user type into, with its own `set_keyboard_focus`. The host is
  given every key event, and passes one on only to that app; `RemoteApp`
  passes it to its process only if the focused layer is one that process
  created. A host that does nothing gives no app any key.
- **The web display** listens for keys on the page, and while a layer has
  the focus it sends them and cancels the browser's default action for
  each key it sends. It keeps a short list for the browser and sends
  nothing of those ([protocol](protocol.md#the-web-displays-keys)).
- **Keys are not logged.** Neither the display nor the SDK writes a key,
  its text, or a key event to a log; an event that is dropped is reported
  by the name of the field that was wrong.
- **Input methods are left out**: composition, pasted text, and soft
  keyboards
  ([open question 11](open-questions.md#11-how-does-text-from-an-input-method-editor-reach-the-app)).
  The web display sends nothing while an input method composes.

### Rationale

- The W3C names are the one list of keys that is platform-neutral,
  maintained, and already produced by every browser. Other platforms'
  key codes map onto it, and a new key needs no change to the protocol.
- `text` travels with the key because only the display knows the layout,
  dead keys, and Caps Lock, and because a terminal emulator decides per
  key press: text if there is any, otherwise a sequence for the key and
  its modifiers.
- Sending keys only on request keeps keystrokes, the most sensitive
  input, away from apps that never asked, and leaves the browser its
  shortcuts on pages that take no text.
- One focused layer, named in each event, is what a host needs to route a
  key as it routes a pointer, by the part of its tree the layer is in,
  and what a widget tree needs to find the widget.
- The focus is asked for by apps and granted by hosts, because the
  display cannot tell the layers of one embedded app from another's: if
  an embedded app's operation went through, an app in the background
  could take the focus, and the keys, from the app the user sees.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Text as an event of its own, apart from the key | A terminal emulator would have to pair two events to tell Alt+a from a; text without a key (an input method, a paste) can become an event of its own later without changing this one |
| Keys as an enum | A table in every display, and a protocol change for each new key; the strings are bounded and validated instead |
| Platform key codes, such as X11 keysyms or the web's legacy `keyCode` | Tied to one platform, and `keyCode` is deprecated and differs between browsers |
| A flag for the whole app, "send me keys" | Says nothing of whose keys they are once apps are composited into one scene graph, nor which widget of an app they are for |
| A `focusable` layer property, with the display focusing what is pressed | Puts a policy in every display, needs a rule for layers that overlap, and gives an app no way to take keys before the first press, as a terminal emulator does when it opens |
| The display always sends keys | Keystrokes reach apps that never asked, and the web display would have to swallow the browser's shortcuts on every page |
| An embedded app's focus goes straight to the display, and the host only filters the events | An app in the background could not read the keys, but could take them from the app in front |

### Consequences

- An up may come without its down, and a down without its up; apps must
  not depend on pairs.
- A host of embedded apps has to grant the focus and forward the keys:
  WireOS's launcher service does neither yet, so its apps receive no
  keys until it does.
- A text field is possible but poor: every character makes a round trip,
  and there is no composition, selection by the platform, or clipboard
  ([open question 6](open-questions.md#6-how-does-the-display-show-editable-text)).

## 26. The display sends what it has, unasked, and names its features

**Decided:** 2026-12-28

### Context

Open question 5 asked how an app learns what only the display knows,
first the fonts, for layout; open question 10 asked how an app learns
which features of the protocol a display supports. A terminal's grid,
labels' widths, and keys the display may or may not send all wait on
both ([fonts and text measurement](font-rendering.md)).

### Decision

- **One message, sent unasked.** The display sends `Capabilities` right
  after the first `Viewport`, with no request from the app, and again
  whenever any of it changes, as when the window moves to another
  screen. Each one replaces the last whole.
- **It carries** the features the display supports, as names such as
  `keys`, `fixed-pitch-text`, and `text-size-reports`; the device pixel
  ratio; the physical density of the screen, in its pixels per inch, as
  an optional field that a display leaves out when it does not know it;
  and, for each generic family, the advance of "0", the ascent, the
  descent, and the line height, in ems
  ([protocol](protocol.md#capabilities)).
- **Every value is bounded**, the display sends nothing beyond the
  bounds, and the app drops a message that breaks them, as for keys.
- **The web display never sends a density**, because no browser API
  gives one.
- **No protocol version number.** The features are the version: a
  feature that a display supports is named, and one it lacks is not. The
  baseline, what every display does without naming it, is the protocol
  as it is today, except the features listed. The app sends no list of
  its own: the display already ignores what it does not know, so an
  app's features need no announcing.
- **SDKs.** `SceneProxy::capabilities` in Rust, `SceneProxy.capabilities`
  in TypeScript, `capabilities_changed` on the app; `Embedded` passes a
  change on, and `RemoteApp` sends the capabilities to its process right
  after the viewport and again when they change.

This answers the first part of
[open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has),
with the handshake of its option 1, and settles open question 10, how
the protocol is versioned, with its option 3, a list of named features;
that question is removed.

### Rationale

- Facts every app needs at the start are worth sending before the app
  asks: a query would put a round trip in front of the first layout,
  for an answer that is the same for every app.
- Re-sending the whole message on a change is simpler than a delta, and
  the message is a few hundred bytes.
- Names are as fine as features get, and a display that lacks one loses
  only that one, where a version number would make it claim an older
  version and lose everything since. The list grows, but it is bounded,
  and each name is a short string.
- Metrics of the generic families tell an app a monospace font's cell
  and a line's height without naming installed fonts, which would help
  fingerprint the device.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A query from the app and an answer | A round trip before the first layout, for facts every app needs; queries remain possible for what only some apps need |
| A protocol version number | A display that lacks one feature must claim an older version and lose every later one |
| A version for each part of the protocol, as Wayland does for each interface | More to negotiate and test than names, and no finer |
| The app announces its features too | The display ignores what it does not know already; nothing it would do differs |
| Sending the message once, never again | A window that moves to another screen changes the density, and a font that loads changes metrics |
| The device's physical density estimated on the web from the user agent or the screen's size | Wrong as often as right, and a value an app would trust; unknown is stated as unknown |

### Consequences

- An app must work without the message, from an older display, and
  treat a feature it does not see as absent.
- On the web, a physical size can only be approximated, as CSS does:
  a logical pixel is taken as 1/96 inch.
- Queries, for what only some apps need, such as the largest texture or
  HDR, are still open in open question 5.

## 27. Monospaced text is placed on a grid of cells by the display

**Decided:** 2026-12-28

### Context

WireOS's
[terminal experiment](https://github.com/wireos-dev/wireos/blob/main/docs/experiments/terminal-grid.md)
showed that an app cannot keep a grid with the display's fonts: the
monospace font's advance is the display's, and every glyph from a
fallback font, box drawing and CJK, has another one, so the rest of a
row moves off its columns. Metrics from the display (decision 26) give
the cell, but not the fallback glyphs' advances.

### Decision

- **`Text.cell_width`.** When it is above 0, the display places each
  grapheme cluster (UAX #29) at a multiple of it, two cells for a
  cluster whose first character has the East Asian Width W or F, one
  otherwise, whatever font each glyph comes from. The text is as wide as
  its cells and is aligned as such. 0 is proportional text; a negative
  value or one above 1024 is invalid.
- **A glyph narrower than its cells is centered in them; a wider one is
  condensed horizontally to fit**, never clipped and never spilling into
  the next cell. The web display condenses by the advance a glyph whose
  ink reaches an edge of its advance, as box drawing does, and moves,
  unscaled, a glyph whose ink lies inside it, as an arrow's does.
- **The feature is named `fixed-pitch-text`.** An older display draws
  the text proportionally.

### Rationale

- Only the display knows which font draws each glyph, so only it can
  put every glyph in its cell.
- Condensing keeps every glyph whole and the grid intact; clipping cuts
  off parts of characters, and spilling overlaps the next one. Terminals
  such as Ghostty and kitty fit wide glyphs to their cells in the same
  way.
- Centering a narrow glyph is what terminals do with an ideograph in its
  two cells.
- Condensing by the advance, not by the ink box that a 2D canvas rounds
  to whole pixels, keeps box-drawing lines joined: by the ink, they had
  seams a pixel wide ([measurements](font-rendering.md#measurements)).

### Alternatives considered

| Alternative | Why not |
|---|---|
| A text layer for each cell | Thousands of layers for a screen, as the experiment measured |
| A grid layer, a cell array in one layer | More protocol for the same pixels; not worth it until large screens with a color per cell need it |
| Font metrics only, the app placing runs | Fallback glyphs still have other advances |
| Clipping a wide glyph to its cells | Cuts off parts of characters |
| Letting a wide glyph spill into the next cell | Overlaps the next character, and the next cell's background hides it |
| Width by `wcwidth` of the whole cluster, or emoji presentation | The first character's East Asian Width is what terminals mostly agree on; the rest can be refined |

### Consequences

- The web display segments graphemes and looks up East Asian Width,
  which adds about 15 KB, gzipped, to its download.
- The app knows the width of a fixed-pitch line without measuring:
  cells times the cell width.
- Only monospaced text should use it; a terminal port, such as the one
  of `st`, can adopt it.

## 28. The display reports the size of text that asks for it

**Decided:** 2026-12-28

### Context

[Decision 21](#21-the-app-lays-out-widgets) has the app lay out with
text sizes from the display, asked in batches, and left the message to
open question 5. Widgets estimate text sizes until then.

### Decision

- **`Text.report_size`.** The display measures such text once it is laid
  out, displayed or not, and whenever its size differs from the last
  report: a font that loads, a change of the text, a change of
  capabilities. It sends a `TextSizeEvent` with the layer, the width
  (the advance, which the horizontal alignment places), the height (the
  line box, which the vertical alignment places), and the baseline, at
  most one per layer per frame ([protocol](protocol.md#text-sizes)).
- **It is asynchronous.** The app lays out with its estimate and again
  when a report arrives; the last report is right once the display has
  applied all the app sent.
- **Reports are routed like keys.** `Embedded` passes a report to its
  app only for one of the app's own layers, and `RemoteApp` passes its
  process only reports of the layers it created. In TypeScript, a
  widget hears the reports of its own layers in its `textSize` method.
- **No widget uses it yet.** `Label` still estimates; making it use
  reports is the next step ([TODO](../TODO.md#widgets)), and the jump
  from estimate to report that it causes is to be solved then. (Since
  0.8.2, `Label` and `Button` lay out by reports, and the jump is
  accepted; see [widgets](widgets.md#text-is-measured-by-the-display).)
- **The feature is named `text-size-reports`.**

This supersedes the batch query of decision 21: the app does not ask
the display to measure, it marks the text whose size it wants.

### Rationale

- A report needs no round trip in the app's way: the first frame shows
  at once, with the estimate, and a request would hold every layout
  that meets new text for a round trip.
- Reports measure what is drawn, with the font that draws it, fallback
  glyphs and kerning included, and come again when the fonts change,
  which a one-time answer would not.
- Asking with a flag on the text, rather than for strings apart from
  layers, keeps the display's work bounded by the scene's limits: one
  measurement for each text that asks and changed.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A synchronous measure request, in batches, as decision 21 planned | A round trip in every layout that meets new text; does not help fixed-pitch text; with shared fonts the app could measure itself |
| Fonts shipped with the display, measured by the app | The download grows by megabytes ([option C](font-rendering.md#c-fonts-shipped-with-the-display)) |
| A font file the app names, so that both ends have it | A font parser is attack surface, and downloads are undecided ([option D](font-rendering.md#d-a-font-file-the-app-names)) |
| The app shapes with HarfBuzz and sends glyph IDs | Needs the same font file on both ends, as D does ([option F](font-rendering.md#f-the-app-shapes-text)) |
| Reporting every text's size | Most text needs none, and each report is a message |

### Consequences

- A widget that adopts reports changes size a frame or two after it
  appears.
- Every message the display sends to the app about a layer can name one
  the app has removed; reports, like gesture events, may.

## 29. The display draws box drawing, blocks, and Braille to the cell's edges

**Decided:** 2026-12-28

### Context

With fixed-pitch text (decision 27) the box-drawing glyphs of a
terminal stay in their columns, but WireOS's ports of `st` and Ghostty
showed gaps between rows in every vertical line of a box: a font's
glyph spans the font's own line box, 17.55 logical pixels of Noto Mono
at 15, and the app's rows are 18 apart. Terminals, Ghostty, kitty,
WezTerm, and Alacritty among them, draw these characters themselves
for this reason. The display has no cell height to draw them to: its
line box is the font's.

### Decision

- **`Text.cell_height`.** Fixed-pitch text may give the height of its
  cells, which becomes its line box: the vertical alignment places it,
  the font's ascent and descent are centered in it, and a size report
  gives it as the height. 0 is the font's line box, as before. Above 0
  without a cell width, negative, or above 1024, it is invalid.
- **Always in fixed-pitch text.** There, the display draws every
  grapheme cluster that is one character of box drawing (U+2500 to
  U+257F), block elements (U+2580 to U+259F), or Braille (U+2800 to
  U+28FF) as shapes that fill the cell, in the text's color; no
  property asks for it. Proportional text keeps the font's glyphs.
- **The shapes** are those of Ghostty's sprite font, whose geometry
  `viewwire_display::box_drawing` follows: lines through the cell's
  center that reach its edges, light lines a sixteenth of the em wide,
  heavy ones twice that, double lines, dashes evenly spaced across
  cells, rounded corners as quarter curves, diagonals, eighths of
  blocks, quadrants, shades at a quarter, half, and three quarters of
  the color's alpha, and Braille's eight dots on a grid. Everything is
  on whole pixels of the screen
  ([fonts and text measurement](font-rendering.md#box-drawing)).
- **The web display** draws them into the text's texture with the 2D
  canvas, so that WebGPU and WebGL 2 show the same pixels, and rounds
  the cell height up to a whole pixel of the screen, so that rows
  overlap by less than a pixel rather than leave a gap.
- **The feature is named `box-drawing`.** An older display ignores
  `cell_height` and draws the font's glyphs.

### Rationale

- Only the display knows the pixels of the screen, so only it can put
  a line on the same pixels in two neighboring cells.
- A font's box drawing does not fit any cell but the one it was
  designed for; no terminal user wants the gaps, and every terminal
  that draws these characters itself does so without asking. A
  property would be one more thing for every terminal port to set.
- The cell height has to be the app's: it is the pitch of its rows,
  which it chooses, often on whole logical pixels and with some
  leading. Centering the font in it is what terminals do with extra
  line height.
- Following Ghostty's geometry gives shapes already tuned for every
  character of the ranges, light and heavy junctions and doubled lines
  included.
- Braille is in scope because btop and other monitors draw their graphs
  with it, a font's dots are not on a grid that continues into the
  next cell, and the pattern is computed from the code point.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A property that asks for the shapes | Every terminal would set it; nothing wants the gaps |
| The layer's frame as the cell's height | Text is placed in its frame by alignment, and a frame taller than a row would stretch the lines |
| The font's line box, rounded, as the cell height | Rows the app spaced otherwise still have gaps, and the app could not choose its leading |
| Geometric shapes U+25E2 to U+25FF (triangles of a cell's corners) too | Rare in terminal programs, and a font's triangle need not join a neighbor; left for later |
| Symbols for Legacy Computing, U+1FB00 to U+1FBFF | Over 200 shapes, sextants and wedges among them, which few programs use; sextants, the most used, can come next as blocks do |
| Shades as a dither pattern | A pattern beats against the screen's pixels when scaled; Ghostty also fills with alpha |

### Consequences

- A terminal port sets `cell_height` to its row pitch to get boxes
  without gaps.
- The web display grew by 12 KB of WebAssembly, before compression.
- Characters drawn as shapes ignore the font: an app cannot have a
  font's own box drawing in fixed-pitch text.


## 30. Pointer events carry every button and the modifiers, and a layer may take the wheel

**Decided:** 2026-12-28

### Context

A `PointerEvent` reported the primary button only, with no modifier,
and the display kept the wheel for gesture values
([decision 15](#15-momentum-is-an-exponential-decay-known-at-release-and-wheels-drag)). WireOS's port of
Ghostty needs more of a mouse than that: a terminal selects with Shift
held, pastes with the middle button, opens its menu with the secondary
one, reports buttons and the wheel to programs such as `vim` and
`htop` that ask for mouse reporting, and scrolls its scrollback with
the wheel by lines it counts itself. A browser also shows its own
context menu on a right click, over the terminal as over anything.

### Decision

- **Buttons.** A `PointerEvent` has `button`, the button that went
  down or up, numbered as the W3C Pointer Events specification numbers
  them (0 primary, 1 middle, 2 secondary, 3 back, 4 forward, 5 eraser,
  up to 31), and `buttons`, those held after the event, bit n for
  button n. The primary button keeps `PHASE_DOWN` and `PHASE_UP`, which
  looks and gesture values follow; any other goes down and up with the
  new phases `PHASE_BUTTON_DOWN` and `PHASE_BUTTON_UP`, which move no
  look and no gesture value and capture nothing. `button` is 0 except
  with those, and both ends reject an event that breaks this, for the
  phases they know.
- **Modifiers.** Every `PointerEvent` has `shift`, `control`, `alt`,
  and `meta`, as a `KeyEvent` has
  ([decision 25](#25-keys-are-reported-with-their-w3c-names-and-their-text-to-the-layer-with-the-keyboard-focus)).
- **The wheel.** A layer that sets `wheel_events` asks for the wheel:
  over it or a layer within it, the display sends a `WheelEvent` to the
  innermost such layer, with the pointer's position, the deltas in
  logical pixels, lines, or pages (`delta_mode`, raw as the platform
  gives them), and the modifiers, and moves no gesture value. A handle
  that takes the wheel and lies within it, closer to the pointer, still
  scrolls, so a scroll view inside a terminal scrolls by itself; one
  that a pointer drags does not count.
- **Pinch and horizontal wheels are not special.** A trackpad's pinch
  comes as Control with the wheel, as browsers give it, and goes to a
  layer that asks, where it would otherwise zoom the page; the display
  does not turn Shift with a vertical wheel into a horizontal one, and
  passes both deltas as they are.
- **Coalescing.** As for movement
  ([decision 7](#7-pointer-movement-is-reported-coalesced-to-one-per-frame)),
  the display adds up the turns between frames into one
  event, sends it with the frame's movement, and holds it while the
  connection is backed up, as it does movement; it flushes the sum
  before a turn over another layer, in another unit, or with other
  modifiers, and before any press, so no event is reordered with a
  press. Deltas are clamped to 1,000,000.
- **The context menu.** A layer that sets `suppress_context_menu`, or
  one within it, keeps the platform's context menu away; elsewhere the
  platform's menu shows, as before. The web display cancels the
  `contextmenu` event there and nowhere else.
- **Touch is unchanged.** A touch or a pen's contact is the primary
  button, and comes as before.
- **Features.** A display that does this names `pointer-buttons` and
  `wheel-events` in its capabilities. An older display sends none of
  the new fields and ignores the properties; an older app ignores the
  fields, the phases, which decode as unknown, and the message.
- **Hosts** pass a `WheelEvent` on only to the app whose layer it
  names, as they do a key
  ([decision 24](#24-an-app-in-another-process-is-shown-by-an-app-that-stands-in-for-it)): `Embedded::wheel` in the Rust SDK, and
  `RemoteApp` over its process's layers only. A widget receives the
  wheel through its `wheel` method; widgets hear the primary button
  only, for now.

### Rationale

- New phases for the other buttons keep every app built before them
  correct: it ignores a phase it does not know, where a right click
  reported as `PHASE_DOWN` would press its buttons and drag its sliders.
- The W3C's numbering is what browsers, and the programs a terminal
  reports to, already use; a mask in that numbering lets an app tell
  which buttons a drag holds without keeping state.
- The wheel goes to the app only where it asks, so that scroll views,
  whose wheel the display handles without a round trip (decision 15),
  keep scrolling locally; and the innermost wheel-taking handle wins
  over an outer layer that asks, as the innermost scroll view wins
  today.
- Raw deltas let a terminal count lines as it does natively; converting
  them would lose the platform's distinction between a notched wheel
  and a trackpad.
- Suppressing the context menu everywhere would take a standard
  control away from every app that does not handle the secondary
  button.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Report every button with `PHASE_DOWN` and `PHASE_UP` | Older apps would take a right click for a press |
| A message for buttons apart from `PointerEvent` | Buttons and movement would race; one message keeps them in order |
| Send every wheel to the app | Scrolling would wait for a round trip, and an app that ignores it would scroll nothing |
| Send the wheel to the layer under the pointer, without asking | Same as above, and the deepest layer is rarely the one that scrolls |
| Convert the deltas to logical pixels always | A terminal scrolls by lines, and would have to guess how many pixels a line was |
| Turn Shift with the wheel into a horizontal wheel | Platforms differ; an app that wants it can do it with `shift` |
| A separate pinch event | The platforms that pinch on a trackpad report it as Control with the wheel already; a gesture event can come later with touch pinches |
| Suppress the context menu over the whole drawing area | Takes the platform's menu away from apps that have none |

### Consequences

- A terminal port sets `wheel_events` and `suppress_context_menu` on
  its terminal layer, and handles `PHASE_BUTTON_DOWN`,
  `PHASE_BUTTON_UP`, `buttons`, the modifiers, and `WheelEvent`.
- Code in Rust that builds a `PointerEvent` itself, as WireOS's
  launcher service does, must give the new fields;
  `PointerEvent::new` gives the plain values. The same holds in
  TypeScript.
- Widgets hear the other buttons only once a widget needs them.

## 31. Text fields are edited by the display's own controls

**Decided:** 2026-12-29, by the owner: the text is the display's
platform's to edit. The shape of the protocol below is proposed.

### Context

An app needs fields that people type into, in any language: with an
input method editor for Chinese, Japanese, and Korean, with right-to-left
scripts, with the clipboard, spell checking, and a phone's soft keyboard.
WireOS's Calendar and Reminders need single and multi-line fields, and
its Notes app needs rich text. Option 3 of
[open question 6](open-questions.md#6-how-does-the-display-show-editable-text),
an app that draws the text and edits it key by key, was tried first and
dropped: an app cannot do input methods, bidirectional text, and the
rest of what a platform's text controls do, and doing part of it is
worth nothing. So this is option 1: a platform control over the canvas.

### Decision

- **A text field is a layer property.** `LayerProperties.text_field`
  makes a layer a field of one line, of lines that wrap, or of rich
  text, with its purpose, which chooses a soft keyboard, its
  placeholder, font, color, alignment, and padding, and its value. The
  display puts its platform's control over the layer, where the screen
  shows it, with the layer's transform, clipped to the innermost layer
  that clips it, and hidden while the layer is not shown. The layer
  draws the field's background and border; the control is transparent
  and draws the text, caret, selection, and composition.
- **The text is the display's while the user types.** The app sets the
  value with a revision, and the display shows it only when the
  revision is newer than any it has shown, so that an app sending back
  what it heard, or describing the field again, never takes back
  typing. A `TextFieldEvent` reports each change, at most one a frame,
  with the value, the selection, and the revision the display had
  shown; an app that has set a newer one since drops it, since the
  user typed into text it replaced. It also reports focus, blur, and
  Enter in a single line.
- **Focus follows the control.** `SetKeyboardFocus` on a field focuses
  its control; a press on the control gives the field the keyboard
  focus, the one move of the focus a display makes itself, and the
  control's blur takes it away. Hosts keep the focus where the display
  put it. Keys typed into a control are its own, but for Escape, Tab,
  and shortcuts the control does not use for editing.
- **Rich text is Markdown.** The value of a rich text field is
  Markdown, of a subset that WireOS's Notes app stores as it is: `#`,
  `##`, `###`, fenced code, `**`, `*`, `~~`, `<u>`, `* ` bulleted,
  `- ` dashed, `1. ` numbered, `- [ ] ` and `- [x] ` checklists, and
  two spaces of indentation a level. Each line is a block, so that an
  empty line is an empty paragraph and the two forms convert into each
  other without loss. `EditTextField` applies a command at the
  selection, a style, a paragraph style, a list, indentation, undo, or
  redo, as the platform's own editing commands do, in the field's undo
  history, so that an app's toolbar or system menu can drive it.
- **The web display** uses an `<input>`, a `<textarea>`, and a
  `contenteditable` element. It builds rich text from Markdown with
  `createElement` and text nodes only, reads it back after each edit,
  runs only editing commands that insert no markup, and pastes plain
  text. A press on a checklist item's box checks it.
- **The library** has a `TextField` widget for all three kinds, which
  keeps the app's text, and `Commands.focusField` and
  `Commands.editField`.

### Rationale

- The platform's controls already do everything an editor needs in
  every script and with every input method; the display's job is only
  to place them, and an app on another display gets that display's
  platform's controls.
- A revision, rather than comparing texts, lets the app say "this is
  new" with nothing to diff, and lets both ends tell a stale event.
- Markdown as the value keeps the protocol free of a document model
  and a sanitizer, and is what Notes stores.
- Lines as blocks make the conversion exact; CommonMark's paragraphs
  would join lines that the editor shows apart.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The app draws and edits the text (option 3 of open question 6) | Input methods, bidirectional text, and selection are beyond what an app can do well; tried, and dropped |
| The value as HTML | Markup from the app would reach the page, and the display would need a sanitizer |
| A document model in the protocol for rich text | Much more protocol, and Notes would convert it to Markdown anyway |
| Every edit as a delta | Merging deltas is not needed while the text is the display's as the user types |
| Commands as markup the display inserts | The browser's `insertHTML` would put app markup in the page |

### Consequences

- **The control is above every layer.** A layer drawn over a field
  does not cover its text; an app keeps sheets and menus away from
  fields it does not hide.
- The field's text is drawn by the platform, in its fonts, which can
  differ slightly from the canvas's.
- Text sizes of fields are not reported; a field's height is the app's
  to choose.
- A checklist item made with Enter after a checked one starts checked,
  as the browser copies the item; and the browser's `execCommand`,
  which is deprecated but the only one that edits with undo, may
  change. Both are for later.

## 32. Frosted glass blurs the backdrop, not the subtree

**Decided:** 2026-12-29, for WireOS 0.7.2: frosted glass, and not glass
that bends what lies behind it.

### Context

The system menu, which the system UI draws over the app in front, the
launcher's open folder over the home screen, and the bar over every app
should look like frosted glass: what lies behind each shows through,
blurred, under a translucent tint. Design decision 6 made effects that
read pixels apply to a layer's own subtree, and planned a blur among them.
A subtree does not contain what lies behind it, which here is often
another app's.

### Decision

- **`backdrop_blur`, a layer property,** blurs with a Gaussian everything
  drawn before the layer into the same image, the screen or the image of
  the nearest ancestor with a subtree effect, and draws it in the layer's
  frame, rounded corners, and clips, under its background. Its radius is
  from 0 to 100 logical pixels and animates. It does not affect hit
  testing. Displays that do it name the feature `backdrop-blur`.
- **Its cost is bounded.** The region is shrunk by an integer factor
  before the Gaussian, so the passes read a bounded number of texels per
  pixel whatever the radius; a frame blurs at most 16 backdrops, and a
  display may draw more without their blur.
- **No blur subtree effect** for now: nothing needs one.
- **Only blur.** Effects that move what lies behind a layer, such as
  refraction, are not added while Apple's patents on such materials stand.
- The details are in [backdrop-blur.md](backdrop-blur.md).

### Rationale

- Frosted glass is defined by what is behind it. Only the display has
  every app's layers at hand, and it never gives their pixels to the app
  that asks for the blur.
- Decision 6 avoided the backdrop because the result depends on drawing
  order and unrelated layers. A blur is a low-pass filter: what shows
  through is meant to be vague, so that dependence does no harm here,
  while it would for a lens.
- Shrinking before blurring is what every frosted-glass implementation
  does; it makes a large radius cheaper than a small one at full size.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A blur subtree effect, as decision 6 planned | Cannot blur another app's layers, or the home screen under a folder without a copy of it |
| Apps draw a blurred copy of their own background | Works only for what the app draws itself, and costs a second copy of the background |
| A full-resolution Gaussian | Its cost grows with the radius |
| Refraction, as Liquid Glass | Apple's patents |

### Consequences

- What a frosted layer shows depends on what is drawn before it; a layer
  that should not show through glass is drawn after it.
- Each blurred layer splits the pass it is drawn in, and costs a copy of
  its region and three small passes.
- Decision 6 stands for effects that move pixels.

## 33. The display measures the round-trip time with a ping of the protocol

**Decided:** 2026-12-29, for WireOS 0.8.1.

### Context

The web display's debug overlay shows the frames drawn and the bytes
sent each second, but not how long the app takes to answer, which is
what a user of an app in the cloud feels first.

### Decision

- `DisplayToApp` carries a `Ping` with an id, and `AppToDisplay` a
  `Pong` with the same id, which the app's session sends at once, ahead
  of its transactions. The display times the round trip on its own
  clock; the web display pings as a connection opens, and after that
  only beside another message it sends, at most every 2 seconds, never
  on an idle connection, and shows the result in its debug overlay.
- The outermost session answers, and a host never passes a ping on.
- The details are in [protocol.md](protocol.md#round-trip-time).

### Rationale

- The browser's WebSocket API exposes neither WebSocket's own ping nor
  its timing, so a display in a browser cannot measure latency without
  a message of the protocol.
- Answering in the session, not in the app, makes every app written
  with the SDKs answer, and keeps a busy app's work behind the pong.
- Timing on the display's clock alone needs no clock synchronization,
  and the id lets the display ignore a pong it did not ask for.

### Alternatives considered

| Alternative | Why not |
|---|---|
| WebSocket's ping and pong frames | Not exposed to a page, and would end at the server that relays the bytes, not at the app |
| The time between an input event and the transaction it causes | Includes the app's work, and not every event causes one |
| A ping every few seconds, idle or not | Keeps a mobile network's radio in its power-hungry state, and uses data, while nothing else is sent |
| A ping that carries the display's send time | Ties the message to one clock's units; an id does the same with less to validate |

### Consequences

- A connection that is in use carries a few bytes more each way, at
  most every 2 seconds; an idle one carries nothing more after its
  first ping, which spares the radio and the data of a mobile network.
  Its round-trip time is then the last measured, which may be old.
- Through WireOS, the round trip ends at the launcher service, so it
  measures the network, the server's relay, and the service's event
  loop, not an app behind it.

## 34. The drawing area ends above the soft keyboard that keys brought up

**Decided:** 2026-12-31, for the open item of keeping the Terminal's
cursor line above an iPad's on-screen keyboard.

### Context

A tap on a layer that takes keys and is no text field focuses the web
display's hidden control, which brings up the soft keyboard (see
[protocol.md](protocol.md#keys)). Safari on iOS draws the keyboard over
the page and shrinks only the visual viewport; the layout viewport,
which the canvas fills, keeps its size, and no setting asks otherwise:
Chrome on Android's `interactive-widget=resizes-content` is not
supported in WebKit
([Chrome's article](https://developer.chrome.com/blog/viewport-resize-behavior),
[WebKit bug 230225](https://bugs.webkit.org/show_bug.cgi?id=230225)).
For a real form control Safari scrolls the page to show it, but the
hidden control sits at the canvas's top left, so nothing moves, and a
terminal's cursor line, at the bottom, is under the keyboard.

### Decision

- While the hidden control has the focus, the web display limits the
  canvas's height to where the visual viewport ends, read from
  `window.visualViewport` on each frame, and so sends the app a smaller
  `Viewport`. When the control loses the focus, or the keyboard goes
  away and the visual viewport grows back, the canvas fills the page
  again. A zoomed page, where the visual viewport is smaller for
  another reason, is left as it is.
- The protocol does not change: `Viewport` was already the size of the
  drawing area, and the display decides what that area is.
- A text field's control is left to the browser, which scrolls it into
  view itself.

### Rationale

- Every app that takes keys gets it without a line of its own: it lays
  itself out for the new viewport as for any resize. A terminal has
  fewer rows and keeps its cursor line on the screen, as a native
  terminal does when the keyboard shows, and the shell redraws for the
  new size.
- Native platforms do the same: iOS apps move their content above the
  keyboard's frame, and Android resizes a window for the keyboard by
  default.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Place the hidden control at the app's caret, which the app reports, so that Safari scrolls it into view | A new message every app with a caret must send; Safari pans the whole page, moving the top of the scene, the bar included, off the screen, and how far it pans is Safari's, which a page cannot rely on |
| Report the keyboard's height to the app, as an inset, and let it lay out around it | A protocol change, and every app would need code for it, where a smaller viewport works for all of them already. [Decision 37](#37-the-display-reports-when-a-soft-keyboard-is-shown-or-hidden-and-its-height) later reports whether a keyboard is up, and its height, as information an app may ignore, while the drawing area still ends above the keyboard as here |
| `interactive-widget=resizes-content` in the page's viewport tag | Not supported in Safari, where the problem is |

### Consequences

- An app is resized each time the keyboard comes up and goes away;
  what it draws under the keyboard is not seen in the meantime.
- Safari updates the visual viewport at the end of the keyboard's
  animation, so the canvas follows then, not while the keyboard slides.
- Whether a real iPad behaves as Chromium with a visual viewport made
  smaller does, which `scripts/test-onscreen-keyboard.py` in WireOS
  checks, is for a person to see on the device. On iPadOS 26 it did not
  at first: in a tab of Chrome a tap brought the keyboard up and it went
  away at once, and in Safari, as a web app on the home screen held
  sideways, the Terminal's last line stayed under the keyboard. The web
  display's viewport diagnostic
  ([troubleshooting](troubleshooting.md#the-on-screen-keyboard-covers-the-app-or-goes-away-at-once))
  was added to see what the browser reports there, and showed two
  causes, both fixed:
  - In the web app the visual viewport's `scale` was 1.15 with the
    keyboard and without it: Safari's page zoom for the site, not a
    pinch. The visual viewport was as wide as the layout viewport, 1052
    CSS pixels, and 325 of the layout viewport's 697 high with the
    keyboard up; the display took the scale for a zoom and limited
    nothing. A pinch is now told by a visual viewport narrower than the
    layout viewport (`PINCH_SLACK`), and never by the scale.
  - In Chrome, 1210 by 696 with a keyboard that left 197, the control
    lost the focus 40 ms after the canvas was made smaller, to no other
    element and not by the display, and the keyboard went away. The
    `mousedown` that WebKit sends after a tap, which would move the
    focus to the canvas, now has its default cancelled while the control
    has the focus, and the control is fixed to the window, where the
    canvas's layout cannot move it. Cancelling the `touchend`'s default
    instead, which was tried first, kept the keyboard up but often left
    it down after a tap: iPadOS then took several taps to show it.

## 35. An animation that repeats forever can play in step with the display's clock

**Decided:** 2026-12-31, for WireOS's band of light that sweeps across
the launcher's icons and the field where the user talks to the AI
agent every half minute.

### Context

A repeating animation's time starts when its transaction is applied
(rule 5 of [Animation](protocol.md#animation)). Two apps that want a
band of light to cross their layers at the same moments, such as
WireOS's launcher app and its system UI, which are two processes, could
each compute a delay from the wall clock, but the delay is then counted
from when the display applies the transaction, so the bands are as far
apart as the two messages' latencies, and the app's wall clock is not
the display's clock. A widget that is built again, such as an icon
after a folder closes, starts its animation from the beginning. And a
display whose clock a test controls, such as the screenshots' page in
WireOS, would see the band at a time that depends on when the test ran.

### Decision

- `Animate` has `in_step`. An animation that repeats forever with it is
  shown as though it had started at the delay past the last time the
  display's clock read a whole multiple of its period: its duration, or
  twice that with `autoreverse`. It may be part way through a play when
  it arrives.
- It is ignored for an animation that ends, whose start a period would
  move in a way nothing asked for.
- Both SDKs give it as an option of a transition: `inStep` in
  TypeScript, `Transition::in_step` in Rust.

### Rationale

- The display alone knows when it draws, so only it can put animations
  from several apps, or several transactions, at the same point.
- The delay keeps its meaning, a time past the start, so a stagger, a
  band that crosses one icon after another, is a delay as before.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Each app computes the delay from its wall clock | Off by the latency of each message, and by the difference between the app's clock and the display's; a test that controls the display's clock cannot control the apps' |
| A start time on the display's clock that the app gives | The app would need to know the display's clock, and the protocol never compares the two (rule 5) |
| A message that sets a common epoch for all animations | More protocol for the same result, since the display's clock already is one |

### Consequences

- A display that predates the field ignores it and starts the animation
  when the transaction is applied, as before: the band still sweeps,
  only not in step.
- The phase is the display's: after a page is loaded again, the bands
  sweep at other moments of the wall clock, but still together.

## 36. Text can be filled with a gradient

**Decided:** 2026-12-31, for WireOS's field where the user talks to the
AI agent, whose placeholder lets a rainbow through its letters every
half minute.

### Context

A layer's text was drawn in one color, `text_color`. An effect in which
colors move through the letters, as in iOS's "slide to unlock" shimmer
or CSS's `background-clip: text` with a moving background, could only
be faked: a band laid over the text colors the background around the
letters too, and a band under text that has a transparent color shows
nothing, since a layer cannot let what is beneath it through its
glyphs.

### Decision

- `LayerProperties.text_gradient` is a `Gradient` that fills the
  glyphs of the layer's text instead of `text_color`, laid out across
  the layer's frame as `background_gradient` is.
- It animates as `background_gradient` does, between two gradients of
  the same shape and number of stops, so a band of colors that slides
  through the letters is one `Animate` of its geometry, and with
  `in_step` it plays in step with the display's clock
  ([decision 35](#35-an-animation-that-repeats-forever-can-play-in-step-with-the-displays-clock)).
- The display names the feature `text-gradients`. One without it draws
  the text in `text_color`.
- The TypeScript library's `ShineLabel` is a label whose letters let a
  band of colors through every `SHINE_PERIOD_MS`, together with every
  band of light.

### Rationale

- Text is already drawn as a coverage mask that the shader colors; a
  gradient there is one more way to color the quad, evaluated per pixel
  in the same pass, with the gradient table that background gradients
  use. It costs nothing when it is not used.
- Laid out on the frame, the gradient is placed by the app as a
  background gradient is, without the size of the text, which only the
  display knows.
- Degrading to `text_color` keeps the text readable on an older
  display: what it loses is the decoration.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A layer masked by another layer's text | Any content could show through letters, but each mask needs an offscreen image and one more pass, as a subtree effect does; nothing asks for more than colors yet |
| A blend mode that keeps what is beneath only where the text is | Depends on drawing order and on what other layers, even another app's, drew beneath, which a fill does not |
| A band over the text, as `Shine` is | Colors the background around the letters as well as the letters |
| Colors per character, in the text | The band would jump from letter to letter instead of sliding, and the text would be sent again for every step |

### Consequences

- A display without the feature shows the text in `text_color`, so an
  app picks that as the color the text has where nothing moves through
  it.
- A text field's placeholder is drawn by the platform's control, not
  by a layer, so text that shimmers in place of a placeholder is a
  label that the app shows while the field is empty and not focused.

## 37. The display reports when a soft keyboard is shown or hidden, and its height

**Decided:** 2026-12-31 by the owner, for WireOS's Terminal, which draws
a row of Esc, Ctrl, Alt, Tab, the arrows, and other keys above an iPad's
or a phone's on-screen keyboard, as Termius does.

### Context

A soft keyboard has no Esc, Ctrl, Alt, Tab, or arrows, which a terminal
cannot be used without. A terminal on iOS or Android shows a row of them
above the keyboard, and only while the keyboard is up: with a physical
keyboard, or on a desktop, the row would take a line of the screen for
keys the user has already. The drawing area ends above the keyboard
([decision 34](#34-the-drawing-area-ends-above-the-soft-keyboard-that-keys-brought-up)),
but a smaller viewport does not say why it is smaller: a window made
shorter looks the same to the app.

### Decision

- The display tells every app when a soft keyboard that it shows for
  keys is shown or hidden: `Viewport` has `soft_keyboard`, set while one
  is up just below the drawing area, and `soft_keyboard_height`, the
  logical pixels of the screen it covers there, or 0 if the display
  does not know. The display sends a `Viewport` each time either
  changes, even if the size does not. An app that does not care ignores
  both.
- The web display sets them while its hidden control has the focus and
  the visual viewport ends at least `SOFT_KEYBOARD_LEAST`, 120 CSS
  pixels, above the bottom of the layout viewport: more than the bar
  of shortcuts that iPadOS shows over the page with a physical keyboard
  attached, and less than the smallest soft keyboard. The height is
  what the visual viewport leaves of the layout viewport's bottom.
- While a soft keyboard is up, a tap on the layer with the keyboard
  focus leaves the control focused, rather than blurring and focusing
  it again to bring a hidden keyboard back, so that keys an app draws
  above the keyboard do not make it flicker.
- Both SDKs give it with the viewport, as the keyboard's height or
  none: `SceneProxy::soft_keyboard` in Rust, `ui.softKeyboard` in
  TypeScript, and a change of it is a `viewport_changed`. A host
  passes it on to an embedded app, which sees the display's.

### Rationale

- Only the display knows whether a keyboard is on the screen, and the
  fields say only that, in the terms of the device, not of a terminal:
  any app may use them, for a row of keys, a toolbar for formatting, or
  nothing.
- The app draws the row itself, so that the display stays free of any
  one kind of app, and the keys are the app's to choose, encode, and
  restyle; a terminal encodes Ctrl and the arrows for the modes its
  program asked for, which the display cannot know.
- In `Viewport`, not a message of its own: a keyboard shown or hidden
  changes the drawing area in the same moment, so one message gives the
  app the new size and the reason together, it lays itself out once,
  and every host that passes viewports on, as WireOS's launcher service
  does, passes the keyboard on with no code of its own.
- The height is given for an app that wants to know how much of the
  screen is covered, such as one that places a popup; the drawing area
  already ends above the keyboard, so most apps need only whether.
- Decision 34 rejected reporting the keyboard's height to the app, as
  an inset that every app would have to lay out around. This is not
  that inset: the drawing area still ends above the keyboard, so no app
  needs code for it and an app that ignores the fields works as before.
  What the fields add is why the viewport is smaller, which a terminal's
  row of keys needs and a smaller viewport cannot say.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The display draws the row of terminal keys, as a `<div>` over the keyboard | The keys of one kind of app in every display; the display does not know the terminal's modes, and an app that needs other keys could not change them |
| A message of its own, `SoftKeyboard`, beside `Viewport` | Two messages for one change, which an app would lay itself out for twice, or would have to pair; every host would need code to pass it on |
| The app guesses from the viewport's height | A window made shorter is not a keyboard, and a physical keyboard on an iPad would show the row for keys the user has |
| A capability that the display has a soft keyboard | Whether a device has one does not say whether it is up; an iPad has one until a keyboard is attached |

### Consequences

- A display that predates the fields never sets them, and the app shows
  no row: an app must work without them.
- As in decision 34, only the keyboard that the hidden control for keys
  brings up is reported, and only it makes the canvas smaller. A text
  field's own control is left to the browser, which scrolls it into view;
  its keyboard is not reported, and apps with text fields behave as
  before.
- The threshold is a guess at devices: a soft keyboard shorter than 120
  CSS pixels, such as an iPad's keyboard made floating, which leaves the
  visual viewport whole, is no keyboard to the app.
- The height is Safari's visual viewport's: it is known once the
  keyboard's animation ends, as decision 34's smaller canvas is.
- An embedded app whose slot does not reach the bottom of the drawing
  area is told of a keyboard that is not just below it; WireOS's open
  app's slot reaches it.

## 38. A wheel settles a value with snap points once it stops turning

**Decided:** 2026-12-31 by the owner.

### Context

A wheel moved a gesture value as a drag does, and the app heard each
move as a gesture that began and ended
([decision 15](#15-momentum-is-an-exponential-decay-known-at-release-and-wheels-drag)).
For a value with snap points that meant the value rested between them,
as a drag would before its release, and the app heard that value as the
end of a gesture: a pager could stop half way between two pages, and a
toggle half way between off and on. A paged scroll view on a Mac, and a
browser's scroll container with `scroll-snap-type: mandatory`, settle on
a snap point once the wheel stops. A browser's wheel events say nothing
of when a wheel stops, or of a trackpad's fingers lifting.

### Decision

- A wheel's first turn of a value with snap points begins a gesture, and
  its later turns change it. Once the wheel has not turned for
  `WHEEL_SETTLE_MS`, 500 milliseconds, the display settles the value on
  a snap point with the transition, as a release does, and ends the
  gesture then with the snap point, while the value is still moving
  there, as decision 13 does for a release. The display does it on its
  own, without a round trip.
- The snap point is the first at or beyond the value the way the wheel
  last moved it; the nearest if the wheel moved the value no more than
  the slop of a tap in all, or if no snap point lies that way.
- A turn while the value settles stops it where it is shown, and begins
  a new gesture. A press on the handle takes over the wheel's gesture: the
  app hears no new beginning, and the gesture ends when the pointer is
  released, as a drag's does. An app's `SetGestureValue` does not move a
  value whose wheel has not settled, as it does not move one under a
  finger.
- A value without snap points is wheeled as before.

### Rationale

- 500 milliseconds is Chromium's `kDefaultMouseWheelLatchingTransaction`,
  after which Chromium ends the scroll of a wheel that reports no phases:
  the browser's own idea of when such a wheel has stopped. A trackpad's momentum begins within 100 milliseconds
  of its fingers lifting (Chromium's
  `max_time_between_phase_ended_and_momentum_phase_began_`), so the value
  does not settle between the two. A shorter time would settle the value
  while fingers rest on a trackpad, which Firefox was reported for
  ([bug 1779909](https://bugzilla.mozilla.org/show_bug.cgi?id=1779909)).
- The way the wheel moved, not the nearest snap point: CSS Scroll Snap
  requires that a user can always leave a snap position, whatever the
  method ([6.2](https://www.w3.org/TR/css-scroll-snap-1/#choosing)), and
  a mouse wheel's notch, 100 or 120 pixels, is shorter than half a page:
  with the nearest, a wheel could never turn a page. A browser's wheel
  events do not say whether they come from a notched wheel or a
  trackpad, so the display cannot snap notches as Chromium does, to the
  next snap point at once.
- The slop of a tap, as for a press: a trackpad touched while scrolling
  along the other axis sends a few pixels across, which should not turn
  a page.
- No momentum of its own: a trackpad's arrives as more turns, and a
  notched wheel has none.
- Ending the gesture when the value settles, with the snap point, keeps
  what the app hears the same as for a drag: it learns the outcome
  immediately.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Leaving the value between snap points | A pager or a toggle at rest between its states, and the app told that is where it ends |
| The nearest snap point | A notched wheel turns less than half a page a notch, and could never leave a page |
| Momentum from the speed of the last turns | A trackpad's momentum is already in its turns, and a notch has no speed to measure |
| The app settles the value when it hears the wheel stop | A round trip, and every app would need a timer |
| A shorter idle time, such as 100 milliseconds | Settles while a trackpad's fingers rest; a slow wheel would settle between notches |

### Consequences

- A value with snap points settles half a second after the wheel stops:
  slower to respond to a notched wheel than Chromium's own snapping, and
  the same as it on a trackpad without phases.
- The app hears a wheel's gesture on such a value as one that begins,
  changes, and ends, as a drag's, instead of as gestures that begin and
  end at once.
- A display calls `Scene::settle_wheels` every frame.

## 39. The display says how far a pointer may move and still tap

**Decided:** 2027-01-01 by the owner.

### Context

The display tells a tap from a drag by how far the pointer moves
between going down and up: 4 logical pixels for a press on a gesture
value's handle ([decision 13](#13-toggles-are-relative-gesture-values-with-snap-points-and-taps)),
and, in the web display, 10 CSS pixels for a finger's tap that brings up
the soft keyboard. Apps draw the same line for themselves: the
TypeScript SDK's `Drag` and scroll view at 4, and the Terminal of
WireOS, which selects text by dragging, at 10, copied from the web
display so that a light tap that brings up the keyboard selects
nothing, and again for a drag of its row of keys. Each number was kept
in its own file, with nothing to say that they must agree; a display
that changed its own would leave the apps behind, and a press it took
for a tap would also drag in the app.

### Decision

- The thresholds that tell one kind of input from another, the slops of
  a tap, the window of a fling's speed and its least speed, and how long
  a wheel must rest before it settles, are kept in one module of the
  display, `viewwire_display::input_thresholds`, each with where its
  number comes from. The web display uses it too.
- `Capabilities` gains two optional fields, in logical pixels:
  `tap_slop`, how far any pointer may move and still be a tap, and
  `touch_tap_slop`, how far a finger or a pen may, whose tap brings up
  the soft keyboard. Each is greater than 0 and at most 64. The web
  display sends 4 and 10 CSS pixels in logical pixels.
- An app that needs either reads it from the capabilities and keeps its
  own number only as the fallback for a display that does not send it.
  The Rust SDK gives them as `Capabilities::tap_slop` and
  `touch_tap_slop`, the TypeScript one as `capabilities.tapSlops`, and
  the C library of linux-ports as `vw_tap_slop` and `vw_touch_tap_slop`.
- The TypeScript SDK's widgets, which have no capabilities at hand when
  a pointer moves, keep the display's `TAP_SLOP` in
  `ts/src/input-thresholds.ts`, and a test pins that it agrees with the
  Rust.

### Rationale

- One place for a number that several programs must agree on, and the
  display, which draws the line first, is that place: an app that asks
  for it cannot drift from it.
- Capabilities, not a constant of the protocol: a display on another
  platform may tell taps apart differently, as a platform's own slop
  differs (Android's is 8 density-independent pixels, in
  `ViewConfiguration`), and the web display's touch slop is in CSS
  pixels, which are not logical pixels on every screen.
- Two fields, not one per kind of pointer in each pointer event: the
  display has these two lines today, and a pointer event does not say
  what kind of pointer it is. An app that cannot tell waits for the
  larger before it drags, which is what the Terminal did with its copy.
- Optional, so that an app on an older display keeps working with its
  own number.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Each app keeps its own copy, with a comment that names the display's | What was done; nothing catches a change on one side |
| A constant in the protocol's schema | Fixes every display to one number, in one unit, for good |
| The kind of pointer in every `PointerEvent`, and one slop for each | More than the apps need now, and every event pays for it |
| One slop, the larger | Loses the line at which the display's own drags begin, which a scroll view's content needs |

### Consequences

- An app that drags on its own reads the capabilities, and needs a
  fallback for a display that sends none.
- On a screen where a CSS pixel is not a logical pixel, such as a
  desktop's at the default scale, the Terminal's line for a finger moves
  with the web display's, from 10 logical pixels to what 10 CSS pixels
  are there.

## 40. A view is dragged in two dimensions by two paired gesture values

**Decided:** 2027-01-01 by the owner.

### Context

An AI-generated app of WireOS asked three times for notes that can be
dragged around a board never made them draggable.
Dragging existed only for a widget of one's own, with `Drag` and
pointer handlers, and a gesture value follows the pointer along one
axis: a pointer took only the innermost handle under it, so no layer
could follow it in two dimensions on the display. An app that moved a
layer itself at each pointer event would lag by a round trip, which
on a network is what a user feels most in direct manipulation
([direct-manipulation.md](direct-manipulation.md)).

### Decision

- `SetGestureValue` gains `paired`. A pointer that takes a paired value
  also takes the nearest handle above it whose value is paired too,
  along the other axis, and that no pointer drags, and drags both. A
  value that is not paired is taken alone, as before.
- The display keeps up to two handles for each pointer, the inner
  first, and reports each value's gesture as before, the inner one's
  first.
- The TypeScript SDK gains `Draggable`, a view that fills its area and
  shows its content at `x`, `y`. Its root layer holds the value along x
  and stays in place; a layer of its own inside it holds the value
  along y and is bound to move along x; a second layer of its own,
  bound to move along y, holds the content. The app hears the drop
  once, as a message with the new place, rounded to a hundredth of a
  logical pixel, and keeps it in its state.
- A widget may name a layer of its own that the tree puts its
  children's layers in, `Widget.contentLayer`, so that a widget can
  keep layers between its root and its children.

### Rationale

- The display moves the content, so dragging is as smooth on a slow
  network as on a fast one, as a slider's knob is
  ([decision 12](#12-gesture-values-are-dragged-by-the-display-and-followed-by-bindings)).
- Two values of one axis each, not a new kind of value of two axes:
  snap points, momentum, rubber bands, transitions, and bindings stay
  as they are, and a value of two axes would need bindings that
  interpolate over a plane.
- Opt-in: a list that scrolls inside a pager must still scroll alone
  when pressed, as it does now.
- The outer handle stays in place and the inner moves only along the
  outer's axis, so neither handle moves along its own axis, where a
  relative value would follow nothing.
- Layers of the view's own carry the content, so the content's own
  style, a tilt or a shadow, is kept.
- The app hears only the drop: a place in its state that changed at
  every move would ask it to describe its view again at every frame,
  for nothing that it draws.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The app moves the content at each pointer event | A round trip per move: the content trails the finger by the network's latency |
| A gesture value with two axes | Every rule of gesture values and of bindings doubled |
| A handle holds one value per axis | The content still needs two bound layers, one per axis, and every event then needs its axis |
| A pointer takes every handle under it, one per axis | A list in a pager would scroll both ways at once |
| Binding the content's own root layer | Replaces the content's own transform, such as a tilt |

### Consequences

- A paired value whose partner is missing drags alone, along its axis.
- A press on a draggable view's content drags it, and a tap still
  reaches a button in it. A text field in it is the platform's own
  control, above the layers, and takes the presses on it: the content is
  dragged by what lies outside its fields.
- The display reports the values' changes while they are dragged, at
  most once a frame, as for any gesture value; `Draggable` turns only
  the drop into a message.

## 41. A layer may be a link, which the display opens in the browser

**Decided:** 2027-01-01 by the owner.

### Context

An app had no way to send the user to a web page. WireOS wants a link
to its source on GitHub on the home screen and in its Settings app,
and apps written by a model will want to cite what they show. An app
runs in a sandbox with no network of its own, and whatever it draws
reaches the user only as layers: it cannot open a window of the
browser, and it cannot ask the display to in any other way. A browser
opens a window only in the handler of an input event of the user's,
its user activation, so the display must open it while it handles the
press, before any round trip to the app.

### Decision

- `LayerProperties` gains `link`, a string, as HTML's `<a href>`: a tap
  on the layer or on a layer within it opens the address in a new
  window or tab of the browser. Of the layers under the press, the
  innermost with a link has it. It opens only when the primary button
  goes down and up on the same link, not farther apart than a tap may
  move (`tap_slop`, or `touch_tap_slop` for a finger or a pen).
- Only an absolute `https:` address with a host, with no user name or
  password, of printable ASCII without spaces or backslashes, at most
  2048 bytes; the display rejects the transaction otherwise, as it does
  any invalid value, and both SDKs refuse it before sending. The empty
  string removes the link. It cannot be animated or set by a look.
- The web display opens it with `window.open(url, "_blank",
  "noopener,noreferrer")`, in the handler of the `pointerup` for a mouse
  or a pen and of the `touchend` that follows a finger's `pointerup`,
  as it does for the soft keyboard, since iOS's Safari asks for that.
  The page opened has no opener and gets no referrer.
- The press is reported to the app as usual, and nothing else is: the
  app is not told whether a window opened.
- A display that supports it names the feature `links`. One without it
  ignores the property, so an app shows the address as text where it
  must be followed.

### Rationale

- A property of a layer, not a message that asks the display to open an
  address: a message would come after the press, too late for the
  browser's user activation, and would let an app open windows when the
  user did nothing. Tied to a layer, a window opens only for a tap of
  the user's, on what the app drew there.
- `https:` alone: it is the one scheme that leaves the session for the
  web without running code in the display's page (`javascript:`),
  reading the device (`file:`), or starting another program (`mailto:`,
  `tel:`, a custom scheme).
- The user's protection is the browser's own window, with its address
  bar and its warnings about unsafe sites, which no app can draw over.
  A label may say one thing and the link go elsewhere, as on any web
  page; refusing user names closes the one trick by which the address
  itself names a host it does not go to.
- Innermost wins, and down and up on the same link within a tap's slop,
  as a browser follows an `<a>`: a drag that starts on a link, such as
  one that scrolls, opens nothing.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A message from the app, "open this address" | Outside the press's handler, so the browser blocks it as a pop-up; and an app could open windows unasked |
| An HTML `<a>` element over the canvas, as the text fields are controls | Many elements to keep in place under transforms, for what a hit test already finds |
| Any scheme, as HTML allows | `javascript:` and `file:` would reach the display's page and the device |
| Report to the app that a window opened | The browser does not say whether `window.open` with `noopener` opened one, and the app needs nothing from it |

### Consequences

- A host that shows other apps, such as WireOS's launcher service,
  passes links on with the rest of their layers, so any app it shows
  can set one. Whether a host should refuse them for apps it trusts
  less is its own choice; see WireOS's
  [open questions](https://github.com/wireos-dev/wireos/blob/main/docs/open-questions.md).
- Only the web display opens links, as it is the only display. Another
  platform's display opens the address in its own browser the same way.
