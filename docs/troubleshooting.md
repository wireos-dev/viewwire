# Troubleshooting

## Which renderer is drawing

The web display renders with WebGPU when it can, and with WebGL 2 otherwise
(see [design decision 4](design-decisions.md)). The debug overlay at the
right of the page, halfway down, shows which one draws. When it is WebGL 2,
the overlay also shows why WebGPU is not used, on a line that starts with
`Not WebGPU:`. The browser console logs the same reason.

To force one renderer, add `renderer=webgpu` or `renderer=webgl` to the
page's query string, for example `http://localhost:8080/?renderer=webgl`.

## "Not WebGPU: insecure context"

Browsers expose WebGPU only in
[secure contexts](https://developer.mozilla.org/docs/Web/Security/Secure_Contexts):
pages served over HTTPS, and pages on `localhost`. The WireOS server serves
plain HTTP, so a page opened at `http://localhost:8080/` gets WebGPU, but
the same page opened from another machine, at an address such as
`http://203.0.113.7:8080/`, does not, and falls back to WebGL 2.

Ways to get WebGPU:

- **Mark the address as secure in Chrome**, for testing on your own
  machine:
  1. Open `chrome://flags/#unsafely-treat-insecure-origin-as-secure`.
  2. Enter the page's origin, such as `http://203.0.113.7:8080` (scheme,
     host, and port, without a path). Separate several origins with
     commas.
  3. Set the flag to **Enabled** and click **Relaunch**.

  This affects only that browser, and only for the origins you entered. It
  makes Chrome treat an unencrypted connection as secure, so use it only
  for development.
- **Forward a local port over SSH**, so that the page is on `localhost`:

  ```sh
  ssh -L 8080:localhost:8080 <server>
  ```

  Then open `http://localhost:8080/`.
- **Serve the page over HTTPS**, behind a reverse proxy, as
  [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md#serving-it-over-https)
  describes. Use this for a server that others connect to.

## "Not WebGPU: this browser does not offer WebGPU"

The browser has no WebGPU, or has it disabled. Use a browser version that
ships it, or keep using WebGL 2, which draws the same pixels.

## "Not WebGPU" with another message

WebGPU is present but could not be initialized, for example because the
browser found no suitable GPU adapter or blocklists the GPU. The message is
the browser's. In Chrome, `chrome://gpu` shows whether WebGPU is enabled and
why not.

## "HDR: off"

The debug overlay's `HDR:` line says whether colors brighter than SDR white
are shown. They need all of:

- **The WebGPU renderer.** WebGL cannot show HDR (`WebGL cannot show HDR`).
  See the sections above for why WebGPU may not be used.
- **An HDR screen, as the browser reports it** (`the screen is not HDR`).
  The display queries it with the CSS media query `(dynamic-range: high)`. On
  macOS, a built-in Liquid Retina XDR screen, or an external HDR screen
  with HDR turned on, qualifies. On Windows, turn on **Use HDR** in the
  display settings.
- **Extended tone mapping in the browser** (`the browser has no extended
  tone mapping`). Chromium-based browsers have it; other browsers may not
  yet.

The display checks when the page loads: after moving the window to another
screen, or turning HDR on or off, reload the page.

## The on-screen keyboard covers the app, or goes away at once

The debug overlay can show what the browser says of the page's size and
the keyboard, for a screenshot from the device, in place of what it
shows by default. Show it so with `?debug=viewport` on the page's
address; `?debug=on` shows the overlay as by default, and `?debug=off`
hides it. The choice is kept in
the browser's `localStorage`. A web app added to an iPad's or an
iPhone's home screen has no address bar and storage of its own, so three
fingers on the screen at once also go to the next: from no overlay, to
the overlay, to these lines, and back.

It shows these lines:

- `inner`: `innerWidth` and `innerHeight`, the layout viewport, and
  `html`, the root element's `clientHeight`.
- `visual`: the visual viewport's size, `offsetTop`, `pageTop`, and
  `scale`. On iOS the keyboard should make its height smaller.
- `canvas`: the canvas's top and height on screen, and the height the
  display limited it to for the keyboard, or `none`.
- `input focused`: whether the hidden control that brings up the
  keyboard has the focus; `standalone`: whether the page runs as a web
  app from the home screen, by `(display-mode: standalone)` and by
  Safari's `navigator.standalone`. On iPadOS 26 a web app on the home
  screen said `no` to the first and `yes` to the second.
- `touch points` and the user agent.
- The last ten events, newest first, each with its time in milliseconds
  since the page loaded: the visual viewport's and the window's
  `resize` and `scroll`, `orientationchange`, `focusin` and `focusout`
  with the element and the other element of the change, what the display
  did itself, such as `display: focus input` or `display: blur input`
  and why, each change of the canvas's limit, and for each tap with a
  finger whether it was a tap and on a layer that takes keys (`tap:`),
  a `touchend` with no tap decided, and a `mousedown` whose default was
  cancelled to keep the hidden control's focus.
