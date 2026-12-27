# Fonts and text measurement

The fonts are on the display, and the app lays out
([design decision 21](design-decisions.md#21-the-app-lays-out-widgets)).
This document collects what that costs, the options considered for it,
which were adopted, and why the others were not. The decisions are
[26](design-decisions.md#26-the-display-sends-what-it-has-unasked-and-names-its-features),
[27](design-decisions.md#27-monospaced-text-is-placed-on-a-grid-of-cells-by-the-display),
and
[28](design-decisions.md#28-the-display-reports-the-size-of-text-that-asks-for-it).

## The problem

An app sends text as a string with a family, a size, and a weight
([protocol](protocol.md#text)), and the display shapes and rasterizes it
with whatever font it has for that family. The app never sees the font.
Four problems follow:

- **A terminal's grid is a guess.** WireOS's
  [terminal experiment](https://github.com/wireos-dev/wireos/blob/main/docs/experiments/terminal-grid.md)
  put `monospace` on a grid of 0.6 em cells, because the web display's
  font there advances 0.6001 em. That is a property of one machine's
  fonts, and nothing told the app.
- **Fallback glyphs break the grid.** A character the monospace font
  lacks comes from another font with its own advance: box drawing
  advanced 0.71 em and CJK ideographs 1.0 em where the grid had 0.6 and
  1.2, so every glyph after one of them moved off its column.
- **Widths of labels are estimates.** `Label` measures its text by a
  table of average advances, so a label is too wide or too narrow, and
  layout around it is off by as much.
- **Missing fonts draw boxes.** A display without a CJK font, as a
  server without fonts is, draws a box for each ideograph, and nothing
  tells the app.

## Options

| | Option | Status |
|---|---|---|
| A | The display sends what it has: features, density, and metrics of its generic families | Adopted, without the physical density on the web |
| B | Fixed-pitch text: the display places each cluster on a grid of cells | Adopted, for monospaced text only |
| C | Fonts shipped with the display | Not done: the download grows too much |
| D | A font file the app names, downloaded by the display | Not done for now: a font parser is attack surface |
| E | The display reports the size of text that asks | Adopted, with no widget using it yet |
| F | The app shapes text and sends glyph IDs | Not done: the same problem as D |
| G | The app asks the display to measure, and waits for the answer | Rejected |

### A. The display sends what it has

The display sends a `Capabilities` message right after the first
viewport, unasked, and again whenever any of it changes
([protocol](protocol.md#capabilities)): the features it supports, by
name; how many pixels of the screen a logical pixel covers; the physical density of the screen, if it
knows it; and, for each generic family, the advance of "0", the ascent,
the descent, and the line height, per em.

- **Gains.** No round trip: the first layout can use it. A monospace
  font's cell is known, and so is a line's height. An app can tell
  which features a display has before it relies on one.
- **Costs.** A few hundred bytes at the start of a session. Metrics of
  generic families add a little to what fingerprints a device; the
  display names no installed font.
- **The physical density is unknown on the web.** No browser API gives
  the screen's pixels per inch: a CSS inch is 96 CSS pixels by
  definition, whatever the screen, and `devicePixelRatio` says how many
  device pixels make a CSS pixel, not how large either is. The web
  display therefore never sends it, and an app that wants a physical
  size, such as a button a centimeter wide, has to treat a logical pixel
  as about 1/96 inch, as CSS does. A native display that can ask its
  platform sends it.

The web display, in headless Chromium on Linux with Noto fonts, sends:

| Family | Advance of "0" | Ascent | Descent | Line height |
|---|---|---|---|---|
| `sans-serif` | 0.556 | 0.91 | 0.21 | 1.12 |
| `serif` | 0.5 | 0.89 | 0.22 | 1.11 |
| `monospace` | 0.600 | 0.93 | 0.24 | 1.17 |

with the features `keys`, `fixed-pitch-text`, and `text-size-reports`,
2 pixels of the screen for each logical pixel, and no density. The ascent and descent move
by 0.01 em between page zooms, since a 2D canvas rounds them to device
pixels.

### B. Fixed-pitch text

A `Text` with a `cell_width` is placed by the display on a grid: each
grapheme cluster at a multiple of the cell width, two cells for a wide
character, whatever font each glyph comes from
([protocol](protocol.md#text)). A glyph narrower than its cells is
centered; a wider one is condensed horizontally to fit, never clipped
and never spilling into the next cell.

- **Gains.** A terminal's grid holds with any font, fallback glyphs
  included, and the app knows the width of a line without measuring
  it: cells times the cell width.
- **Costs.** The display segments text into grapheme clusters
  (UAX #29) and looks up the East Asian Width of each, which with
  `unicode-segmentation` and `unicode-width` adds about 15 KB, gzipped,
  to the web display. Each cluster is drawn with its own `fillText`.
- **Only for monospaced text.** Proportional text laid on a grid looks
  wrong; it is what a terminal needs, and what a code editor may.

How the web display places a glyph wider than its cells was measured
(below): condensing by the ink box, which a 2D canvas rounds to whole
pixels, left seams in box-drawing lines; condensing by the advance keeps
them joined.

### C. Fonts shipped with the display

The display carries its own fonts, the same on every device, so the app
can measure exactly by itself.

- **Gains.** The same pixels everywhere, and measurement on the app's
  side with no protocol at all.
- **Costs.** Noto Sans alone is hundreds of kilobytes, and a CJK font is
  ten to twenty megabytes; the web display's whole download is under
  200 KB gzipped today. The fonts would also have to come to the app,
  in the same version.
- **Status: not done.**

### D. A font file the app names

The app names a font by URL, and the display downloads and uses it, as a
web page uses `@font-face`.

- **Gains.** Any font an app needs, and the app can hold the same file
  and measure exactly.
- **Costs.** A font file is a program for a complex parser, which has
  been a source of remote code execution; browsers sanitize every web
  font with OTS before use, and a native display would need the same. It
  also needs a way to download large content
  ([open question 2](open-questions.md#2-how-does-the-display-download-large-content-over-http)),
  undecided, and the web display's Content Security Policy allows no
  font source today.
- **Status: not done for now.** It may be reconsidered with fonts served
  by a WireOS server over HTTPS, which the system trusts, rather than by
  any app.

### E. The display reports the size of text

A `Text` with `report_size` is measured by the display once laid out and
whenever its size changes, and the display sends a `TextSizeEvent` with
the layer, the width, the height, and the baseline
([protocol](protocol.md#text-sizes)). Reports are routed like keys: an
embedded app hears only those of its own layers.

- **Gains.** Exact sizes, with kerning, complex scripts, and fallback
  fonts, from the font that draws them, without a round trip in the
  app's way: the app lays out with its estimate and lays out again when
  the size arrives. A change of fonts, such as a web font that loads or
  a window that moves to another screen, is reported too.
- **Costs.** The first frame uses the estimate, so a label may change
  size a frame or two after it appears; layout must not depend on a
  report to be correct. The display measures every text that asks,
  once, which is bounded by the scene's limits.
- **Status: adopted, with no widget using it yet.** `Label` still
  estimates. Making it use reports is the next step
  ([TODO](../TODO.md#widgets)); the visible jump from estimate to report
  is accepted for now and can be smoothed later, for example by keeping
  a label hidden or its old size until the first report.

### F. The app shapes text

The app shapes text itself, with HarfBuzz, and sends glyph IDs and
positions, as GTK's GSK sends glyph runs to its renderer.

- **Gains.** Exact layout on the app's side, the same on every display.
- **Costs.** The display must have the very font file the app shaped
  with, which is option D with its parser, and the app grows by a
  shaper and its fonts.
- **Status: not done**, for the same reasons as D.

### G. A synchronous measure request

The app sends strings and waits for the display to answer with their
sizes before it lays out, as
[design decision 21](design-decisions.md#21-the-app-lays-out-widgets)
first planned in batches.

- **Costs.** A round trip in every layout that meets new text, which on
  a phone's connection is a hundred milliseconds or more before a
  screen can change. It does not solve fallback glyphs in a grid, which
  B does. With fonts shared by both ends (C, D), the app could measure
  by itself and need no request at all.
- **Status: rejected**, in favor of E.

## Measurements

Headless Chromium from Playwright on Linux, with no GPU, WebGPU and
WebGL 2 on SwiftShader, at device pixel ratios 1 and 2; Noto fonts, Noto
Sans Mono CJK JP for ideographs. The scene is six lines mixing ASCII,
box drawing `─┬┼│`, block elements `█▀▄░▒▓`, CJK `中文あ`, and arrows
`←↑→↓`, at 15 and 20 logical pixels: once with a cell width of 0.6 em,
once without, and once with a text layer for each cell as the
reference.

- **Alignment.** With the cell width, the vertical strokes of box
  drawing are at the same x in every row within 0.2 logical pixels,
  and within 0.2 of where a layer for each cell puts them; without it,
  they are up to 6 pixels apart after one ideograph, and the right edge
  of a box does not line up.
- **The renderers.** WebGPU and WebGL 2 draw the scene with differences
  of at most one level in 8 bits, in 15 pixels at ratio 1 and 29 at
  ratio 2.
- **A glyph wider than its cells.** The browser rounds ink boxes to
  whole pixels, so a box-drawing glyph of 21.25 pixels' advance has ink
  from 1 to 22; condensing it by its ink moved strokes by a pixel and
  left seams between cells. Condensing by the advance when the ink
  reaches an edge, and moving a glyph whose ink lies inside its advance,
  as an arrow's does, keeps lines joined and arrows at full size.
- **Text size reports.** A line of 212 characters of `sans-serif` at
  16 logical pixels was reported 1580.33 wide and 18 high with the
  baseline at 14.5, at both ratios, though only 750 of it was in view;
  a fixed-pitch line of 12 clusters in 14 cells of
  9 pixels, 126 wide, as its cells.
- **Download.** The web display's WebAssembly grew from 158 KB to
  187 KB gzipped with capabilities, fixed-pitch text, and reports;
  about 15 KB of that is grapheme segmentation.
