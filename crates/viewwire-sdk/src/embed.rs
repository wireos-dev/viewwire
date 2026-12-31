//! Running an app inside a layer of another app.

use std::time::Duration;

use crate::{
    GestureEvent, KeyEvent, LayerId, PointerEvent, Rect, SceneGraphApp, SceneProxy, TextFieldEvent,
    TextFieldEventKind, TextSizeEvent, WheelEvent,
};

/// An app running inside a layer of its host, the slot.
///
/// The embedded app is written as if it had the whole display: its root
/// becomes the slot's only child, and its viewport is the slot's size. The
/// host passes on the events it wants the app to have, and [`Embedded::stop`]
/// removes everything the app created.
///
/// The app cannot take the keyboard focus, only ask for it: the host
/// gives the focus to the app it lets the user type into, with
/// `ui.set_keyboard_focus(embedded.keyboard_focus(ui))`, and passes that
/// app the key events with [`Embedded::key`]. An app whose host does
/// neither receives no key.
///
/// The app sees the host's display in [`SceneProxy::capabilities`]. The
/// host tells it when they change with [`Embedded::capabilities_changed`],
/// and passes it the sizes of its text with [`Embedded::text_size`], which
/// takes only the app's own layers; an app whose host does not is never
/// told the size of its text.
///
/// The host must call [`Embedded::stop`] before it removes the slot or one
/// of its ancestors: once the slot is gone, every other call panics.
///
/// The embedded app is trusted like its host: nothing stops it from
/// changing the host's layers if it learns their IDs.
pub struct Embedded {
    app: Box<dyn SceneGraphApp>,
    slot: LayerId,
    /// The slot's frame in the display's drawing area. Pointer positions are
    /// translated by its origin only, so they are right while the slot's
    /// transform is the identity. A host may animate the transform, for
    /// example to grow the app out of an icon, as long as it ends at the
    /// identity: until then positions are those the app will have.
    frame: Rect,
    /// Every layer the app created.
    layers: Vec<LayerId>,
    /// The layer the app last asked the keyboard focus for.
    keyboard_focus: Option<LayerId>,
    /// Whether the app asked for the keyboard focus since the host last
    /// took the request.
    focus_requested: bool,
    /// The soft keyboard that was up when the app was last told of its
    /// viewport, if any.
    soft_keyboard: Option<f32>,
}

impl Embedded {
    /// Starts `app` in `slot`, whose frame in the display's drawing area is
    /// `frame`. The slot should have no children of its own.
    pub fn start(
        mut app: Box<dyn SceneGraphApp>,
        ui: &mut SceneProxy,
        slot: LayerId,
        frame: Rect,
    ) -> Embedded {
        let ((), ran) = ui.embedded(slot, (frame.width, frame.height), |ui| app.start(ui));
        Embedded {
            app,
            slot,
            frame,
            layers: ran.created,
            keyboard_focus: ran.keyboard_focus.flatten(),
            focus_requested: ran.keyboard_focus.is_some(),
            soft_keyboard: ui.soft_keyboard(),
        }
    }

    /// Tells the app that the slot moved or changed size, or that a soft
    /// keyboard was shown, hidden, or resized since it was last told.
    pub fn set_frame(&mut self, ui: &mut SceneProxy, frame: Rect) {
        let resized = (frame.width, frame.height) != (self.frame.width, self.frame.height)
            || ui.soft_keyboard() != self.soft_keyboard;
        self.frame = frame;
        self.soft_keyboard = ui.soft_keyboard();
        if resized {
            self.run(ui, |app, ui| app.viewport_changed(ui));
        }
    }

    /// Passes a pointer event to the app, in its own coordinates.
    pub fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        let event = PointerEvent {
            x: event.x - self.frame.x,
            y: event.y - self.frame.y,
            ..*event
        };
        self.run(ui, |app, ui| app.pointer(ui, &event));
    }

    /// Passes a gesture event to the app, if its handle is one of the app's
    /// layers. Returns whether it was.
    pub fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        self.run(ui, |app, ui| app.gesture(ui, event));
        true
    }

    /// Passes a key event to the app, if the layer with the keyboard
    /// focus is one of the app's layers. Returns whether it was.
    pub fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        self.run(ui, |app, ui| app.key(ui, event));
        true
    }

    /// Passes a text field's event to the app, if the field is one of the
    /// app's. Returns whether it was. A field that took the focus is
    /// what the app has asked to focus, so that the host, which passes
    /// on [`Embedded::keyboard_focus`], leaves it there.
    pub fn text_field(&mut self, ui: &mut SceneProxy, event: &TextFieldEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        match event.kind {
            TextFieldEventKind::Focus => self.keyboard_focus = Some(event.layer),
            TextFieldEventKind::Blur if self.keyboard_focus == Some(event.layer) => {
                self.keyboard_focus = None;
            }
            _ => {}
        }
        self.run(ui, |app, ui| {
            match event.kind {
                TextFieldEventKind::Focus => ui.text_field_focused(event.layer, true),
                TextFieldEventKind::Blur => ui.text_field_focused(event.layer, false),
                _ => {}
            }
            app.text_field(ui, event);
        });
        true
    }

    /// Passes a wheel event to the app, in its own coordinates, if the
    /// layer that asked for it is one of the app's. Returns whether it
    /// was.
    pub fn wheel(&mut self, ui: &mut SceneProxy, event: &WheelEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        let event = WheelEvent {
            x: event.x - self.frame.x,
            y: event.y - self.frame.y,
            ..*event
        };
        self.run(ui, |app, ui| app.wheel(ui, &event));
        true
    }

    /// Tells the app that the display's capabilities changed.
    pub fn capabilities_changed(&mut self, ui: &mut SceneProxy) {
        self.run(ui, |app, ui| app.capabilities_changed(ui));
    }

    /// Passes the size of a layer's text to the app, if the layer is one
    /// of the app's. Returns whether it was.
    pub fn text_size(&mut self, ui: &mut SceneProxy, event: &TextSizeEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        self.run(ui, |app, ui| app.text_size(ui, event));
        true
    }

    /// The layer the app asks the keyboard focus for, if it asks and the
    /// layer still exists. The display is told only if the host passes
    /// it on, with [`SceneProxy::set_keyboard_focus`].
    pub fn keyboard_focus(&self, ui: &SceneProxy) -> Option<LayerId> {
        self.keyboard_focus.filter(|&layer| ui.exists(layer))
    }

    /// Whether the app asked for the keyboard focus since this was last
    /// called. A host passes such a request on with
    /// [`SceneProxy::set_keyboard_focus_again`], since the display may
    /// have taken the focus from the field before the host heard of it,
    /// and [`SceneProxy::set_keyboard_focus`] would take the request for
    /// no change.
    pub fn take_focus_request(&mut self) -> bool {
        std::mem::take(&mut self.focus_requested)
    }

    /// Whether the app has ended by itself; see
    /// [`SceneGraphApp::finished`].
    pub fn finished(&self) -> bool {
        self.app.finished()
    }

    pub fn tick_interval(&self) -> Option<Duration> {
        self.app.tick_interval()
    }

    pub fn tick(&mut self, ui: &mut SceneProxy) {
        self.run(ui, |app, ui| app.tick(ui));
    }

    /// Removes every layer the app created.
    pub fn stop(self, ui: &mut SceneProxy) {
        // Removing a layer removes its descendants, so some may be gone
        // already.
        for id in self.layers {
            if ui.exists(id) {
                ui.remove(id);
            }
        }
    }

    fn run(
        &mut self,
        ui: &mut SceneProxy,
        f: impl FnOnce(&mut dyn SceneGraphApp, &mut SceneProxy),
    ) {
        let viewport = (self.frame.width, self.frame.height);
        let app = &mut *self.app;
        let ((), ran) = ui.embedded(self.slot, viewport, |ui| f(app, ui));
        self.layers.extend(ran.created);
        if let Some(asked) = ran.keyboard_focus {
            self.keyboard_focus = asked;
            self.focus_requested = true;
        }
        // Forget layers the app removed, so the list does not grow forever.
        self.layers.retain(|&id| ui.exists(id));
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;
    use viewwire_protocol::v1::{Operation, SetKeyboardFocus, operation::Kind};

    use super::*;
    use crate::{PointerPhase, Props, hex, rect};

    /// Fills its viewport and records the pointer positions it sees.
    #[derive(Default)]
    struct Panel {
        root: Option<LayerId>,
        seen: std::sync::Arc<std::sync::Mutex<Vec<(f32, f32)>>>,
    }

    impl SceneGraphApp for Panel {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let root = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, 0.0, width, height))
                    .background_color(hex(0x336699)),
            );
            let child = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
            ui.set_children(root, &[child]);
            ui.set_root(root);
            self.root = Some(root);
        }

        fn viewport_changed(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            ui.set(
                self.root.unwrap(),
                Props::new().frame(rect(0.0, 0.0, width, height)),
            );
        }

        fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
            self.seen.lock().unwrap().push((event.x, event.y));
            // A layer created later is cleaned up too.
            ui.create_layer(Props::new());
        }

        /// Records a wheel's position and its vertical delta at x = -2.
        fn wheel(&mut self, _ui: &mut SceneProxy, event: &WheelEvent) {
            let mut seen = self.seen.lock().unwrap();
            seen.push((event.x, event.y));
            seen.push((-2.0, event.delta_y));
        }

        /// Records a gesture's value as a position at x = -1.
        fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
            self.seen.lock().unwrap().push((-1.0, event.value));
        }
    }

    struct Host {
        ui: SceneProxy,
        scene: Scene,
        slot: LayerId,
    }

    impl Host {
        fn new() -> Host {
            let mut ui = SceneProxy::new();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
            let slot = ui.create_layer(Props::new().frame(rect(0.0, 40.0, 800.0, 560.0)));
            ui.set_children(root, &[slot]);
            ui.set_root(root);
            let mut host = Host {
                ui,
                scene: Scene::new(),
                slot,
            };
            host.sync();
            host
        }

        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, 0.0)
                    .expect("display rejected");
            }
        }
    }

    #[test]
    fn embedded_app_runs_in_its_slot() {
        let mut host = Host::new();
        let panel = Panel::default();
        let seen = panel.seen.clone();
        let mut embedded = Embedded::start(
            Box::new(panel) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        host.sync();
        // The app's root fills the slot, below the host's bar.
        let hit = host
            .scene
            .hit_test(400.0, 300.0, 0.0)
            .and_then(LayerId::from_wire);
        assert_ne!(hit, Some(host.slot));
        assert!(host.ui.is_within(hit.unwrap(), host.slot));
        assert_eq!(host.scene.hit_test(400.0, 20.0, 0.0), Some(1));

        let event = PointerEvent::new(PointerPhase::Down, 1, 100.0, 140.0, hit);
        embedded.pointer(&mut host.ui, &event);
        assert_eq!(*seen.lock().unwrap(), vec![(100.0, 100.0)]);
        embedded.set_frame(&mut host.ui, rect(0.0, 40.0, 400.0, 560.0));
        host.sync();
        assert_eq!(
            host.scene.hit_test(600.0, 300.0, 0.0),
            Some(host.slot.get())
        );

        embedded.stop(&mut host.ui);
        host.sync();
        assert_eq!(host.ui.layer_count(), 2);
        assert_eq!(host.scene.layer_count(), 2);
    }

    #[test]
    fn gestures_reach_the_app_whose_layer_is_the_handle() {
        let mut host = Host::new();
        let panel = Panel::default();
        let seen = panel.seen.clone();
        let mut embedded = Embedded::start(
            Box::new(panel) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        let mut event = GestureEvent {
            phase: crate::GesturePhase::Began,
            layer: host.slot,
            value: 0.5,
            span: 100.0,
        };
        assert!(!embedded.gesture(&mut host.ui, &event), "the host's layer");
        event.layer = embedded.layers[0];
        assert!(embedded.gesture(&mut host.ui, &event));
        assert_eq!(*seen.lock().unwrap(), [(-1.0, 0.5)]);
    }

    #[test]
    fn wheels_reach_the_app_whose_layer_asked() {
        let mut host = Host::new();
        let panel = Panel::default();
        let seen = panel.seen.clone();
        let mut embedded = Embedded::start(
            Box::new(panel) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        let mut event = WheelEvent {
            layer: host.slot,
            x: 100.0,
            y: 140.0,
            delta_x: 0.0,
            delta_y: 30.0,
            delta_mode: crate::DeltaMode::Pixel,
            shift: false,
            control: false,
            alt: false,
            meta: false,
        };
        assert!(!embedded.wheel(&mut host.ui, &event), "the host's layer");
        event.layer = embedded.layers[0];
        assert!(embedded.wheel(&mut host.ui, &event));
        assert_eq!(*seen.lock().unwrap(), [(100.0, 100.0), (-2.0, 30.0)]);
    }

    /// Asks for the keyboard focus on its only layer, and records the
    /// keys it is given.
    #[derive(Default)]
    struct Typist {
        typed: std::sync::Arc<std::sync::Mutex<String>>,
    }

    impl SceneGraphApp for Typist {
        fn start(&mut self, ui: &mut SceneProxy) {
            let field = ui.create_layer(Props::new());
            ui.set_root(field);
            ui.set_keyboard_focus(Some(field));
        }

        fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
            self.typed.lock().unwrap().push_str(&event.text);
            if event.key == "Escape" {
                ui.set_keyboard_focus(None);
            }
        }
    }

    fn key(layer: LayerId, key: &str, text: &str) -> KeyEvent {
        KeyEvent {
            phase: crate::KeyPhase::Down,
            layer,
            code: String::new(),
            key: key.into(),
            shift: false,
            control: false,
            alt: false,
            meta: false,
            repeat: false,
            text: text.into(),
        }
    }

    #[test]
    fn the_host_gives_the_keyboard_focus_and_the_keys() {
        let mut host = Host::new();
        let other_slot = host.ui.create_layer(Props::new());
        let slot_frame = rect(0.0, 40.0, 800.0, 560.0);
        let start = |host: &mut Host, slot| {
            let typist = Typist::default();
            let typed = typist.typed.clone();
            let app: Box<dyn SceneGraphApp> = Box::new(typist);
            (Embedded::start(app, &mut host.ui, slot, slot_frame), typed)
        };
        let front_slot = host.slot;
        let (mut front, front_typed) = start(&mut host, front_slot);
        let (mut back, back_typed) = start(&mut host, other_slot);
        // Both asked, and neither has the focus: the display sends no key.
        host.sync();
        assert_eq!(host.scene.keyboard_focus(), None);
        let (front_field, back_field) = (
            front.keyboard_focus(&host.ui).expect("asked"),
            back.keyboard_focus(&host.ui).expect("asked"),
        );
        assert_ne!(front_field, back_field);

        // The host lets the user type into the app in front.
        host.ui.set_keyboard_focus(front.keyboard_focus(&host.ui));
        host.sync();
        assert_eq!(host.scene.keyboard_focus(), Some(front_field.get()));
        let event = key(front_field, "a", "a");
        assert!(front.key(&mut host.ui, &event));
        // The other app is not given a key for a layer that is not its own.
        assert!(!back.key(&mut host.ui, &event));
        assert_eq!(
            (
                &**front_typed.lock().unwrap(),
                &**back_typed.lock().unwrap()
            ),
            ("a", "")
        );

        // An app that gives the focus up no longer asks for it.
        assert!(front.key(&mut host.ui, &key(front_field, "Escape", "")));
        assert_eq!(front.keyboard_focus(&host.ui), None);
        // Nor does one whose layer is gone.
        host.ui.remove(back_field);
        assert_eq!(back.keyboard_focus(&host.ui), None);
        // The display is told only what the host passes on.
        host.sync();
        assert_eq!(host.scene.keyboard_focus(), Some(front_field.get()));
        host.ui.set_keyboard_focus(front.keyboard_focus(&host.ui));
        host.sync();
        assert_eq!(host.scene.keyboard_focus(), None);
    }

    #[test]
    fn an_apps_request_for_the_focus_is_passed_on_even_without_a_change() {
        let mut host = Host::new();
        let typist: Box<dyn SceneGraphApp> = Box::new(Typist::default());
        let mut app = Embedded::start(
            typist,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        let field = app.keyboard_focus(&host.ui).expect("asked");
        assert!(app.take_focus_request(), "asked at its start");
        assert!(!app.take_focus_request(), "taken");
        host.ui.set_keyboard_focus(Some(field));
        host.sync();
        assert_eq!(host.scene.keyboard_focus(), Some(field.get()));
        // The host believes the field focused, but the display may have
        // taken the focus from it already: a request is sent again.
        host.ui.set_keyboard_focus(Some(field));
        assert!(
            host.ui.take_transaction().is_none(),
            "no change, so nothing sent"
        );
        host.ui.set_keyboard_focus_again(Some(field));
        let sent = host.ui.take_transaction().expect("sent again");
        assert!(matches!(
            sent.operations[..],
            [Operation { kind: Some(Kind::SetKeyboardFocus(SetKeyboardFocus { layer_id })) }]
                if layer_id == field.get()
        ));
        // Giving the focus up is a request too.
        assert!(app.key(&mut host.ui, &key(field, "Escape", "")));
        assert!(app.take_focus_request());
        assert_eq!(app.keyboard_focus(&host.ui), None);
    }

    #[test]
    #[should_panic(expected = "does not exist")]
    fn a_call_after_the_slot_is_removed_panics() {
        let mut host = Host::new();
        let mut embedded = Embedded::start(
            Box::new(Panel::default()) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        // The host forgot to stop the app first.
        host.ui.remove(host.slot);
        embedded.tick(&mut host.ui);
    }

    #[test]
    fn nested_layers_belong_to_the_outer_app() {
        let mut ui = SceneProxy::new();
        let outer = ui.create_layer(Props::new());
        let ((), created) = ui.embedded(outer, (10.0, 10.0), |ui| {
            let inner = ui.create_layer(Props::new());
            let ((), nested) = ui.embedded(inner, (5.0, 5.0), |ui| {
                assert_eq!(ui.viewport(), (5.0, 5.0));
                ui.create_layer(Props::new());
            });
            assert_eq!(nested.created.len(), 1);
            assert_eq!(ui.viewport(), (10.0, 10.0));
        });
        assert_eq!(created.created.len(), 2);
        assert_eq!(ui.viewport(), SceneProxy::DEFAULT_VIEWPORT);
    }
}
