//! What the display tells the app of itself and its fonts: the
//! capabilities it sends when a session opens, with the metrics of its
//! generic families.
//!
//! Fonts are measured with a 2D canvas of their own, in the font and at
//! the scale the renderer rasterizes at, so that what the app hears is
//! how the text is drawn.

use viewwire_display::Font;
use viewwire_protocol::capabilities::{FIXED_PITCH_TEXT, KEYS};
use viewwire_protocol::v1::{Capabilities, FontMetrics};
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::renderer::{canvas_2d, css_font, measure};
use crate::scale::SCALE;

/// The families whose metrics are sent: the generic ones, which a
/// browser always has. Named families are not, since a list of the fonts
/// installed helps fingerprint a device.
const FAMILIES: [&str; 3] = ["sans-serif", "serif", "monospace"];

/// The em size, in logical pixels, at which a family's metrics are
/// measured: large, so that they are not rounded to whole pixels.
const METRICS_SIZE: f32 = 50.0;

/// Measures fonts and text with a 2D canvas.
pub struct Fonts {
    _canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl Fonts {
    pub fn new() -> Result<Self, JsValue> {
        let (canvas, context) = canvas_2d()?;
        Ok(Fonts {
            _canvas: canvas,
            context,
        })
    }

    /// What the display is and has. The screen's physical density is
    /// left out: a browser does not expose it, and a CSS inch is 96 CSS
    /// pixels whatever the screen.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            features: [KEYS, FIXED_PITCH_TEXT].map(str::to_owned).to_vec(),
            device_pixel_ratio: SCALE as f32,
            screen_pixels_per_inch: None,
            fonts: FAMILIES
                .iter()
                .filter_map(|family| self.metrics(family))
                .collect(),
        }
    }

    /// The metrics of the font the display uses for `family`, per em.
    fn metrics(&self, family: &str) -> Option<FontMetrics> {
        let font = Font {
            family: family.to_owned(),
            size: METRICS_SIZE,
            ..Font::default()
        };
        let line = measure(&self.context, "0", &css_font(&font, SCALE as f32))?;
        let em = METRICS_SIZE * SCALE as f32;
        let (ascent, descent) = (line.ascent / em, line.descent / em);
        Some(FontMetrics {
            family: family.to_owned(),
            zero_advance: line.advance / em,
            ascent,
            descent,
            line_height: ascent + descent,
        })
    }
}
