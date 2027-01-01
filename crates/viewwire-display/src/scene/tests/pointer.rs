use super::*;

/// Sets properties of layer `id` of [`small_tree`] without changing the
/// rest.
fn set(id: u32, properties: v1::LayerProperties) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetLayer(v1::SetLayer {
            id,
            properties: Some(properties),
            children: None,
        })),
    }
}

const GITHUB: &str = "https://github.com/wireos-dev/wireos";

fn link(link: &str) -> v1::LayerProperties {
    v1::LayerProperties {
        link: Some(link.to_owned()),
        ..Default::default()
    }
}

fn wheel_events() -> v1::LayerProperties {
    v1::LayerProperties {
        wheel_events: Some(true),
        ..Default::default()
    }
}

/// Layer 1 as the handle of a gesture value along x that takes the wheel.
fn wheel_handle() -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: 1,
            start: 10.0,
            end: 90.0,
            wheel: true,
            ..Default::default()
        })),
    }
}

#[test]
fn the_context_menu_is_suppressed_over_a_layer_that_asks_and_its_descendants() {
    let mut scene = small_tree();
    assert!(!scene.context_menu_suppressed(Some(3)));
    let suppress = v1::LayerProperties {
        suppress_context_menu: Some(true),
        ..Default::default()
    };
    scene.apply(&tx(vec![set(1, suppress)]), 0.0).unwrap();
    assert!(scene.context_menu_suppressed(Some(1)));
    assert!(scene.context_menu_suppressed(Some(3)));
    assert!(!scene.context_menu_suppressed(None));
    assert!(!scene.context_menu_suppressed(Some(99)));
}

#[test]
fn the_wheel_goes_to_the_innermost_layer_that_asks() {
    let mut scene = small_tree();
    assert_eq!(scene.wheel_events_layer(Some(3), false), None);
    scene.apply(&tx(vec![set(1, wheel_events())]), 0.0).unwrap();
    assert_eq!(scene.wheel_events_layer(Some(3), false), Some(1));
    scene.apply(&tx(vec![set(3, wheel_events())]), 0.0).unwrap();
    assert_eq!(scene.wheel_events_layer(Some(3), false), Some(3));
    assert_eq!(scene.wheel_events_layer(Some(2), false), Some(1));
    assert_eq!(scene.wheel_events_layer(None, false), None);
}

#[test]
fn a_closer_handle_that_takes_the_wheel_keeps_it() {
    // A layer that asks, around a handle: the handle scrolls.
    let mut scene = small_tree();
    let outer = set(
        4,
        v1::LayerProperties {
            frame: Some(rect(0.0, 0.0, 200.0, 200.0)),
            wheel_events: Some(true),
            ..Default::default()
        },
    );
    let wrap = v1::Operation {
        kind: Some(Kind::SetLayer(v1::SetLayer {
            id: 4,
            properties: None,
            children: Some(v1::LayerList { ids: vec![1] }),
        })),
    };
    let ops = vec![outer, wrap, set_root(4), wheel_handle()];
    scene.apply(&tx(ops), 0.0).unwrap();
    assert_eq!(scene.wheel_events_layer(Some(3), false), None);
    // But not a pinch, which moves no gesture value.
    assert_eq!(scene.wheel_events_layer(Some(3), true), Some(4));
    // A layer that asks inside the handle takes the wheel from it.
    scene.apply(&tx(vec![set(3, wheel_events())]), 0.0).unwrap();
    assert_eq!(scene.wheel_events_layer(Some(3), false), Some(3));
}

#[test]
fn the_new_properties_are_neither_animated_nor_looks() {
    let mut scene = small_tree();
    for (name, properties) in [
        (
            "suppress_context_menu",
            v1::LayerProperties {
                suppress_context_menu: Some(true),
                ..Default::default()
            },
        ),
        ("wheel_events", wheel_events()),
        ("link", link(GITHUB)),
    ] {
        let animate = animate_props(
            1,
            properties.clone(),
            v1::Animate {
                duration_ms: 100,
                ..Default::default()
            },
        );
        assert_eq!(
            scene.apply(&tx(vec![animate]), 0.0),
            Err(Error::NotAnimatable(1, name))
        );
        let looks = v1::Operation {
            kind: Some(Kind::SetLooks(v1::SetLooks {
                layer_id: 1,
                hover: Some(v1::Look {
                    properties: Some(properties),
                    ..Default::default()
                }),
                pressed: None,
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![looks]), 0.0),
            Err(Error::NotALookProperty(1, name))
        );
    }
}

#[test]
fn a_tap_opens_the_link_of_the_innermost_layer_that_has_one() {
    let mut scene = small_tree();
    assert_eq!(scene.link_at(Some(3)), None);
    scene.apply(&tx(vec![set(1, link(GITHUB))]), 0.0).unwrap();
    assert_eq!(scene.link_at(Some(3)), Some((1, GITHUB.into())));
    assert_eq!(scene.link_at(Some(1)), Some((1, GITHUB.into())));
    let other = "https://example.com/";
    scene.apply(&tx(vec![set(3, link(other))]), 0.0).unwrap();
    assert_eq!(scene.link_at(Some(3)), Some((3, other.into())));
    assert_eq!(scene.link_at(Some(2)), Some((1, GITHUB.into())));
    assert_eq!(scene.link_at(None), None);
    // The empty string removes it.
    scene.apply(&tx(vec![set(1, link(""))]), 0.0).unwrap();
    assert_eq!(scene.link_at(Some(2)), None);
    assert_eq!(scene.link_at(Some(3)), Some((3, other.into())));
}

#[test]
fn a_link_that_is_no_https_address_is_rejected() {
    let mut scene = small_tree();
    scene.apply(&tx(vec![set(1, link(GITHUB))]), 0.0).unwrap();
    for bad in [
        "javascript:alert(1)",
        "http://example.com/",
        "file:///etc/passwd",
        "https://github.com@evil.example/",
    ] {
        assert_eq!(
            scene.apply(&tx(vec![set(1, link(bad))]), 0.0),
            Err(Error::InvalidLink),
            "{bad}"
        );
    }
    // The rejected transactions changed nothing.
    assert_eq!(scene.link_at(Some(1)), Some((1, GITHUB.into())));
}
