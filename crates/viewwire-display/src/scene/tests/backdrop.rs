//! Backdrop blur: frosted glass over what is drawn beneath a layer.

use super::*;

fn blurred(radius: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        backdrop_blur: Some(radius),
        ..Default::default()
    }
}

#[test]
fn a_blur_comes_before_the_layers_background() {
    let mut scene = small_tree();
    scene
        .apply(
            &tx(vec![set_props(
                3,
                v1::LayerProperties {
                    opacity: Some(0.5),
                    ..blurred(20.0)
                },
            )]),
            0.0,
        )
        .unwrap();
    assert_eq!(
        outline(&scene, 0.0),
        [
            "fill 10,10 1",
            "fill 11,11 1",
            // Half the radius, with the layer's opacity.
            "backdrop 12,12 10 0.5",
            "fill 12,12 0.5",
        ]
    );
    // Presses are not affected.
    assert_eq!(scene.hit_test(12.5, 12.5, 0.0), Some(3));
}

#[test]
fn a_blur_scales_with_the_layer() {
    let mut scene = small_tree();
    scene
        .apply(
            &tx(vec![set_props(
                3,
                v1::LayerProperties {
                    transform: Some(v1::Transform {
                        scale_x: Some(3.0),
                        scale_y: Some(2.0),
                        ..Default::default()
                    }),
                    ..blurred(10.0)
                },
            )]),
            0.0,
        )
        .unwrap();
    let mut out = Vec::new();
    scene.draw(0.0, &mut out);
    let sigmas: Vec<f32> = out
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Backdrop { sigma, .. } => Some(*sigma),
            _ => None,
        })
        .collect();
    assert_eq!(sigmas, [15.0]);
}

#[test]
fn a_blur_goes_under_the_image_of_a_subtree_effect() {
    let mut scene = small_tree();
    scene
        .apply(
            &tx(vec![set_props(
                1,
                v1::LayerProperties {
                    backdrop_blur: Some(8.0),
                    ..with_lens(0.25)
                },
            )]),
            0.0,
        )
        .unwrap();
    assert_eq!(
        outline(&scene, 0.0),
        [
            // In the enclosing image, where the layer's image goes.
            "backdrop 10,10 4 1",
            "begin 100x100 at 1",
            "fill 0,0 1",
            "fill 1,1 1",
            "fill 2,2 1",
            "end 10,10 1 lens 0.25",
        ]
    );
}

#[test]
fn no_blur_draws_nothing() {
    let mut scene = small_tree();
    scene
        .apply(&tx(vec![set_props(3, blurred(0.0))]), 0.0)
        .unwrap();
    assert!(
        !outline(&scene, 0.0)
            .iter()
            .any(|line| line.starts_with("backdrop"))
    );
}

#[test]
fn a_blur_is_bounded() {
    let mut scene = small_tree();
    for radius in [-1.0, 100.5] {
        assert_eq!(
            scene.apply(&tx(vec![set_props(3, blurred(radius))]), 0.0),
            Err(Error::OutOfRange("backdrop_blur")),
            "{radius}"
        );
    }
    assert_eq!(
        scene.apply(&tx(vec![set_props(3, blurred(f32::NAN))]), 0.0),
        Err(Error::NonFinite("backdrop_blur"))
    );
    scene
        .apply(&tx(vec![set_props(3, blurred(100.0))]), 0.0)
        .unwrap();
}

#[test]
fn a_blur_animates_and_stays_in_range() {
    let mut scene = small_tree();
    scene
        .apply(&tx(vec![set_props(3, blurred(20.0))]), 0.0)
        .unwrap();
    scene
        .apply(
            &tx(vec![animate_props(
                3,
                blurred(100.0),
                v1::Animate {
                    from: Some(blurred(0.0)),
                    // Overshoots past both ends.
                    easing: Some(v1::CubicBezier {
                        x1: 0.5,
                        y1: -1.0,
                        x2: 0.5,
                        y2: 2.0,
                    }),
                    ..Default::default()
                },
            )]),
            0.0,
        )
        .unwrap();
    let sigma = |now| {
        let mut out = Vec::new();
        assert!(scene.draw(now, &mut out));
        out.iter()
            .find_map(|command| match command {
                DrawCommand::Backdrop { sigma, .. } => Some(*sigma),
                _ => None,
            })
            .unwrap_or(0.0)
    };
    let sigmas: Vec<f32> = (1..10).map(|i| sigma(f64::from(i) * 10.0)).collect();
    assert!(
        sigmas.iter().all(|&s| (0.0..=50.0).contains(&s)),
        "{sigmas:?}"
    );
    assert!(
        sigmas.contains(&50.0) && sigmas.contains(&0.0),
        "{sigmas:?}"
    );
}
