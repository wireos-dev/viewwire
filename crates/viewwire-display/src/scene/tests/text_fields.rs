use viewwire_protocol::v1::{
    TextFieldEvent, edit_text_field::Command, text_field::Kind as FieldKind,
    text_field_event::Kind as EventKind,
};

use super::*;
use crate::{EditCommand, TextFieldKind};

fn field(kind: FieldKind, value: &str, revision: u64) -> v1::LayerProperties {
    v1::LayerProperties {
        text_field: Some(v1::TextField {
            kind: kind.into(),
            value: value.into(),
            revision,
            placeholder: "Title".into(),
            padding_x: 8.0,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn edit(layer_id: u32, command: Command) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::EditTextField(v1::EditTextField {
            layer_id,
            command: command.into(),
        })),
    }
}

/// A root that clips, 1, at (10, 20), and its child 2, a single line
/// field, at (5, 5) in it.
fn scene() -> Scene {
    let mut scene = Scene::new();
    scene
        .apply(
            &tx(vec![
                set_layer(2, rect(5.0, 5.0, 100.0, 30.0), None),
                set_props(2, field(FieldKind::SingleLine, "hi", 1)),
                set_layer(1, rect(10.0, 20.0, 50.0, 50.0), Some(vec![2])),
                set_props(
                    1,
                    v1::LayerProperties {
                        clips_children: Some(true),
                        ..Default::default()
                    },
                ),
                set_root(1),
            ]),
            0.0,
        )
        .unwrap();
    scene
}

#[test]
fn a_field_is_placed_and_clipped() {
    let scene = scene();
    let fields = scene.text_fields(0.0);
    assert_eq!(fields.len(), 1);
    let placed = &fields[0];
    assert_eq!(placed.id, 2);
    assert_eq!(placed.field.kind, TextFieldKind::SingleLine);
    assert_eq!(placed.field.value, "hi");
    assert_eq!(placed.field.placeholder, "Title");
    assert_eq!(placed.field.padding_x, 8.0);
    assert_eq!((placed.width, placed.height), (100.0, 30.0));
    let [x, y, _, w] = placed.transform.project(0.0, 0.0);
    assert_eq!((x / w, y / w), (15.0, 25.0));
    let clip = placed.clip.expect("the root clips");
    let [x, y, _, w] = clip.transform.project(0.0, 0.0);
    assert!((x / w - 10.0).abs() < 1e-4 && (y / w - 20.0).abs() < 1e-4);
    let [x, y, _, w] = clip.field.project(0.0, 0.0);
    assert!((x / w - 5.0).abs() < 1e-4 && (y / w - 5.0).abs() < 1e-4);
    assert_eq!((clip.width, clip.height), (50.0, 50.0));
}

#[test]
fn a_hidden_field_or_none_is_not_listed() {
    let mut scene = scene();
    let hide = v1::LayerProperties {
        opacity: Some(0.0),
        ..Default::default()
    };
    scene.apply(&tx(vec![set_props(1, hide)]), 0.0).unwrap();
    assert!(scene.text_fields(0.0).is_empty());
    let mut scene = self::scene();
    let none = field(FieldKind::None, "", 0);
    scene.apply(&tx(vec![set_props(2, none)]), 0.0).unwrap();
    assert!(scene.text_fields(0.0).is_empty());
    assert!(scene.text_field(2).is_none());
}

#[test]
fn a_field_is_bounded_and_not_animated() {
    let mut scene = scene();
    let mut long = field(FieldKind::MultiLine, "", 0);
    long.text_field.as_mut().unwrap().placeholder = "p".repeat(1025);
    assert_eq!(
        scene.apply(&tx(vec![set_props(2, long)]), 0.0),
        Err(Error::OutOfRange("text field placeholder"))
    );
    let mut padded = field(FieldKind::MultiLine, "", 0);
    padded.text_field.as_mut().unwrap().padding_y = -1.0;
    assert_eq!(
        scene.apply(&tx(vec![set_props(2, padded)]), 0.0),
        Err(Error::OutOfRange("text field padding"))
    );
    let animate = v1::Operation {
        kind: Some(Kind::Animate(v1::Animate {
            layer_id: 2,
            to: Some(field(FieldKind::SingleLine, "x", 2)),
            duration_ms: 100,
            ..Default::default()
        })),
    };
    assert_eq!(
        scene.apply(&tx(vec![animate]), 0.0),
        Err(Error::NotAnimatable(2, "text_field"))
    );
}

#[test]
fn commands_go_to_rich_fields_only_and_roll_back() {
    let mut scene = scene();
    assert_eq!(
        scene.apply(&tx(vec![edit(2, Command::Bold)]), 0.0),
        Err(Error::NotARichTextField(2))
    );
    let rich = field(FieldKind::Rich, "# Notes", 1);
    scene.apply(&tx(vec![set_props(2, rich)]), 0.0).unwrap();
    scene
        .apply(
            &tx(vec![
                edit(2, Command::Bold),
                edit(2, Command::Unspecified),
                edit(2, Command::Checklist),
            ]),
            0.0,
        )
        .unwrap();
    // A failed transaction queues nothing.
    assert!(
        scene
            .apply(
                &tx(vec![edit(2, Command::Undo), edit(9, Command::Undo)]),
                0.0
            )
            .is_err()
    );
    assert_eq!(
        scene.take_text_field_commands(),
        [(2, EditCommand::Bold), (2, EditCommand::Checklist)]
    );
    assert!(scene.take_text_field_commands().is_empty());
}

#[test]
fn the_display_moves_the_focus_to_and_from_a_field() {
    let mut scene = scene();
    assert!(!scene.focus_text_field(1));
    assert!(scene.focus_text_field(2));
    assert_eq!(scene.keyboard_focus(), Some(2));
    assert!(!scene.blur_text_field(1));
    assert!(scene.blur_text_field(2));
    assert_eq!(scene.keyboard_focus(), None);
    assert!(!scene.blur_text_field(2));
}

#[test]
fn events_are_sent_for_fields_only() {
    let scene = scene();
    let event = |layer_id| TextFieldEvent {
        layer_id,
        kind: EventKind::Change.into(),
        value: "hey".into(),
        revision: 1,
        selection_start: 3,
        selection_end: 3,
    };
    assert_eq!(scene.text_field_event(event(2)), Some(event(2)));
    assert_eq!(scene.text_field_event(event(1)), None);
    let past = TextFieldEvent {
        selection_end: 4,
        ..event(2)
    };
    assert_eq!(scene.text_field_event(past), None);
}

#[test]
fn a_fields_accent_is_the_apps_or_the_systems() {
    let scene = scene();
    assert_eq!(
        scene.text_fields(0.0)[0].field.accent,
        crate::value::SYSTEM_ACCENT
    );
    let mut scene = self::scene();
    let mut yellow = field(FieldKind::Rich, "- [x] a", 2);
    yellow.text_field.as_mut().unwrap().accent = Some(v1::Color {
        red: 0.85,
        green: 0.64,
        blue: 0.0,
        alpha: 1.0,
    });
    scene.apply(&tx(vec![set_props(2, yellow)]), 0.0).unwrap();
    let accent = scene.text_fields(0.0)[0].field.accent;
    assert_eq!((accent.red, accent.green, accent.blue), (0.85, 0.64, 0.0));
}
