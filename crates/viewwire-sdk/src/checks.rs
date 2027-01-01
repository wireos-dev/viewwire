//! Debug-build checks that the app sends only values the display accepts.
//!
//! The display rejects a whole transaction for one invalid value, and
//! `SceneProxy` has already recorded the transaction by then, so the app and
//! the display fall out of step until the display reconnects. Catching the value where
//! the app makes it, with a message that names it, is far easier to debug.
//! The limits follow the Validation section of docs/protocol.md; the display
//! stays the authority, and release builds check nothing here.

use viewwire_protocol::v1;

/// `assert!`, except that a test of the checks themselves can gather
/// what fails instead of panicking; see [`fail`].
macro_rules! check {
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            fail(format!($($message)+));
        }
    };
}

#[cfg(not(test))]
fn fail(message: String) {
    panic!("{message}");
}

#[cfg(test)]
thread_local! {
    /// What failed, while a test gathers it rather than panicking.
    static FAILED: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn fail(message: String) {
    let unheard = FAILED.with_borrow_mut(|failed| match failed {
        Some(failed) => {
            failed.push(message);
            None
        }
        None => Some(message),
    });
    if let Some(message) = unheard {
        panic!("{message}");
    }
}

const MAX_MAGNITUDE: f32 = 1e6;
const MAX_COLOR_COMPONENT: f32 = 16.0;
const MAX_SHADOW_RADIUS: f32 = 1000.0;
const MAX_LIGHT_STRENGTH: f32 = 10.0;
const MAX_SHININESS: f32 = 1000.0;
const MAX_GRADIENT_STOPS: usize = 8;
const MAX_LENS_STRENGTH: f32 = 0.9;
const MAX_BACKDROP_BLUR: f32 = 100.0;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_FAMILY_BYTES: usize = 64;
const MAX_FONT_SIZE: f32 = 1024.0;
const MAX_FONT_WEIGHT: u32 = 1000;
const MAX_CELL_WIDTH: f32 = 1024.0;
const MAX_IMAGE_URL_BYTES: usize = 2048;

/// Panics, in debug builds, if `props` holds a value the display would
/// reject.
pub(crate) fn props(props: &v1::LayerProperties) {
    if !cfg!(debug_assertions) {
        return;
    }
    if let Some(link) = &props.link {
        check!(
            viewwire_protocol::link::valid_link(link),
            "link {link:?} is not an https: address with a host"
        );
    }
    if let Some(frame) = &props.frame {
        numbers("frame", &[frame.x, frame.y, frame.width, frame.height]);
        check!(
            frame.width >= 0.0 && frame.height >= 0.0,
            "frame {frame:?} has a negative size"
        );
    }
    if let Some(opacity) = props.opacity {
        within("opacity", opacity, 0.0, 1.0);
    }
    for (what, color) in [
        ("background color", &props.background_color),
        ("text color", &props.text_color),
    ] {
        if let Some(color) = color {
            self::color(what, color);
        }
    }
    if let Some(text) = &props.text {
        self::text(text);
    }
    if let Some(t) = &props.transform {
        numbers(
            "transform",
            &[
                t.translate_x,
                t.translate_y,
                t.translate_z,
                t.rotate_x,
                t.rotate_y,
                t.rotate_z,
                t.scale_x.unwrap_or(1.0),
                t.scale_y.unwrap_or(1.0),
                t.anchor_x.unwrap_or(0.5),
                t.anchor_y.unwrap_or(0.5),
            ],
        );
    }
    if let Some(distance) = props.child_perspective {
        within("child perspective", distance, 0.0, MAX_MAGNITUDE);
    }
    if let Some(shadow) = &props.shadow {
        numbers("shadow offset", &[shadow.offset_x, shadow.offset_y]);
        within("shadow radius", shadow.radius, 0.0, MAX_SHADOW_RADIUS);
        if let Some(color) = &shadow.color {
            self::color("shadow color", color);
        }
    }
    if let Some(light) = &props.child_light {
        self::light(light);
    }
    if let Some(radius) = props.corner_radius {
        within("corner radius", radius, 0.0, MAX_MAGNITUDE);
    }
    if let Some(gradient) = &props.background_gradient {
        self::gradient(gradient);
    }
    if let Some(gradient) = &props.text_gradient {
        self::gradient(gradient);
    }
    if let Some(effect) = &props.subtree_effect {
        match &effect.kind {
            Some(v1::subtree_effect::Kind::Lens(lens)) => {
                within("lens strength", lens.strength, 0.0, MAX_LENS_STRENGTH);
                for radius in [lens.radius_x, lens.radius_y].into_iter().flatten() {
                    within("lens radius", radius, 0.0, 1.0);
                }
            }
            None => {}
        }
    }
    if let Some(radius) = props.backdrop_blur {
        within("backdrop blur", radius, 0.0, MAX_BACKDROP_BLUR);
    }
    if let Some(image) = &props.background_image {
        let path = image.url.as_str();
        let allowed = |c: char| c.is_ascii_graphic() && c != '\\';
        check!(
            path.is_empty()
                || (path.starts_with('/')
                    && !path.starts_with("//")
                    && path.len() <= MAX_IMAGE_URL_BYTES
                    && path.chars().all(allowed)),
            "background image {path:?} is not a path on the session's origin"
        );
    }
}

fn numbers(what: &str, values: &[f32]) {
    for &value in values {
        check!(
            value.is_finite() && value.abs() <= MAX_MAGNITUDE,
            "{what} has {value}, which is not finite or above {MAX_MAGNITUDE} in magnitude"
        );
    }
}

fn within(what: &str, value: f32, min: f32, max: f32) {
    check!(
        (min..=max).contains(&value),
        "{what} is {value}, outside {min} to {max}"
    );
}

fn color(what: &str, color: &v1::Color) {
    for component in [color.red, color.green, color.blue] {
        within(what, component, 0.0, MAX_COLOR_COMPONENT);
    }
    within(what, color.alpha, 0.0, 1.0);
}

fn text(text: &v1::Text) {
    check!(
        text.content.len() <= MAX_TEXT_BYTES,
        "text of {} bytes is longer than {MAX_TEXT_BYTES}",
        text.content.len()
    );
    within("cell width", text.cell_width, 0.0, MAX_CELL_WIDTH);
    within("cell height", text.cell_height, 0.0, MAX_CELL_WIDTH);
    check!(
        text.cell_height == 0.0 || text.cell_width > 0.0,
        "a cell height of {} needs a cell width",
        text.cell_height
    );
    let Some(font) = &text.font else {
        return;
    };
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
    check!(
        font.family.len() <= MAX_FAMILY_BYTES && font.family.chars().all(allowed),
        "font family {:?} is too long or has a character other than ASCII letters, digits, \
         spaces, and hyphens",
        font.family
    );
    within("font size", font.size, 0.0, MAX_FONT_SIZE);
    check!(
        font.weight <= MAX_FONT_WEIGHT,
        "font weight {} is above {MAX_FONT_WEIGHT}",
        font.weight
    );
}

fn light(light: &v1::Light) {
    numbers(
        "light direction",
        &[light.direction_x, light.direction_y, light.direction_z],
    );
    for (what, strength) in [
        ("light diffuse", light.diffuse),
        ("light ambient", light.ambient),
        ("light specular", light.specular),
    ] {
        if let Some(strength) = strength {
            within(what, strength, 0.0, MAX_LIGHT_STRENGTH);
        }
    }
    if let Some(shininess) = light.shininess {
        within("light shininess", shininess, 1.0, MAX_SHININESS);
    }
    if let Some(brightness) = light.highlight_brightness {
        within(
            "light highlight brightness",
            brightness,
            1.0,
            MAX_COLOR_COMPONENT,
        );
    }
}

fn gradient(gradient: &v1::Gradient) {
    check!(
        gradient.stops.len() <= MAX_GRADIENT_STOPS,
        "a gradient has {} stops, more than {MAX_GRADIENT_STOPS}",
        gradient.stops.len()
    );
    match &gradient.shape {
        Some(v1::gradient::Shape::Linear(linear)) => numbers(
            "gradient",
            &[linear.start_x, linear.start_y, linear.end_x, linear.end_y],
        ),
        Some(v1::gradient::Shape::Radial(radial)) => {
            numbers("gradient center", &[radial.center_x, radial.center_y]);
            within("gradient radius", radial.radius_x, 0.0, MAX_MAGNITUDE);
            within("gradient radius", radial.radius_y, 0.0, MAX_MAGNITUDE);
        }
        None => {}
    }
    let mut previous = 0.0;
    for stop in &gradient.stops {
        within("gradient stop position", stop.position, previous, 1.0);
        previous = stop.position;
        if let Some(color) = &stop.color {
            self::color("gradient stop color", color);
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;
    use viewwire_protocol::v1;

    use crate::{Gradient, Props, SceneProxy, SubtreeEffect, rect, rgba};

    // Each case the display would reject panics in a debug build before the
    // transaction is sent.

    #[test]
    #[should_panic(expected = "opacity is 1.5")]
    fn an_opacity_above_one() {
        SceneProxy::new().create_layer(Props::new().opacity(1.5));
    }

    #[test]
    #[should_panic(expected = "negative size")]
    fn a_negative_frame() {
        SceneProxy::new().create_layer(Props::new().frame(rect(0.0, 0.0, -1.0, 1.0)));
    }

    #[test]
    #[should_panic(expected = "9 stops")]
    fn too_many_gradient_stops() {
        let gradient = (0..9).fold(Gradient::linear([0.0; 2], [1.0; 2]), |gradient, _| {
            gradient.stop(0.5, rgba(1.0, 1.0, 1.0, 1.0))
        });
        SceneProxy::new().create_layer(Props::new().background_gradient(gradient));
    }

    #[test]
    #[should_panic(expected = "9 stops")]
    fn too_many_text_gradient_stops() {
        let gradient = (0..9).fold(Gradient::linear([0.0; 2], [1.0; 2]), |gradient, _| {
            gradient.stop(0.5, rgba(1.0, 1.0, 1.0, 1.0))
        });
        SceneProxy::new().create_layer(Props::new().text_gradient(gradient));
    }

    #[test]
    #[should_panic(expected = "gradient stop position")]
    fn gradient_stops_out_of_order() {
        let gradient = Gradient::linear([0.0; 2], [1.0; 2])
            .stop(0.6, rgba(1.0, 1.0, 1.0, 1.0))
            .stop(0.4, rgba(1.0, 1.0, 1.0, 1.0));
        SceneProxy::new().create_layer(Props::new().background_gradient(gradient));
    }

    #[test]
    #[should_panic(expected = "lens strength")]
    fn a_lens_too_strong() {
        SceneProxy::new().create_layer(Props::new().subtree_effect(SubtreeEffect::lens(0.95)));
    }

    #[test]
    #[should_panic(expected = "backdrop blur")]
    fn a_backdrop_blur_too_large() {
        SceneProxy::new().create_layer(Props::new().backdrop_blur(101.0));
    }

    #[test]
    #[should_panic(expected = "is not an https: address")]
    fn a_link_of_another_scheme() {
        SceneProxy::new().create_layer(Props::new().link("javascript:alert(1)"));
    }

    #[test]
    #[should_panic(expected = "background color")]
    fn a_color_too_bright() {
        SceneProxy::new().create_layer(Props::new().background_color(rgba(17.0, 0.0, 0.0, 1.0)));
    }

    /// The constants here are the display's, written again, so that the
    /// SDK does not need the display; they must not drift apart.
    #[test]
    fn the_limits_are_the_displays() {
        assert_eq!(super::MAX_MAGNITUDE, viewwire_display::MAX_MAGNITUDE);
        assert_eq!(
            super::MAX_COLOR_COMPONENT,
            viewwire_display::MAX_COLOR_COMPONENT
        );
        assert_eq!(
            super::MAX_GRADIENT_STOPS,
            viewwire_display::MAX_GRADIENT_STOPS
        );
        assert_eq!(
            super::MAX_LENS_STRENGTH,
            viewwire_display::MAX_LENS_STRENGTH
        );
        assert_eq!(
            super::MAX_BACKDROP_BLUR,
            viewwire_display::MAX_BACKDROP_BLUR
        );
    }

    /// Whether the checks pass `props`, gathering what fails rather than
    /// panicking.
    fn passes(props: &v1::LayerProperties) -> Result<(), Vec<String>> {
        super::FAILED.set(Some(Vec::new()));
        super::props(props);
        let failed = super::FAILED.take().unwrap_or_default();
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed)
        }
    }

    /// Whether the display takes a layer with `props`.
    fn taken(props: &v1::LayerProperties) -> bool {
        let operation = v1::Operation {
            kind: Some(v1::operation::Kind::SetLayer(v1::SetLayer {
                id: 1,
                properties: Some(props.clone()),
                children: None,
            })),
        };
        let transaction = v1::Transaction {
            operations: vec![operation],
        };
        Scene::new().apply(&transaction, 0.0).is_ok()
    }

    /// Values at and around every limit the checks know, and some that no
    /// limit takes.
    const NUMBERS: [f32; 24] = [
        f32::NAN,
        f32::INFINITY,
        -1.1e6,
        -1.0,
        -0.0,
        0.0,
        0.5,
        0.9,
        0.95,
        1.0,
        1.5,
        10.0,
        10.5,
        16.0,
        16.5,
        100.0,
        100.5,
        1000.0,
        1000.5,
        1024.0,
        1025.0,
        1e6,
        1.1e6,
        4096.0,
    ];

    /// SplitMix64, to pick from [`NUMBERS`] from a fixed seed.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) % n as u64) as usize
        }

        fn number(&mut self) -> f32 {
            NUMBERS[self.below(NUMBERS.len())]
        }
    }

    /// Properties with one group of values the checks look at, in which
    /// one value is from [`NUMBERS`] and the others are valid, so that
    /// each limit decides alone.
    fn random_props(random: &mut Random) -> v1::LayerProperties {
        let mut props = v1::LayerProperties::default();
        let group = random.below(13);
        // `v(i, valid)` is a value from NUMBERS for the one field picked of
        // up to four, and `valid` for the others.
        let which = random.below(4);
        let mut v = |i: usize, valid: f32| if i == which { random.number() } else { valid };
        let color = |red: f32, alpha: f32| v1::Color {
            red,
            green: 0.5,
            blue: 0.5,
            alpha,
        };
        match group {
            0 => {
                props.frame = Some(v1::Rect {
                    x: v(0, 0.0),
                    y: 0.0,
                    width: v(1, 10.0),
                    height: 1.0,
                });
            }
            1 => props.opacity = Some(v(which, 1.0)),
            2 => props.background_color = Some(color(v(0, 1.0), v(1, 1.0))),
            3 => {
                props.transform = Some(v1::Transform {
                    translate_z: v(0, 0.0),
                    scale_x: Some(v(1, 1.0)),
                    anchor_y: Some(v(2, 0.5)),
                    ..Default::default()
                });
            }
            4 => props.child_perspective = Some(v(which, 0.0)),
            5 => {
                props.shadow = Some(v1::Shadow {
                    offset_x: v(0, 0.0),
                    radius: v(1, 4.0),
                    color: Some(color(v(2, 0.0), v(3, 1.0))),
                    ..Default::default()
                });
            }
            6 => {
                props.child_light = Some(v1::Light {
                    direction_z: v(0, 1.0),
                    diffuse: Some(v(1, 1.0)),
                    shininess: Some(v(2, 10.0)),
                    highlight_brightness: Some(v(3, 1.0)),
                    ..Default::default()
                });
            }
            7 => props.corner_radius = Some(v(which, 0.0)),
            8 => {
                let stop = |position| v1::GradientStop {
                    position,
                    color: Some(color(1.0, 1.0)),
                };
                props.background_gradient = Some(v1::Gradient {
                    stops: vec![stop(v(0, 0.0)), stop(v(1, 1.0))],
                    shape: Some(v1::gradient::Shape::Radial(v1::RadialGradient {
                        center_x: v(2, 0.5),
                        center_y: 0.5,
                        radius_x: v(3, 0.5),
                        radius_y: 0.5,
                    })),
                });
            }
            9 => {
                props.subtree_effect = Some(v1::SubtreeEffect {
                    kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                        strength: v(0, 0.5),
                        radius_x: Some(v(1, 0.5)),
                        ..Default::default()
                    })),
                });
            }
            10 => props.backdrop_blur = Some(v(which, 0.0)),
            11 => {
                props.text = Some(v1::Text {
                    content: "Hi".into(),
                    cell_width: v(0, 8.0),
                    cell_height: v(1, 16.0),
                    ..Default::default()
                });
            }
            _ => {
                let weight = [400, 0, 1000, 1001][which];
                props.text = Some(v1::Text {
                    content: "Hi".into(),
                    font: Some(v1::Font {
                        family: "sans-serif".into(),
                        size: v(0, 16.0),
                        weight,
                        ..Default::default()
                    }),
                    ..Default::default()
                });
            }
        }
        props
    }

    /// The checks of a debug build pass exactly what the display takes,
    /// so that they neither panic over what would work nor let through
    /// what would break the session.
    #[test]
    fn the_checks_pass_exactly_what_the_display_takes() {
        /// Picked: every group many times, in well under a second.
        const CASES: usize = 5_000;
        let mut random = Random(0xc0ff_ee15);
        for case in 0..CASES {
            let props = random_props(&mut random);
            let passed = passes(&props);
            assert_eq!(
                passed.is_ok(),
                taken(&props),
                "case {case}: {props:?}, checks say {passed:?}"
            );
        }
    }
}
