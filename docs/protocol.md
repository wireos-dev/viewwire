# ViewWire Protocol

This document describes the design of the ViewWire protocol: the model behind
the messages and the reasons for its shape. The exact message definitions are
in [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto),
which is the authoritative specification. If this document and the `.proto`
file disagree, the `.proto` file is right and this document needs fixing.

The protocol is at an early stage. It currently covers what a display needs to
draw a tree of colored, gradient-filled, or image-filled, optionally rounded
rectangles with single lines of text, place them in 3D with perspective,
light and shadow them, blend them additively, distort a subtree through a
lens, clip a layer's descendants, animate them, once, repeatedly, or
through keyframes, report presses, pointer movement, and keys back to the
app, tell the app what the display has, and respond to the pointer by
itself with looks and gesture values.

## Messages and transport

Messages are encoded as Protocol Buffers. One transport message carries
exactly one envelope message, with no additional framing. The envelope for
the app-to-display direction is `AppToDisplay`, and for the display-to-app
direction `DisplayToApp`.

A message-oriented transport, such as WebSocket, needs nothing more. Over
a byte stream, such as a Unix domain socket between two
processes on one machine, each envelope is prefixed with its length in
bytes as a 32-bit little-endian integer. A length over 16 MiB (16,777,216) is
invalid, and the receiver closes the stream.

## Transactions

Every change the app makes is sent inside a `Transaction`, which holds an
ordered list of operations. The display applies the operations in order and
then shows the result. It never shows a state in which only some of the
operations have been applied.

There are seven operations:

| Operation | Effect |
|---|---|
| `SetLayer` | Creates a layer, or updates it if it already exists |
| `RemoveLayer` | Removes a layer and all of its descendants |
| `SetRoot` | Selects the layer at the top of the displayed tree |
| `Animate` | Animates properties of a layer to new values |
| `SetLooks` | Sets the looks a layer takes while hovered or pressed ([Looks](#looks)) |
| `SetGestureValue` | Sets a value on a layer that the pointer drags ([Gesture values](#gesture-values)) |
| `SetKeyboardFocus` | Gives a layer the keyboard focus, or takes it from every layer ([Keys](#keys)) |

## Layers

A layer is a rectangle in a tree. It is identified by a 32-bit ID chosen by
the app; ID 0 is not a valid layer.

A layer has eighteen visual properties and three for input, grouped in
`LayerProperties`:

| Property | Type | Default | Meaning |
|---|---|---|---|
| `frame` | `Rect` (x, y, width, height) | Zero-sized, at the origin | Position and size in the parent's coordinate space |
| `opacity` | float, 0 to 1 | 1 | Multiplied by the opacity of every ancestor |
| `background_color` | `Color` (red, green, blue, alpha) | Fully transparent | Fills the frame, with its rounded corners |
| `text` | `Text` | None | A line of text drawn in the frame |
| `text_color` | `Color` | Opaque black | Color of the text |
| `transform` | `Transform` | Identity | 3D transform of the layer and its subtree |
| `child_perspective` | float, 0 or more | 0 (none) | Perspective given to the children |
| `backface_visible` | bool | true | Whether the layer's own content shows from behind |
| `shadow` | `Shadow` | None | A blurred copy of the frame's shape drawn beneath the layer |
| `child_light` | `Light` | None | A directional light for the layer's descendants |
| `corner_radius` | float, 0 or more | 0 | Radius of the layer's rounded corners |
| `background_gradient` | `Gradient` | None | A linear or radial gradient drawn over the background color |
| `blend_mode` | `BlendMode` | Normal | How the layer's own content combines with what is beneath it |
| `subtree_effect` | `SubtreeEffect` | None | Draws the layer and its descendants as one image, through an effect such as a lens |
| `background_image` | `Image` | None | An image the display downloads over HTTP, drawn over the background color |
| `pointer_transparent` | bool | false | Whether presses pass through the layer itself to the layers beneath |
| `clips_children` | bool | false | Whether the layer clips its descendants to its frame and rounded corners |
| `suppress_context_menu` | bool | false | Whether the platform's context menu is kept away over the layer and its descendants ([Buttons and modifiers](#buttons-and-modifiers)) |
| `wheel_events` | bool | false | Whether a wheel over the layer and its descendants is sent to the app instead of moving gesture values ([The wheel](#the-wheel)) |
| `text_field` | TextField | none | Makes the layer a text field, which the display edits with its platform's own control ([Text fields](#text-fields)) |
| `backdrop_blur` | float, 0 to 100 | 0 | Blurs what is drawn beneath the layer, inside its frame, for frosted glass ([Backdrop blur](#backdrop-blur)) |
| `text_gradient` | `Gradient` | None | Fills the text's glyphs instead of `text_color` ([Text filled with a gradient](#text-filled-with-a-gradient)) |
| `link` | string, an `https:` address | None | A web address that a tap on the layer or its descendants opens in a new window of the platform's browser ([Links](#links)) |

Every property is optional in the message. `SetLayer` uses this to send only
what changed: a property that is absent takes its default when the layer is
created and keeps its current value when the layer is updated.

### Coordinates and color

Coordinates are in logical pixels, which the display scales by the device
pixel ratio. The origin is the top-left corner of the parent, with
x increasing to the right and y increasing downward.

Colors are in the sRGB color space with straight (non-premultiplied) alpha.
Alpha is from 0 to 1. Red, green, and blue are from 0 to 16: up to 1 is the
standard dynamic range (SDR), with 1 being SDR white, and above 1 is
brighter, for high dynamic range (HDR) screens. This is extended-range
sRGB: the values above 1 continue the sRGB curve. A display that cannot show
a component above 1 clamps it to 1, after blending.

### Design notes

- **HDR is brightness past 1, not a separate color type.** An app makes a
  glow or a highlight brighter than white by going past 1, and the same
  color is still valid on an SDR screen: it is clamped to 1 there.
  Interpolation, opacity, and additive blending work on extended values as
  on any other. See [design decision 5](design-decisions.md). Colors more
  saturated than sRGB (wide gamut) are not expressible yet; that part of
  [open question 3](open-questions.md) is still open.
- **A single `frame` describes geometry.** There is no separate bounds and
  position. The point that rotation and scaling keep fixed is part of the
  transform (its anchor), since only a transform needs it.
- **Opacity multiplies down the tree.** A layer is drawn with its own opacity
  times that of its ancestors, so an ordinary subtree is drawn in one pass,
  without an offscreen buffer. The visible consequence is that overlapping
  children of a translucent parent show through each other. Changing this
  later would change how existing content looks. Only a layer with a
  [subtree effect](#subtree-effects) is drawn offscreen, and its opacity
  then applies to the subtree as a whole.

### Text

A layer can show one line of text. The display draws a layer's shadow, then
its background color, then its background image, then its background
gradient, then its text, then its children.

`Text` holds the content (UTF-8, at most 4096 bytes), a `Font`, and a
horizontal and a vertical alignment. Setting text with empty content removes
it.

| `Font` field | Meaning | If 0 or empty |
|---|---|---|
| `family` | A family name, or `sans-serif`, `serif`, or `monospace` | `sans-serif` |
| `size` | Em size in logical pixels, at most 1024 | 16 |
| `weight` | 1 to 1000; 400 is regular, 700 is bold | 400 |
| `italic` | Italic style | Upright |

The display lays the text out inside the frame. The horizontal alignment
places it at the left edge, in the center, or at the right edge. The vertical
alignment places the font's line box (ascent plus descent) at the top, in the
middle, or at the bottom; the middle is the default. Text that does not fit
is clipped to the frame. There is no wrapping.

**Fixed pitch.** Monospaced text, such as a terminal's, gives
`cell_width`, the width of a cell in logical pixels. The display then
places each grapheme cluster at the next multiple of it instead of after
the advance of the one before, whatever font each glyph comes from. A
cluster whose first character has the Unicode East_Asian_Width W or F
(ideographs, kana, full-width forms, most emoji) takes two cells, and
any other cluster one. A glyph that advances no further than its cells
is centered in them; a wider one is condensed horizontally to the width
of its cells, or, if its ink is narrower than its advance, as an arrow's
is, may be moved so that the ink lies in the cells unscaled.
The text is as wide as its cells, and the horizontal alignment places
that width. Without a cell width, or with 0, text is laid out with the
font's own advances.

**Cells.** Fixed-pitch text may also give `cell_height`, the height of
its cells, which is then its line box: the vertical alignment places
it, the font's ascent and descent are centered in it, and a size report
gives it as the height. Glyphs that reach beyond it are cut off. With
0, the line box is the font's. In fixed-pitch text the display draws
each grapheme cluster that is one character of box drawing (U+2500 to
U+257F), block elements (U+2580 to U+259F), or Braille (U+2800 to
U+28FF) as shapes that fill its cell, in the text's color, so that the
lines of a box meet across cells and rows whatever the font: lines
through the cell's center that reach its edges, light, heavy, double,
dashed, and with rounded corners; diagonals; blocks, quadrants, and
shades; and the dots of Braille
([fonts and text measurement](font-rendering.md#box-drawing)).

**Size reports.** Text that sets `report_size` asks the display for the
size it takes: see [Text sizes](#text-sizes). Other text costs no
traffic back.

#### Design notes

- **The display shapes and rasterizes text.** Text stays sharp at any pixel
  density (philosophy, principle 3), uses the device's own font rendering,
  and costs a few bytes per string instead of a layer per glyph. The trade-off
  is that the app cannot know the exact size of the text, so it positions text
  by frame and alignment rather than by measuring. Reporting measurements
  back to the app is left for later.
- **Fonts are requests.** The display uses the closest font it has and falls
  back to its default. Apps cannot send font files, so they cannot make the
  display parse untrusted font data. Family names are restricted to letters,
  digits, spaces, and hyphens so that a display can pass them to its text
  engine without escaping.
- **Fixed pitch is placed by the display, not by the app.** A terminal
  draws a grid, and its app knows the column of every character. Without
  a cell width the grid rests on the display's monospace font advancing
  exactly what the app assumed, which holds for the characters of that
  font and fails for every glyph that comes from a fallback font: box
  drawing, block elements, arrows, and CJK have advances of their own
  ([WireOS's terminal experiment](https://github.com/wireos-dev/wireos/blob/main/docs/experiments/terminal-grid.md#alignment)).
  Font metrics sent to the app would not fix the fallback glyphs; placing
  each cluster on the grid does, for every font.
- **A glyph too wide for its cells is condensed**, not clipped and not
  left to overflow. Clipped, a fallback glyph loses part of itself, such
  as the right 40% of a `▽`; overflowing, it covers the next cell's
  character. Condensed, it stays whole and within its cells, and
  box-drawing lines, whose glyphs span their advance, still meet at the
  cell's edges. A narrower glyph is centered, as terminals center an
  ideograph in its two cells.
- **The web display condenses by the advance a glyph that joins its
  neighbors**, one whose ink reaches an edge of its advance, as box
  drawing and block elements do, so that a junction's stem stays in line
  with a vertical line's; it moves, unscaled, a glyph that lies inside
  its advance, such as an arrow, so that it keeps its size. Measured on
  `monospace` at 15 and 20 logical pixels, vertical strokes of box
  drawing line up across rows within 0.2 logical pixels, and within
  0.2 of where a text layer for each cell puts them; without a cell width
  they are up to 6 pixels apart.
- **Box drawing is drawn, not taken from the font.** A font draws
  `│` for its own line box, so on rows spaced otherwise the lines of a
  box have gaps, as WireOS's terminals showed. Terminals draw these
  characters themselves, and so does the display, always, in
  fixed-pitch text: no app wants the gaps. The cell's height is the
  app's to give, since it is the pitch of its rows
  ([design decision 29](design-decisions.md#29-the-display-draws-box-drawing-blocks-and-braille-to-the-cells-edges)).
- **Sizes are reported, not asked for.** The app does not ask the
  display to measure a string and wait for the answer: that is a round
  trip for every layout, and the answer would be stale whenever a font
  loads. Text that asks is measured whenever it is laid out, and its
  size comes back when it changes. See
  [font-rendering.md](font-rendering.md) for the options weighed.
- **Text is not animated, its color is.** Interpolating between strings or
  fonts has no useful meaning. Keeping the color separate from `Text` lets
  `Animate` reuse `LayerProperties` unchanged, and a display can draw text as a
  coverage mask tinted with the color, so a color animation never triggers
  text layout.

### Transforms

`transform` moves, rotates, and scales a layer in 3D on top of the position
given by its frame. It is made of components rather than a matrix:

| Field | Default | Meaning |
|---|---|---|
| `translate_x`, `translate_y`, `translate_z` | 0 | Offset in logical pixels; z points toward the display |
| `rotate_x`, `rotate_y`, `rotate_z` | 0 | Angles in degrees |
| `scale_x`, `scale_y` | 1 | Scale factors |
| `anchor_x`, `anchor_y` | 0.5 | The point that stays fixed, as a fraction of the frame's size |

About the anchor, the layer is scaled, then rotated about z, then y, then x,
then translated. Positive `rotate_z` turns clockwise on screen, positive
`rotate_y` makes the right edge recede, and positive `rotate_x` brings the
bottom edge closer. These match CSS transforms.

`child_perspective` on a layer gives its children perspective, as seen by an
eye at that distance in front of the center of the layer's frame. Children
share one vanishing point, which is what a row of cards turning in 3D needs.

`backface_visible` set to false hides the layer's own content (shadow,
background, image, gradient, and text) while its back faces the display, and
excludes it from hit testing. Two such layers back
to back, one turned half a turn, make a card with two faces.

`pointer_transparent` set to true lets presses pass through the layer
itself to whatever lies beneath it; its children are still hit. A
container that covers the screen, such as one that only positions a
button at the bottom, then does not intercept the presses meant for the
layers beneath it.

`clips_children` set to true clips the layer's descendants to its frame,
following its rounded corners: they are drawn, and hit, only inside it.
The layer's own content and shadow are not clipped, but its descendants'
shadows are. Clipping flattens the descendants into the layer's plane, as
a subtree effect does, without drawing them into an image: their
transforms and the layer's `child_perspective` still place them, but none
stands out of the plane toward the eye or away from it. Clips nest. A
display keeps at least the innermost two around each layer, and drops an
outer clip that contains a whole inner one, so that only deeper nesting
of clips that cross can lose an outer clip (design decision 14).

#### Design notes

- **Components, not matrices.** Interpolating matrices distorts a layer in
  the middle of a rotation and collapses it at half a turn. Components are
  interpolated one by one, so a flip is `rotate_y` going from 0 to 180, and
  an animation from 0 to 360 turns a layer once.
- **Nothing is flattened.** Transforms and perspective multiply down the
  tree, so a layer's children stay in 3D with it, and the faces of a card
  turn with the card. Flattening a subtree would need an offscreen buffer,
  which ordinary layers avoid, as with opacity. A subtree effect does
  flatten its subtree into an image.
- **Drawing order is still tree order.** There is no depth buffer and no
  sorting: the app orders children back to front. Depth testing and
  translucency do not mix well, and an explicit order is predictable.
- **Perspective belongs to the parent.** A per-layer perspective would give
  each layer its own vanishing point, which looks wrong when layers are
  arranged together. It is interpolated on the reciprocal of the distance,
  so animating it to or from 0 (no perspective) is smooth.

### Shadows and light

`shadow` draws a blurred copy of the layer's frame, with its rounded corners,
beneath its background,
with a color, an offset, and a blur radius (the Gaussian's standard deviation
is half the radius). The shadow lies in the layer's own plane, so it turns
with the layer, and it is hidden with the layer's content when the layer
hides its back. It is drawn only outside the frame, as CSS's `box-shadow`
is, so a translucent background does not show its own shadow through it. It
is drawn even when the background is transparent.

`child_light` lights the layer's descendants with a directional light, until
a descendant sets a light of its own. A `Light` has a direction toward the
light, in the coordinates of the layer that holds it, and two strengths:

```
factor = ambient + diffuse * max(0, dot(normal, direction))
```

`normal` is the unit normal of the side of a layer that faces the display.
Each lit layer is shaded flat: the red, green, and blue components of its
background and text colors are multiplied by the factor and clamped to 1,
or to the unlit component if that is above 1 (an HDR color), so light never
makes a color brighter than SDR white or than it already is.
With the default strengths of 0.5 each, a layer that faces the light keeps
its colors, and one turned edge-on to it is drawn at half brightness. A light
whose direction is all zeros means none. One whose direction only comes out
as zero while it is drawn, halfway through turning around or under a layer
scaled to nothing, gives way to the light from above, so that what it lights
does not flash unlit.

A light can also add a white highlight, `specular` strong (default 0, none),
computed at every point of a layer rather than flat (Blinn-Phong):

```
highlight = specular * max(0, dot(normal, half)) ^ shininess
half      = normalize(direction + toward_eye)
```

`toward_eye` is the unit vector from the point toward the eye: the eye of the
nearest ancestor with `child_perspective`, at its distance in front of the
center of that ancestor's frame, or, without one, infinitely far away in the
+z direction of the screen. `shininess` (1 to 1000, default 32) makes the
highlight smaller and sharper. A layer the light does not reach
(`dot(normal, direction) <= 0`) gets none. The highlight is added to the red,
green, and blue components after the factor, before the same clamping.

`highlight_brightness` (1 to 16, default 1) makes the highlight brighter
than SDR white on HDR screens: the highlight is multiplied by it, and the
clamping is to it instead of to 1:

```
color = min(color + highlight * highlight_brightness,
            max(color, highlight_brightness))
```

A display that cannot show colors brighter than SDR white uses 1, so on an
SDR screen the highlight looks exactly as without it. Clipping the brighter
highlight there would instead turn a larger spot white.

#### Design notes

- **Both are computed, not rendered in passes.** A Gaussian-blurred rectangle
  has a closed form, and a blurred rounded rectangle a close and cheap
  approximation, so a display can draw a shadow in one pass without blurring
  an offscreen image. Flat shading is one factor per layer.
- **Shadows are drop shadows, not cast shadows.** The app sets each shadow's
  offset; it does not follow the light. Shadows cast by one layer onto
  another would need the display to render depth from the light's point of
  view, which conflicts with drawing in tree order.
- **The light lives in a layer's coordinates.** Turning the layer that holds
  the light turns the light with it, so a lit group can be moved as a whole.
  Lights are inherited down the tree like perspective.
- **The highlight uses the perspective eye.** With an eye at a finite
  distance, the direction toward it differs across a layer, so a highlight
  forms a spot and slides over a layer as it turns, which is what makes a
  surface look glossy. The direction toward the eye is affine in the layer's
  coordinates, so a GPU can interpolate it exactly and compute the highlight
  per pixel. The highlight is white: lights have no color yet.
- **Lights animate only between lights.** "None" has no direction to
  interpolate from, so an animation that starts or ends without a light is
  invalid; the app sets a light first and then animates it.

### Corner radius

`corner_radius` rounds the four corners of the layer with circular arcs of
the same radius. The rounded shape is the shape of the layer's own content:
the background is filled with it, the text is clipped to it, the shadow
takes it (blurred), and hit testing follows it. Children are not clipped
unless the layer sets `clips_children`, which follows the corners. A
radius larger than half the shorter side of the frame is clamped to half that
side, so a square with a large radius is a circle and a wide layer a pill.

#### Design notes

- **One radius for all corners, as a single float.** It covers buttons,
  cards, icons, and pills. Separate radii per corner, or elliptical corners,
  can be added later as new fields without changing this one.
- **Circular arcs, not continuous curvature.** The corners of some platforms'
  app icons follow a smoother curve. A circular arc is what every drawing
  API has, and a display can draw it exactly from a signed distance; a corner
  style can be added later as a new field.
- **Too large a radius is clamped, not rejected.** The frame can animate
  while the radius stays, so a radius that is valid for one size must not
  become an error at another. Clamping to half the shorter side makes
  circles and pills easy to ask for.
- **Hit testing follows the corners.** A press in a cut-off corner should
  reach what is visible there, as it does in CSS.
- **Not a clip.** Clipping children is a separate property,
  `clips_children`; the radius alone only shapes the layer's own content.

### Gradients

`background_gradient` fills the layer, in the same rounded shape as the
background color and over it, with a gradient of up to 8 color stops. Its
geometry is in fractions of the frame, so it follows the frame as the frame
changes:

| Shape | Fields | The parameter t at a point |
|---|---|---|
| `LinearGradient` | `start`, `end` | 0 at start, 1 at end, constant along lines perpendicular to the line between them (in logical pixels) |
| `RadialGradient` | `center`, `radius_x`, `radius_y` | The distance from the center, in units of the ellipse with these radii (fractions of the width and height) |

Each stop has a position from 0 to 1, positions do not decrease, and the
color at t is interpolated between the stops around it, in premultiplied
alpha. Before the first stop and after the last, the color is that stop's.
A gradient with no stops removes it. The stops' colors are lit and take the
layer's opacity like any other color.

A gradient animates per component (shape and every stop's position and
color), but only to a gradient of the same shape with the same number of
stops.

#### Design notes

- **Gradients are fills, not drawing.** Arbitrary drawing inside a layer is
  still an open question ([open question 1](open-questions.md)), but a
  gradient fill is as bounded as a color: a fixed amount of data, evaluated
  per pixel in one pass. Keeping it next to `background_color`, as CSS keeps
  `background-image`, gives buttons, highlights, and glows their shading
  without waiting for a drawing language.
- **Premultiplied interpolation.** A fade from a color to transparent stays
  that color as it fades, instead of passing through a darker one, which
  matters most for glows and soft edges.
- **At most 8 stops.** It covers soft glows and multi-color bands, and lets
  a display keep a gradient's stops in a fixed-size buffer.
- **Animating needs matching gradients.** Interpolating between different
  shapes or numbers of stops has no single obvious meaning, so, as with
  lights, the app first sets a gradient of the right form and then animates
  it.

### Text filled with a gradient

`text_gradient` fills the glyphs of the layer's text with a gradient
instead of `text_color`, as CSS's `background-clip: text` does: the text
is a window onto the gradient. The gradient is a `Gradient` as above,
laid out across the layer's frame, not across the text, so that a
gradient that moves across the frame moves through the letters, and box
drawing, blocks, and Braille in fixed-pitch text are filled with it too.
Its stops are lit and take the layer's opacity as `text_color` does. A
gradient with no stops removes it, and the text is drawn in `text_color`
again. It animates under the rules of `background_gradient`, so a band of
colors that slides through the letters is one `Animate` of the
gradient's geometry, and with `in_step` it plays in step with every other
such animation.

A display without the feature `text-gradients` ignores the property and
draws the text in `text_color`. An app gives `text_color` a color that
reads on its own, such as the gradient's color where nothing moves
through it.

#### Design notes

- **A fill of the text, not a mask.** Masking a layer by another's text
  would let any content show through letters, but it needs an offscreen
  image per mask, as a subtree effect does; a gradient in the glyphs is
  one more way to color a quad the display draws already, in the same
  pass ([design decision 36](design-decisions.md#36-text-can-be-filled-with-a-gradient)).
- **Laid out on the frame.** A gradient laid out across the text would
  need the text's size, which only the display knows; on the frame, the
  app places it as it places a background gradient.

### Background images

`background_image` names an image by its path on the origin the session
came from, such as `/images/background.jpg`; the display downloads it over
HTTP GET. The path starts with a single `/` and holds only printable ASCII
other than spaces and backslashes, up to 2048 bytes, with an optional
query. An empty path removes the image.

The image is drawn over the background color and under the gradient,
scaled to cover the frame while keeping its aspect ratio, centered, and
cropped, and clipped to the frame's rounded corners. Its colors are lit and
take the layer's opacity like any other color. Until it has loaded, and if
it cannot be loaded or decoded, nothing is drawn for it: the background
color shows. Displays decode at least PNG and JPEG, and draw images up to
8192 pixels on a side, enough to cover a 6K or 8K screen at its native
resolution; they may refuse larger images, and images that the device
cannot hold. The image cannot be animated, and setting it again to the same
path does not download it again.

#### Design notes

- **Downloaded, not sent.** Images travel over HTTP beside the session,
  not in it, so they are cached by the browser, proxies, and CDNs, and a
  large download does not block the transactions behind it. See
  [design decision 9](design-decisions.md) and
  [open question 2](open-questions.md).
- **Only the session's own origin.** A path cannot name another host, so an
  app cannot make the display contact third parties, which would reveal the
  user's IP address, or probe the user's local network. The app's server
  decides what each path serves, and can proxy other content if it must.
- **Cover is the only fit.** It fills a background without distortion at
  any size. Other fits, such as contain or tiling, can be added as new
  fields with cover as the default.
- **Nothing is reported back yet.** The app does not learn whether an
  image loaded. A layer should therefore have a background color that
  works without it.

### Blend mode

`blend_mode` is `normal` (the default) or `add`. With `add`, the red, green,
and blue of the layer's content, premultiplied by its alpha, are added to
what is already drawn beneath it, as light adds up, and the sum is clamped
to what the screen can show (1 on SDR screens): black
or transparent content changes nothing, and overlapping glows get brighter.
It applies to the layer's own content (shadow, background color, image,
gradient, and text), not to its children, and it cannot be animated.

#### Design notes

- **Own content only.** Blending a whole subtree as a group needs the
  subtree rendered into an offscreen image first, which plain layers avoid,
  as with opacity; a layer with a subtree effect (below) is blended as one
  image. Blending each layer's content directly onto what
  is beneath it is one change of the blend function on a GPU.
- **Only `add` so far.** Additive blending is what glows, sparks, and light
  effects need. Other modes, such as multiply or screen, can be added as new
  values.

### Subtree effects

A layer with `subtree_effect` is drawn as one image. The display renders the
layer's background, gradient, and text, with normal blending, and all its
descendants, as they would otherwise be drawn, into an offscreen image the
size of the frame, in the layer's own coordinates. Then it draws the image
through the effect, with the layer's transform, opacity, and blend mode.
Pixels never leave the display.

- **Flattened.** Descendants' 3D transforms, with the layer's
  `child_perspective`, are projected into the image, so they no longer
  interleave in depth with layers outside it; the image is transformed with
  the layer as one quad.
- **Clipped.** The image is clipped to the frame and its rounded corners.
- **Group opacity.** The layer's opacity applies once to the whole image;
  inside it, opacities multiply down from 1. The layer's blend mode applies
  to the image.
- **Shadow outside.** The layer's shadow is drawn as usual, outside the
  image.
- **Hit testing is unchanged.** Presses hit the layers where they are
  without the effect, unclipped.
- **Hidden whole.** If the layer has no area, or faces away and hides its
  back, nothing of the subtree is drawn, and nothing of it is hit either:
  what cannot be seen cannot be pressed.

The only effect so far is `lens`, a convex lens like a glass dome. A point
of the frame at offset d from its center, at distance r from it in units of
an ellipse with radii `radius_x` and `radius_y` (fractions of the width and
height, 0 to 1, default 0.5), shows the image at d × (1 − strength ×
(1 − r²)) inside the ellipse and at d outside it. `strength` is from 0 to
0.9; the center is magnified 1 / (1 − strength) times. The mapping is
continuous at the rim, so the lens has no visible edge of its own.

An effect animates only between two effects of the same kind. A
`SubtreeEffect` with no kind removes the effect.

#### Design notes

- **The subtree, not the backdrop.** The effect applies to the layer's own
  descendants, not to whatever was drawn before it, so the result depends
  on the tree alone, not on drawing order or on unrelated layers behind it.
  The layer that distorts is the parent of what it distorts.
- **A fixed list, not shaders.** Apps cannot send shader code: each effect
  is defined here with bounded parameters, so every display can draw every
  app.
- **The cost is opt-in.** Each such layer costs an image as large as the
  layer on screen and one more draw of it. Plain layers stay single-pass.
  The full design is in [offscreen-subtrees.md](offscreen-subtrees.md).

### Backdrop blur

A layer with `backdrop_blur` above 0 is frosted glass: the display blurs
what is drawn beneath it and shows that inside the layer's frame. It
takes everything drawn before the layer into the same image, the screen,
or the image of the nearest ancestor with a subtree effect, blurs it with
a Gaussian whose standard deviation is half the radius, and draws it in
the frame, with the layer's transform, rounded corners, clips, and
opacity, after the layer's shadow and before its background. A
translucent background color then tints the glass. The radius is in
logical pixels of the layer, from 0 to 100, so it grows with the layer's
scale on screen, and it animates as a number.

- **Normal blending.** The blur ignores the layer's blend mode.
- **Hit testing is unchanged.**
- **The edges** of the image read from are extended, so the blur does not
  darken toward them.
- **Optional.** A display draws a layer without its blur when a frame
  has more blurred layers than it can afford (the web display blurs 16),
  and a display without the feature `backdrop-blur` ignores the property.
  An app keeps text on glass readable without the blur too, with a
  background that is opaque enough.

#### Design notes

- **The backdrop, not the subtree.** Unlike a subtree effect, the result
  depends on what was drawn before the layer, even by another app, such
  as the app beneath the system menu. A blur hides detail by design, so
  that does no harm; effects that move pixels stay subtree effects. The
  app never sees the pixels.
- **Bounded cost.** The display shrinks the region before blurring it, so
  a large radius costs no more than a small one. The full design is in
  [backdrop-blur.md](backdrop-blur.md).

## The scene graph

The scene graph is a tree of layers. Its structure is defined only by each
layer's list of children.
`SetLayer` can carry a `children` list, which replaces the layer's children as
a whole; if the list is absent, the children are unchanged.

- Children are ordered back to front. The display draws a layer's own content
  and then its children in order, so later children appear on top.
- A layer has at most one parent. Listing a layer under a new parent moves it
  there.
- `SetRoot` selects the root. Only the root and its descendants are drawn.
  Layers that are not reachable from the root still exist and can be attached
  later. If the root layer is removed, the root is cleared and nothing is
  drawn.
- `RemoveLayer` removes a layer together with all of its descendants.

## Animation

`Animate` animates one or more properties of one layer:

| Field | Meaning |
|---|---|
| `layer_id` | The layer to animate |
| `to` | Target values; each property present here is animated |
| `from` | Optional explicit start values |
| `duration_ms` | Length of the animation |
| `delay_ms` | Time to wait before it starts |
| `easing` | Optional cubic Bezier curve; linear if absent |
| `repeat_count` | How many more times it plays after the first |
| `repeat_forever` | Plays until replaced or cancelled |
| `autoreverse` | Each play goes to the target and back, taking twice the duration |
| `keyframes` | Values to pass through on the way to the target, making a timeline |
| `keyframe_easings` | Optional easing of each segment of the timeline |
| `in_step` | An animation that repeats forever plays in step with the display's clock |

The rules:

1. **The layer's value changes immediately.** When the transaction is applied,
   the layer's value for each animated property becomes the value the
   animation ends at: the value in `to`, or with `autoreverse` the start
   value. While the animation runs the display shows an interpolated value
   instead, and when it ends it shows the layer's value. The app sends
   nothing when an animation finishes.
2. **The default start value is what is on screen.** If `from` does not give a
   start value for a property, the animation starts from the value the display
   is displaying when the transaction is applied, even if the animation has
   a delay.
3. **A new animation replaces the old one.** Starting an animation on a
   property replaces any animation already running on that property of the
   same layer. Combined with rule 2, an interrupted animation continues
   smoothly from where it was.
4. **Setting a property cancels its animation.** A `SetLayer` that sets a
   property stops any animation running on it.
5. **Time is the display's.** Time is measured on the display's clock, starting
   when the transaction is applied, or with `in_step` at whole multiples of
   the animation's period. The app and display clocks are never compared.

Interpolation is linear and per component: x, y, width, and height for a
frame; red, green, blue, and alpha for a color; each component of a
transform, shadow, light, or gradient. `text`, `backface_visible`,
`blend_mode`, `background_image`, `pointer_transparent`, and
`clips_children` cannot be animated; `text_color`,
`child_perspective`, `shadow`, `child_light`, `corner_radius`,
`background_gradient`, `text_gradient`, `subtree_effect`, and
`backdrop_blur` can, though a light only
between two lights, a gradient
only between two of the same form, and an effect only between two of the
same kind.

An easing curve that overshoots, or a timeline through extreme keyframes,
can carry a value past its valid range: an opacity above 1, a negative
shadow radius, a lens stronger than 0.9. The display clamps every displayed
value to the range its message would be validated against. The app cannot
be trusted to keep its curves in range (philosophy, principle 6), and a value
the display would reject in a message must not reach the renderer through an
animation either.

An animation can repeat: `repeat_count` more times, or forever. With
`autoreverse` each play goes from the start value to the target and back,
following the easing curve backward on the way back. The delay comes once,
before the first play. A repeating animation is still one animation, so
rules 3 and 4 replace and cancel it as usual. An animation with a duration
of 0 does not repeat.

An animation that repeats forever with `in_step` plays in step with the
display's clock: it is shown as though it had started at the delay past
the last time the clock read a whole multiple of its period, which is
its duration, or twice that with `autoreverse`. So it may be part way
through a play when it arrives. Every animation in step with the same
period and delay is at the same point at the same time, whenever it was
sent and by whichever app, and one sent again, as a widget that is built
again sends it, goes on from where it was. A band of light that sweeps
across every icon of a home screen and across another app's field every
half minute is made so, without the apps knowing of each other or of
the network's latency. `in_step` is ignored for an animation that ends.

### Timelines

An animation with `keyframes` is a timeline: it passes through each
keyframe's values on its way from the start value to `to`, like a bounce
that overshoots its target and settles. A keyframe has an `offset`, the
fraction of the progress at which it is reached, from 0 at the start value
to 1 at `to`, and `values`, which must set exactly the properties that `to`
sets. Offsets increase strictly and lie between 0 and 1, exclusive.

`easing` still maps elapsed time to progress through the whole timeline.
Between two neighboring points (the start value, the keyframes, and `to`),
progress is mapped by that segment's curve in `keyframe_easings`, which is
either empty, for linear segments, or has one more curve than there are
keyframes. Everything else is the same as for any animation: the layer's
value becomes `to` at once, and a timeline repeats, autoreverses, is
replaced, and is cancelled as one animation.

### Design notes

- **`to` and `from` reuse `LayerProperties`.** There is no enumeration of
  property names and no variant type for values. Making a new property
  animatable means adding a field to `LayerProperties`.
- **Animations have no identity.** Because rules 3 and 4 cover replacement and
  cancellation, an animation needs no ID and there is no operation to remove
  one.
- **Repetition runs on the display.** A breathing glow or a spinner is
  declared once and runs for as long as it is shown, at no cost on the
  network (philosophy, principle 5). An app that had to restart such an
  animation itself would send messages forever, and the motion would
  stutter with the network.
- **Autoreverse leaves the start value.** That is where such an animation
  ends, so the layer shows no jump when it does.
- **Keyframes live in `Animate`.** A timeline is still one animation of
  some properties of one layer, so it gets no operation, identity, or
  property names of its own, and rules 1 to 5 apply unchanged. Keyframes
  reuse `LayerProperties` like `to` and `from`. Requiring every keyframe to
  set the same properties keeps each segment a plain interpolation; a
  property with other keyframes goes in an animation of its own.
- **Easing has one mechanism.** A cubic Bezier curve expresses linear,
  ease-in, ease-out, and ease-in-out. Named presets are constants in the app
  library, and the display implements a single function.
- **Color is interpolated on straight-alpha sRGB values.** This is the
  simplest rule to implement. A fade from fully transparent passes through
  slightly darker intermediate colors than premultiplied interpolation would
  give.

## Looks

`SetLooks` gives a layer looks that the display shows by itself, as soon as
the pointer does something, without a round trip to the app: a button that
darkens while pressed, an icon that lights up while hovered.

| Field | Meaning |
|---|---|
| `layer_id` | The layer |
| `hover` | The look while a pointer that is not down is over the layer or one of its descendants |
| `pressed` | The look while a pointer that went down on the layer or one of its descendants is down and still over them |

A `Look` has `properties`, the values to show, and the transitions to and
from them: `enter_ms` and `enter_easing` when its state begins, `exit_ms`
and `exit_easing` when it ends. Only `opacity`, `background_color`,
`text_color`, `transform`, and `shadow` may be set in a look.

The rules:

1. **A look is shown on top of the layer's own values.** It does not change
   them: what the app sets or animates while a look is shown is displayed
   under it, and shows again once the look fades out. A look and an
   animation of the same property do not cancel each other.
2. **Pressed wins over hover.** The pressed look is applied after the hover
   look, so where both set a property, the pressed value is shown.
3. **A pressed look follows the pointer.** It fades out when the pointer
   that went down moves off the layer and its descendants, and back in if
   it returns, as a button shows that releasing there would not tap it.
4. **Hit testing decides what is under the pointer**, as for the
   `layer_id` of a pointer event, and a look changes what is hit as it
   changes the layer: a pressed look that scales a layer down also shrinks
   the area that hits it.
5. **The app is not notified.** It still receives every pointer event, and
   decides on its own what a press means. The display only changes what it
   shows.
6. **Each `SetLooks` replaces both looks** of the layer; a look that is
   absent removes it at once, and a look replaced while it is shown shows
   its new values at once.

### Design notes

- **Looks are the first step of direct manipulation** (see
  [direct-manipulation.md](direct-manipulation.md)): responses to the
  pointer that the display runs, described by the app as data. They are the
  declarative bindings of open question 4, for presses and hovers.
- **Looks are not properties.** A look is a state of the layer with its own
  transitions, not a value to animate, so it is set by an operation of its
  own rather than by fields of `LayerProperties`, which would make looks
  of looks possible.
- **Few properties.** The five that may be set are those a press or a hover
  usually changes, and all of them can be interpolated without restriction.
  More can be allowed later without breaking anything.
- **Hover is not for touch.** A finger is not over anything before it goes
  down, and when it lifts the browser reports that it left, so a hover look
  only ever shows for a mouse or a pen.

## Gesture values

`SetGestureValue` puts a gesture value on a layer, its handle: a number
from 0 to 1 that the display changes by itself while a pointer drags on the
handle, and that other layers' properties follow. A slider is a gesture
value whose handle is the slider and whose bindings move its knob and
stretch its fill, so that the knob follows the finger without a round
trip.

| Field | Meaning |
|---|---|
| `layer_id` | The handle |
| `axis` | `AXIS_X` or `AXIS_Y`, in the handle's coordinates |
| `start`, `end` | Positions along the axis where the value is 0 and 1 |
| `value` | The value, from 0 to 1 |
| `bindings` | Up to 16 layers, each with the values it shows at 0 (`at_start`) and at 1 (`at_end`) |
| `relative` | Whether the value moves with the pointer from where it is, instead of jumping to the pointer |
| `snap_points` | Up to 16 values from 0 to 1 that the value settles on when released |
| `tap` | `TAP_NEAREST`, or `TAP_NEXT_SNAP_POINT` to move to the next snap point on a tap |
| `transition_ms`, `transition_easing` | How the value moves when no pointer drags it |
| `deceleration_rate` | 0 for no momentum, or the fraction of its speed a released value keeps each millisecond, from 0.9 to below 1 |
| `wheel` | Whether a wheel over the handle moves the value |
| `rubber_band` | 0 to clamp the value at 0 and 1, or how far beyond them a pointer can pull it at most, in logical pixels |
| `paired` | Whether a pointer that takes the handle also drags the nearest paired value above it along the other axis |

The rules:

1. **A press on the handle starts a gesture.** A pointer that goes down on
   the handle or one of its descendants takes the innermost handle under
   it that no other pointer is dragging. From then until it goes up or is
   cancelled, the value is the pointer's position along the axis, in the
   handle's coordinates as displayed, mapped from `start` and `end` to 0
   and 1, and clamped to 0 to 1, unless it has a rubber band (rule 8).
   The value jumps to the pointer when it
   goes down, as a slider's knob jumps to where its track is pressed. A
   `relative` value instead starts where it is and moves as far as the
   pointer does, as a toggle's knob does. A press on a value that is still
   moving stops it where it is shown.
   If the value it takes is `paired`, the pointer also takes the nearest
   handle above that one whose value is paired too, along the other
   axis, and that no pointer drags, and drags both values at once, each
   as this rule and the next say. Two such values move a layer in two
   dimensions: the outer handle stays in place, the inner one is moved
   along the outer one's axis only, so its own axis is not disturbed,
   and the bound layers carry the content. A press on a handle that is
   not paired takes that handle alone, so a list that scrolls inside a
   pager still scrolls alone.
2. **A release settles the value.** When the pointer goes up or is
   cancelled, a value with snap points moves to the nearest of them, with
   the transition. A tap, a press that goes up within 4 logical pixels of
   where it went down, moves it to the next snap point above the nearest,
   or to the lowest after the highest, if `tap` is
   `TAP_NEXT_SNAP_POINT`: with snap points at 0 and 1, a tap flips it.
   With a `deceleration_rate`, a value released while it moves keeps
   moving with the speed it had over the last 100 milliseconds, slowing
   down exponentially, until it is slower than 0.02 logical pixels per
   millisecond or reaches 0 or 1, where it stops. With snap points too,
   it settles instead on the snap point nearest where it would have
   stopped. A value released after holding still does not move on.
3. **Bound layers follow the value.** A binding makes a layer show the
   values in `at_start` at 0 and those in `at_end` at 1, interpolated in
   between, instead of its own values for those properties; its looks are
   shown on top. A binding sets the same properties at both ends, and only
   the properties a look may set. A layer is bound to at most one value:
   a later binding of the same layer replaces an earlier one.
4. **The app is notified of the value.** The display sends a
   `GestureEvent` when a
   gesture begins, each time the value changes, at most once a frame like
   movement, and when it ends, with the final value: the snap point it
   settles on, or where its momentum will stop it, even while it is still
   moving there. The pointer's own events still go to the app as usual.
5. **A wheel moves a value that takes it.** A wheel, or a trackpad's
   scrolling, over a handle with `wheel` moves its value at once, as
   dragging the pointer as far the other way would, so that content
   bound to it scrolls the way the wheel does. Of the handles under the
   pointer that take the wheel along an axis, and that no pointer drags,
   the innermost moves; a wheel turned along both axes can move two
   values. The app receives each move as a gesture that begins and ends at
   once, and the moves not yet reported as one such gesture. A layer that
   sets `wheel_events` and is closer to the pointer than every such
   handle takes the wheel instead ([The wheel](#the-wheel)).
   A value with snap points instead settles on one once the wheel has
   not turned for 500 milliseconds, as a release settles it, with the
   transition: its first turn begins a gesture, and the settling ends it,
   with the snap point, as rule 4 says. The value settles on the first
   snap point at or beyond it the way the wheel last moved it, so that
   turns shorter than half the way to the next snap point still leave
   one; on the nearest if the wheel moved it no more than a tap may
   move, 4 logical pixels in all, or if no snap point lies that way. A
   wheel has no momentum of its own: a trackpad's comes as its turns.
   A turn while the value settles stops it where it is shown and begins
   a new gesture; a press on the handle takes over the wheel's gesture,
   which then ends when the pointer is released.
6. **The app can set the value, but not under the finger.** Each
   `SetGestureValue` replaces the value and the bindings, and the value
   moves to the new one with the transition, at once without one, unless
   a gesture is in progress on the handle, of a pointer or of a wheel
   that has not settled, which keeps its value. A value
   the same as before keeps moving as it was, so an app that sends back
   where a fling will stop does not stop it.
7. **Removing the handle removes its gesture value**, and the layers it
   bound show their own values again.
8. **A rubber band lets the value beyond its ends.** With `rubber_band`,
   a length `d`, a pointer that drags the value `x` logical pixels
   beyond 0 or 1 moves it `(1 - 1 / (0.55 * x / d + 1)) * d` beyond:
   as far as the pointer at first, ever less, and never further than
   `d`. Bound layers show a value beyond 0 or 1 by extending the line
   between `at_start` and `at_end`, so scrolled content moves past its
   end. Released beyond an end, the value returns to it as a critically
   damped spring: its distance from the end after `t` milliseconds,
   starting `x0` from it at speed `v0`, is
   `(x0 + (v0 + w * x0) * t) * e^(-w * t)`, with `w` = 0.015 per
   millisecond. A value whose momentum carries it into an end goes on
   beyond it as that spring, with the speed it arrived with, limited so
   that it goes no further than `d`. A value caught while it returns
   stays under the pointer. This holds for a value without snap points;
   one with snap points still stretches, and settles on a snap point
   with the transition. The app never receives a value outside 0 to 1: it
   receives where the value will rest. A wheel does not pull a value beyond
   its ends.

### Design notes

- **This is step 2 of direct manipulation** (see
  [direct-manipulation.md](direct-manipulation.md)), and its smallest
  useful part: clamping and linear bindings, enough for a slider. Step 3
  added relative values, snap points, and taps, for a toggle, and step 4
  momentum and the wheel, for a scroll view. Step 5 added rubber
  banding, with one field (design decision 23).
- **The transition is a curve, not a spring.** A duration and an easing,
  as everywhere else in the protocol, are enough for a toggle. The one
  spring is the rubber band's, which must keep the speed of a fling; the
  app cannot ask for it elsewhere yet.
- **Bindings replace values rather than add to them.** It is the simplest
  rule to state and implement, and it leaves no question of how a bound
  transform combines with the layer's own. A layer that needs both a
  transform of its own and a bound one can be wrapped in another layer.
- **The value is absolute.** The pointer's position sets the value, rather
  than its movement changing it, so that a press on a slider's track moves
  the knob there. A value can be relative instead (`relative`), moving
  with the pointer from where it is, as a toggle and a scroll view need.
- **Bindings use the properties of looks**, which can all be interpolated
  without restriction. A slider's fill is a layer as wide as the whole
  track, bound to a horizontal scale anchored at its left edge.

## Validation

The display treats everything it receives as untrusted (philosophy,
principle 6). If any operation in a transaction is invalid, the display rejects
the whole transaction and leaves its state unchanged.

The following are invalid:

- A floating-point value that is NaN, infinite, or above 1,000,000 in
  magnitude
- A negative width or height
- An opacity or alpha outside the range 0 to 1, or a red, green, or blue
  component outside the range 0 to 16
- An easing curve with x1 or x2 outside the range 0 to 1
- A `SetLayer` with ID 0, or one that would create a layer when the display
  already holds 50,000
- A children list that names a layer that does not exist, names the same
  layer twice, or would make a layer its own ancestor, or that is set on a
  layer with more than 256 ancestors
- Removing a layer that does not exist
- Selecting a root layer that does not exist
- Animating a layer that does not exist, an `Animate` whose `to` contains no
  properties, or an `Animate` whose `to` or `from` contains text,
  `backface_visible`, `blend_mode`, `background_image`,
  `pointer_transparent`, `clips_children`, `suppress_context_menu`,
  `wheel_events`, `text_field`, or `link`
- Setting looks on a layer that does not exist, or a look whose
  properties include anything other than `opacity`, `background_color`,
  `text_color`, `transform`, and `shadow`
- A `SetGestureValue` on a layer that does not exist, whose `start` and
  `end` are equal, whose `value` or a snap point is outside 0 to 1, whose
  `deceleration_rate` is neither 0 nor from 0.9 to below 1, whose
  `rubber_band` is negative, with more
  than 16 snap points or bindings, or with a binding of a layer that does not exist, whose ends
  set different properties, or that sets a property a look may not set
- A `SetKeyboardFocus` on a layer that does not exist, other than 0
- An `EditTextField` on a layer that is no rich text field, and a
  `text_field` whose value, placeholder, or padding breaks its limit
- A negative `child_perspective` or `corner_radius`
- A shadow radius outside 0 to 1000, a light strength (diffuse, ambient, or
  specular) outside 0 to 10, a light shininess outside 1 to 1000, or a
  highlight brightness outside 1 to 16
- An `Animate` of `child_light` whose start or target is no light
- A gradient with more than 8 stops, stops but no shape, a stop position
  outside 0 to 1 or below the one before it, or a negative radius
- An `Animate` of `background_gradient` or `text_gradient` whose start or
  target is no gradient, or whose start and target differ in shape or
  number of stops
- An `Animate` with a keyframe that does not set exactly the properties of
  `to`, keyframe offsets that do not increase strictly between 0 and 1,
  exclusive, or a number of `keyframe_easings` other than zero or one more
  than the keyframes. A keyframe of `child_light`, `background_gradient`,
  `text_gradient`, or `subtree_effect` must also follow the rules for
  animating that property
- An `Animate` whose `to` or `from` contains `blend_mode` or
  `background_image`
- An image path that does not start with a single `/`, is longer than 2048
  bytes, or contains anything other than printable ASCII without spaces and
  backslashes
- A `link` that is not empty and not an absolute `https:` address with a
  host, that has a user name or password before its host, is longer than
  2048 bytes, or contains anything other than printable ASCII without
  spaces and backslashes
- A lens strength outside 0 to 0.9, or a lens radius outside 0 to 1
- A `backdrop_blur` outside 0 to 100
- An `Animate` of `subtree_effect` whose start or target is no effect, or
  whose start and target differ in kind
- Text content longer than 4096 bytes
- A font family name longer than 64 bytes or containing anything other than
  ASCII letters, digits, spaces, and hyphens
- A font size below 0 or above 1024, or a font weight above 1000
- A cell width below 0 or above 1024
- A cell height below 0 or above 1024, or above 0 without a cell width

An operation of a kind the display does not recognize is not invalid: the
display ignores it, and likewise an envelope whose body it does not recognize.
An alignment or blend mode value the display does not recognize is treated
as the default.
This lets an app built against a newer protocol version still drive an older
display, at the cost of features the display does not have.

## Input

The display reports seven things to the app.

**`Viewport`** is the size of the drawing area in logical pixels. The display
sends it as the first message on every connection, so the app can lay out
its first transaction for the right size, and again whenever the size
changes. It also says whether a soft keyboard is up just below the
drawing area, and how high, and the display sends it again when one is
shown or hidden; see [Keys](#keys).

**`Capabilities`** say what the display is and has: the features it
supports, its pixel density, and the metrics of its fonts. The display
sends them right after the first `Viewport`, and again when they change;
see [Capabilities](#capabilities).

**`PointerEvent`** reports a pointer going down, going up, being cancelled,
moving, or leaving the drawing area, with its position and the layer under
it, the buttons held, and the modifiers. Once a pointer goes down, the
display reports its movement and the matching up or cancel even if the
pointer has left the drawing area. A `pointer_id` distinguishes
simultaneous touches. Buttons other than the primary go down and up with
phases of their own; see [Buttons and modifiers](#buttons-and-modifiers).

**`GestureEvent`** reports a gesture value that a pointer changed (see
[Gesture values](#gesture-values)): when its gesture began, each change,
and when it ended, with the handle, the value, and `span`, the length of
the value's track in logical pixels when the display computed the value.
The app may replace the track at any time, as a scroll view does when
its content grows or shrinks, and an event that was already on its way
still measures the old one: `value * span`, how far the value is from
its start, is what the app can rely on.

**`KeyEvent`** reports a key going down or up while a layer has the
keyboard focus; see [Keys](#keys).

**`TextSizeEvent`** reports the size that the text of a layer takes, for
text that asks for it; see [Text sizes](#text-sizes).

**`WheelEvent`** reports a wheel, or a trackpad's scrolling, over a
layer that asks for it; see [The wheel](#the-wheel).

Movement is reported while a pointer is down, for dragging, and while it is
not, for hovering with a mouse or a pen. A pointer that is not down and
leaves the drawing area is reported once with `PHASE_LEAVE`, so the app can
end a hover effect.

### Movement is coalesced

A mouse reports movement far more often than a screen shows frames, and each
report crosses the network. So the display sends at most one movement per
pointer for each frame it shows, carrying the latest position, and it may
skip movements while earlier messages are still queued. The app
sees where the pointer is now, not every point along the way. Presses are
never coalesced, and are never reordered with movement: any movement that
happened before a down, up, or cancel is reported before it. A wheel is
added up the same way ([The wheel](#the-wheel)).

The app responds to movement after a round trip, so a hover effect lags the
pointer by the network latency. An app hides most of the lag by animating
toward each new position over a short time instead of jumping to it; the
display then moves smoothly between the positions it reports. A layer's
hover and pressed looks ([Looks](#looks)) are shown by the display itself,
with no lag, and a layer bound to a gesture value
([Gesture values](#gesture-values)) follows the pointer exactly; effects
that neither can express still lag (see
[direct-manipulation.md](direct-manipulation.md)).

### Hit testing happens on the display

Each pointer event carries `layer_id`, the topmost layer under the pointer as
displayed at that moment. The display does the hit test because only it knows
where an animating layer actually is on screen; the app knows only the target
values.

The rules follow drawing: only the root and its descendants are considered,
later children are above earlier ones, and a subtree whose accumulated opacity
is 0 is skipped. The point is mapped back through each layer's transform and
perspective onto the layer's own plane, so a tilted layer is hit exactly where
it appears; a layer seen exactly edge-on, or one hiding its back, is not hit,
nor is a layer that is `pointer_transparent`, though its children can be.
A frame contains a point on its left or top edge but not on its right or
bottom edge, and not in the parts that rounded corners cut off. The
background color does not matter, so a fully transparent layer can be hit,
and a layer can be hit outside its parent's frame unless an ancestor clips
it there with `clips_children`. A subtree effect changes none of this: presses hit the layers
where they are without it, unless it hides its whole subtree.

The app receives the deepest layer and decides which of its ancestors should
handle the event, for example the button that contains a label.

### Buttons and modifiers

Every `PointerEvent` carries `buttons`, the buttons held after the
event, bit n for button n, and `shift`, `control`, `alt`, and `meta`,
the modifiers held, as a `KeyEvent` does. Buttons are numbered as the
W3C Pointer Events specification numbers them: 0 the primary (the left
mouse button, a touch, a pen's contact), 1 the middle, 2 the secondary,
3 back, 4 forward, 5 a pen's eraser, and others up to 31. Note that the
bits of a browser's `MouseEvent.buttons` are in another order; the
display converts them.

The primary button goes down and up with `PHASE_DOWN` and `PHASE_UP`,
which looks and gesture values follow, as before. Any other goes down
and up with `PHASE_BUTTON_DOWN` and `PHASE_BUTTON_UP`, and `button`
says which; these move no look and no gesture value, and capture
nothing. A button pressed while another is held is reported, whichever
went down first. `button` is 0 with every other phase. An app built
before these phases ignores them, as it ignores any phase it does not
know, so it never takes a right click for a press. A platform may take
the pointer while a button is down, as a browser's context menu does,
so an up need not follow.

By default the platform's context menu shows on a secondary press, as
for any page. Over a layer that sets `suppress_context_menu`, or one
within it, the display keeps it away, so that the app can show its own;
the web display cancels the browser's `contextmenu` event there. The
display also cancels the browser's default action for a button that goes
down over the canvas, so that the middle button does not start
autoscrolling.

### The wheel

By default the display uses a wheel, or a trackpad's scrolling, to move
the gesture values that take it ([Gesture values](#gesture-values)), and
the app hears only the values. A layer that sets `wheel_events` asks
for the wheel instead: over it or a layer within it, the display sends
a `WheelEvent` to the innermost such layer and moves no gesture value.
A handle that takes the wheel within that layer, closer to the pointer,
still has it, unless a pointer drags it, so a scroll view inside a layer
that asks keeps scrolling on the display.

| Field | Meaning |
|---|---|
| `layer_id` | The layer that asked |
| `x`, `y` | The pointer's position, in logical pixels relative to the drawing area |
| `delta_x`, `delta_y` | How far the wheel turned, positive to scroll right and down, in the unit of `delta_mode` |
| `delta_mode` | `DELTA_MODE_PIXEL`, logical pixels; `DELTA_MODE_LINE` or `DELTA_MODE_PAGE`, lines or pages of a size the app chooses, as the platform gives them |
| `shift`, `control`, `alt`, `meta` | The modifiers held |

The display adds up the turns between frames into one event, sends it
with the frame's movement, and holds it while earlier messages are
still queued. It sends what it holds first when the wheel turns over
another layer, in another unit, or with other modifiers, and before any
press, so a wheel is never reordered with a press. A trackpad's pinch
comes, as browsers give it, as Control with the wheel: over a layer that
asks it goes to the app, and elsewhere it is left to the platform,
which may zoom. The display does not turn Shift with a vertical wheel
into a horizontal one; an app that wants that does it with `shift`.
Each position and delta is finite and at most 1,000,000 in magnitude,
and `layer_id` is never 0; the display clamps the sum to that and sends
no event that breaks it, and the app drops one that does.

A host that shows other apps passes each wheel event on to the app
whose layer it names, and to no other.

### Links

A layer that sets `link` is a link, as HTML's `<a>` is: a tap on it, or
on a layer within it, opens the address in a new window or tab of the
platform's browser, apart from the session, which stays as it was. Of
the layers under the press, the innermost with a link has it. The
display opens it only when the primary button goes down and up on the
same link, and the pointer moved no farther between the two than a tap
may (`tap_slop`, or `touch_tap_slop` for a finger or a pen), so a drag
that starts on a link, such as one that scrolls a list, opens nothing.
The press is sent to the app as any other, down and up, so the app can
draw it pressed, and it learns nothing more: the display does not say
whether the browser opened the window.

The address is an absolute `https:` address with a host, of printable
ASCII without spaces or backslashes, at most 2048 bytes; an address
with other characters is sent percent-encoded, and a host of other
scripts in Punycode. A user name or password before the host is
refused, since `https://example.com@other.example/` goes to
`other.example`. The empty string removes the link. It cannot be
animated, and a look cannot set it.

A display without the feature `links` ignores the property. An app that
needs the address to be followed shows it as text as well, so that the
user can type it.

#### Design notes

- **Only `https:`.** A link takes the user out of the session to the
  web. `javascript:` would run in the display's page, `file:` would
  read the device, and other schemes start other programs; an app that
  needs one of those asks the system for it in another way
  ([design decision 41](design-decisions.md#41-a-layer-may-be-a-link-which-the-display-opens-in-the-browser)).
- **The browser shows where it goes.** Any app may set any `https:`
  address. What protects the user is that the new window is the
  browser's own, with its address bar, its warnings, and none of the
  session's state: the page opened gets no opener and no referrer.
- **Opened on the display.** The display opens the window in the handler
  of the press itself, which browsers require of a page that opens a
  window; a round trip to the app and back would be too late.

### Keys

The display reports keys only while a layer has the **keyboard focus**,
and each `KeyEvent` names that layer. While no layer has it, the display
sends no key event and leaves every key to its platform, so a page that
shows an app without text input keeps all of its browser's shortcuts.

`SetKeyboardFocus` gives the focus to a layer, or with layer 0 to none.
Nothing else moves it, but for a text field, which takes it when pressed
([Text fields](#text-fields)): the display does not focus what the user presses,
and an app that wants that sends the operation when it hears the press.
At most one layer has the focus, no layer has it when a session starts,
and removing the focused layer leaves none focused. The layer need not be
displayed.

A `KeyEvent` carries:

| Field | Meaning |
|---|---|
| `phase` | Down or up |
| `layer_id` | The layer that has the focus |
| `code` | The physical key, whatever the layout: a W3C UI Events [`code`](https://www.w3.org/TR/uievents-code/), such as `KeyA`, `Enter`, `ArrowUp`; empty if unknown |
| `key` | What the key means with the layout and the modifiers held: a W3C UI Events [`key`](https://www.w3.org/TR/uievents-key/), either a name such as `Enter`, `ArrowUp`, `Shift`, or the characters produced, such as `a`, `A`, `é` |
| `shift`, `control`, `alt`, `meta` | The modifiers held |
| `repeat` | Whether this down repeats a key that is held |
| `text` | The text the key press enters, if any |

A held key repeats as downs with `repeat` set, followed by one up. `text`
is what a text field would insert for the press: empty for a key that
produces no character, and while Control or Meta turns the key into a
shortcut. Alt does not empty it, since on some platforms Alt (Option)
chooses another character; an app that takes Alt for shortcuts looks at
`alt`. Enter, Tab, and Backspace enter no text and are named in `key`. A
terminal emulator therefore writes `text` if there is any, and otherwise
maps `key` and the modifiers: a control character for Control with a
letter, an escape sequence for an arrow.

Every string is bounded, and the display sends no event that breaks a
bound: `code` is at most 32 bytes of ASCII letters and digits; `key` is
1 to 64 bytes and `text` at most 64 bytes, neither with control
characters (U+0000 to U+001F, U+007F to U+009F). An up carries no `text`
and no `repeat`.

Downs and ups need not pair. The focus can move, or the display lose the
keyboard, while a key is held, and a display may keep some keys for itself
or its platform and report nothing of them. An app that tracks which keys
are held must forget them when it gives the focus away.

#### The web display's keys

The web display listens for `keydown` and `keyup` on the page. While no
layer has the focus it does nothing with them. While one has it, each key
is sent to the app and its default action in the browser is cancelled
with `preventDefault`, so that Tab stays on the page, Space does not
scroll it, and Ctrl+C, Ctrl+D, Ctrl+L, and Ctrl+R reach a terminal
emulator instead of copying, bookmarking, focusing the address bar, and
reloading. A key that is not sent, because the connection is closed or
the event breaks a bound, keeps its default action.

A few keys stay the browser's even then. The app hears neither their
down nor their up, and their default action is not cancelled:

| Keys | Why |
|---|---|
| Any key while Meta is held (Command on a Mac, the Windows key elsewhere), except Meta itself and plus, minus, and zero (`+`, `=`, `-`, `_`, `0`) | The shortcuts of the system and, on a Mac, of the browser: Cmd+T, Cmd+W, Cmd+R, Cmd+L, Cmd+Q, Cmd+C, Cmd+V |
| F5, F11, and F12, with any modifiers | The page can always be reloaded, taken out of full screen, and inspected |
| Keys an input method takes for a composition (`isComposing`, or the key `Process`) | Composition is not reported yet |

Cmd++, Cmd+-, and Cmd+0 go to the app, as Ctrl++, Ctrl+-, and Ctrl+0
do: on a Mac they are an app's shortcuts for the size of its text,
which on other platforms are made with Control
([Shortcuts](#capabilities)). The display cancels the browser's zoom on
all of them, with or without the focus, since it draws at a fixed
scale.

Ctrl+T, Ctrl+N, Ctrl+W, and Ctrl+Tab are not in the table, and need not
be: a browser that keeps them for its tabs and windows handles them
without showing them to the page, so the tab closes on Ctrl+W and the
app hears nothing. Where the browser does show them to the page, as in
the window of an installed web app or in full screen with the keyboard
locked, they go to the app, and a shell deletes a word on Ctrl+W.

`text` is the event's `key` when that is characters and not the name of
a key, and neither Control nor Meta is held; AltGr, which Windows reports
as Control with Alt, does not count as Control.

A canvas has no text field, so a touch device's soft keyboard would not
appear for it. The web display keeps a hidden `<textarea>` for that: a
tap with a finger or a pen on the layer with the keyboard focus, or
inside it, when that layer is no text field, gives the control the
browser's focus, which brings up the soft keyboard, and a tap
elsewhere takes it away. A key that the browser reports goes to the app
as any other; text that comes without one, from autocorrect,
dictation, or an input method once its composition ends, goes as a key
for each character, with `key` and `text` that character and `code`
empty, since the layout is not known; a line break is Enter, and a
deletion Backspace. The app sees no composition while it is in
progress
([open question 11](open-questions.md#11-how-does-text-from-an-input-method-editor-reach-the-app)).

While that control has the focus, the drawing area ends above the soft
keyboard, where the browser's visual viewport ends, and the display
sends the smaller `Viewport`, so that the app lays itself out in what
the user sees, as a terminal keeps its cursor line in view; once the
keyboard goes away, the drawing area fills the page again and the
display sends that `Viewport`
([design decision 34](design-decisions.md#34-the-drawing-area-ends-above-the-soft-keyboard-that-keys-brought-up)).
The display also tells the app when the soft keyboard is shown or
hidden: `Viewport`'s `soft_keyboard` is set while it is up, that is,
while the control has the focus and the visual viewport ends well above
the page's bottom, by more than iPadOS's bar of shortcuts for a
physical keyboard, and `soft_keyboard_height` is the logical pixels it
covers below the drawing area, or 0 if the display does not know. The
display sends a `Viewport` each time they change, even if the size
does not. An app may ignore them, or draw at the bottom of its drawing
area the keys that a soft keyboard lacks, as a terminal draws Esc,
Ctrl, and the arrows; a tap on them, inside the layer with the keyboard
focus, leaves the keyboard up
([design decision 37](design-decisions.md#37-the-display-reports-when-a-soft-keyboard-is-shown-or-hidden-and-its-height)).
A text field is left to the browser, which scrolls the page to show its
control.

#### Design notes

- **Keys are named as the web names them.** The W3C names are a
  maintained, platform-neutral list that every browser already produces
  and that other platforms' key codes map onto. Strings cost a few bytes
  more than an enum but need no table in every display and no protocol
  change for a new key.
- **Both `code` and `key`.** A shortcut by position, such as WASD, needs
  the physical key; text and most shortcuts need the meaning.
- **`text` comes with the key.** Only the display knows the layout, dead
  keys, and the state of Caps Lock, so the app cannot derive text from
  `code`; and a terminal emulator needs the key, its modifiers, and its
  text in one event, as X11 gave them.
- **Focus is an operation, not a layer property.** One layer has the
  focus, so it is one piece of state, set in the transaction that needs
  it; a property on every layer would need a rule for two layers that
  both ask.
- **Input methods are a text field's.** Text composed by an input method
  editor, pasted text, and soft keyboards go into a text field's control
  ([Text fields](#text-fields)), not into key events.

### Text fields

A layer that sets `text_field` is a **text field**: the display puts its
platform's own control for editing text over the layer, where the
screen shows it, and the control draws the text, the caret, the
selection, and what an input method composes, and does the clipboard,
spell checking, right-to-left text, and the soft keyboard, as the
platform does them for its own apps. The app does not edit text key by
key and does not place a caret. The layer draws what any layer draws,
such as the field's background and border; the control is transparent
over it.

| Field | Meaning |
|---|---|
| `kind` | `KIND_SINGLE_LINE`, one line, where Enter submits; `KIND_MULTI_LINE`, lines that wrap at the layer's width, where Enter starts a line; `KIND_RICH`, rich text whose value is Markdown ([Rich text](#rich-text)); `KIND_NONE`, or a kind the display does not know, makes the layer no text field |
| `purpose` | Text, a number, a search, an email address, or a URL, which chooses a soft keyboard; the display does not refuse other text |
| `value`, `revision` | The text the app sets, at most 1 MiB, and the revision it sets it in; see below |
| `placeholder` | Shown, dimmed, while the field is empty; at most 1024 bytes |
| `font`, `color`, `alignment` | The text's font, as a `Text` has it, its color, black if absent, and its horizontal alignment |
| `padding_x`, `padding_y` | The space between the layer's edges and the text, at the sides and above and below, from 0 to 10,000 |
| `accent` | The color of what the field draws to show a state, such as a checked checklist item's box in rich text; if absent, the system's accent, Apple's systemBlue, (0, 122, 255) |

The property is set whole, and cannot be animated or be part of a look.

**Whose the text is.** While the user types, the text is the display's:
it sends each change, and the app keeps what it hears. The display
shows a field's `value` only when its `revision` is greater than any it
has shown for the layer, so an app that sends back the value it last
heard, or describes the field again unchanged, never takes back what
the user typed in the meantime. An app raises the revision when it
changes the text itself, as when it clears a field after a submit or
shows another note; that text replaces what the user typed.

A `TextFieldEvent` names the field's layer, and has:

| Field | Meaning |
|---|---|
| `kind` | `KIND_CHANGE`: the user changed the text or the selection; the display sends at most one a frame. `KIND_FOCUS` and `KIND_BLUR`: the field took the keyboard focus, or lost it. `KIND_SUBMIT`: Enter in a single line |
| `value` | The text now, at most 1 MiB; Markdown in a rich text field |
| `revision` | The last revision of the app's that the display had shown before the change. An app that has since set a greater one may drop the event: the user typed into text that the app has replaced |
| `selection_start`, `selection_end` | The selection, counted in Unicode scalar values of `value`; both at the caret when nothing is selected. 0 in a rich text field |

An app ignores a kind it does not know, and drops an event that breaks
a limit. A host passes the event on only to the app whose layer it
names, as it passes a key.

**Focus.** `SetKeyboardFocus` on a text field gives its control the
platform's focus, and taking the keyboard focus from it takes that
away. A press on the control gives the field the keyboard focus, which
is the one move of the focus that the display makes itself, and a
control that loses the platform's focus loses the keyboard focus too;
the display sends `KIND_FOCUS` and `KIND_BLUR` for both. Keys typed
into a focused control are the control's, not `KeyEvent`s, except
Escape and Tab, and keys held with the shortcut modifier that the
control does not use itself for editing (select all, copy, cut, paste,
undo, redo, and, in rich text, bold, italic, and underline): those come
as keys, so that an app's shortcuts work while a field has the focus.
The shortcuts of rich text that the display handles itself, below, are
never sent as keys either.

**Keys while the focus moves.** A press elsewhere takes the platform's
focus from a control at once, and the app answers it a round trip
later, often by focusing the field again, as Notes does when a tool of
its toolbar is tapped. Keys typed in between are not lost: after a
press the web display holds those that type text, and Enter,
Backspace, and Delete, while no layer but a text field may take them,
until the app sends a `SetKeyboardFocus`, and then types them, in
order, where the focus landed: into a field's control after the
commands that came with the focus, or to a layer as `KeyEvent`s. A
control that takes the platform's focus, as when the user presses it,
counts as the answer. Keys held when nothing is focused within five
seconds, or two round trips on a slower connection, are dropped. A
focus answers every press before it, since the display cannot tell
which one the app answered: keys typed between two tools tapped before
the first is answered come before the second tool's command.

**The control is above every layer.** The scene graph cannot draw over
it: a layer drawn over a text field does not cover the field's text,
and a field is shown only where it is visible at all. The display clips
it to the innermost layer that clips it, and hides it while it, or an
ancestor, is transparent or faces away.

### Rich text

The value of a rich text field is Markdown, of this subset, which the
display shows as styled text and turns the user's edits back into. Text
outside the subset is shown as it is written, as plain text.

| Markdown | Shown as |
|---|---|
| `# `, `## `, `### ` at the start of a line | A title, a heading, a subheading |
| A fenced code block, between lines of three or more backquotes, which ends at a line of at least as many, so that a shorter one is code | Monospaced paragraphs |
| `**bold**`, `*italic*`, `~~struck~~`, `<u>underlined</u>` | Bold, italic, strikethrough, underline; `<u>` is the only HTML, and any other is plain text |
| `* ` | An item of a bulleted list |
| `- ` | An item of a dashed list |
| `1. ` | An item of a numbered list |
| `- [ ] `, `- [x] ` | An item of a checklist, unchecked or checked; a tap on its box checks it |
| Two spaces before a list item's marker for each level | A nested item |
| Each line | One paragraph, heading, line of code, or list item; an empty line is an empty paragraph |
| `\` before a character | That character, not markup |

`EditTextField` changes a rich text field at its selection with a
command, as the platform's own menu would, so that the app's toolbar
or menu can drive it, and the change joins the field's undo history:
undo and redo; bold, italic, underline, and strikethrough, each turned
on, or off where all the selection has it; a paragraph style, title,
heading, subheading, body, or monospaced; a bulleted, dashed, or
numbered list, or a checklist, made of the paragraphs or taken away
from them; and indenting and outdenting list items. A command the
display does not know is ignored; one sent to a layer that is no rich
text field is invalid. A field without the keyboard focus is changed
at the selection it had last and does not take the focus, nor send a
focus event: formatting needs no keyboard, and the focus would bring up
an on-screen one. An app that wants the field focused after the
command sets the keyboard focus on it too. So that the user sees where
such a command applies, the display keeps drawing a field's last
selection while the field has not the focus, in gray, as macOS draws
the selection of a window that is not in front: a range with a gray
background, a caret as a gray line that does not blink.

The user can do the same from the keyboard, with Apple Notes'
shortcuts, made with Command on Apple's platforms and with Control
elsewhere: Command-B, -I, and -U for bold, italic, and underline;
Shift-Command-T, -H, -J, -B, and -M for a title, a heading, a
subheading, body, and monospaced; Shift-Command-7, -8, and -9 for a
bulleted, dashed, and numbered list, and Shift-Command-L for a
checklist; Shift-Command-U to check or uncheck the checklist items of
the selection; Command-] and Command-[, and Tab and Shift-Tab in a
list, to indent and outdent; and Control-Command-Up and -Down, or
Alt-Shift-Up and -Down elsewhere, to move a list item past the one
before or after it. Typing `- `, `* `, or a number and `. ` at the
start of a line of body text makes it a dashed, bulleted, or numbered
list, and a checklist item that Enter starts is unchecked.

The display builds the field's content from the Markdown itself, and
never from markup the app sends. What the user pastes is reduced to
the subset first.

### Capabilities

Some facts only the display knows, and an app that knows them lays out
better. The display sends them in one `Capabilities` message, unasked,
right after the first `Viewport` on every connection and before anything
else, so they cost no round trip. It sends the message again whenever
any of it changes, as when its window moves to a screen of another
density; each one replaces the last whole. An app may have started on
the viewport by the time they arrive, and then hears them as a change.

| Field | Meaning |
|---|---|
| `features` | The features of the protocol the display supports, by name; see below |
| `screen_pixels_per_logical_pixel` | How many pixels of the screen a logical pixel covers along each axis |
| `screen_pixels_per_inch` | The physical density of the screen, in pixels of the screen per inch, or absent if the display does not know it |
| `fonts` | For each generic family, the metrics of the font the display uses for it, per em: `zero_advance`, the advance of the digit zero (CSS's `1ch`), which for a monospace font is the advance of a cell; `ascent` and `descent`; and `line_height`, the line box the display gives a line of text |
| `shortcut_modifier` | The modifier that the platform's shortcuts are made with: `SHORTCUT_MODIFIER_META` (Command) on macOS, iOS, and iPadOS, `SHORTCUT_MODIFIER_CONTROL` elsewhere; see below |
| `time_zone` | The time zone of the display's clock, by its IANA name, such as `Asia/Taipei`, or empty if the display does not know it |
| `locale` | The user's preferred locale, a BCP 47 tag such as `zh-TW`, or empty |
| `first_day_of_week` | The first day of the week where the user is, numbered as in ISO 8601, 1 Monday to 7 Sunday, or 0 |
| `hour_cycle` | `HOUR_CYCLE_12` or `HOUR_CYCLE_24`, the clock the user reads the time of day on, or `HOUR_CYCLE_UNSPECIFIED` |
| `tap_slop` | How far, in logical pixels, a pointer of any kind may move between going down and up and still be a tap to the display, or absent; see below |
| `touch_tap_slop` | How far, in logical pixels, a finger or a pen may move and still be a tap, which brings up the soft keyboard, or absent; see below |

The time zone and the locale are at most 64 bytes, the zone of ASCII
letters, digits, `/`, `_`, `+`, and `-`, the locale of ASCII letters,
digits, and hyphens, and the first day of the week at most 7. They are
not features: a display that does not know them leaves them empty. The
web display reads them from `Intl`: the options that
`Intl.DateTimeFormat` resolves for the hour, and the week of the
resolved locale from `Intl.Locale`, which some browsers do not give. A
calendar shows days and times with them, as the user's own device would;
the app's server may be in another zone.

**Tap slops.** The display tells a tap from a drag by how far the
pointer moved, and an app that tells them apart too should draw the
line where the display does, or a press the display takes for a tap
also drags something in the app
([design decision 39](design-decisions.md#39-the-display-says-how-far-a-pointer-may-move-and-still-tap)).
`tap_slop` is the distance for any pointer, below which a press does
not drag a gesture value; the web display sends 4. `touch_tap_slop` is
the distance for a finger or a pen, below which a tap brings up the
soft keyboard where keys go; the web display keeps it as 10 CSS pixels
and sends it in logical pixels, so a change of the page's zoom sends
the capabilities again. A pointer event does not say what kind of
pointer it is, so an app that must not drag on what may be a finger's
tap, as a terminal that selects by dragging, waits for the larger. Each
is greater than 0 and at most 64, and absent on a display older than
it, where the app keeps its own number.

**Features.** The protocol as it was when `Capabilities` was added is
the baseline, which every display that sends them supports. What was
added since is a feature, named in `features` by a display that
supports it:

| Name | The display |
|---|---|
| `keys` | Sends key events while a layer has the keyboard focus ([Keys](#keys)) |
| `fixed-pitch-text` | Places text that has a cell width on a grid of cells ([Text](#text)) |
| `text-size-reports` | Reports the size of text that asks for it ([Text sizes](#text-sizes)) |
| `box-drawing` | Honors `cell_height`, and draws box drawing, block elements, and Braille in fixed-pitch text as shapes that fill the cell ([Text](#text)) |
| `pointer-buttons` | Reports every button with `button` and `buttons`, and the modifiers, with each pointer event, and honors `suppress_context_menu` ([Buttons and modifiers](#buttons-and-modifiers)) |
| `wheel-events` | Sends `WheelEvent`s to layers that set `wheel_events` ([The wheel](#the-wheel)) |
| `text-fields` | Edits layers that set `text_field` with its platform's controls, applies `EditTextField`, and sends `TextFieldEvent`s ([Text fields](#text-fields)) |
| `backdrop-blur` | Blurs what is beneath layers that set `backdrop_blur` ([Backdrop blur](#backdrop-blur)) |
| `text-gradients` | Fills the text of layers that set `text_gradient` with it ([Text filled with a gradient](#text-filled-with-a-gradient)) |
| `links` | Opens the link of a layer that sets `link` when it is tapped ([Links](#links)) |

A name the app does not know comes from a newer display, and is
ignored. A display that sends no `Capabilities` is older than them, and
the app assumes none of the features. The app does not announce its own
features: the display ignores operations and fields it does not know
([Validation](#validation)), so there is nothing for it to adapt.

**Density.** A logical pixel is the unit of every frame. How many pixels
of the screen it covers is `screen_pixels_per_logical_pixel`, which a
display always knows; it is not a browser's `devicePixelRatio`, which
counts pixels of the screen per CSS pixel. How large it is physically
is `screen_pixels_per_inch` divided by that ratio, which a display may
not know, and then leaves out. A web
display cannot know it: the browser exposes no physical size of the
screen, and a CSS inch is by definition 96 CSS pixels, whatever the
screen. The web display therefore never sends the field, rather than a
guess that would be wrong on most screens. A native display, which can
ask its platform for the screen's physical size, sends the real value.

**Shortcuts.** An app that offers a shortcut, such as making text
larger with `+`, makes it with `shortcut_modifier`, so that it is Cmd++
on a Mac and Ctrl++ elsewhere, as the platform's own apps are. Only the
display can tell the platform. An app that is shown on a Mac from a
server running Linux would otherwise take Control, which a terminal
emulator on a Mac sends to the shell. A display that does not know,
and one older than the field, leaves it `SHORTCUT_MODIFIER_UNSPECIFIED`,
and the app takes Control, as it does for a value it does not know.

The web display draws a fixed number of pixels of the screen for each
logical pixel, whatever the browser's zoom: 3 on a phone, 2 elsewhere,
and that is its `screen_pixels_per_logical_pixel`. It chooses once,
when the page loads, from the device and not the window, so that
rotating a phone or resizing a window changes nothing: a device is a
phone when its primary pointer is coarse and cannot hover
(`(pointer: coarse)` and `(hover: none)`) and the shorter side of its
screen is under 600 CSS pixels. It does not read the user agent, which
iPadOS's Safari gives as a Mac's and Chromium reduces. The page's query
`?scale=2` or `?scale=3` overrides the choice, for testing. It
measures its fonts with a 2D canvas for `sans-serif`, `serif`, and
`monospace`, the families it is sure to have; it does not
say which named families it has, since a list of installed fonts helps
fingerprint a device and a browser gives no reliable answer.
Its `shortcut_modifier` is Meta when the browser names an Apple
platform, in `navigator.userAgentData.platform` or else
`navigator.platform`: macOS, iOS, or iPadOS, whose Safari says
`MacIntel`. Elsewhere it is Control.

Every value is bounded, and the display sends no `Capabilities` that
break a bound: at most 64 feature names of 1 to 64 bytes of lowercase
ASCII letters, digits, and hyphens, none twice; a ratio above 0 and at
most 16; a density above 0 and at most 10,000; at most 16 fonts, one for
each family, each named as `Font.family` must be, with metrics from 0 to
16 ems and a line height of at least the ascent plus the descent. The
app drops a message that breaks one.

#### Design notes

- **Pushed, not asked for.** Facts that nearly every app needs come when
  the connection opens, as the viewport does, so that the first layout
  can use them without waiting a round trip
  ([open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has)).
- **Features by name, not a version number.** A display that lacks one
  feature need not claim an older version and lose every feature added
  since. A name costs a few bytes once per connection. This is how the
  protocol is versioned ([design decision 26](design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features)).
- **No physical size that is a guess.** An app that sizes a touch target
  in millimeters must know when it cannot; an explicit "unknown" says so,
  where a default of 96 would silently be wrong.

### Text sizes

The display lays text out with its own fonts, so only it knows how large
the text is. For a layer whose text sets `report_size`, it sends a
`TextSizeEvent` with the text's `width`, its advance, or for fixed-pitch
text the width of its cells; its `height`, the line box; and its
`baseline`, from the top of the line box, all in logical pixels. It
sends one once it has laid the text out, whether or not the layer is
displayed, and another whenever the size differs from the last one it
reported for that layer: when the content, the font, or the cell width
changes it, when a font finishes loading, or when its fonts change. At
most one goes for each layer in each frame. Text that stops asking, or
is removed with its layer, is forgotten, and asking again reports again.

A report comes after the transaction that set the text, so it can
describe text the app has replaced in the meantime; if the new text's
size differs, its own report follows. So the last report the app holds
for a layer is the size of the text the display shows, once the display
has applied what the app sent. Each value is finite, from 0 to
1,000,000, with the baseline at most the height; the display sends no
report that breaks this, and the app drops one that does. The
`layer_id` is never 0, and the app must not trust it, as for any event.

A host that shows other apps passes each report on to the app whose
layer it names, as it does a key, and to no other.

The web display measures text with the same 2D canvas it draws text
with, at the size it draws it, in the frame after the transaction.

### Round-trip time

The display measures the round-trip time to the app on its own clock,
since a WebSocket in a browser exposes no ping of its own. It sends a
`Ping` with an `id` it chooses now and then, at a low rate, and the app
answers each with a `Pong` that carries the same `id`, at once, ahead of
any transaction it has ready, before it has started too. A host that
shows other apps answers its pings itself and never passes one on: the
round trip is to the app the display is connected to, the transport and
the app's event loop included. The SDKs in Rust and TypeScript answer
in their session, so an app written with them does nothing.

The display ignores a `Pong` whose `id` no `Ping` of its waits for. It
bounds the pings that wait, and an app may bound the pongs it has yet to
send, leaving the rest unanswered, as if lost. An app older than these
messages answers nothing, and the display then knows no round-trip time.

The web display sends one `Ping` on the first frame of each connection,
and after that only in a frame in which it sent another message, at
most once every 2 seconds: never on an idle connection. On a mobile
network a message wakes the radio, which stays in its power-hungry
state for seconds after it, so pinging an idle connection would drain
the battery and use data for nothing the user asked for; beside another
message, the ping rides on a radio that is on already. Its ids count up
and are never 0, and it waits for at most 4. A `Pong` answers its own `Ping` and every one sent
before it. Its debug overlay shows the latest round trip and the median
of the last 5, or a dash before the first `Pong` and while a `Ping` has
waited more than 6 seconds. On an idle connection it shows the last
round trip measured.

### The app validates input

The trust boundary runs both ways (philosophy, principle 6). The app must
treat everything from the display as untrusted: positions can be non-finite,
and `layer_id` can name a layer that was just removed or never existed. A
key event that breaks a bound above is dropped, and its `layer_id` may name
a layer that never had the focus. A pointer event whose `button` is above
31, or not 0 with a phase other than the two for other buttons, or 0
with them, is dropped, as is a wheel event that breaks a bound above.

## Not yet in the protocol

The following are deliberately left out of this first version:

- Borders, per-corner radii,
  cast shadows, point lights, and colored lights
- Subtree effects other than the lens, such as blur
- Conic gradients, gradients on text, and blend modes other than add
- Images other than backgrounds, video, notification to the app when an
  image loads, custom drawing (see [open-questions.md](open-questions.md)),
  and multi-line or rich text
- Font files sent by the app ([font-rendering.md](font-rendering.md))
- Notification to the app when an animation finishes
- Text from an input method editor, pasted text, and raising a soft
  keyboard (see [open-questions.md](open-questions.md))
