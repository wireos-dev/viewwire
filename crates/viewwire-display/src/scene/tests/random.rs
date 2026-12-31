//! Random transactions, as a careless or hostile app could send them, from
//! a fixed seed so that a failure is the same on every run. Each one either
//! leaves the scene exactly as it was or leaves a tree that holds together.
//! The fuzz target in `fuzz/` explores bytes; this explores the operations
//! that decode, which bytes rarely reach, and runs with every `cargo test`.

use std::collections::{BTreeMap, HashSet};

use super::*;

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
