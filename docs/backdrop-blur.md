# Backdrop blur, for frosted glass

**Status:** Implemented\
**Date:** 2026-12-29

This document specifies `backdrop_blur`, a layer property that blurs what
is drawn beneath a layer, inside its frame, so that a panel, a menu, or a
bar looks like frosted glass: what lies behind it shows through as soft
shapes and colors, and its own content stays sharp on top.
[Design decision 32](design-decisions.md#32-frosted-glass-blurs-the-backdrop-not-the-subtree)
records the decision; this document holds the details.

## Why the backdrop

Frosted glass is about what is behind it. In WireOS the system menu is
drawn by the system UI, one app, over the app in front, another; the
launcher's open folder is drawn over the home screen. A subtree effect
([offscreen-subtrees.md](offscreen-subtrees.md)) sees only the layer's own
descendants, so a panel would have to hold a copy of what lies behind it,
which an app cannot do for another app's layers and which is costly to
keep in step even within one app. So the blur reads the backdrop: the
pixels already drawn into the image that the layer is drawn into.

That is what [design decision 6](design-decisions.md#6-effects-that-read-pixels-apply-to-a-layers-subtree-rendered-offscreen)
set aside, because the result depends on drawing order and on unrelated
layers. For a blur that is acceptable: it is a low-pass filter, so what
shows through is soft by design, and nothing depends on where an exact
pixel lands. Effects that move pixels, such as a lens or refraction, stay
subtree effects.

Only blur is offered. Glass that bends or magnifies what lies behind it,
as Apple's Liquid Glass does, is left out while Apple's patents on such
materials stand (see [TODO.md](../TODO.md)). A Gaussian blur of the
backdrop under a translucent tint is the frosted glass of Windows Vista's
Aero (2006) and of iOS 7 (2013), and of CSS's `backdrop-filter: blur()`.

## Protocol

```proto
// In LayerProperties:
optional float backdrop_blur = 21;
```

| Field | Type | Default | Meaning |
|---|---|---|---|
| `backdrop_blur` | float, logical pixels, 0 to 100 | 0 | The blur's radius; the Gaussian's standard deviation is half of it, as for shadows |

### Rules

1. **What is blurred.** Everything drawn before the layer into the same
   image: the screen, or the image of the nearest ancestor with a subtree
   effect. Inside such an image only that subtree is behind the layer.
2. **Where it goes.** The blurred backdrop is drawn in the layer's frame,
   with its transform, rounded corners, and clips, after the layer's
   shadow and before its background, which tints it. A frosted panel is a
   blur and a translucent background color.
3. **Opacity.** The blurred backdrop is mixed with the sharp one by the
   layer's accumulated opacity, so fading the layer fades the frost.
4. **Blend mode.** The blur is always drawn with normal blending; the
   layer's blend mode applies to its own content as before.
5. **Scale.** The radius is in the layer's units: a layer scaled up on
   screen blurs more, as its shadow does.
6. **Edges.** The backdrop is extended at the edges of the image it is
   read from, so the blur does not darken toward them.
7. **Hit testing** is unchanged.
8. **Animation.** The radius animates as a number.
9. **With a subtree effect.** The blur is drawn under the layer's image,
   in the enclosing image, as the shadow is.
10. **Optional.** A display may draw a layer without its blur when a frame
    has more blurred layers than it can afford; a display without the
    feature `backdrop-blur` ignores the property. An app that needs its
    content to stay readable gives the background enough opacity without
    the blur too.

## Rendering

### Draw commands

The display core emits `DrawCommand::Backdrop` for a layer with a blur,
where the layer's background would start: its quad, the standard
deviation in logical pixels on screen (half the radius times the most
logical pixels that one unit of the layer covers), and its opacity.

### Passes

The frame builder of the web display, at a `Backdrop`:

1. Ends the pass it is building. What the pass drew so far is the
   backdrop. The pass continues after the blur, drawing over what it
   drew instead of clearing it.
2. Finds the region to blur: the layer's bounds in that pass's pixels,
   widened by three standard deviations, aligned to the downsampling
   factor below, and cut to the image. A layer partly behind the eye
   takes the whole image.
3. Adds four passes: a copy of the region into an image; a box filter that
   shrinks it by a factor `d`; a horizontal Gaussian; a vertical Gaussian.
4. In the continued pass, draws the layer's quad, sampling the last image
   bilinearly at each pixel's position on the screen, clipped to the
   frame, its rounded corners, and its clips.

The shader reads texels with exact integer loads in the blur passes, so
the two renderers compute the same values; only the final bilinear
sample filters.

### Cost and bounds

- `d` is the smallest integer that leaves a standard deviation of at most
  4 pixels after shrinking, so the Gaussian passes read at most 25 texels
  for each pixel they write, however large the radius. The box filter
  reads each pixel of the region once. The standard deviation is capped
  at 96 device pixels, so `d` is at most 24.
- The box filter's own variance is taken out of the Gaussian, so the
  blur keeps its size as `d` changes.
- The region is aligned to multiples of `d` in the image, so the blur does
  not shimmer as the layer moves by a pixel.
- A frame blurs at most 16 backdrops; later layers are drawn without
  their blur. Each costs a copy of its region, three small passes, and a
  pass switch; a screen-sized blur at a large radius costs about one more
  read of the screen.
- The WebGPU renderer copies with `copyTextureToTexture`, from the canvas
  or an offscreen image; the WebGL renderer with `blitFramebuffer`,
  through a canvas-sized framebuffer when it reads the screen, since the
  canvas may be multisampled and a multisampled blit cannot move pixels.

## Alternatives considered

| Alternative | Why not |
|---|---|
| A blur subtree effect | Sees only the layer's own descendants: the system menu cannot blur the app beneath it, nor a folder the home screen, without a copy of it |
| A full-resolution Gaussian | Its cost grows with the radius; shrinking first bounds it |
| Downsampling with bilinear filtering only | Fine detail behind the glass aliases and shimmers as it moves |
| Refraction or magnification of the backdrop | Covered by Apple's patents on such materials |
