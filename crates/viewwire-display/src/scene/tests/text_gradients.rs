//! Text filled with a gradient instead of its color.

use super::*;
use crate::GradientShape;

/// A horizontal band at `center`, in fractions of the frame, `width`
/// wide, of the stops (position, alpha) of an orange.
fn band(center: f32, width: f32, stops: &[(f32, f32)]) -> v1::Gradient {
    let radial = radial(stops).background_gradient.unwrap();
    v1::Gradient {
        shape: Some(v1::gradient::Shape::Linear(v1::LinearGradient {
            start_x: center - width / 2.0,
            start_y: 0.5,
            end_x: center + width / 2.0,
            end_y: 0.5,
        })),
        ..radial
    }
}

fn text_gradient(gradient: v1::Gradient) -> v1::LayerProperties {
    v1::LayerProperties {
        text_gradient: Some(gradient),
        ..Default::default()
    }
}

/// The gradient of each text drawn, if it has one.
fn text_gradients(scene: &Scene, now: f64) -> Vec<Option<Gradient>> {
    let mut out = Vec::new();
    scene.draw(now, &mut out);
    out.into_iter()
        .filter_map(|command| match command {
            DrawCommand::Text { gradient, .. } => Some(gradient),
            _ => None,
        })
        .collect()
}

#[test]
fn a_text_gradient_fills_the_text_with_the_opacity() {
    let mut scene = small_tree();
    scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
    assert_eq!(text_gradients(&scene, 0.0), [None]);

    let mut props = text_gradient(band(0.5, 0.5, &[(0.0, 1.0), (1.0, 0.0)]));
    props.opacity = Some(0.5);
    scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
    let [Some(gradient)] = &text_gradients(&scene, 0.0)[..] else {
        panic!();
    };
    assert_eq!(gradient.stops().len(), 2);
    assert_eq!(gradient.stops()[0].color.alpha, 0.5);
    assert_eq!(gradient.stops()[0].color.green, 0.5);
    // The color stays, for a renderer that cannot draw the gradient.
    let (_, _, color) = texts(&scene, 0.0)[0].clone();
    assert_eq!(color.alpha, 0.5);

    // A gradient without stops gives the text its color back.
    scene
        .apply(
            &tx(vec![set_props(1, text_gradient(band(0.5, 0.5, &[])))]),
            0.0,
        )
        .unwrap();
    assert_eq!(text_gradients(&scene, 0.0), [None]);
}

#[test]
fn text_in_a_transparent_gradient_is_not_drawn() {
    let mut scene = small_tree();
    let props = text_gradient(band(0.5, 0.5, &[(0.0, 0.0), (1.0, 0.0)]));
    scene
        .apply(&tx(vec![set_text(1, "hello"), set_props(1, props)]), 0.0)
        .unwrap();
    assert!(text_gradients(&scene, 0.0).is_empty());
}

#[test]
fn a_text_gradient_without_text_draws_nothing() {
    let mut scene = small_tree();
    let props = text_gradient(band(0.5, 0.5, &[(0.0, 1.0)]));
    scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
    let mut out = Vec::new();
    scene.draw(0.0, &mut out);
    assert!(
        out.iter()
            .all(|command| !matches!(command, DrawCommand::Text { .. }))
    );
}

#[test]
fn a_band_slides_through_the_text_in_step() {
    let mut scene = small_tree();
    let stops = [(0.0, 1.0), (0.5, 0.5), (1.0, 1.0)];
    scene
        .apply(
            &tx(vec![
                set_text(1, "hello"),
                set_props(1, text_gradient(band(0.0, 0.5, &stops))),
            ]),
            0.0,
        )
        .unwrap();
    // Sent 350 ms after a whole period of 1000 ms, with a delay of 100:
    // in step, it is 250 ms, a quarter, past its start already.
    let slide = v1::Operation {
        kind: Some(Kind::Animate(v1::Animate {
            layer_id: 1,
            to: Some(text_gradient(band(6.0, 0.5, &stops))),
            duration_ms: 1000,
            delay_ms: 100,
            repeat_forever: true,
            in_step: true,
            ..Default::default()
        })),
    };
    scene.apply(&tx(vec![slide]), 1350.0).unwrap();
    let mut out = Vec::new();
    assert!(scene.draw(1350.0, &mut out), "slides forever");
    let [Some(gradient)] = &text_gradients(&scene, 1350.0)[..] else {
        panic!();
    };
    let GradientShape::Linear { start, end } = gradient.shape else {
        panic!("{gradient:?}");
    };
    // The band's center, a quarter of the way from 0 to 6.
    let center = (start[0] + end[0]) / 2.0;
    assert!((center - 1.5).abs() < 1e-4, "{center}");
    assert_eq!(gradient.stops()[1].color.alpha, 0.5);
}

#[test]
fn text_gradients_animate_only_between_matching_gradients() {
    let mut scene = small_tree();
    scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
    let from_none = animate_props(
        1,
        text_gradient(band(0.5, 0.5, &[(0.0, 1.0)])),
        Default::default(),
    );
    assert_eq!(
        scene.apply(&tx(vec![from_none]), 0.0),
        Err(Error::AnimatedGradientMismatch(1))
    );
    let two = text_gradient(band(0.5, 0.5, &[(0.0, 1.0), (1.0, 1.0)]));
    scene.apply(&tx(vec![set_props(1, two)]), 0.0).unwrap();
    let three = animate_props(
        1,
        text_gradient(band(0.5, 0.5, &[(0.0, 1.0); 3])),
        Default::default(),
    );
    assert_eq!(
        scene.apply(&tx(vec![three]), 0.0),
        Err(Error::AnimatedGradientMismatch(1))
    );
    let radial = animate_props(
        1,
        text_gradient(
            radial(&[(0.0, 1.0), (1.0, 1.0)])
                .background_gradient
                .unwrap(),
        ),
        Default::default(),
    );
    assert_eq!(
        scene.apply(&tx(vec![radial]), 0.0),
        Err(Error::AnimatedGradientMismatch(1))
    );
}

#[test]
fn invalid_text_gradients_are_rejected() {
    let mut scene = small_tree();
    let reject = |scene: &mut Scene, gradient, error| {
        let props = text_gradient(gradient);
        assert_eq!(scene.apply(&tx(vec![set_props(1, props)]), 0.0), Err(error));
    };
    reject(
        &mut scene,
        band(0.5, 0.5, &[(0.0, 1.0); 9]),
        Error::OutOfRange("gradient stops"),
    );
    reject(
        &mut scene,
        band(0.5, 0.5, &[(0.6, 1.0), (0.4, 1.0)]),
        Error::OutOfRange("gradient stop position"),
    );
}
