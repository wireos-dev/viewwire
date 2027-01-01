//! Applying transactions: validation, and rolling back a transaction that
//! fails partway.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use viewwire_protocol::v1::{self, operation::Kind};

use crate::animation::{Animation, Repeat, Timeline, displayed};
use crate::value::Properties;
use crate::{CubicBezier, Error};

use super::gestures::Gesture;
use super::looks::Looks;
use super::{EditCommand, Layer, MAX_DEPTH, MAX_LAYERS, Scene};
use crate::TextFieldKind;

impl Scene {
    /// Applies a transaction at time `now` (milliseconds on the display's
    /// clock). Either every operation is applied or, if any of them is
    /// invalid, none is and the error is returned.
    pub fn apply(&mut self, transaction: &v1::Transaction, now: f64) -> Result<(), Error> {
        let mut txn = Txn {
            scene: self,
            journal: Journal::default(),
        };
        for operation in &transaction.operations {
            if let Err(error) = txn.apply(operation, now) {
                txn.roll_back();
                return Err(error);
            }
        }
        let touched: Vec<u32> = txn.journal.layers.into_keys().collect();
        // Layers may have moved under the pointers, or gained or lost looks.
        self.update_looks(now);
        // Text whose size the app asked for may have changed.
        self.note_text_changes(touched);
        Ok(())
    }
}

/// The state needed to undo a partly applied transaction: the original of
/// every layer touched so far (`None` if it did not exist), the original
/// root, and the original keyboard focus.
#[derive(Default)]
struct Journal {
    layers: HashMap<u32, Option<Layer>>,
    root: Option<Option<u32>>,
    keyboard_focus: Option<Option<u32>>,
    /// How many text field commands were queued before the transaction.
    text_field_commands: Option<usize>,
}

/// A transaction in progress. Every mutation goes through a method that
/// records the original state first, so that rolling back costs time
/// proportional to what the transaction touched, not to the size of the
/// scene.
struct Txn<'a> {
    scene: &'a mut Scene,
    journal: Journal,
}

impl Txn<'_> {
    fn record(&mut self, id: u32) {
        let layers = &self.scene.layers;
        self.journal
            .layers
            .entry(id)
            .or_insert_with(|| layers.get(&id).cloned());
    }

    fn layer(&self, id: u32) -> Result<&Layer, Error> {
        self.scene.layers.get(&id).ok_or(Error::UnknownLayer(id))
    }

    fn layer_mut(&mut self, id: u32) -> Result<&mut Layer, Error> {
        if !self.scene.layers.contains_key(&id) {
            return Err(Error::UnknownLayer(id));
        }
        self.record(id);
        Ok(self.scene.layers.get_mut(&id).expect("checked above"))
    }

    fn insert(&mut self, id: u32, layer: Layer) {
        self.record(id);
        self.scene.layers.insert(id, layer);
    }

    fn remove(&mut self, id: u32) -> Option<Layer> {
        self.record(id);
        self.scene.layers.remove(&id)
    }

    fn set_root(&mut self, root: Option<u32>) {
        self.journal.root.get_or_insert(self.scene.root);
        self.scene.root = root;
    }

    fn set_keyboard_focus(&mut self, layer: Option<u32>) {
        let original = self.scene.keyboard_focus;
        self.journal.keyboard_focus.get_or_insert(original);
        self.scene.keyboard_focus = layer;
    }

    fn roll_back(self) {
        let Txn { scene, journal } = self;
        for (id, original) in journal.layers {
            match original {
                Some(layer) => scene.layers.insert(id, layer),
                None => scene.layers.remove(&id),
            };
        }
        if let Some(root) = journal.root {
            scene.root = root;
        }
        if let Some(focus) = journal.keyboard_focus {
            scene.keyboard_focus = focus;
        }
        if let Some(queued) = journal.text_field_commands {
            scene.text_field_commands.truncate(queued);
        }
    }

    fn apply(&mut self, operation: &v1::Operation, now: f64) -> Result<(), Error> {
        match &operation.kind {
            Some(Kind::SetLayer(op)) => self.set_layer(op),
            Some(Kind::RemoveLayer(op)) => self.remove_layer(op.id),
            Some(Kind::SetRoot(op)) => self.select_root(op.id),
            Some(Kind::Animate(op)) => self.animate(op, now),
            Some(Kind::SetLooks(op)) => self.set_looks(op),
            Some(Kind::SetGestureValue(op)) => self.set_gesture_value(op, now),
            Some(Kind::SetKeyboardFocus(op)) => self.focus(op.layer_id),
            Some(Kind::EditTextField(op)) => self.edit_text_field(op),
            // An operation from a newer protocol version that this display
            // does not know.
            None => Ok(()),
        }
    }

    fn set_layer(&mut self, op: &v1::SetLayer) -> Result<(), Error> {
        if op.id == 0 {
            return Err(Error::ZeroLayerId);
        }
        let properties = Properties::from_message(op.properties.as_ref())?;
        if self.scene.layers.contains_key(&op.id) {
            self.layer_mut(op.id)?.set(&properties);
        } else {
            if self.scene.layers.len() >= MAX_LAYERS {
                return Err(Error::TooManyLayers);
            }
            let mut layer = Layer::default();
            layer.set(&properties);
            self.insert(op.id, layer);
        }
        if let Some(children) = &op.children {
            self.set_children(op.id, &children.ids)?;
        }
        Ok(())
    }

    fn set_children(&mut self, parent: u32, children: &[u32]) -> Result<(), Error> {
        let mut listed = HashSet::with_capacity(children.len());
        for &child in children {
            self.layer(child)?;
            if !listed.insert(child) {
                return Err(Error::DuplicateChild(child));
            }
        }

        // A listed layer must not be the parent or one of its ancestors.
        let mut ancestor = Some(parent);
        let mut ancestors = 0;
        while let Some(id) = ancestor {
            if listed.contains(&id) {
                return Err(Error::Cycle(id));
            }
            if ancestors > MAX_DEPTH {
                return Err(Error::TooDeep(parent));
            }
            ancestors += 1;
            ancestor = self.layer(id)?.parent;
        }

        let previous = std::mem::replace(&mut self.layer_mut(parent)?.children, children.to_vec());
        for id in previous {
            if !listed.contains(&id) {
                self.layer_mut(id)?.parent = None;
            }
        }
        // Children that move here leave their old parents' lists, each list
        // filtered once however many of its children move.
        let mut old_parents = HashSet::new();
        for &child in children {
            let old_parent = self.layer(child)?.parent;
            if old_parent == Some(parent) {
                continue;
            }
            old_parents.extend(old_parent);
            self.layer_mut(child)?.parent = Some(parent);
        }
        for old_parent in old_parents {
            self.layer_mut(old_parent)?
                .children
                .retain(|id| !listed.contains(id));
        }
        Ok(())
    }

    fn remove_layer(&mut self, id: u32) -> Result<(), Error> {
        if let Some(parent) = self.layer(id)?.parent {
            self.layer_mut(parent)?
                .children
                .retain(|&child| child != id);
        }
        let mut pending = vec![id];
        let mut gestures = Vec::new();
        while let Some(id) = pending.pop() {
            if let Some(layer) = self.remove(id) {
                pending.extend(layer.children);
                if let Some(gesture) = layer.gesture {
                    gestures.push((id, gesture.bound));
                }
            }
        }
        // The layers bound to a removed handle show their own values again.
        for (handle, bound) in gestures {
            self.unbind(handle, &bound)?;
        }
        if self
            .scene
            .root
            .is_some_and(|root| !self.scene.layers.contains_key(&root))
        {
            self.set_root(None);
        }
        // The focus goes with its layer, so that keys never go to a layer
        // the app made later.
        if self
            .scene
            .keyboard_focus
            .is_some_and(|focus| !self.scene.layers.contains_key(&focus))
        {
            self.set_keyboard_focus(None);
        }
        Ok(())
    }

    fn edit_text_field(&mut self, op: &v1::EditTextField) -> Result<(), Error> {
        let rich = self.layer(op.layer_id)?.text_field.as_ref();
        if rich.is_none_or(|field| field.kind != TextFieldKind::Rich) {
            return Err(Error::NotARichTextField(op.layer_id));
        }
        let Some(command) = EditCommand::from_value(op.command) else {
            // A command from a newer protocol version.
            return Ok(());
        };
        let queued = self.scene.text_field_commands.len();
        self.journal.text_field_commands.get_or_insert(queued);
        self.scene.text_field_commands.push((op.layer_id, command));
        Ok(())
    }

    fn focus(&mut self, id: u32) -> Result<(), Error> {
        if id == 0 {
            self.set_keyboard_focus(None);
        } else {
            self.layer(id)?;
            self.set_keyboard_focus(Some(id));
        }
        Ok(())
    }

    fn set_looks(&mut self, op: &v1::SetLooks) -> Result<(), Error> {
        let mut looks = Looks::from_message(op)?;
        let layer = self.layer_mut(op.layer_id)?;
        if let (Some(looks), Some(old)) = (&mut looks, &layer.looks) {
            looks.keep_mixes(old);
        }
        layer.looks = looks.map(Box::new);
        Ok(())
    }

    fn set_gesture_value(&mut self, op: &v1::SetGestureValue, now: f64) -> Result<(), Error> {
        let (mut gesture, bindings) = Gesture::from_message(op)?;
        for (id, _) in &bindings {
            self.layer(*id)?;
        }
        let handle = self.layer_mut(op.layer_id)?;
        if let Some(old) = handle.gesture.take() {
            gesture.replace(&old, now);
            self.unbind(op.layer_id, &old.bound)?;
        }
        self.layer_mut(op.layer_id)?.gesture = Some(Box::new(gesture));
        for (id, binding) in bindings {
            self.layer_mut(id)?.binding = Some(Box::new(binding));
        }
        Ok(())
    }

    /// Removes the bindings of `layers` to the gesture value of `handle`,
    /// leaving those that a later binding replaced.
    fn unbind(&mut self, handle: u32, layers: &[u32]) -> Result<(), Error> {
        for &id in layers {
            let bound_here = self
                .scene
                .layers
                .get(&id)
                .and_then(|layer| layer.binding.as_ref())
                .is_some_and(|binding| binding.handle == handle);
            if bound_here {
                self.layer_mut(id)?.binding = None;
            }
        }
        Ok(())
    }

    fn select_root(&mut self, id: u32) -> Result<(), Error> {
        if id == 0 {
            self.set_root(None);
        } else {
            self.layer(id)?;
            self.set_root(Some(id));
        }
        Ok(())
    }

    fn animate(&mut self, op: &v1::Animate, now: f64) -> Result<(), Error> {
        let to = Properties::from_message(op.to.as_ref())?;
        if to.is_empty() {
            return Err(Error::EmptyAnimation(op.layer_id));
        }
        let from = Properties::from_message(op.from.as_ref())?;
        if to.text.is_some() || from.text.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "text"));
        }
        if to.background_image.is_some() || from.background_image.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "background_image"));
        }
        if to.backface_visible.is_some() || from.backface_visible.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "backface_visible"));
        }
        if to.pointer_transparent.is_some() || from.pointer_transparent.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "pointer_transparent"));
        }
        if to.clips_children.is_some() || from.clips_children.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "clips_children"));
        }
        if to.suppress_context_menu.is_some() || from.suppress_context_menu.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "suppress_context_menu"));
        }
        if to.wheel_events.is_some() || from.wheel_events.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "wheel_events"));
        }
        if to.link.is_some() || from.link.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "link"));
        }
        if to.text_field.is_some() || from.text_field.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "text_field"));
        }
        if to.blend_mode.is_some() || from.blend_mode.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "blend_mode"));
        }
        let easing = op.easing.as_ref().map(CubicBezier::try_from).transpose()?;
        let keyframes = op
            .keyframes
            .iter()
            .map(|keyframe| {
                Ok((
                    keyframe.offset,
                    Properties::from_message(keyframe.values.as_ref())?,
                ))
            })
            .collect::<Result<Vec<(f32, Properties)>, Error>>()?;
        let keyframe_easings = op
            .keyframe_easings
            .iter()
            .map(CubicBezier::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let mut last_offset = 0.0;
        for (offset, values) in &keyframes {
            // Also rejects offsets that are not finite.
            if !(*offset > last_offset && *offset < 1.0) || values.present() != to.present() {
                return Err(Error::InvalidKeyframes(op.layer_id));
            }
            last_offset = *offset;
        }
        if !keyframe_easings.is_empty() && keyframe_easings.len() != keyframes.len() + 1 {
            return Err(Error::InvalidKeyframes(op.layer_id));
        }
        let offsets: Vec<f32> = keyframes.iter().map(|(offset, _)| *offset).collect();
        let duration = f64::from(op.duration_ms);
        let delay = f64::from(op.delay_ms);
        let start = if op.in_step && op.repeat_forever && op.duration_ms > 0 {
            // As though it had started at the delay past the last whole
            // multiple of its period, so that it is where every other
            // animation in step with the same period and delay is.
            let period = if op.autoreverse {
                2.0 * duration
            } else {
                duration
            };
            now - (now - delay).rem_euclid(period)
        } else {
            now + delay
        };
        let instant = op.delay_ms == 0 && op.duration_ms == 0;
        let repeat = Repeat {
            plays: if op.repeat_forever {
                None
            } else {
                Some(op.repeat_count.saturating_add(1))
            },
            autoreverse: op.autoreverse,
        };
        // With autoreverse the animation ends where it started, so that is
        // the value it leaves.
        let ends_at_start = op.autoreverse && op.duration_ms > 0;

        let layer = self.layer_mut(op.layer_id)?;

        // Builds the animation of one property: it starts from the explicit
        // start value if given, otherwise from what is displayed now, and
        // the layer's own value becomes the value it ends at immediately.
        macro_rules! animate_property {
            ($value:ident, $animation:ident) => {
                if let Some(target) = to.$value {
                    let start_value = from
                        .$value
                        .unwrap_or_else(|| displayed(layer.$value, &layer.$animation, now));
                    let values = keyframes
                        .iter()
                        .map(|(_, values)| values.$value.expect("checked above"))
                        .collect();
                    layer.$value = if ends_at_start { start_value } else { target };
                    layer.$animation = (!instant).then_some(Animation {
                        from: start_value,
                        to: target,
                        timeline: make_timeline(&offsets, values, &keyframe_easings),
                        start,
                        duration,
                        easing,
                        repeat,
                    });
                }
            };
        }
        animate_property!(frame, frame_animation);
        animate_property!(opacity, opacity_animation);
        animate_property!(background_color, background_color_animation);
        animate_property!(text_color, text_color_animation);
        animate_property!(transform, transform_animation);
        animate_property!(child_perspective, child_perspective_animation);
        animate_property!(shadow, shadow_animation);
        animate_property!(corner_radius, corner_radius_animation);
        animate_property!(backdrop_blur, backdrop_blur_animation);
        if let Some(target) = to.child_light {
            // Lights animate only between two lights.
            let start_value = match from.child_light {
                Some(explicit) => explicit,
                None => layer.displayed_light(now),
            };
            let (Some(start_value), Some(target)) = (start_value, target) else {
                return Err(Error::AnimatedMissingLight(op.layer_id));
            };
            let values = keyframes
                .iter()
                .map(|(_, values)| values.child_light.flatten())
                .collect::<Option<Vec<_>>>()
                .ok_or(Error::AnimatedMissingLight(op.layer_id))?;
            layer.child_light = Some(if ends_at_start { start_value } else { target });
            layer.child_light_animation = (!instant).then_some(Animation {
                from: start_value,
                to: target,
                timeline: make_timeline(&offsets, values, &keyframe_easings),
                start,
                duration,
                easing,
                repeat,
            });
        }
        // Gradients animate only between two of the same kind.
        macro_rules! animate_gradient {
            ($value:ident, $animation:ident, $displayed:ident) => {
                if let Some(target) = to.$value {
                    let start_value = match from.$value {
                        Some(explicit) => explicit,
                        None => layer.$displayed(now),
                    };
                    let (Some(start_value), Some(target)) = (start_value, target) else {
                        return Err(Error::AnimatedGradientMismatch(op.layer_id));
                    };
                    if !start_value.matches(&target) {
                        return Err(Error::AnimatedGradientMismatch(op.layer_id));
                    }
                    let values = keyframes
                        .iter()
                        .map(|(_, values)| values.$value.flatten())
                        .collect::<Option<Vec<_>>>()
                        .filter(|values| values.iter().all(|value| value.matches(&target)))
                        .ok_or(Error::AnimatedGradientMismatch(op.layer_id))?;
                    layer.$value = Some(if ends_at_start { start_value } else { target });
                    layer.$animation = (!instant).then_some(Animation {
                        from: start_value,
                        to: target,
                        timeline: make_timeline(&offsets, values, &keyframe_easings),
                        start,
                        duration,
                        easing,
                        repeat,
                    });
                }
            };
        }
        animate_gradient!(
            background_gradient,
            background_gradient_animation,
            displayed_gradient
        );
        animate_gradient!(
            text_gradient,
            text_gradient_animation,
            displayed_text_gradient
        );
        if let Some(target) = to.subtree_effect {
            // Effects animate only between two of the same kind.
            let start_value = match from.subtree_effect {
                Some(explicit) => explicit,
                None => layer.displayed_effect(now),
            };
            let (Some(start_value), Some(target)) = (start_value, target) else {
                return Err(Error::AnimatedEffectMismatch(op.layer_id));
            };
            if !start_value.matches(&target) {
                return Err(Error::AnimatedEffectMismatch(op.layer_id));
            }
            let values = keyframes
                .iter()
                .map(|(_, values)| values.subtree_effect.flatten())
                .collect::<Option<Vec<_>>>()
                .filter(|values| values.iter().all(|value| value.matches(&target)))
                .ok_or(Error::AnimatedEffectMismatch(op.layer_id))?;
            layer.subtree_effect = Some(if ends_at_start { start_value } else { target });
            layer.subtree_effect_animation = (!instant).then_some(Animation {
                from: start_value,
                to: target,
                timeline: make_timeline(&offsets, values, &keyframe_easings),
                start,
                duration,
                easing,
                repeat,
            });
        }
        Ok(())
    }
}

/// The timeline of one property, from its value at each keyframe, or `None`
/// for an animation without keyframes.
fn make_timeline<T>(
    offsets: &[f32],
    values: Vec<T>,
    easings: &[CubicBezier],
) -> Option<Arc<Timeline<T>>> {
    (!values.is_empty()).then(|| {
        Arc::new(Timeline {
            keyframes: offsets.iter().copied().zip(values).collect(),
            easings: easings.to_vec(),
        })
    })
}
