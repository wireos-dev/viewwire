use viewwire_protocol::v1::{KeyEvent, key_event::Phase};

use super::*;

fn focus(layer_id: u32) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetKeyboardFocus(v1::SetKeyboardFocus { layer_id })),
    }
}

/// Two layers, 1 the root and 2 its child.
fn scene() -> Scene {
    let mut scene = Scene::new();
    let frame = rect(0.0, 0.0, 10.0, 10.0);
    scene
        .apply(
            &tx(vec![
                set_layer(2, frame, None),
                set_layer(1, frame, Some(vec![2])),
                set_root(1),
            ]),
            0.0,
        )
        .unwrap();
    scene
}

fn key(phase: Phase, key: &str) -> KeyEvent {
    KeyEvent {
        phase: phase.into(),
        code: "KeyA".into(),
        key: key.into(),
        ..Default::default()
    }
}

#[test]
fn no_key_is_sent_while_no_layer_has_the_focus() {
    let mut scene = scene();
    assert_eq!(scene.keyboard_focus(), None);
    assert_eq!(scene.key_event(key(Phase::Down, "a")), None);
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    scene.apply(&tx(vec![focus(0)]), 0.0).unwrap();
    assert_eq!(scene.key_event(key(Phase::Down, "a")), None);
}

#[test]
fn keys_go_to_the_focused_layer_as_they_came() {
    let mut scene = scene();
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    let pressed = KeyEvent {
        shift: true,
        control: true,
        alt: true,
        meta: true,
        repeat: true,
        text: "A".into(),
        // Whatever the caller put here, the layer is the focused one.
        layer_id: 1,
        ..key(Phase::Down, "A")
    };
    let sent = scene.key_event(pressed.clone()).expect("focused");
    assert_eq!(
        sent,
        KeyEvent {
            layer_id: 2,
            ..pressed
        }
    );
    // The focus moves only when the app moves it.
    scene.apply(&tx(vec![focus(1)]), 0.0).unwrap();
    let up = scene.key_event(key(Phase::Up, "A")).expect("focused");
    assert_eq!((up.layer_id, up.phase()), (1, Phase::Up));
}

#[test]
fn an_event_that_breaks_a_limit_is_not_sent() {
    let mut scene = scene();
    scene.apply(&tx(vec![focus(1)]), 0.0).unwrap();
    assert_eq!(scene.key_event(key(Phase::Down, "")), None);
    assert_eq!(scene.key_event(key(Phase::Down, &"a".repeat(65))), None);
    let mut event = key(Phase::Down, "a");
    event.text = "\n".into();
    assert_eq!(scene.key_event(event), None);
}

#[test]
fn focusing_a_layer_that_does_not_exist_is_invalid() {
    let mut scene = scene();
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    assert_eq!(
        scene.apply(&tx(vec![focus(9)]), 0.0),
        Err(Error::UnknownLayer(9))
    );
    assert_eq!(scene.keyboard_focus(), Some(2));
}

#[test]
fn the_focus_goes_with_its_layer() {
    let mut scene = scene();
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    // Removing an ancestor removes the focused layer too.
    scene.apply(&tx(vec![remove(1)]), 0.0).unwrap();
    assert_eq!(scene.keyboard_focus(), None);
    // A layer made later with the same ID does not inherit the focus.
    scene
        .apply(&tx(vec![set_layer(2, rect(0.0, 0.0, 1.0, 1.0), None)]), 0.0)
        .unwrap();
    assert_eq!(scene.keyboard_focus(), None);
}

#[test]
fn a_rejected_transaction_leaves_the_focus_as_it_was() {
    let mut scene = scene();
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    for operations in [
        vec![focus(1), remove(9)],
        vec![focus(0), remove(9)],
        vec![remove(2), remove(9)],
    ] {
        assert!(scene.apply(&tx(operations), 0.0).is_err());
        assert_eq!(scene.keyboard_focus(), Some(2));
    }
}

#[test]
fn a_layer_that_is_not_displayed_can_have_the_focus() {
    let mut scene = scene();
    scene
        .apply(
            &tx(vec![set_layer(3, rect(0.0, 0.0, 1.0, 1.0), None), focus(3)]),
            0.0,
        )
        .unwrap();
    assert_eq!(scene.keyboard_focus(), Some(3));
}

#[test]
fn keys_are_taken_at_the_focused_layer_and_inside_it() {
    let mut scene = scene();
    // Nothing takes keys while no layer has the focus.
    assert!(!scene.takes_keys_at(Some(2)));
    scene.apply(&tx(vec![focus(1)]), 0.0).unwrap();
    assert!(scene.takes_keys_at(Some(1)));
    assert!(scene.takes_keys_at(Some(2)));
    assert!(!scene.takes_keys_at(None));
    // Outside the focused layer, as on a bar beside the app.
    scene.apply(&tx(vec![focus(2)]), 0.0).unwrap();
    assert!(!scene.takes_keys_at(Some(1)));
    assert!(scene.takes_keys_at(Some(2)));
}

#[test]
fn a_focused_text_field_takes_keys_with_its_own_control() {
    let mut scene = scene();
    let field = v1::LayerProperties {
        text_field: Some(v1::TextField {
            kind: v1::text_field::Kind::SingleLine.into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    scene
        .apply(&tx(vec![set_props(2, field), focus(2)]), 0.0)
        .unwrap();
    assert!(!scene.takes_keys_at(Some(2)));
}
