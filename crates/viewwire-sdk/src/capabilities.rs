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
    /// The modifier that the platform's shortcuts are made with.
    pub shortcut_modifier: ShortcutModifier,
    /// The display's time zone, an IANA name such as `Europe/Paris`, if
    /// it knows it.
    pub time_zone: Option<String>,
    /// The user's locale, a BCP 47 tag such as `zh-TW`, if the display
    /// knows it.
    pub locale: Option<String>,
    /// The first day of the week, from 1, Monday, to 7, Sunday, if the
    /// display knows it.
    pub first_day_of_week: Option<u8>,
    /// Whether the user reads time on a clock of 12 hours or of 24, if
    /// the display knows it.
    pub hour_cycle: Option<HourCycle>,
    /// How far, in logical pixels, a pointer may move between going down
    /// and up and still be a tap to the display, if it says.
    pub tap_slop: Option<f32>,
    /// How far, in logical pixels, a finger or a pen may move and still
    /// be a tap to the display, which brings up its soft keyboard, if it
    /// tells touches apart. An app that does not want such a tap to act
    /// as a drag moves at least this far before it drags.
    pub touch_tap_slop: Option<f32>,
}

/// A clock of 12 hours or of 24.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HourCycle {
    Twelve,
    TwentyFour,
}

/// The modifier that the platform's shortcuts are made with, such as the
/// one held with `+` to make text larger: Command on macOS, iOS, and
/// iPadOS, Control elsewhere. A display that does not say has Control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortcutModifier {
    #[default]
    Control,
    /// Meta, which is Command on those platforms.
    Meta,
}

impl ShortcutModifier {
    fn from_message(value: i32) -> ShortcutModifier {
        match v1::capabilities::ShortcutModifier::try_from(value) {
            Ok(v1::capabilities::ShortcutModifier::Meta) => ShortcutModifier::Meta,
            _ => ShortcutModifier::Control,
        }
    }

    fn to_message(self) -> v1::capabilities::ShortcutModifier {
        match self {
            ShortcutModifier::Control => v1::capabilities::ShortcutModifier::Control,
            ShortcutModifier::Meta => v1::capabilities::ShortcutModifier::Meta,
        }
    }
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
            shortcut_modifier: ShortcutModifier::from_message(message.shortcut_modifier),
            time_zone: (!message.time_zone.is_empty()).then_some(message.time_zone),
            locale: (!message.locale.is_empty()).then_some(message.locale),
            first_day_of_week: u8::try_from(message.first_day_of_week)
                .ok()
                .filter(|day| *day != 0),
            hour_cycle: match v1::capabilities::HourCycle::try_from(message.hour_cycle) {
                Ok(v1::capabilities::HourCycle::HourCycle12) => Some(HourCycle::Twelve),
                Ok(v1::capabilities::HourCycle::HourCycle24) => Some(HourCycle::TwentyFour),
                _ => None,
            },
            tap_slop: message.tap_slop,
            touch_tap_slop: message.touch_tap_slop,
        }
    }

    pub(crate) fn to_message(&self) -> v1::Capabilities {
        v1::Capabilities {
            features: self.features.clone(),
            screen_pixels_per_logical_pixel: self.screen_pixels_per_logical_pixel,
            screen_pixels_per_inch: self.screen_pixels_per_inch,
            fonts: self.fonts.clone(),
            shortcut_modifier: self.shortcut_modifier.to_message().into(),
            time_zone: self.time_zone.clone().unwrap_or_default(),
            locale: self.locale.clone().unwrap_or_default(),
            first_day_of_week: self.first_day_of_week.map_or(0, u32::from),
            hour_cycle: match self.hour_cycle {
                None => v1::capabilities::HourCycle::Unspecified,
                Some(HourCycle::Twelve) => v1::capabilities::HourCycle::HourCycle12,
                Some(HourCycle::TwentyFour) => v1::capabilities::HourCycle::HourCycle24,
            }
            .into(),
            tap_slop: self.tap_slop,
            touch_tap_slop: self.touch_tap_slop,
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
            shortcut_modifier: ShortcutModifier::Meta,
            time_zone: None,
            locale: None,
            first_day_of_week: None,
            hour_cycle: None,
            tap_slop: Some(4.0),
            touch_tap_slop: Some(10.0),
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

    #[test]
    fn a_display_that_does_not_say_has_control_for_shortcuts() {
        let message = |value: i32| v1::Capabilities {
            screen_pixels_per_logical_pixel: 2.0,
            shortcut_modifier: value,
            ..Default::default()
        };
        let modifier = |value| Capabilities::from_message(message(value)).shortcut_modifier;
        assert_eq!(modifier(0), ShortcutModifier::Control);
        assert_eq!(modifier(1), ShortcutModifier::Control);
        assert_eq!(modifier(2), ShortcutModifier::Meta);
        // From a newer display.
        assert_eq!(modifier(99), ShortcutModifier::Control);
    }
}
