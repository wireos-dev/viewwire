use viewwire_display::Scene;
use viewwire_protocol::v1;

use super::*;

/// Text of a fixed size, recording what was asked for, and pictures, of
/// which only those whose path contains "loaded" have loaded, at 400 by
/// 100 pixels.
#[derive(Default)]
struct FixedText {
    asked: Vec<String>,
    /// The grid of each text asked for, in device pixels.
    grids: Vec<Option<Grid>>,
    pictures_asked: Vec<String>,
}

impl PictureSource for FixedText {
    fn picture(&mut self, url: &Arc<str>) -> Option<(u32, u32)> {
        self.pictures_asked.push(url.to_string());
        url.contains("loaded").then_some((400, 100))
    }
}

impl TextSource for FixedText {
    fn text(
        &mut self,
        key: &str,
        _content: &str,
        _css_font: &str,
        grid: Option<Grid>,
    ) -> Option<TextSize> {
        self.asked.push(key.to_owned());
        self.grids.push(grid);
        Some(TextSize {
            width: 40,
            height: 20,
            advance: 38.0,
            padding: 1.0,
        })
    }
}

fn layer(id: u32, properties: v1::LayerProperties) -> v1::Operation {
    v1::Operation {
        kind: Some(v1::operation::Kind::SetLayer(v1::SetLayer {
            id,
            properties: Some(v1::LayerProperties {
                frame: Some(v1::Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 50.0,
                }),
                ..properties
            }),
            children: None,
        })),
    }
}

fn white() -> Option<v1::Color> {
    Some(v1::Color {
        red: 1.0,
        green: 1.0,
        blue: 1.0,
        alpha: 1.0,
    })
}

/// A frame for a root with children laid out by `children`.
fn frame_of(children: Vec<v1::LayerProperties>) -> (Frame, FixedText) {
    frame_with(children, v1::LayerProperties::default(), false)
}

/// A frame for a root with `root` properties, children laid out by
/// `children`, drawn with or without HDR.
fn frame_with(
    children: Vec<v1::LayerProperties>,
    root: v1::LayerProperties,
    hdr: bool,
) -> (Frame, FixedText) {
    frame_at(children, root, hdr, 2.0)
}

/// As [`frame_with`], at `scale` device pixels per logical pixel.
fn frame_at(
    children: Vec<v1::LayerProperties>,
    root: v1::LayerProperties,
    hdr: bool,
    scale: f32,
) -> (Frame, FixedText) {
    let ids: Vec<u32> = (2..2 + children.len() as u32).collect();
    let mut operations: Vec<v1::Operation> = children
        .into_iter()
        .zip(&ids)
        .map(|(properties, &id)| layer(id, properties))
        .collect();
    operations.push(v1::Operation {
        kind: Some(v1::operation::Kind::SetLayer(v1::SetLayer {
            id: 1,
            properties: Some(root),
            children: Some(v1::LayerList { ids }),
        })),
    });
    operations.push(v1::Operation {
        kind: Some(v1::operation::Kind::SetRoot(v1::SetRoot { id: 1 })),
    });
    let mut scene = Scene::new();
    scene
        .apply(&v1::Transaction { operations }, 0.0)
        .expect("valid scene");
    let mut commands = Vec::new();
    scene.draw(0.0, &mut commands);
    let mut frame = Frame::default();
    let mut texts = FixedText::default();
    let mut pictures = FixedText::default();
    frame.build(
        &commands,
        (200.0, 100.0),
        scale,
        hdr,
        &mut texts,
        &mut pictures,
    );
    texts.pictures_asked = pictures.pictures_asked;
    (frame, texts)
}

fn fill(blend: v1::BlendMode) -> v1::LayerProperties {
    v1::LayerProperties {
        background_color: white(),
        blend_mode: Some(blend as i32),
        ..Default::default()
    }
}

#[test]
fn fills_share_a_batch_until_the_blend_mode_changes() {
    let (frame, _) = frame_of(vec![
        fill(v1::BlendMode::Normal),
        fill(v1::BlendMode::Normal),
        fill(v1::BlendMode::Add),
        fill(v1::BlendMode::Normal),
    ]);
    let blends: Vec<(usize, BlendMode)> = frame
        .screen_batches()
        .iter()
        .map(|batch| match batch {
            Batch::Fills { count, blend, .. } => (count / VERTICES_PER_QUAD, *blend),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        blends,
        [
            (2, BlendMode::Normal),
            (1, BlendMode::Add),
            (1, BlendMode::Normal)
        ]
    );
    assert_eq!(frame.vertices.len(), 4 * VERTICES_PER_QUAD * VERTEX_FLOATS);
    // No gradient, but the table has a row.
    assert_eq!(frame.gradient_rows(), 1);
}

#[test]
fn gradients_get_rows_with_padded_premultiplied_stops() {
    let gradient = v1::LayerProperties {
        background_gradient: Some(v1::Gradient {
            shape: Some(v1::gradient::Shape::Radial(v1::RadialGradient {
                center_x: 0.5,
                center_y: 0.5,
                radius_x: 0.5,
                radius_y: 0.5,
            })),
            stops: vec![
                v1::GradientStop {
                    position: 0.0,
                    color: white(),
                },
                v1::GradientStop {
                    position: 0.6,
                    color: Some(v1::Color {
                        red: 1.0,
                        green: 0.0,
                        blue: 0.0,
                        alpha: 0.5,
                    }),
                },
            ],
        }),
        ..Default::default()
    };
    let (frame, _) = frame_of(vec![gradient.clone(), gradient]);
    assert_eq!(frame.gradient_rows(), 2);
    let row = &frame.gradients[GRADIENT_FLOATS..];
    // Positions, the last repeated into the unused stops.
    assert_eq!(&row[..3], &[0.0, 0.6, 0.6]);
    assert_eq!(row[7], 0.6);
    // The second stop's color, premultiplied, and repeated after it.
    assert_eq!(&row[12..16], &[0.5, 0.0, 0.0, 0.5]);
    assert_eq!(&row[GRADIENT_FLOATS - 4..], &[0.5, 0.0, 0.0, 0.5]);
    // The second quad points at row 1, as a radial gradient (kind 4).
    let second = &frame.vertices[VERTICES_PER_QUAD * VERTEX_FLOATS..];
    assert_eq!(second[13], 1.0);
    assert_eq!(second[15], 4.0);
}

#[test]
fn text_is_placed_in_logical_pixels_and_snapped() {
    let text = v1::LayerProperties {
        text: Some(v1::Text {
            content: "Hi".to_owned(),
            horizontal_alignment: v1::HorizontalAlignment::Center as i32,
            ..Default::default()
        }),
        ..Default::default()
    };
    let (frame, texts) = frame_of(vec![text]);
    assert_eq!(texts.asked.len(), 1);
    assert!(texts.asked[0].ends_with("Hi"));
    let [Batch::Text { first: 0, .. }] = frame.screen_batches() else {
        panic!("{:?}", frame.passes);
    };
    // At scale 2 the 40 by 20 texture is 20 by 10 logical pixels,
    // centered with its padding of half a pixel left of the advance.
    let local = |vertex: usize| {
        let v = &frame.vertices[vertex * VERTEX_FLOATS..];
        (v[5], v[6])
    };
    assert_eq!(local(0), (40.0, 20.0));
    assert_eq!(local(5), (60.0, 30.0));
}

#[test]
fn text_filled_with_a_gradient_points_at_its_row() {
    let stop = |position, red| v1::GradientStop {
        position,
        color: Some(v1::Color {
            red,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        }),
    };
    let text = |gradient| v1::LayerProperties {
        text: Some(v1::Text {
            content: "Hi".to_owned(),
            ..Default::default()
        }),
        text_gradient: gradient,
        ..Default::default()
    };
    let linear = v1::Gradient {
        shape: Some(v1::gradient::Shape::Linear(v1::LinearGradient {
            start_x: -0.5,
            start_y: 0.5,
            end_x: 0.25,
            end_y: 0.5,
        })),
        stops: vec![stop(0.0, 1.0), stop(1.0, 0.5)],
    };
    let radial = v1::Gradient {
        shape: Some(v1::gradient::Shape::Radial(v1::RadialGradient {
            center_x: 0.5,
            center_y: 0.5,
            radius_x: 0.5,
            radius_y: 0.25,
        })),
        ..linear.clone()
    };
    let (frame, _) = frame_of(vec![text(None), text(Some(linear)), text(Some(radial))]);
    // A row for each gradient, in the order the texts are drawn.
    assert_eq!(frame.gradient_rows(), 2);
    assert_eq!(&frame.gradients[8..12], &[1.0, 0.0, 0.0, 1.0]);
    assert_eq!(&frame.gradients[12..16], &[0.5, 0.0, 0.0, 1.0]);
    let quad = |n: usize| &frame.vertices[n * VERTICES_PER_QUAD * VERTEX_FLOATS..];
    // Plain text is kind 1, its color in the vertices.
    assert_eq!(quad(0)[15], 1.0);
    // Linear (kind 10) and radial (kind 11) gradients carry their
    // geometry and their row.
    assert_eq!(&quad(1)[9..13], &[-0.5, 0.5, 0.25, 0.5]);
    assert_eq!((quad(1)[13], quad(1)[15]), (0.0, 10.0));
    assert_eq!(&quad(2)[9..13], &[0.5, 0.5, 0.5, 0.25]);
    assert_eq!((quad(2)[13], quad(2)[15]), (1.0, 11.0));
    // Each text is a batch of its own, with its texture.
    assert_eq!(frame.screen_batches().len(), 3);
}

#[test]
fn fixed_pitch_text_is_rasterized_apart_with_its_cells() {
    let text = |cell_width, cell_height| v1::LayerProperties {
        text: Some(v1::Text {
            content: "ls".to_owned(),
            cell_width,
            cell_height,
            ..Default::default()
        }),
        ..Default::default()
    };
    let texts = vec![
        text(0.0, 0.0),
        text(9.0, 0.0),
        text(8.4, 0.0),
        text(9.0, 18.0),
    ];
    let (_, texts) = frame_of(texts);
    // In device pixels, at scale 2, each with a texture of its own.
    let grid = |cell_width, cell_height| {
        Some(Grid {
            cell_width,
            cell_height,
            em: 32.0,
        })
    };
    assert_eq!(
        texts.grids,
        [
            None,
            grid(18.0, None),
            grid(16.8, None),
            grid(18.0, Some(36.0))
        ]
    );
    let keys: std::collections::HashSet<_> = texts.asked.iter().collect();
    assert_eq!(keys.len(), 4);
}

/// The clip position x, y, w of a vertex.
fn clip(frame: &Frame, vertex: usize) -> [f32; 3] {
    let v = &frame.vertices[vertex * VERTEX_FLOATS..];
    [v[0], v[1], v[2]]
}

#[test]
fn a_square_fill_is_snapped_to_device_pixels() {
    // The root, from 0.5 to 11 logical pixels across, at 3 device pixels each: its
    // left edge, in the middle of device pixel 1, moves to 2.
    let square = v1::LayerProperties {
        frame: Some(v1::Rect {
            x: 0.5,
            y: 0.5,
            width: 10.5,
            height: 10.5,
        }),
        ..fill(v1::BlendMode::Normal)
    };
    let rounded = v1::LayerProperties {
        corner_radius: Some(2.0),
        ..square.clone()
    };
    let device_x = |frame: &Frame, vertex| (clip(frame, vertex)[0] + 1.0) / 2.0 * 600.0;
    let (frame, _) = frame_at(Vec::new(), square.clone(), false, 3.0);
    assert!((device_x(&frame, 0) - 2.0).abs() < 1e-3);
    assert!((device_x(&frame, 5) - 33.0).abs() < 1e-3);
    // At 2 device pixels per logical pixel the edges are on boundaries.
    let (frame, _) = frame_at(Vec::new(), square, false, 2.0);
    assert!(((clip(&frame, 0)[0] + 1.0) / 2.0 * 400.0 - 1.0).abs() < 1e-3);
    // A rounded fill is antialiased by the shader, and left where it is.
    let (frame, _) = frame_at(Vec::new(), rounded, false, 3.0);
    let margin = ROUNDED_FILL_MARGIN * 3.0;
    assert!((device_x(&frame, 0) - (1.5 - margin)).abs() < 1e-3);
}

#[test]
fn positions_are_in_clip_space() {
    // The 100 by 50 fill in a 200 by 100 drawing area.
    let (frame, _) = frame_of(vec![fill(v1::BlendMode::Normal)]);
    assert_eq!(clip(&frame, 0), [-1.0, 1.0, 1.0]);
    assert_eq!(clip(&frame, 5), [0.0, 0.0, 1.0]);
}

#[test]
fn nested_images_are_numbered_in_the_order_their_passes_are_drawn() {
    let lens = |strength| v1::SubtreeEffect {
        kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
            strength,
            ..Default::default()
        })),
    };
    // The root has a lens, and so does its child: the child's image is
    // drawn first, into the root's.
    let child = v1::LayerProperties {
        subtree_effect: Some(lens(0.2)),
        ..fill(v1::BlendMode::Normal)
    };
    let root = v1::LayerProperties {
        frame: Some(v1::Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0,
        }),
        subtree_effect: Some(lens(0.1)),
        ..Default::default()
    };
    let (frame, _) = frame_with(vec![child], root, false);
    let images: Vec<_> = frame.passes.iter().map(|pass| pass.image).collect();
    assert_eq!(images, [Some((0, 200, 100)), Some((1, 400, 200)), None]);
    // Each pass draws only images that earlier passes drew.
    for (index, pass) in frame.passes.iter().enumerate() {
        for batch in &pass.batches {
            if let Batch::Image { image, .. } = batch {
                assert!(*image < index, "pass {index} draws image {image}");
            }
        }
    }
}

#[test]
fn a_subtree_effect_draws_an_offscreen_pass_first() {
    let lens = v1::LayerProperties {
        subtree_effect: Some(v1::SubtreeEffect {
            kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                strength: 0.25,
                radius_x: Some(0.4),
                ..Default::default()
            })),
        }),
        opacity: Some(0.5),
        blend_mode: Some(v1::BlendMode::Add as i32),
        ..fill(v1::BlendMode::Normal)
    };
    let (frame, _) = frame_of(vec![lens, fill(v1::BlendMode::Normal)]);
    let [image, screen] = &frame.passes[..] else {
        panic!("{:?}", frame.passes);
    };
    // 100 by 50 logical pixels at scale 2.
    assert_eq!(image.image, Some((0, 200, 100)));
    assert_eq!(
        image.batches,
        [Batch::Fills {
            first: 0,
            count: VERTICES_PER_QUAD,
            blend: BlendMode::Normal,
        }]
    );
    // The layer fills its whole image, at full opacity.
    assert_eq!(clip(&frame, 0), [-1.0, 1.0, 1.0]);
    assert_eq!(clip(&frame, 5), [1.0, -1.0, 1.0]);
    assert_eq!(frame.vertices[19], 1.0);
    // The screen draws the image with the layer's opacity and blend
    // mode, then the next layer.
    assert_eq!(screen.image, None);
    assert_eq!(
        screen.batches[0],
        Batch::Image {
            first: VERTICES_PER_QUAD,
            image: 0,
            blend: BlendMode::Add,
        }
    );
    let vertex = &frame.vertices[VERTICES_PER_QUAD * VERTEX_FLOATS..];
    // The lens's parameters, kind 5, and premultiplied opacity.
    assert_eq!(&vertex[9..13], &[0.25, 0.4, 0.5, 0.0]);
    assert_eq!(vertex[15], 5.0);
    assert_eq!(&vertex[16..20], &[0.5; 4]);
    // Texture coordinates span the frame.
    assert_eq!(&vertex[3..5], &[0.0, 0.0]);
    assert!(matches!(screen.batches[1], Batch::Fills { .. }));
}

#[test]
fn highlights_are_brighter_than_sdr_white_only_with_hdr() {
    let lit_root = v1::LayerProperties {
        child_light: Some(v1::Light {
            direction_z: 1.0,
            specular: Some(1.0),
            highlight_brightness: Some(4.0),
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = v1::LayerProperties {
        background_color: white(),
        ..Default::default()
    };
    let brightness = |hdr| {
        let (frame, _) = frame_with(vec![card.clone()], lit_root.clone(), hdr);
        // Strength, shininess, and brightness are the last three floats.
        let vertex = &frame.vertices[..VERTEX_FLOATS];
        assert_eq!(vertex[29], 1.0, "a highlight is drawn");
        vertex[31]
    };
    assert_eq!(brightness(true), 4.0);
    assert_eq!(brightness(false), 1.0);
}

#[test]
fn css_font_quotes_family_names() {
    let font = Font {
        family: "Inter".to_owned(),
        size: 10.0,
        weight: 700,
        italic: true,
    };
    assert_eq!(
        css_font(&font, 2.0),
        "italic 700 20px \"Inter\", sans-serif"
    );
}

fn picture(url: &str) -> v1::LayerProperties {
    v1::LayerProperties {
        background_image: Some(v1::Image {
            url: url.to_owned(),
        }),
        ..Default::default()
    }
}

#[test]
fn a_picture_covers_its_frame_and_is_cropped_on_the_overflowing_sides() {
    let quad = |width, height| Quad {
        transform: viewwire_display::Mat4::IDENTITY,
        width,
        height,
        corner_radius: 0.0,
        clips: [None; MAX_CLIPS],
    };
    // 4:1 on 2:1: half the width shows, in the middle.
    let wide = cover_uv(&quad(100.0, 50.0), [0.0, 0.0, 100.0, 50.0], (400, 100));
    assert_eq!(wide, [0.25, 0.0, 0.75, 1.0]);
    // 1:4 on 2:1: an eighth of the height shows.
    let tall = cover_uv(&quad(100.0, 50.0), [0.0, 0.0, 100.0, 50.0], (100, 400));
    assert_eq!(tall, [0.0, 0.4375, 1.0, 0.5625]);
}

#[test]
fn a_picture_is_drawn_once_it_has_loaded() {
    let (frame, texts) = frame_of(vec![picture("/loaded.jpg"), picture("/later.jpg")]);
    assert_eq!(texts.pictures_asked, ["/loaded.jpg", "/later.jpg"]);
    // Only the loaded one is drawn.
    let pictures: Vec<_> = frame
        .screen_batches()
        .iter()
        .filter_map(|batch| match batch {
            Batch::Picture { first, url, .. } => Some((*first, url.to_string())),
            _ => None,
        })
        .collect();
    assert_eq!(pictures.len(), 1);
    let (first, url) = &pictures[0];
    assert_eq!(url, "/loaded.jpg");
    let vertex = &frame.vertices[first * VERTEX_FLOATS..];
    assert_eq!(vertex[15], 6.0, "kind");
    // Opaque white, untinted.
    assert_eq!(&vertex[16..20], &[1.0; 4]);
    // 4:1 on the 2:1 frame: the middle half of its width.
    assert_eq!(&vertex[3..5], &[0.25, 0.0]);
}

#[test]
fn vertices_carry_where_they_are_in_their_clips() {
    // The root, 100 by 50 at the origin, clips its child, moved right by 10.
    let root = v1::LayerProperties {
        frame: Some(v1::Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        }),
        corner_radius: Some(8.0),
        clips_children: Some(true),
        ..Default::default()
    };
    let child = v1::LayerProperties {
        background_color: white(),
        transform: Some(v1::Transform {
            translate_x: 10.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let (frame, _) = frame_with(vec![child], root, false);
    // Only the child is drawn: the root has no background.
    assert_eq!(frame.vertices.len(), VERTICES_PER_QUAD * VERTEX_FLOATS);
    let clip = |vertex: usize| {
        let v = &frame.vertices[vertex * VERTEX_FLOATS + 32..][..2 * 6];
        v.to_vec()
    };
    // The first vertex is the child's top left, the second its top right.
    assert_eq!(
        clip(0),
        [
            10.0, 0.0, 1.0, 100.0, 50.0, 8.0, 0.0, 0.0, 1.0, -1.0, -1.0, -1.0
        ]
    );
    assert_eq!(&clip(1)[..3], &[110.0, 0.0, 1.0]);
}

/// A layer of 100 by 50 at (`x`, 10), blurred by `radius`.
fn frosted_at(x: f32, radius: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        transform: Some(v1::Transform {
            translate_x: x,
            translate_y: 10.0,
            ..Default::default()
        }),
        backdrop_blur: Some(radius),
        opacity: Some(0.5),
        ..fill(v1::BlendMode::Normal)
    }
}

fn frosted(radius: f32) -> v1::LayerProperties {
    frosted_at(20.0, radius)
}

#[test]
fn a_backdrop_splits_its_pass_and_blurs_what_it_drew() {
    // A layer, then a frosted one over it, then another layer.
    let (frame, _) = frame_of(vec![
        fill(v1::BlendMode::Normal),
        frosted(4.0),
        fill(v1::BlendMode::Normal),
    ]);
    let [before, copy, shrunk, across, down, after] = &frame.passes[..] else {
        panic!("{:?}", frame.passes);
    };
    // The screen up to the frosted layer.
    assert_eq!(
        (before.image, before.keep, before.copy),
        (None, false, None)
    );
    assert_eq!(before.batches.len(), 1);
    // A standard deviation of 2 logical pixels is 4 device pixels: no
    // shrinking. The region is the layer, 200 by 100 device pixels at
    // (40, 20), widened by three standard deviations and a pixel.
    assert_eq!(copy.image, Some((0, 226, 126)));
    assert_eq!(
        copy.copy,
        Some(Copy {
            source: None,
            x: 27,
            y: 7
        })
    );
    assert!(copy.batches.is_empty());
    for (pass, image, source) in [(shrunk, 1, 0), (across, 2, 1), (down, 3, 2)] {
        assert_eq!(pass.image, Some((image, 226, 126)));
        let [Batch::Image { image, first, .. }] = pass.batches[..] else {
            panic!("{pass:?}");
        };
        assert_eq!(image, source);
        let vertex = &frame.vertices[first * VERTEX_FLOATS..];
        // Each fills its image, in pixels.
        assert_eq!(clip(&frame, first), [-1.0, 1.0, 1.0]);
        assert_eq!(&vertex[5..9], &[0.0, 0.0, 226.0, 126.0]);
    }
    let kind_of = |pass: &Pass| {
        let Batch::Image { first, .. } = pass.batches[0] else {
            panic!("{pass:?}");
        };
        let vertex = &frame.vertices[first * VERTEX_FLOATS..];
        (vertex[15], vertex[9..13].to_vec(), vertex[13])
    };
    assert_eq!(kind_of(shrunk), (7.0, vec![1.0, 0.0, 0.0, 0.0], 0.0));
    assert_eq!(kind_of(across), (8.0, vec![1.0, 0.0, 0.0, 0.0], 4.0));
    assert_eq!(kind_of(down), (8.0, vec![0.0, 1.0, 0.0, 0.0], 4.0));
    // The screen goes on over what it drew: the blurred image, then the
    // layer's background, then the last layer.
    assert_eq!((after.image, after.keep), (None, true));
    let Batch::Image {
        first,
        image: 3,
        blend: BlendMode::Normal,
    } = after.batches[0]
    else {
        panic!("{:?}", after.batches);
    };
    let vertex = &frame.vertices[first * VERTEX_FLOATS..];
    assert_eq!(vertex[15], 9.0);
    // From device pixels on the screen to the blurred image.
    assert_eq!(
        &vertex[9..13],
        &[1.0 / 226.0, 1.0 / 126.0, -27.0 / 226.0, -7.0 / 126.0]
    );
    // With the layer's opacity, premultiplied.
    assert_eq!(&vertex[16..20], &[0.5; 4]);
    assert_eq!(after.batches.len(), 2);
    assert_eq!(frame.image_count(), 4);
}

#[test]
fn a_large_blur_is_shrunk_first_and_cut_to_the_screen() {
    let (frame, _) = frame_of(vec![frosted(100.0)]);
    let copy = &frame.passes[1];
    // 50 logical pixels are 100 device pixels, capped at 96: shrunk by
    // 24, from a region that covers the screen, 400 by 200.
    assert_eq!(copy.image, Some((0, 400, 200)));
    assert_eq!(
        copy.copy,
        Some(Copy {
            source: None,
            x: 0,
            y: 0
        })
    );
    let shrunk = &frame.passes[2];
    assert_eq!(shrunk.image, Some((1, 17, 9)));
    let Batch::Image { first, .. } = shrunk.batches[0] else {
        panic!("{shrunk:?}");
    };
    let vertex = &frame.vertices[first * VERTEX_FLOATS..];
    assert_eq!(vertex[9], 24.0);
    // The Gaussian left after the box filter.
    let Batch::Image { first, .. } = frame.passes[3].batches[0] else {
        panic!();
    };
    let sigma = frame.vertices[first * VERTEX_FLOATS + 13];
    let expected = (96.0f32 * 96.0 - (24.0 * 24.0 - 1.0) / 12.0).sqrt() / 24.0;
    assert!((sigma - expected).abs() < 1e-5, "{sigma}");
    assert!(sigma <= MAX_SHRUNK_SIGMA);
}

#[test]
fn a_region_is_aligned_to_the_shrinking() {
    let region = |x: f32| {
        let (frame, _) = frame_of(vec![frosted_at(x, 20.0)]);
        frame.passes[1].copy.expect("a copy")
    };
    // A standard deviation of 20 device pixels shrinks by 5.
    let xs: Vec<u32> = [40.0, 40.5, 41.0, 42.0, 43.0]
        .into_iter()
        .map(|x| region(x).x)
        .collect();
    // 65 device pixels of reach left of 80, 81, 82, 84, and 86.
    assert_eq!(xs, [15, 15, 15, 15, 20]);
}

#[test]
fn a_backdrop_inside_an_image_reads_that_image() {
    let lens = v1::SubtreeEffect {
        kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
            strength: 0.2,
            ..Default::default()
        })),
    };
    let root = v1::LayerProperties {
        frame: Some(v1::Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0,
        }),
        subtree_effect: Some(lens),
        ..fill(v1::BlendMode::Normal)
    };
    let (frame, _) = frame_with(vec![frosted(4.0)], root, false);
    let images: Vec<_> = frame
        .passes
        .iter()
        .map(|pass| (pass.image.map(|image| image.0), pass.keep))
        .collect();
    // The root's image, split; the four steps of the blur; the rest of
    // the root's image; the screen.
    assert_eq!(
        images,
        [
            (Some(0), false),
            (Some(1), false),
            (Some(2), false),
            (Some(3), false),
            (Some(4), false),
            (Some(0), true),
            (None, false),
        ]
    );
    assert_eq!(frame.passes[1].copy.map(|copy| copy.source), Some(Some(0)));
    // Each pass reads only images that earlier passes finished drawing.
    for (index, pass) in frame.passes.iter().enumerate() {
        for batch in &pass.batches {
            if let Batch::Image { image, .. } = batch {
                let drawn = frame.passes[..index]
                    .iter()
                    .any(|earlier| earlier.image.map(|image| image.0) == Some(*image));
                assert!(drawn && pass.image.map(|i| i.0) != Some(*image));
            }
        }
    }
}

#[test]
fn backdrops_are_bounded() {
    let (frame, _) = frame_of((0..MAX_BACKDROPS + 3).map(|_| frosted(4.0)).collect());
    let blurred = frame
        .passes
        .iter()
        .filter(|pass| pass.copy.is_some())
        .count();
    assert_eq!(blurred, MAX_BACKDROPS);
}
