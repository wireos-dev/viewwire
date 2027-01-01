//! What the display tells the app of itself and its fonts: the
//! capabilities it sends when a session opens, with the metrics of its
//! generic families, and the size of text that asks for it.
//!
//! Both are measured with a 2D canvas of their own, in the font and at
//! the scale the renderer rasterizes at, so that what the app hears is
//! how the text is drawn.

use viewwire_display::{Font, Text, TextExtent};
use viewwire_protocol::capabilities::{
    BACKDROP_BLUR, BOX_DRAWING, FIXED_PITCH_TEXT, KEYS, LINKS, POINTER_BUTTONS, TEXT_FIELDS,
    TEXT_GRADIENTS, TEXT_SIZE_REPORTS, WHEEL_EVENTS,
};
use viewwire_protocol::v1::{Capabilities, FontMetrics};
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::renderer::{canvas_2d, cell_baseline, cell_height, css_font, measure};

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
    /// Device pixels per logical pixel, at which text is drawn.
    scale: f32,
}

impl Fonts {
    pub fn new(scale: f64) -> Result<Self, JsValue> {
        let (canvas, context) = canvas_2d()?;
        Ok(Fonts {
            _canvas: canvas,
            context,
            scale: scale as f32,
        })
    }

    /// What the display is and has. The screen's physical density is
    /// left out: a browser does not expose it, and a CSS inch is 96 CSS
    /// pixels whatever the screen.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            features: [
                KEYS,
                FIXED_PITCH_TEXT,
                TEXT_SIZE_REPORTS,
                BOX_DRAWING,
                POINTER_BUTTONS,
                WHEEL_EVENTS,
                TEXT_FIELDS,
                BACKDROP_BLUR,
                TEXT_GRADIENTS,
                LINKS,
            ]
            .map(str::to_owned)
            .to_vec(),
            screen_pixels_per_logical_pixel: self.scale,
            screen_pixels_per_inch: None,
            fonts: FAMILIES
                .iter()
                .filter_map(|family| self.metrics(family))
                .collect(),
            ..Default::default()
        }
    }

    /// The metrics of the font the display uses for `family`, per em.
    fn metrics(&self, family: &str) -> Option<FontMetrics> {
        let font = Font {
            family: family.to_owned(),
            size: METRICS_SIZE,
            ..Font::default()
        };
        let line = measure(&self.context, "0", &css_font(&font, self.scale))?;
        let em = METRICS_SIZE * self.scale;
        let (ascent, descent) = (line.ascent / em, line.descent / em);
        Some(FontMetrics {
            family: family.to_owned(),
            zero_advance: line.advance / em,
            ascent,
            descent,
            line_height: ascent + descent,
        })
    }

    /// The size of `text` as the renderer lays it out, in logical pixels:
    /// the advance, the line box its texture has, and the baseline in it.
    /// The scene makes fixed-pitch text as wide as its cells, and as high
    /// as its cell height if it has one; the font is centered in that.
    pub fn text(&self, text: &Text) -> Option<TextExtent> {
        let scale = self.scale;
        let line = measure(&self.context, &text.content, &css_font(&text.font, scale))?;
        if let (Some(_), Some(height)) = (text.cell_width, text.cell_height) {
            let height = cell_height(&line, Some(height * scale));
            return Some(TextExtent {
                width: line.advance / scale,
                height: height as f32 / scale,
                baseline: cell_baseline(&line, height) / scale,
            });
        }
        Some(TextExtent {
            width: line.advance / scale,
            height: line.height() as f32 / scale,
            baseline: line.ascent / scale,
        })
    }
}
