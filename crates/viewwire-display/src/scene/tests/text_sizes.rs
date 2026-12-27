use std::sync::Arc;

use super::*;

/// Sets the text of layer `id`, asking for its size if `report`.
fn set_text(id: u32, content: &str, report: bool, cell_width: f32) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetLayer(v1::SetLayer {
            id,
            properties: Some(v1::LayerProperties {
                text: Some(v1::Text {
                    content: content.into(),
                    report_size: report,
                    cell_width,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            children: None,
        })),
    }
}

fn extent(width: f32) -> TextExtent {
    TextExtent {
        width,
        height: 18.0,
        baseline: 14.0,
    }
}

/// Measures what the scene asks for as `width` for each character, and
/// returns the events to send, as (layer, width).
fn measure(scene: &mut Scene, width: f32) -> Vec<(u32, f32)> {
    let texts: Vec<(u32, Arc<Text>)> = scene.texts_to_measure();
    texts
        .into_iter()
        .filter_map(|(id, text)| {
            let size = extent(width * text.content.chars().count() as f32);
            scene.text_measured(id, size)
        })
        .map(|event| (event.layer_id, event.width))
        .collect()
}

/// Layer 1, the root, with layer 2 in it.
fn scene() -> Scene {
    let mut scene = Scene::new();
    let frame = rect(0.0, 0.0, 100.0, 20.0);
    let layers = vec![
        set_layer(2, frame, None),
        set_layer(1, frame, Some(vec![2])),
        set_root(1),
    ];
    scene.apply(&tx(layers), 0.0).unwrap();
    scene
}

#[test]
fn only_text_that_asks_is_measured() {
    let mut scene = scene();
    scene
        .apply(&tx(vec![set_text(1, "quiet", false, 0.0)]), 0.0)
        .unwrap();
    assert!(scene.texts_to_measure().is_empty());
    // A layer without text, or one the app never asked about, gets nothing.
    assert_eq!(scene.text_measured(1, extent(5.0)), None);
    assert_eq!(scene.text_measured(9, extent(5.0)), None);

    scene
        .apply(&tx(vec![set_text(2, "hello", true, 0.0)]), 0.0)
        .unwrap();
    let event = {
        let texts = scene.texts_to_measure();
        assert_eq!(texts.len(), 1);
        assert_eq!((texts[0].0, &*texts[0].1.content), (2, "hello"));
        scene.text_measured(2, extent(40.0)).expect("first report")
    };
    assert_eq!(
        event,
        v1::TextSizeEvent {
            layer_id: 2,
            width: 40.0,
            height: 18.0,
            baseline: 14.0,
        }
    );
    // Once measured, it waits for a change.
    assert!(scene.texts_to_measure().is_empty());
}

#[test]
fn a_size_is_reported_again_only_when_it_changes() {
    let mut scene = scene();
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(measure(&mut scene, 8.0), [(2, 24.0)]);
    // The same text again is not measured again.
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0)]), 0.0)
        .unwrap();
    assert!(scene.texts_to_measure().is_empty());
    // Other text of the same size is measured, and not reported.
    scene
        .apply(&tx(vec![set_text(2, "xyz", true, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(measure(&mut scene, 8.0), []);
    scene
        .apply(&tx(vec![set_text(2, "abcd", true, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(measure(&mut scene, 8.0), [(2, 32.0)]);
    // The fonts changed: everything is measured, and what differs reported.
    scene.measure_texts_again();
    assert_eq!(measure(&mut scene, 8.0), []);
    scene.measure_texts_again();
    assert_eq!(measure(&mut scene, 9.0), [(2, 36.0)]);
}

#[test]
fn text_that_stops_asking_is_forgotten() {
    let mut scene = scene();
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(measure(&mut scene, 8.0), [(2, 24.0)]);
    scene
        .apply(&tx(vec![set_text(2, "abc", false, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(scene.text_measured(2, extent(30.0)), None);
    // Asking again reports again, even the same size.
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0)]), 0.0)
        .unwrap();
    assert_eq!(measure(&mut scene, 8.0), [(2, 24.0)]);
    // Removing the text, or an ancestor of its layer, forgets it.
    scene
        .apply(&tx(vec![set_text(2, "", true, 0.0)]), 0.0)
        .unwrap();
    assert!(scene.texts_to_measure().is_empty());
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0), remove(1)]), 0.0)
        .unwrap();
    assert!(scene.texts_to_measure().is_empty());
    assert_eq!(scene.text_measured(2, extent(30.0)), None);
}

#[test]
fn a_rejected_transaction_changes_no_report() {
    let mut scene = scene();
    let rejected = tx(vec![set_text(2, "abc", true, 0.0), remove(9)]);
    assert!(scene.apply(&rejected, 0.0).is_err());
    assert!(scene.texts_to_measure().is_empty());
}

#[test]
fn text_that_is_not_displayed_is_measured() {
    let mut scene = scene();
    let detached = vec![
        set_layer(3, rect(0.0, 0.0, 10.0, 10.0), None),
        set_text(3, "hidden", true, 0.0),
    ];
    scene.apply(&tx(detached), 0.0).unwrap();
    assert_eq!(measure(&mut scene, 5.0), [(3, 30.0)]);
}

#[test]
fn fixed_pitch_text_is_as_wide_as_its_cells() {
    let mut scene = scene();
    scene
        .apply(&tx(vec![set_text(2, "a中", true, 9.0)]), 0.0)
        .unwrap();
    // Whatever the fonts measure, three cells of 9.
    assert_eq!(measure(&mut scene, 7.3), [(2, 27.0)]);
}

#[test]
fn fixed_pitch_text_with_a_cell_height_is_as_high_as_a_cell() {
    let mut scene = scene();
    let mut op = set_text(2, "ab", true, 9.0);
    if let Some(Kind::SetLayer(set)) = &mut op.kind {
        set.properties
            .as_mut()
            .unwrap()
            .text
            .as_mut()
            .unwrap()
            .cell_height = 21.5;
    }
    scene.apply(&tx(vec![op]), 0.0).unwrap();
    let texts = scene.texts_to_measure();
    let event = scene.text_measured(texts[0].0, extent(14.0)).unwrap();
    assert_eq!((event.width, event.height), (18.0, 21.5));
}

#[test]
fn a_size_that_breaks_a_limit_is_not_sent() {
    let mut scene = scene();
    scene
        .apply(&tx(vec![set_text(2, "abc", true, 0.0)]), 0.0)
        .unwrap();
    scene.texts_to_measure();
    let nan = TextExtent {
        width: f32::NAN,
        ..extent(1.0)
    };
    assert_eq!(scene.text_measured(2, nan), None);
    let low = TextExtent {
        baseline: 20.0,
        ..extent(1.0)
    };
    assert_eq!(scene.text_measured(2, low), None);
    assert!(scene.text_measured(2, extent(1.0)).is_some());
}
