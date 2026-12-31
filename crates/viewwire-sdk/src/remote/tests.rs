use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use viewwire_display::Scene;
use viewwire_protocol::v1::{self, Operation, Transaction};

use super::*;
use crate::{Capabilities, Embedded, GestureValue, Props, Rect, Session, feature, hex, rect};

type Log = Arc<Mutex<Vec<String>>>;

/// The app at the far end: fills its viewport, has a small handle with a
/// gesture value, and records what it is told.
struct Panel {
    root: Option<LayerId>,
    log: Log,
}

impl SceneGraphApp for Panel {
    fn start(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        self.log.lock().unwrap().push(format!("{width}x{height}"));
        if let Some(capabilities) = ui.capabilities() {
            let line = format!("capabilities {}", capabilities.features.join(" "));
            self.log.lock().unwrap().push(line);
        }
        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, width, height))
                .background_color(hex(0x336699)),
        );
        let handle = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
        ui.set_children(root, &[handle]);
        ui.set_root(root);
        let value = GestureValue::horizontal(0.0, 90.0, 0.0).bind(
            handle,
            Props::new().opacity(1.0),
            Props::new().opacity(0.5),
        );
        ui.set_gesture_value(handle, value);
        self.root = Some(root);
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let frame = rect(0.0, 0.0, width, height);
        ui.set(self.root.unwrap(), Props::new().frame(frame));
        let keyboard = match ui.soft_keyboard() {
            Some(height) => format!(" keyboard {height}"),
            None => String::new(),
        };
        let line = format!("viewport {width}x{height}{keyboard}");
        self.log.lock().unwrap().push(line);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        ui.set_keyboard_focus(self.root);
        let layer = event.layer.map(LayerId::get);
        let line = format!("pointer {},{} on {layer:?}", event.x, event.y);
        self.log.lock().unwrap().push(line);
        if event.phase == PointerPhase::ButtonDown {
            let line = format!(
                "button {} of {} shift {}",
                event.button, event.buttons, event.shift
            );
            self.log.lock().unwrap().push(line);
        }
    }

    fn wheel(&mut self, _ui: &mut SceneProxy, event: &WheelEvent) {
        let WheelEvent { x, y, delta_y, .. } = event;
        let layer = event.layer.get();
        let line = format!(
            "wheel {x},{y} by {delta_y} {:?} on {layer}",
            event.delta_mode
        );
        self.log.lock().unwrap().push(line);
    }

    fn text_field(&mut self, ui: &mut SceneProxy, event: &TextFieldEvent) {
        let focus = ui.keyboard_focus().map(LayerId::get);
        let line = format!(
            "{:?} {:?} at {} on {} with focus {focus:?}",
            event.kind,
            event.value,
            event.revision,
            event.layer.get()
        );
        self.log.lock().unwrap().push(line);
    }

    fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
        let line = format!("gesture {} on {}", event.value, event.layer.get());
        self.log.lock().unwrap().push(line);
    }

    fn capabilities_changed(&mut self, ui: &mut SceneProxy) {
        let features = ui.capabilities().map(|c| c.features.join(" "));
        let line = format!("capabilities {}", features.unwrap_or_default());
        self.log.lock().unwrap().push(line);
    }

    fn text_size(&mut self, _ui: &mut SceneProxy, event: &TextSizeEvent) {
        let TextSizeEvent {
            width,
            height,
            baseline,
            ..
        } = event;
        let layer = event.layer.get();
        let line = format!("text size {width}x{height} at {baseline} on {layer}");
        self.log.lock().unwrap().push(line);
    }

    /// Takes the keyboard focus on its root when it is pressed, and gives
    /// it up on Escape.
    fn key(&mut self, ui: &mut SceneProxy, event: &KeyEvent) {
        let KeyEvent {
            phase, key, text, ..
        } = event;
        let flags = [event.shift, event.control, event.alt, event.meta];
        let flags = flags.map(|flag| if flag { "1" } else { "0" }).concat();
        let repeat = if event.repeat { " repeat" } else { "" };
        let layer = event.layer.get();
        let line = format!("key {phase:?} {key} {flags} [{text}]{repeat} on {layer}");
        self.log.lock().unwrap().push(line);
        if key == "Escape" {
            ui.set_keyboard_focus(None);
        }
    }
}

/// A link to a session in this process, and to messages a test wrote
/// itself.
struct Loopback {
    session: Session,
    written: Written,
    failure: Log,
}

/// Messages a test wrote, as the app's bytes.
type Written = Arc<Mutex<VecDeque<Vec<u8>>>>;

fn message(operations: Vec<Operation>) -> Vec<u8> {
    let body = app_to_display::Body::Transaction(Transaction { operations });
    AppToDisplay { body: Some(body) }.encode_to_vec()
}

impl Link for Loopback {
    fn send(&mut self, message: Vec<u8>) {
        self.session.handle_message(&message).expect("valid");
        self.session.start();
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        let written = self.written.lock().unwrap().pop_front();
        written.or_else(|| self.session.take_message())
    }

    fn failed(&mut self, error: &RemoteError) {
        self.failure.lock().unwrap().push(error.to_string());
    }
}

const SLOT: Rect = Rect {
    x: 0.0,
    y: 40.0,
    width: 800.0,
    height: 560.0,
};

/// A host with a root and a slot below a bar, a display showing it, and a
/// remote panel in the slot, which first sends `written`.
struct Host {
    ui: SceneProxy,
    scene: Scene,
    slot: LayerId,
    app: Embedded,
    written: Written,
    log: Log,
    failure: Log,
}

impl Host {
    fn new(written: Vec<Vec<Operation>>) -> Host {
        Host::on(SceneProxy::new(), written)
    }

    /// A host whose display has said what it has.
    fn with_capabilities(capabilities: Capabilities) -> Host {
        let mut ui = SceneProxy::new();
        ui.set_capabilities(capabilities);
        Host::on(ui, Vec::new())
    }

    fn on(mut ui: SceneProxy, written: Vec<Vec<Operation>>) -> Host {
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let slot = ui.create_layer(Props::new().frame(SLOT));
        ui.set_children(root, &[slot]);
        ui.set_root(root);

        let (log, failure) = (Log::default(), Log::default());
        let panel: Box<dyn SceneGraphApp> = Box::new(Panel {
            root: None,
            log: log.clone(),
        });
        let written: Written = Arc::new(Mutex::new(written.into_iter().map(message).collect()));
        let link = Loopback {
            session: Session::new(panel),
            written: written.clone(),
            failure: failure.clone(),
        };
        let remote: Box<dyn SceneGraphApp> = Box::new(RemoteApp::new(link));
        let app = Embedded::start(remote, &mut ui, slot, SLOT);
        let mut host = Host {
            ui,
            scene: Scene::new(),
            slot,
            app,
            written,
            log,
            failure,
        };
        host.sync();
        host
    }

    /// Shows the host's changes, which the display must accept.
    fn sync(&mut self) {
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<LayerId> {
        self.scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire)
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.lock().unwrap())
    }
}

fn operation(kind: Kind) -> Operation {
    Operation { kind: Some(kind) }
}

fn set_children(id: u32, children: &[u32]) -> Operation {
    operation(Kind::SetLayer(v1::SetLayer {
        id,
        properties: None,
        children: Some(v1::LayerList {
            ids: children.to_vec(),
        }),
    }))
}

#[test]
fn a_remote_app_is_shown_in_its_slot() {
    let mut host = Host::new(Vec::new());
    // The app was told the slot's size, and its two layers are the host's
    // third and fourth.
    assert_eq!(host.log(), ["800x560"]);
    assert_eq!(host.ui.layer_count(), 4);
    assert_eq!(host.hit(400.0, 20.0).map(LayerId::get), Some(1));
    let root = host.hit(400.0, 300.0).unwrap();
    let handle = host.hit(5.0, 45.0).unwrap();
    assert_eq!((root.get(), handle.get()), (3, 4));
    assert!(host.ui.is_within(handle, host.slot));

    // Events reach the app in its own coordinates, with its own IDs.
    let mut event = PointerEvent::new(PointerPhase::Down, 1, 100.0, 140.0, Some(root));
    host.app.pointer(&mut host.ui, &event);
    event.layer = Some(host.slot);
    host.app.pointer(&mut host.ui, &event);
    let gesture = GestureEvent {
        phase: GesturePhase::Changed,
        layer: handle,
        value: 0.5,
        span: 90.0,
    };
    assert!(host.app.gesture(&mut host.ui, &gesture));
    assert_eq!(
        host.log(),
        [
            "pointer 100,100 on Some(1)",
            "pointer 100,100 on None",
            "gesture 0.5 on 2"
        ]
    );

    // Buttons and modifiers pass through, and wheels over the app's layers.
    let right = PointerEvent {
        phase: PointerPhase::ButtonDown,
        button: crate::button::SECONDARY,
        buttons: 4,
        shift: true,
        ..PointerEvent::new(PointerPhase::Down, 1, 100.0, 140.0, Some(root))
    };
    host.app.pointer(&mut host.ui, &right);
    let mut wheel = WheelEvent {
        layer: host.slot,
        x: 100.0,
        y: 140.0,
        delta_x: 0.0,
        delta_y: 3.0,
        delta_mode: DeltaMode::Line,
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };
    assert!(!host.app.wheel(&mut host.ui, &wheel), "the host's layer");
    wheel.layer = root;
    assert!(host.app.wheel(&mut host.ui, &wheel));
    assert_eq!(
        host.log(),
        [
            "pointer 100,100 on Some(1)",
            "button 2 of 4 shift true",
            "wheel 100,100 by 3 Line on 1"
        ]
    );

    // A slot half as wide: the app made its root fit.
    let narrow = rect(0.0, 40.0, 400.0, 560.0);
    host.app.set_frame(&mut host.ui, narrow);
    host.sync();
    assert_eq!(host.hit(600.0, 300.0), Some(host.slot));

    assert!(host.failure.lock().unwrap().is_empty());
    let Host {
        app,
        mut ui,
        mut scene,
        ..
    } = host;
    app.stop(&mut ui);
    scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
    assert_eq!(ui.layer_count(), 2);
    assert_eq!(scene.layer_count(), 2);
}

#[test]
fn a_remote_app_cannot_name_its_hosts_layers() {
    // The slot is the host's layer 2, which the app has not created.
    let remove = operation(Kind::RemoveLayer(v1::RemoveLayer { id: 2 }));
    let mut host = Host::new(vec![vec![remove]]);
    assert_eq!(*host.failure.lock().unwrap(), ["layer 2 does not exist"]);
    // Nothing more is shown, not even what the app sent next.
    assert_eq!(host.ui.layer_count(), 2);
    assert_eq!(host.app.tick_interval(), None);
    host.app.tick(&mut host.ui);
    assert_eq!(host.ui.layer_count(), 2);
}

#[test]
fn children_the_display_would_reject_are_refused() {
    let create = |id| {
        operation(Kind::SetLayer(v1::SetLayer {
            id,
            properties: None,
            children: None,
        }))
    };
    let cycle = vec![
        create(7),
        create(8),
        set_children(7, &[8]),
        set_children(8, &[7]),
    ];
    let host = Host::new(vec![cycle]);
    assert_eq!(
        *host.failure.lock().unwrap(),
        ["invalid children: a layer would be its own ancestor"]
    );

    let twice = vec![create(7), create(8), set_children(7, &[8, 8])];
    let host = Host::new(vec![twice]);
    assert_eq!(
        *host.failure.lock().unwrap(),
        ["invalid children: a layer is listed twice"]
    );

    let host = Host::new(vec![vec![create(0)]]);
    assert_eq!(*host.failure.lock().unwrap(), ["layer 0 does not exist"]);
}

#[test]
fn an_app_that_clears_its_root_leaves_the_slot_empty() {
    let mut host = Host::new(Vec::new());
    let clear = operation(Kind::SetRoot(v1::SetRoot { id: 0 }));
    host.written.lock().unwrap().push_back(message(vec![clear]));
    host.app.tick(&mut host.ui);
    host.sync();
    assert_eq!(host.hit(400.0, 300.0), Some(host.slot));
    // The app's layers are still there, for it to show again.
    assert_eq!(host.ui.layer_count(), 4);
    assert!(host.failure.lock().unwrap().is_empty());
}

fn key(layer: LayerId, key: &str, text: &str) -> KeyEvent {
    KeyEvent {
        phase: KeyPhase::Down,
        layer,
        code: "KeyA".into(),
        key: key.into(),
        shift: false,
        control: false,
        alt: false,
        meta: false,
        repeat: false,
        text: text.into(),
    }
}

fn press(host: &mut Host) {
    let event = PointerEvent::new(PointerPhase::Down, 1, 100.0, 140.0, host.hit(400.0, 300.0));
    host.app.pointer(&mut host.ui, &event);
    host.log();
}

#[test]
fn a_remote_app_asks_its_host_for_the_keyboard_focus() {
    let mut host = Host::new(Vec::new());
    assert_eq!(host.app.keyboard_focus(&host.ui), None);
    press(&mut host);
    // The app asked for its root, the host's third layer, and nothing
    // reaches the display until the host passes it on.
    let root = host.app.keyboard_focus(&host.ui).expect("asked");
    assert_eq!(root.get(), 3);
    host.sync();
    assert_eq!(host.scene.keyboard_focus(), None);
    host.ui.set_keyboard_focus(Some(root));
    host.sync();
    assert_eq!(host.scene.keyboard_focus(), Some(3));

    // Keys reach the app as they were sent, with its own ID for the layer.
    let mut held = key(root, "A", "A");
    (held.shift, held.repeat) = (true, true);
    let mut chord = key(root, "c", "");
    (chord.control, chord.alt, chord.meta) = (true, true, true);
    let mut up = key(root, "ArrowUp", "");
    up.phase = KeyPhase::Up;
    for event in [held, chord, up] {
        assert!(host.app.key(&mut host.ui, &event));
    }
    // A key for a layer of the host's is not the app's.
    assert!(!host.app.key(&mut host.ui, &key(host.slot, "x", "x")));
    assert_eq!(
        host.log(),
        [
            "key Down A 1000 [A] repeat on 1",
            "key Down c 0111 [] on 1",
            "key Up ArrowUp 0000 [] on 1",
        ]
    );

    // The app gives the focus up, and the host hears that too.
    assert!(host.app.key(&mut host.ui, &key(root, "Escape", "")));
    assert_eq!(host.app.keyboard_focus(&host.ui), None);
    assert!(host.failure.lock().unwrap().is_empty());
}

#[test]
fn a_remote_app_cannot_focus_its_hosts_layers() {
    // The slot is the host's layer 2, which the app has not created.
    let focus = |layer_id| operation(Kind::SetKeyboardFocus(v1::SetKeyboardFocus { layer_id }));
    let host = Host::new(vec![vec![focus(2)]]);
    assert_eq!(*host.failure.lock().unwrap(), ["layer 2 does not exist"]);
    assert_eq!(host.app.keyboard_focus(&host.ui), None);

    // Asking for none is always allowed.
    let host = Host::new(vec![vec![focus(0)]]);
    assert!(host.failure.lock().unwrap().is_empty());
}

#[test]
fn a_remote_app_that_is_not_embedded_has_the_focus_it_asks_for() {
    let mut ui = SceneProxy::new();
    let panel: Box<dyn SceneGraphApp> = Box::new(Panel {
        root: None,
        log: Log::default(),
    });
    let link = Loopback {
        session: Session::new(panel),
        written: Written::default(),
        failure: Log::default(),
    };
    let mut remote = RemoteApp::new(link);
    remote.start(&mut ui);
    let event = PointerEvent::new(PointerPhase::Down, 1, 0.0, 0.0, None);
    remote.pointer(&mut ui, &event);
    assert_eq!(ui.keyboard_focus().map(LayerId::get), Some(1));
}

fn capabilities(features: &[&str]) -> Capabilities {
    Capabilities {
        features: features.iter().map(|&name| name.to_owned()).collect(),
        screen_pixels_per_logical_pixel: 2.0,
        screen_pixels_per_inch: None,
        fonts: Vec::new(),
        shortcut_modifier: Default::default(),
        time_zone: None,
        locale: None,
        first_day_of_week: None,
        hour_cycle: None,
        tap_slop: None,
        touch_tap_slop: None,
    }
}

#[test]
fn a_remote_app_hears_the_capabilities_after_the_viewport_and_when_they_change() {
    let mut host = Host::with_capabilities(capabilities(&[feature::KEYS]));
    // The viewport starts the app; the capabilities follow at once.
    assert_eq!(host.log(), ["800x560", "capabilities keys"]);
    let more = capabilities(&[feature::KEYS, feature::TEXT_SIZE_REPORTS]);
    host.ui.set_capabilities(more);
    host.app.capabilities_changed(&mut host.ui);
    assert_eq!(host.log(), ["capabilities keys text-size-reports"]);
    // A host whose display said nothing passes nothing on.
    let mut quiet = Host::new(Vec::new());
    assert_eq!(quiet.log(), ["800x560"]);
    quiet.app.capabilities_changed(&mut quiet.ui);
    assert_eq!(quiet.log(), Vec::<String>::new());
}

#[test]
fn a_remote_app_hears_that_a_soft_keyboard_came_up_and_went_away() {
    let mut host = Host::new(Vec::new());
    host.log();
    let above_keyboard = Rect {
        height: 300.0,
        ..SLOT
    };
    host.ui.set_soft_keyboard(Some(260.0));
    host.app.set_frame(&mut host.ui, above_keyboard);
    assert_eq!(host.log(), ["viewport 800x300 keyboard 260"]);
    // The slot keeps its size, as it may when the keyboard goes: the app
    // is told all the same.
    host.ui.set_soft_keyboard(None);
    host.app.set_frame(&mut host.ui, above_keyboard);
    assert_eq!(host.log(), ["viewport 800x300"]);
    host.app.set_frame(&mut host.ui, above_keyboard);
    assert_eq!(host.log(), Vec::<String>::new());
}

#[test]
fn a_remote_app_hears_the_size_of_its_own_text_only() {
    let mut host = Host::new(Vec::new());
    host.log();
    let root = host.hit(400.0, 300.0).unwrap();
    let size = |layer| TextSizeEvent {
        layer,
        width: 120.5,
        height: 18.0,
        baseline: 14.5,
    };
    // With the app's own ID for its layer.
    assert!(host.app.text_size(&mut host.ui, &size(root)));
    // The host's slot is not the app's.
    assert!(!host.app.text_size(&mut host.ui, &size(host.slot)));
    assert_eq!(host.log(), ["text size 120.5x18 at 14.5 on 1"]);
}

#[test]
fn a_remote_app_hears_its_own_text_fields_and_edits_them() {
    let rich = operation(Kind::SetLayer(v1::SetLayer {
        id: 1,
        properties: Some(v1::LayerProperties {
            text_field: Some(v1::TextField {
                kind: v1::text_field::Kind::Rich.into(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        children: None,
    }));
    let bold = operation(Kind::EditTextField(v1::EditTextField {
        layer_id: 1,
        command: crate::EditCommand::Bold.into(),
    }));
    let mut host = Host::new(vec![vec![rich, bold]]);
    host.log();
    host.app.tick(&mut host.ui);
    host.sync();
    let root = host.hit(400.0, 300.0).unwrap();
    assert_eq!(
        host.scene.take_text_field_commands(),
        [(root.get(), viewwire_display::EditCommand::Bold)]
    );
    let event = |layer, kind| TextFieldEvent {
        layer,
        kind,
        value: "**hi**".into(),
        revision: 3,
        selection: (0, 0),
    };
    host.app
        .text_field(&mut host.ui, &event(root, TextFieldEventKind::Focus));
    // The host leaves the focus where the display put it.
    assert_eq!(host.app.keyboard_focus(&host.ui), Some(root));
    host.app
        .text_field(&mut host.ui, &event(root, TextFieldEventKind::Change));
    assert!(
        !host
            .app
            .text_field(&mut host.ui, &event(host.slot, TextFieldEventKind::Change))
    );
    assert_eq!(
        host.log(),
        [
            "Focus \"**hi**\" at 3 on 1 with focus Some(1)",
            "Change \"**hi**\" at 3 on 1 with focus Some(1)"
        ]
    );
    host.app
        .text_field(&mut host.ui, &event(root, TextFieldEventKind::Blur));
    assert_eq!(host.app.keyboard_focus(&host.ui), None);
}

/// A link that hands over the messages a test queued, as a host that
/// checked them first would.
struct Checked(Written);

impl Link for Checked {
    fn send(&mut self, _message: Vec<u8>) {}

    fn receive(&mut self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().pop_front()
    }

    fn failed(&mut self, error: &RemoteError) {
        panic!("a checked message failed: {error}");
    }
}

/// SplitMix64, for the transactions of the next test, from a fixed seed
/// so that a failure is the same on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    /// One of the remote app's layer IDs: few, so that operations meet
    /// the same layers, and 0, which is invalid.
    fn id(&mut self) -> u32 {
        self.below(9) as u32
    }

    /// One that is never a child, so that a root never has a parent,
    /// which an embedded app's root cannot have yet (see TODO.md).
    fn top(&mut self) -> u32 {
        self.below(3) as u32
    }

    /// One that may be a child.
    fn child(&mut self) -> u32 {
        3 + self.below(6) as u32
    }
}

fn random_operation(random: &mut Random) -> Operation {
    let kind = match random.below(7) {
        0..=2 => Kind::SetLayer(v1::SetLayer {
            id: random.id(),
            properties: Some(v1::LayerProperties {
                frame: Some(v1::Rect {
                    x: random.below(50) as f32,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                }),
                ..Default::default()
            }),
            children: (random.below(2) == 0).then(|| v1::LayerList {
                ids: (0..random.below(4)).map(|_| random.child()).collect(),
            }),
        }),
        3 => Kind::RemoveLayer(v1::RemoveLayer { id: random.id() }),
        4 => Kind::SetRoot(v1::SetRoot { id: random.top() }),
        5 => Kind::SetKeyboardFocus(v1::SetKeyboardFocus {
            layer_id: random.id(),
        }),
        _ => Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: random.id(),
            axis: v1::set_gesture_value::Axis::X.into(),
            start: 0.0,
            end: 10.0,
            bindings: (0..random.below(3))
                .map(|_| v1::GestureBinding {
                    layer_id: random.id(),
                    at_start: None,
                    at_end: None,
                })
                .collect(),
            ..Default::default()
        }),
    };
    operation(kind)
}

/// Whatever a remote app sends that its own display would take, its host's
/// display takes too, once its layers are renamed, and the host's own
/// layers stay as they were: what the launcher service relies on, which
/// checks an app's messages against a scene of the app's own.
#[test]
fn what_an_apps_own_display_takes_its_hosts_display_takes() {
    /// Picked: enough transactions to meet every kind of operation in
    /// many orders, in well under a second.
    const TRANSACTIONS: usize = 2_000;
    let mut ui = SceneProxy::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
    let slot = ui.create_layer(Props::new().frame(SLOT));
    ui.set_children(root, &[slot]);
    ui.set_root(root);
    let queued = Written::default();
    let remote: Box<dyn SceneGraphApp> = Box::new(RemoteApp::new(Checked(queued.clone())));
    let mut app = Embedded::start(remote, &mut ui, slot, SLOT);
    let mut host = Scene::new();
    let mut own = Scene::new();
    let mut random = Random(0x4e30_7e5a);
    let mut taken = 0;
    for step in 0..TRANSACTIONS {
        let operations = (0..random.below(5) + 1)
            .map(|_| random_operation(&mut random))
            .collect();
        let transaction = Transaction { operations };
        if own.apply(&transaction, 0.0).is_err() {
            continue;
        }
        taken += 1;
        let body = app_to_display::Body::Transaction(transaction);
        let bytes = AppToDisplay { body: Some(body) }.encode_to_vec();
        queued.lock().unwrap().push_back(bytes);
        app.tick(&mut ui);
        if let Some(transaction) = ui.take_transaction() {
            host.apply(&transaction, 0.0)
                .unwrap_or_else(|error| panic!("step {step}: {error:?}"));
        }
        // Each of the app's layers is one of the host's, beside the
        // host's root and slot, which are where they were.
        assert_eq!(host.layer_count(), own.layer_count() + 2, "step {step}");
        assert!(ui.exists(root) && ui.exists(slot), "step {step}");
        assert_eq!(host.hit_test(400.0, 20.0, 0.0), Some(root.get()));
    }
    assert!(taken > TRANSACTIONS / 10, "only {taken} were taken");
}
