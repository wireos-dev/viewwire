//! How the canvas's pixels map to logical pixels.
//!
//! The display draws at the screen's full resolution, but always at a
//! fixed number of device pixels per logical pixel, its scale, whatever
//! the browser's zoom or the system's display scaling. So zooming the page
//! changes neither the size of the drawing area that the app lays out for
//! nor the size of anything on screen.
//!
//! The scale is [`PHONE`] on a phone, held close to the eyes, and
//! [`DEFAULT`] elsewhere. It is chosen once, when the page loads, from the
//! device and never from the window (see [`detect`]), so that rotating
//! the phone or resizing the window does not change the size of
//! anything. The query `?scale=2` or `?scale=3` overrides it, for testing.

/// Device pixels per logical pixel on a device that is not a phone.
pub const DEFAULT: f64 = 2.0;

/// Device pixels per logical pixel on a phone, whose screen has three
/// device pixels per CSS pixel and is looked at from closer.
pub const PHONE: f64 = 3.0;

/// The screen's shorter side, in CSS pixels, below which a device with
/// only a coarse pointer is a phone. Phones are 320 to 480; the smallest
/// tablets, 600 and more.
const PHONE_SHORTER_SIDE: f64 = 600.0;

/// What the display knows of the device when the page loads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Device {
    /// Whether the primary pointer is coarse, a finger: `(pointer: coarse)`.
    pub coarse_pointer: bool,
    /// Whether the primary pointer cannot hover: `(hover: none)`.
    pub no_hover: bool,
    /// The screen's shorter side in CSS pixels, whichever way it is held.
    pub shorter_side: f64,
}

impl Device {
    /// Whether the device is a phone: a touch screen, with no mouse as its
    /// primary pointer, too small to be a tablet. A laptop with a touch
    /// screen has a fine pointer that hovers; a tablet is wider.
    pub fn is_phone(self) -> bool {
        self.coarse_pointer && self.no_hover && self.shorter_side < PHONE_SHORTER_SIDE
    }
}

/// The scale for `device`, unless the page's `scale` query asks for 2 or
/// 3, which is used instead; any other value is ignored.
pub fn choose(query: Option<&str>, device: Device) -> f64 {
    match query.map(str::trim) {
        Some("2") => DEFAULT,
        Some("3") => PHONE,
        _ if device.is_phone() => PHONE,
        _ => DEFAULT,
    }
}

/// The scale for this page, from its query and the device. The user
/// agent is not read: iPadOS's Safari says it is a Mac, Chromium reduces
/// what it says, and `navigator.userAgentData.mobile` is Chromium's
/// alone. The media queries and the screen's size are the same in every
/// browser.
pub fn detect(window: &web_sys::Window) -> f64 {
    let matches = |query: &str| {
        window
            .match_media(query)
            .ok()
            .flatten()
            .is_some_and(|list| list.matches())
    };
    let screen = window.screen().ok();
    let side = |value: Option<i32>| value.map_or(f64::INFINITY, f64::from);
    let device = Device {
        coarse_pointer: matches("(pointer: coarse)"),
        no_hover: matches("(hover: none)"),
        shorter_side: side(screen.as_ref().and_then(|screen| screen.width().ok())).min(side(
            screen.as_ref().and_then(|screen| screen.height().ok()),
        )),
    };
    let query = window
        .location()
        .search()
        .ok()
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("scale"));
    choose(query.as_deref(), device)
}

/// The canvas's size in device and logical pixels, and how to turn a
/// position in CSS pixels, as pointer events give it, into logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasSize {
    /// Size of the canvas's backing store, one pixel per device pixel.
    pub device: (u32, u32),
    /// Size of the drawing area in logical pixels.
    pub logical: (f32, f32),
    /// Logical pixels per CSS pixel.
    pub css_to_logical: f64,
}

impl CanvasSize {
    /// The size of a canvas displayed `css_width` by `css_height` CSS
    /// pixels, on a page with `device_pixel_ratio` device pixels per CSS
    /// pixel, which includes the browser's zoom, at `scale` device pixels
    /// per logical pixel.
    pub fn new(css_width: f64, css_height: f64, device_pixel_ratio: f64, scale: f64) -> Self {
        let width = (css_width * device_pixel_ratio).round().max(0.0);
        let height = (css_height * device_pixel_ratio).round().max(0.0);
        CanvasSize {
            device: (width as u32, height as u32),
            logical: ((width / scale) as f32, (height / scale) as f32),
            css_to_logical: device_pixel_ratio / scale,
        }
    }

    /// A position in CSS pixels, relative to the canvas, in logical pixels.
    pub fn to_logical(self, x: f64, y: f64) -> (f32, f32) {
        (
            (x * self.css_to_logical) as f32,
            (y * self.css_to_logical) as f32,
        )
    }
}

impl Default for CanvasSize {
    fn default() -> Self {
        CanvasSize::new(0.0, 0.0, 1.0, DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_6k_display_is_half_as_many_logical_pixels_wide() {
        let size = CanvasSize::new(3008.0, 1692.0, 2.0, DEFAULT);
        assert_eq!(size.device, (6016, 3384));
        assert_eq!(size.logical, (3008.0, 1692.0));
        assert_eq!(size.to_logical(100.0, 50.0), (100.0, 50.0));
    }

    #[test]
    fn zooming_the_page_changes_nothing_the_app_sees() {
        // The same window at 100% and at 150% zoom: the page has fewer CSS
        // pixels, each of more device pixels.
        let plain = CanvasSize::new(3008.0, 1692.0, 2.0, DEFAULT);
        let zoomed = CanvasSize::new(3008.0 / 1.5, 1692.0 / 1.5, 3.0, DEFAULT);
        assert_eq!(zoomed.device, plain.device);
        assert_eq!(zoomed.logical, plain.logical);
        // The same point of the screen is the same logical position.
        assert_eq!(zoomed.to_logical(200.0, 100.0), (300.0, 150.0));
        assert_eq!(plain.to_logical(300.0, 150.0), (300.0, 150.0));
    }

    #[test]
    fn a_low_density_display_has_logical_pixels_of_two_device_pixels() {
        let size = CanvasSize::new(1920.0, 1080.0, 1.0, DEFAULT);
        assert_eq!(size.device, (1920, 1080));
        assert_eq!(size.logical, (960.0, 540.0));
        assert_eq!(size.to_logical(10.0, 20.0), (5.0, 10.0));
    }

    #[test]
    fn a_phone_is_drawn_at_three_device_pixels_per_logical_pixel() {
        // An iPhone held upright, 390 by 844 CSS pixels at 3 device pixels
        // each: its logical pixels are its CSS pixels.
        let size = CanvasSize::new(390.0, 844.0, 3.0, PHONE);
        assert_eq!(size.device, (1170, 2532));
        assert_eq!(size.logical, (390.0, 844.0));
        assert_eq!(size.to_logical(100.0, 50.0), (100.0, 50.0));
    }

    const IPHONE: Device = Device {
        coarse_pointer: true,
        no_hover: true,
        shorter_side: 390.0,
    };

    #[test]
    fn a_phone_has_scale_3_and_other_devices_2() {
        assert_eq!(choose(None, IPHONE), PHONE);
        let ipad = Device {
            shorter_side: 820.0,
            ..IPHONE
        };
        assert_eq!(choose(None, ipad), DEFAULT);
        let laptop = Device {
            coarse_pointer: false,
            no_hover: false,
            shorter_side: 900.0,
        };
        assert_eq!(choose(None, laptop), DEFAULT);
        // A small window on a laptop is not a phone: the screen is what
        // counts, and the pointer.
        let small_screen_with_mouse = Device {
            shorter_side: 500.0,
            ..laptop
        };
        assert_eq!(choose(None, small_screen_with_mouse), DEFAULT);
    }

    #[test]
    fn the_query_overrides_the_device() {
        assert_eq!(choose(Some("2"), IPHONE), DEFAULT);
        let laptop = Device {
            coarse_pointer: false,
            no_hover: false,
            shorter_side: 900.0,
        };
        assert_eq!(choose(Some("3"), laptop), PHONE);
        assert_eq!(choose(Some("7"), IPHONE), PHONE);
        assert_eq!(choose(Some(""), laptop), DEFAULT);
    }

    #[test]
    fn an_odd_number_of_device_pixels_gives_half_a_logical_pixel() {
        let size = CanvasSize::new(901.0, 3.0, 1.0, DEFAULT);
        assert_eq!(size.logical, (450.5, 1.5));
    }
}
