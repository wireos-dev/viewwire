use super::*;

#[test]
fn rejects_negative_size_and_non_finite_values() {
    let negative = v1::Rect {
        x: 0.0,
        y: 0.0,
        width: -1.0,
        height: 1.0,
    };
    assert_eq!(Rect::try_from(&negative), Err(Error::OutOfRange("width")));

    let nan = v1::Rect {
        x: f32::NAN,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
    assert_eq!(Rect::try_from(&nan), Err(Error::NonFinite("x")));
}

fn color(red: f32, green: f32, blue: f32, alpha: f32) -> v1::Color {
    v1::Color {
        red,
        green,
        blue,
        alpha,
    }
}

#[test]
fn accepts_colors_brighter_than_sdr_white() {
    let bright = color(4.0, MAX_COLOR_COMPONENT, 1.0, 1.0);
    assert_eq!(
        Color::try_from(&bright).map(|c| (c.red, c.green)),
        Ok((4.0, 16.0))
    );
}

#[test]
fn rejects_color_components_out_of_range() {
    let cases = [
        (color(16.5, 0.0, 0.0, 1.0), "red"),
        (color(0.0, -0.1, 0.0, 1.0), "green"),
        (color(0.0, 0.0, 0.0, 1.5), "alpha"),
    ];
    for (color, what) in cases {
        assert_eq!(Color::try_from(&color), Err(Error::OutOfRange(what)));
    }
}

fn text(content: &str, font: Option<v1::Font>) -> v1::Text {
    v1::Text {
        content: content.to_owned(),
        font,
        ..Default::default()
    }
}

#[test]
fn transform_defaults_to_identity_components() {
    assert_eq!(
        Transform::try_from(&v1::Transform::default()),
        Ok(Transform::default())
    );
    let nan = v1::Transform {
        rotate_y: f32::NAN,
        ..Default::default()
    };
    assert_eq!(Transform::try_from(&nan), Err(Error::NonFinite("rotate_y")));
}

#[test]
fn validates_shadows() {
    let shadow = |radius| v1::Shadow {
        radius,
        ..Default::default()
    };
    assert_eq!(Shadow::try_from(&shadow(0.0)), Ok(Shadow::default()));
    assert_eq!(
        Shadow::try_from(&shadow(-1.0)),
        Err(Error::OutOfRange("shadow radius"))
    );
    assert_eq!(
        Shadow::try_from(&shadow(f32::INFINITY)),
        Err(Error::NonFinite("shadow radius"))
    );
}

#[test]
fn zero_direction_means_no_light() {
    assert_eq!(light_from_message(&v1::Light::default()), Ok(None));
    let light = v1::Light {
        direction_z: 1.0,
        ..Default::default()
    };
    assert_eq!(
        light_from_message(&light),
        Ok(Some(Light {
            direction: [0.0, 0.0, 1.0],
            diffuse: 0.5,
            ambient: 0.5,
            specular: 0.0,
            shininess: 32.0,
            highlight_brightness: 1.0,
        }))
    );
    let too_bright = v1::Light {
        diffuse: Some(11.0),
        ..light
    };
    assert_eq!(
        light_from_message(&too_bright),
        Err(Error::OutOfRange("light diffuse"))
    );
    let too_glossy = v1::Light {
        specular: Some(-0.1),
        ..light
    };
    assert_eq!(
        light_from_message(&too_glossy),
        Err(Error::OutOfRange("light specular"))
    );
    let too_dull = v1::Light {
        shininess: Some(0.5),
        ..light
    };
    assert_eq!(
        light_from_message(&too_dull),
        Err(Error::OutOfRange("light shininess"))
    );
    for brightness in [0.5, 16.5] {
        let out_of_range = v1::Light {
            highlight_brightness: Some(brightness),
            ..light
        };
        assert_eq!(
            light_from_message(&out_of_range),
            Err(Error::OutOfRange("light highlight_brightness"))
        );
    }
    let hdr = v1::Light {
        highlight_brightness: Some(4.0),
        ..light
    };
    assert_eq!(
        light_from_message(&hdr).map(|light| light.map(|l| l.highlight_brightness)),
        Ok(Some(4.0))
    );
}

#[test]
fn perspective_interpolates_on_reciprocal() {
    let none = Perspective(0.0);
    let near = Perspective(500.0);
    assert!((none.lerp(near, 0.5).0 - 1000.0).abs() < 0.01);
    assert_eq!(none.lerp(near, 0.0), none);
    assert_eq!(
        Perspective::from_value(-1.0),
        Err(Error::OutOfRange("child_perspective"))
    );
}

#[test]
fn empty_text_means_no_text() {
    assert_eq!(text_from_message(&text("", None)), Ok(None));
}

#[test]
fn fills_in_font_defaults() {
    let font = v1::Font::default();
    let converted = text_from_message(&text("hi", Some(font))).unwrap().unwrap();
    assert_eq!(converted.font, Font::default());
}

#[test]
fn rejects_unsafe_family_names() {
    for family in ["Inter\"", "a;b", "x\u{0}", &"a".repeat(65)] {
        let font = v1::Font {
            family: family.to_owned(),
            ..Default::default()
        };
        assert_eq!(
            Font::try_from(&font),
            Err(Error::InvalidFontFamily),
            "{family}"
        );
    }
    let font = v1::Font {
        family: "Noto Sans-TC 2".to_owned(),
        ..Default::default()
    };
    assert!(Font::try_from(&font).is_ok());
}

#[test]
fn rejects_bad_sizes_weights_and_lengths() {
    let font = |size, weight| v1::Font {
        size,
        weight,
        ..Default::default()
    };
    assert_eq!(
        Font::try_from(&font(-1.0, 0)),
        Err(Error::OutOfRange("font size"))
    );
    assert_eq!(
        Font::try_from(&font(2000.0, 0)),
        Err(Error::OutOfRange("font size"))
    );
    assert_eq!(
        Font::try_from(&font(f32::NAN, 0)),
        Err(Error::NonFinite("font size"))
    );
    assert_eq!(
        Font::try_from(&font(12.0, 1001)),
        Err(Error::OutOfRange("font weight"))
    );
    let long = "x".repeat(MAX_TEXT_BYTES + 1);
    assert_eq!(
        text_from_message(&text(&long, None)),
        Err(Error::OutOfRange("text length"))
    );
}

#[test]
fn a_cell_width_makes_text_fixed_pitch() {
    let with = |cell_width: f32| {
        text_from_message(&v1::Text {
            cell_width,
            ..text("ab", None)
        })
    };
    let fixed = with(9.0).unwrap().unwrap();
    assert_eq!(fixed.cell_width, Some(9.0));
    assert_eq!(fixed.fixed_pitch_width(), Some(18.0));
    // 0 is the font's own advances, whose width only the fonts tell.
    let proportional = with(0.0).unwrap().unwrap();
    assert_eq!(proportional.cell_width, None);
    assert_eq!(proportional.fixed_pitch_width(), None);
    assert_eq!(
        with(MAX_CELL_WIDTH).unwrap().unwrap().cell_width,
        Some(1024.0)
    );
    assert_eq!(with(-1.0), Err(Error::OutOfRange("cell width")));
    assert_eq!(with(1024.5), Err(Error::OutOfRange("cell width")));
    assert_eq!(with(f32::NAN), Err(Error::NonFinite("cell width")));
}

#[test]
fn a_cell_height_needs_a_cell_width() {
    let with = |cell_width: f32, cell_height: f32| {
        text_from_message(&v1::Text {
            cell_width,
            cell_height,
            ..text("ab", None)
        })
    };
    let fixed = with(9.0, 18.0).unwrap().unwrap();
    assert_eq!(fixed.cell_height, Some(18.0));
    // 0 is the font's line box.
    assert_eq!(with(9.0, 0.0).unwrap().unwrap().cell_height, None);
    assert_eq!(with(0.0, 0.0).unwrap().unwrap().cell_height, None);
    assert_eq!(
        with(9.0, MAX_CELL_WIDTH).unwrap().unwrap().cell_height,
        Some(1024.0)
    );
    assert_eq!(with(0.0, 18.0), Err(Error::OutOfRange("cell height")));
    assert_eq!(with(9.0, -1.0), Err(Error::OutOfRange("cell height")));
    assert_eq!(with(9.0, 1024.5), Err(Error::OutOfRange("cell height")));
    assert_eq!(
        with(9.0, f32::INFINITY),
        Err(Error::NonFinite("cell height"))
    );
}

#[test]
fn wide_characters_take_two_cells() {
    let grid = |content: &str| -> Vec<(String, u32, u32)> {
        cells(content)
            .map(|cell| (cell.cluster.to_owned(), cell.column, cell.cells))
            .collect()
    };
    let cell = |cluster: &str, column, cells| (cluster.to_owned(), column, cells);
    // Box drawing, block elements, and arrows are narrow; ideographs, kana,
    // full-width forms, and emoji are wide.
    assert_eq!(
        grid("a─┼█→中あＡ😀b"),
        [
            cell("a", 0, 1),
            cell("─", 1, 1),
            cell("┼", 2, 1),
            cell("█", 3, 1),
            cell("→", 4, 1),
            cell("中", 5, 2),
            cell("あ", 7, 2),
            cell("Ａ", 9, 2),
            cell("😀", 11, 2),
            cell("b", 13, 1),
        ]
    );
    // A cluster is one cell or two however many characters it has: a
    // combining accent, a family of emoji joined by ZWJ.
    assert_eq!(
        grid("e\u{301}👩\u{200d}👧x"),
        [
            cell("e\u{301}", 0, 1),
            cell("👩\u{200d}👧", 1, 2),
            cell("x", 3, 1)
        ]
    );
    let text = text_from_message(&v1::Text {
        cell_width: 8.5,
        ..text("中a", None)
    });
    assert_eq!(text.unwrap().unwrap().fixed_pitch_width(), Some(25.5));
}

#[test]
fn unknown_alignment_falls_back_to_default() {
    let message = v1::Text {
        horizontal_alignment: 99,
        vertical_alignment: 99,
        ..text("hi", None)
    };
    let converted = text_from_message(&message).unwrap().unwrap();
    assert_eq!(converted.horizontal_alignment, HorizontalAlignment::Left);
    assert_eq!(converted.vertical_alignment, VerticalAlignment::Middle);
}

#[test]
fn unknown_blend_modes_fall_back_to_normal() {
    // From a newer protocol version.
    assert_eq!(BlendMode::from_value(99), BlendMode::Normal);
    assert_eq!(BlendMode::from_value(-1), BlendMode::Normal);
    assert_eq!(
        BlendMode::from_value(v1::BlendMode::Add as i32),
        BlendMode::Add
    );
}
