//! What the display is and has, as it tells the app when a session opens.

use viewwire_protocol::v1;

pub use viewwire_protocol::v1::FontMetrics;

/// The names of the features a display can have; see
/// [`Capabilities::has`].
pub mod feature {
    pub use viewwire_protocol::capabilities::{
        BOX_DRAWING, FIXED_PITCH_TEXT, KEYS, POINTER_BUTTONS, TEXT_SIZE_REPORTS, WHEEL_EVENTS,
    };
}

/// What the display is and has, validated. A display that sends none is
/// older than this message: [`SceneProxy::capabilities`] is then `None`,
/// and the app assumes no feature.
///
/// [`SceneProxy::capabilities`]: crate::SceneProxy::capabilities
#[derive(Clone, Debug, PartialEq)]
pub struct Capabilities {
    /// The features of the protocol the display supports, by name, such
    /// as those in [`feature`]. Names the app does not know come from a
    /// newer display.
    pub features: Vec<String>,
    /// How many pixels of the screen a logical pixel covers along each
    /// axis.
    pub screen_pixels_per_logical_pixel: f32,
    /// The physical density of the screen, in its pixels per inch, if the
    /// display knows it. A web display does not.
    pub screen_pixels_per_inch: Option<f32>,
    /// The metrics of the fonts the display uses for the generic
    /// families, per em.
    pub fonts: Vec<FontMetrics>,
}

impl Capabilities {
    /// Whether the display has the feature named `name`.
    pub fn has(&self, name: &str) -> bool {
        self.features.iter().any(|feature| feature == name)
    }

    /// The metrics of the font the display uses for `family`, such as
    /// `"monospace"`, if it sent them.
    pub fn font(&self, family: &str) -> Option<&FontMetrics> {
        self.fonts.iter().find(|font| font.family == family)
    }

    /// Logical pixels per inch, if the display knows the screen's
    /// physical density.
    pub fn logical_pixels_per_inch(&self) -> Option<f32> {
        Some(self.screen_pixels_per_inch? / self.screen_pixels_per_logical_pixel)
    }

    pub(crate) fn from_message(message: v1::Capabilities) -> Capabilities {
        Capabilities {
            features: message.features,
            screen_pixels_per_logical_pixel: message.screen_pixels_per_logical_pixel,
            screen_pixels_per_inch: message.screen_pixels_per_inch,
            fonts: message.fonts,
        }
    }

    pub(crate) fn to_message(&self) -> v1::Capabilities {
        v1::Capabilities {
            features: self.features.clone(),
            screen_pixels_per_logical_pixel: self.screen_pixels_per_logical_pixel,
            screen_pixels_per_inch: self.screen_pixels_per_inch,
            fonts: self.fonts.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_fonts_and_density_are_looked_up() {
        let capabilities = Capabilities {
            features: vec![feature::KEYS.into(), "from-a-newer-display".into()],
            screen_pixels_per_logical_pixel: 2.0,
            screen_pixels_per_inch: Some(220.0),
            fonts: vec![FontMetrics {
                family: "monospace".into(),
                zero_advance: 0.6,
                ascent: 0.9,
                descent: 0.25,
                line_height: 1.15,
            }],
        };
        assert!(capabilities.has(feature::KEYS));
        assert!(!capabilities.has(feature::FIXED_PITCH_TEXT));
        assert_eq!(capabilities.font("monospace").unwrap().zero_advance, 0.6);
        assert!(capabilities.font("serif").is_none());
        assert_eq!(capabilities.logical_pixels_per_inch(), Some(110.0));
        let unknown = Capabilities {
            screen_pixels_per_inch: None,
            ..capabilities.clone()
        };
        assert_eq!(unknown.logical_pixels_per_inch(), None);
        let message = capabilities.to_message();
        assert_eq!(Capabilities::from_message(message), capabilities);
    }
}
