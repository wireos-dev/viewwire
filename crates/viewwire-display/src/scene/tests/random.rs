//! Random transactions, as a careless or hostile app could send them, from
//! a fixed seed so that a failure is the same on every run. Each one either
//! leaves the scene exactly as it was or leaves a tree that holds together.
//! The fuzz target in `fuzz/` explores bytes; this explores the operations
//! that decode, which bytes rarely reach, and runs with every `cargo test`.

use std::collections::{BTreeMap, HashSet};

use super::*;
use crate::input_thresholds::WHEEL_SETTLE_MS;

/// The seed of every run. Any value works; this one was picked.
const SEED: u64 = 0x5eed_f00d_7e57;
/// How many transactions each run applies: enough to reach every kind of
/// operation in many orders, picked to keep the test under a second.
const TRANSACTIONS: usize = 3_000;
/// The most operations in a transaction, picked so that some transactions
/// do several things and fail half way.
const MOST_OPERATIONS: u64 = 6;
/// Layer IDs are drawn from 0 to this, including 0, which is invalid, so
/// that operations often meet the same layers.
const HIGHEST_ID: u64 = 10;

/// SplitMix64, which is enough for picking operations and needs no crate.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn id(&mut self) -> u32 {
        self.below(HIGHEST_ID + 1) as u32
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    /// A coordinate, now and then one that the protocol forbids.
    fn number(&mut self) -> f32 {
        match self.below(20) {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => -1.0e30,
            _ => self.below(200) as f32 - 50.0,
        }
    }
}

fn operation(random: &mut Random) -> v1::Operation {
    let kind = match random.below(8) {
        0..=2 => {
            let children = random.chance(50).then(|| {
                let ids = (0..random.below(4)).map(|_| random.id()).collect();
                v1::LayerList { ids }
            });
            Kind::SetLayer(v1::SetLayer {
                id: random.id(),
                properties: Some(v1::LayerProperties {
                    frame: Some(rect(random.number(), random.number(), 20.0, 20.0)),
                    background_color: Some(red()),
                    ..Default::default()
                }),
                children,
            })
        }
        3 => Kind::RemoveLayer(v1::RemoveLayer { id: random.id() }),
        4 => Kind::SetRoot(v1::SetRoot { id: random.id() }),
        5 => Kind::SetKeyboardFocus(v1::SetKeyboardFocus {
            layer_id: random.id(),
        }),
        6 => Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: random.id(),
            axis: v1::set_gesture_value::Axis::X.into(),
            start: 0.0,
            end: random.number(),
            value: 0.5,
            bindings: (0..random.below(3))
                .map(|_| v1::GestureBinding {
                    layer_id: random.id(),
                    at_start: None,
                    at_end: None,
                })
                .collect(),
            ..Default::default()
        }),
        _ => {
            let opacity = |value| v1::LayerProperties {
                opacity: Some(value),
                ..Default::default()
            };
            Kind::Animate(v1::Animate {
                layer_id: random.id(),
                to: Some(opacity(random.number() / 100.0)),
                duration_ms: random.below(500) as u32,
                ..Default::default()
            })
        }
    };
    v1::Operation { kind: Some(kind) }
}

/// What a rolled back transaction must restore, in an order that does
/// not depend on how a hash map happens to lay itself out.
fn state(scene: &Scene, now: f64) -> String {
    let layers: BTreeMap<_, _> = scene
        .layers
        .iter()
        .map(|(id, layer)| (*id, format!("{layer:?}")))
        .collect();
    let mut commands = Vec::new();
    scene.draw(now, &mut commands);
    format!(
        "{layers:?} root {:?} focus {:?} edits {:?} draws {commands:?}",
        scene.root, scene.keyboard_focus, scene.text_field_commands
    )
}

/// The tree's own invariants, which every operation must keep.
fn check_tree(scene: &Scene) {
    let mut listed = HashSet::new();
    for (&id, layer) in &scene.layers {
        if let Some(parent) = layer.parent {
            let parent = scene.layers.get(&parent).expect("the parent exists");
            assert!(parent.children.contains(&id), "{id} is its parent's child");
        }
        for child in &layer.children {
            assert!(listed.insert(*child), "{child} has one parent");
            let child = scene.layers.get(child).expect("a child exists");
            assert_eq!(child.parent, Some(id), "a child names its parent");
        }
        // Following parents ends, so there is no cycle.
        let mut ancestor = layer.parent;
        for _ in 0..=scene.layers.len() {
            let Some(id) = ancestor else { break };
            ancestor = scene.layers[&id].parent;
        }
        assert_eq!(ancestor, None, "the ancestors of {id} end");
        if let Some(binding) = &layer.binding {
            let handle = scene.layers.get(&binding.handle);
            assert!(
                handle.is_some_and(|handle| handle.gesture.is_some()),
                "{id} is bound to a handle that has a gesture value"
            );
        }
    }
    for id in [scene.root, scene.keyboard_focus].into_iter().flatten() {
        assert!(scene.layers.contains_key(&id), "{id} exists");
    }
}

#[test]
fn random_transactions_apply_whole_or_not_at_all() {
    let mut random = Random(SEED);
    let mut scene = Scene::new();
    let (mut applied, mut rejected) = (0, 0);
    for step in 0..TRANSACTIONS {
        let now = step as f64 * 16.0;
        let count = random.below(MOST_OPERATIONS) + 1;
        let transaction = tx((0..count).map(|_| operation(&mut random)).collect());
        let before = state(&scene, now);
        match scene.apply(&transaction, now) {
            Ok(()) => applied += 1,
            Err(_) => {
                rejected += 1;
                assert_eq!(state(&scene, now), before, "step {step} rolled back");
            }
        }
        check_tree(&scene);
        for (x, y) in [(0.0, 0.0), (10.0, 10.0), (-30.0, 120.0)] {
            scene.hit_test(x, y, now);
        }
    }
    // Both paths ran often, or the test checks less than it seems to.
    let often = TRANSACTIONS / 10;
    assert!(applied > often && rejected > often, "{applied} {rejected}");
}

/// How long after a release every value has come to rest: past the
/// longest spring, `SPRING_MAX_MS`, the longest transition picked below,
/// and a coast at the slowest deceleration the protocol allows, with
/// room to spare.
const AT_REST_MS: f64 = 60_000.0;

/// A gesture value on layer 1, from x = 10 to x = 90 in its coordinates,
/// with a random way of moving.
fn random_gesture(random: &mut Random) -> v1::Operation {
    let snap_points = [0.0, 0.25, 0.5, 1.0]
        .into_iter()
        .filter(|_| random.chance(40))
        .collect();
    let tap = if random.chance(50) {
        v1::set_gesture_value::Tap::NextSnapPoint
    } else {
        v1::set_gesture_value::Tap::Nearest
    };
    v1::Operation {
        kind: Some(Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: 1,
            axis: v1::set_gesture_value::Axis::X.into(),
            start: 10.0,
            end: 90.0,
            value: random.below(5) as f32 / 4.0,
            relative: random.chance(50),
            snap_points,
            tap: tap.into(),
            transition_ms: [0, 150][random.below(2) as usize],
            deceleration_rate: [0.0, 0.95, 0.998][random.below(3) as usize],
            wheel: random.chance(50),
            rubber_band: [0.0, 40.0][random.below(2) as usize],
            ..Default::default()
        })),
    }
}

/// Where the value on layer 1 is shown at `now`, and whether it moves.
fn shown(scene: &Scene, now: f64) -> (f32, bool) {
    let gesture = scene.layers[&1].gesture.as_ref().expect("a gesture value");
    (gesture.shown(now), gesture.is_moving(now))
}

/// Drags, taps, flicks, cancels, and wheel turns, a press now and then
/// taking over from the wheel, from a fixed seed: the
/// value the app last hears is always one from 0 to 1, a snap point if
/// there are any, and where the value comes to rest.
#[test]
fn a_gesture_value_rests_where_the_app_was_told() {
    /// Picked: many gestures of every way of moving, in well under a
    /// second.
    const GESTURES: usize = 1_500;
    let mut random = Random(0x9e57_0e5d);
    let mut scene = Scene::new();
    scene
        .apply(
            &tx(vec![
                set_layer(1, rect(10.0, 10.0, 200.0, 100.0), None),
                set_root(1),
            ]),
            0.0,
        )
        .unwrap();
    let mut now = 0.0;
    for case in 0..GESTURES {
        let gesture = random_gesture(&mut random);
        scene.apply(&tx(vec![gesture.clone()]), now).unwrap();
        scene.take_gesture_events();
        let Some(Kind::SetGestureValue(op)) = &gesture.kind else {
            unreachable!()
        };
        let wheeled = op.wheel && random.chance(30);
        if wheeled {
            // Turns now and then far enough apart for the value to begin
            // to settle in between.
            for _ in 0..1 + random.below(4) {
                now += random.below(2 * WHEEL_SETTLE_MS as u64) as f64;
                scene.settle_wheels(now);
                let delta = random.below(200) as f32 - 100.0;
                scene.wheel(Some(1), (delta, 0.0), now);
            }
        }
        // Now and then a press takes over from the wheel.
        if !wheeled || random.chance(30) {
            let mut x = 10.0 + random.below(200) as f32;
            scene.pointer(PointerPhase::Down, 1, Some(1), (x, 50.0), now);
            for _ in 0..random.below(6) {
                now += random.below(40) as f64;
                // Now and then far beyond either end, onto a rubber band.
                x += random.below(400) as f32 - 200.0;
                scene.pointer(PointerPhase::Move, 1, None, (x, 50.0), now);
            }
            now += random.below(40) as f64;
            let phase = [PointerPhase::Up, PointerPhase::Cancel][random.below(2) as usize];
            scene.pointer(phase, 1, None, (x, 50.0), now);
        }
        now += WHEEL_SETTLE_MS;
        scene.settle_wheels(now);
        let events = scene.take_gesture_events();
        let why = format!("case {case}: {op:?}, {events:?}");
        // Each gesture begins, changes, and ends, one after another.
        let mut open = false;
        for event in &events {
            assert!((0.0..=1.0).contains(&event.value), "{why}");
            assert_eq!(open, event.phase != GesturePhase::Began, "{why}");
            open = event.phase != GesturePhase::Ended;
        }
        let (told, rests) = match events.last() {
            Some(last) => {
                assert_eq!(last.phase, GesturePhase::Ended, "{why}");
                (last.value, shown(&scene, now + AT_REST_MS))
            }
            // A wheel that moved nothing, at an end.
            None => continue,
        };
        assert!(!rests.1, "{why}: still moving");
        assert!((rests.0 - told).abs() < 1e-3, "{why}: rests at {}", rests.0);
        // A wheel settles on a snap point too, once it stops turning.
        if !op.snap_points.is_empty() {
            assert!(op.snap_points.contains(&told), "{why}");
        }
        now += AT_REST_MS;
    }
}
