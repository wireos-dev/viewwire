//! The limits of [`Capabilities`], which the display keeps to when it
//! sends them and the app checks when it receives them, and the names of
//! the features.

use std::collections::HashSet;

use crate::v1::{Capabilities, FontMetrics};

/// The display sends key events while a layer has the keyboard focus.
pub const KEYS: &str = "keys";
/// The display places text with a cell width on a grid of cells.
pub const FIXED_PITCH_TEXT: &str = "fixed-pitch-text";
/// The display reports the size of text that asks for it.
pub const TEXT_SIZE_REPORTS: &str = "text-size-reports";
/// The display draws box drawing, block elements, and Braille in
/// fixed-pitch text as shapes that fill the cell, and honors
/// `Text.cell_height`.
pub const BOX_DRAWING: &str = "box-drawing";
/// The display reports which button of a pointer went down or up, other
/// buttons than the primary with their own phases, the buttons held,
/// and the modifier keys, and honors `suppress_context_menu`.
pub const POINTER_BUTTONS: &str = "pointer-buttons";
/// The display sends wheel events to layers that ask for them with
/// `wheel_events`.
pub const WHEEL_EVENTS: &str = "wheel-events";
/// Edits layers that set `text_field` with the platform's own
/// controls, and sends `TextFieldEvent`s.
pub const TEXT_FIELDS: &str = "text-fields";
/// Blurs what is drawn beneath layers that set `backdrop_blur`.
pub const BACKDROP_BLUR: &str = "backdrop-blur";
/// Fills the text of layers that set `text_gradient` with it.
pub const TEXT_GRADIENTS: &str = "text-gradients";
/// Opens the link of a layer that sets `link` when the layer is tapped.
pub const LINKS: &str = "links";

/// The most feature names in `Capabilities.features`.
pub const MAX_FEATURES: usize = 64;
/// The most bytes of a feature name.
pub const MAX_FEATURE_BYTES: usize = 64;
/// The most entries in `Capabilities.fonts`.
pub const MAX_FONTS: usize = 16;
/// The most bytes of a family name, as in `Font.family`.
pub const MAX_FAMILY_BYTES: usize = 64;
/// The largest `screen_pixels_per_logical_pixel`.
pub const MAX_SCREEN_PIXELS_PER_LOGICAL_PIXEL: f32 = 16.0;
/// The largest `screen_pixels_per_inch`.
pub const MAX_PIXELS_PER_INCH: f32 = 10_000.0;
/// The largest metric of a font, in ems.
pub const MAX_EMS: f32 = 16.0;
/// The most bytes of `time_zone` and of `locale`.
pub const MAX_NAME_BYTES: usize = 64;
/// The largest `tap_slop` and `touch_tap_slop`, in logical pixels.
/// Picked: several times any slop a platform uses, such as Android's
/// touch slop of 8 density-independent pixels (`ViewConfiguration`), so
/// that a display that scales them is not refused, and small enough
/// that a press across a control is never a tap.
pub const MAX_TAP_SLOP: f32 = 64.0;

/// What is wrong with `capabilities`, if they break a limit of the
/// protocol. The answer names the field, so that it can be logged.
pub fn invalid(capabilities: &Capabilities) -> Option<&'static str> {
    let features = &capabilities.features;
    let mut seen = HashSet::new();
    if features.len() > MAX_FEATURES
        || !features
            .iter()
            .all(|name| is_feature_name(name) && seen.insert(name))
    {
        return Some("capability features");
    }
    if !within(
        capabilities.screen_pixels_per_logical_pixel,
        MAX_SCREEN_PIXELS_PER_LOGICAL_PIXEL,
    ) {
        return Some("screen pixels per logical pixel");
    }
    if let Some(ppi) = capabilities.screen_pixels_per_inch
        && !within(ppi, MAX_PIXELS_PER_INCH)
    {
        return Some("screen pixels per inch");
    }
    let mut families = HashSet::new();
    if capabilities.fonts.len() > MAX_FONTS
        || !capabilities
            .fonts
            .iter()
            .all(|font| families.insert(&font.family))
    {
        return Some("capability fonts");
    }
    let zone = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '+' | '-');
    if !is_name(&capabilities.time_zone, zone) {
        return Some("capability time zone");
    }
    let tag = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if !is_name(&capabilities.locale, tag) {
        return Some("capability locale");
    }
    if capabilities.first_day_of_week > 7 {
        return Some("capability first day of the week");
    }
    if let Some(slop) = capabilities.tap_slop
        && !within(slop, MAX_TAP_SLOP)
    {
        return Some("capability tap slop");
    }
    if let Some(slop) = capabilities.touch_tap_slop
        && !within(slop, MAX_TAP_SLOP)
    {
        return Some("capability touch tap slop");
    }
    capabilities.fonts.iter().find_map(invalid_font)
}

/// Whether `name` is empty, or at most [`MAX_NAME_BYTES`] of characters
/// that `allowed` allows.
fn is_name(name: &str, allowed: impl Fn(char) -> bool) -> bool {
    name.len() <= MAX_NAME_BYTES && name.chars().all(allowed)
}

/// What is wrong with the metrics of one font, if anything.
fn invalid_font(font: &FontMetrics) -> Option<&'static str> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
    let family = &font.family;
    if family.is_empty() || family.len() > MAX_FAMILY_BYTES || !family.chars().all(allowed) {
        return Some("font metrics family");
    }
    let ems = [
        font.zero_advance,
        font.ascent,
        font.descent,
        font.line_height,
    ];
    if !ems.iter().all(|&em| (0.0..=MAX_EMS).contains(&em)) {
        return Some("font metrics");
    }
    // With room for rounding in a display that adds the two.
    if font.line_height + 1e-4 < font.ascent + font.descent {
        return Some("font metrics line height");
    }
    None
}

/// Whether `value` is greater than 0 and at most `max`, which NaN is not.
fn within(value: f32, max: f32) -> bool {
    value > 0.0 && value <= max
}

/// Whether `name` is 1 to 64 bytes of lowercase ASCII letters, digits,
/// and hyphens.
fn is_feature_name(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    !name.is_empty() && name.len() <= MAX_FEATURE_BYTES && name.bytes().all(allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Message;
    use crate::v1::capabilities::{HourCycle, ShortcutModifier};

    fn monospace() -> FontMetrics {
        FontMetrics {
            family: "monospace".into(),
            zero_advance: 0.6,
            ascent: 0.9,
            descent: 0.25,
            line_height: 1.15,
        }
    }

    fn capabilities() -> Capabilities {
        Capabilities {
            features: vec![KEYS.into(), "from-a-newer-display".into()],
            screen_pixels_per_logical_pixel: 2.0,
            screen_pixels_per_inch: None,
            fonts: vec![
                monospace(),
                FontMetrics {
                    family: "sans-serif".into(),
                    ..monospace()
                },
            ],
            shortcut_modifier: ShortcutModifier::Meta.into(),
            time_zone: "America/Argentina/Buenos_Aires".into(),
            locale: "zh-Hant-TW".into(),
            first_day_of_week: 7,
            hour_cycle: HourCycle::HourCycle12.into(),
            tap_slop: Some(4.0),
            touch_tap_slop: Some(10.0),
        }
    }

    #[test]
    fn capabilities_survive_encoding() {
        let sent = Capabilities {
            screen_pixels_per_inch: Some(220.0),
            ..capabilities()
        };
        let decoded = Capabilities::decode(sent.encode_to_vec().as_slice()).unwrap();
        assert_eq!(decoded, sent);
        assert_eq!(invalid(&decoded), None);
        // An unknown density stays unknown, not 0, and so do slops that
        // an older display does not send.
        let unknown = Capabilities {
            tap_slop: None,
            touch_tap_slop: None,
            ..capabilities()
        }
        .encode_to_vec();
        let decoded = Capabilities::decode(unknown.as_slice()).unwrap();
        assert_eq!(decoded.screen_pixels_per_inch, None);
        assert_eq!((decoded.tap_slop, decoded.touch_tap_slop), (None, None));
        assert_eq!(invalid(&decoded), None);
    }

    #[test]
    fn limits_are_enforced() {
        let with = |change: &dyn Fn(&mut Capabilities)| {
            let mut capabilities = capabilities();
            change(&mut capabilities);
            invalid(&capabilities)
        };
        let features = Some("capability features");
        assert_eq!(with(&|c| c.features.push(String::new())), features);
        assert_eq!(with(&|c| c.features.push("Keys".into())), features);
        assert_eq!(with(&|c| c.features.push("a b".into())), features);
        assert_eq!(with(&|c| c.features.push(KEYS.into())), features);
        assert_eq!(with(&|c| c.features.push("k".repeat(65))), features);
        assert_eq!(with(&|c| c.features.push("k".repeat(64))), None);
        let many = |c: &mut Capabilities| c.features = (0..65).map(|i| format!("f{i}")).collect();
        assert_eq!(with(&many), features);

        let ratio = Some("screen pixels per logical pixel");
        assert_eq!(with(&|c| c.screen_pixels_per_logical_pixel = 0.0), ratio);
        assert_eq!(
            with(&|c| c.screen_pixels_per_logical_pixel = f32::NAN),
            ratio
        );
        assert_eq!(with(&|c| c.screen_pixels_per_logical_pixel = 17.0), ratio);
        assert_eq!(with(&|c| c.screen_pixels_per_logical_pixel = 16.0), None);

        let ppi = Some("screen pixels per inch");
        assert_eq!(with(&|c| c.screen_pixels_per_inch = Some(0.0)), ppi);
        assert_eq!(with(&|c| c.screen_pixels_per_inch = Some(-96.0)), ppi);
        assert_eq!(
            with(&|c| c.screen_pixels_per_inch = Some(f32::INFINITY)),
            ppi
        );
        assert_eq!(with(&|c| c.screen_pixels_per_inch = Some(10_001.0)), ppi);

        let zone = Some("capability time zone");
        assert_eq!(with(&|c| c.time_zone = "Etc/GMT+5".into()), None);
        assert_eq!(with(&|c| c.time_zone = String::new()), None);
        assert_eq!(with(&|c| c.time_zone = "Europe/Paris ".into()), zone);
        assert_eq!(with(&|c| c.time_zone = "z".repeat(65)), zone);
        let locale = Some("capability locale");
        assert_eq!(with(&|c| c.locale = "en_US".into()), locale);
        assert_eq!(with(&|c| c.locale = "e".repeat(65)), locale);
        assert_eq!(with(&|c| c.locale = String::new()), None);
        let week = Some("capability first day of the week");
        assert_eq!(with(&|c| c.first_day_of_week = 8), week);
        assert_eq!(with(&|c| c.first_day_of_week = 0), None);
        let tap = Some("capability tap slop");
        assert_eq!(with(&|c| c.tap_slop = Some(0.0)), tap);
        assert_eq!(with(&|c| c.tap_slop = Some(f32::NAN)), tap);
        assert_eq!(with(&|c| c.tap_slop = Some(64.5)), tap);
        assert_eq!(with(&|c| c.tap_slop = Some(MAX_TAP_SLOP)), None);
        let touch = Some("capability touch tap slop");
        assert_eq!(with(&|c| c.touch_tap_slop = Some(-10.0)), touch);
        assert_eq!(with(&|c| c.touch_tap_slop = Some(f32::INFINITY)), touch);
        assert_eq!(with(&|c| c.touch_tap_slop = Some(0.5)), None);
    }

    #[test]
    fn font_metrics_are_bounded() {
        let with = |change: &dyn Fn(&mut FontMetrics)| {
            let mut font = monospace();
            change(&mut font);
            invalid(&Capabilities {
                fonts: vec![font],
                ..capabilities()
            })
        };
        let family = Some("font metrics family");
        assert_eq!(with(&|f| f.family = String::new()), family);
        assert_eq!(with(&|f| f.family = "mono\"space".into()), family);
        assert_eq!(with(&|f| f.family = "m".repeat(65)), family);
        assert_eq!(with(&|f| f.family = "Noto Sans Mono".into()), None);
        assert_eq!(with(&|f| f.zero_advance = -0.1), Some("font metrics"));
        assert_eq!(with(&|f| f.ascent = f32::NAN), Some("font metrics"));
        assert_eq!(with(&|f| f.descent = 17.0), Some("font metrics"));
        assert_eq!(
            with(&|f| f.line_height = 1.0),
            Some("font metrics line height")
        );
        let twice = |c: &mut Capabilities| c.fonts.push(monospace());
        let mut capabilities = capabilities();
        twice(&mut capabilities);
        assert_eq!(invalid(&capabilities), Some("capability fonts"));
        capabilities.fonts = (0..17)
            .map(|i| FontMetrics {
                family: format!("family {i}"),
                ..monospace()
            })
            .collect();
        assert_eq!(invalid(&capabilities), Some("capability fonts"));
    }
}
