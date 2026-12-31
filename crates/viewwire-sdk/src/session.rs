use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use prost::Message;
use viewwire_protocol::v1::{
    AppToDisplay, DisplayToApp, Pong, app_to_display, display_to_app, gesture_event, key_event,
    pointer_event::Phase, text_field_event, wheel_event,
};
use viewwire_protocol::{capabilities, keys, pointer, text_field, text_size};

use crate::{
    Capabilities, DeltaMode, GestureEvent, GesturePhase, KeyEvent, KeyPhase, LayerId, PointerEvent,
    PointerPhase, SceneGraphApp, SceneProxy, TextFieldEvent, TextFieldEventKind, TextSizeEvent,
    WheelEvent,
};

/// Why a message from the display was dropped. The session stays usable.
#[derive(Debug)]
pub enum InputError {
    Decode(prost::DecodeError),
    /// A position or size is NaN, infinite, or negative where it must not
    /// be, or a key event, the capabilities, or a text size break a limit
    /// of the protocol. What is named is the field, never its value.
    InvalidValue(&'static str),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::Decode(error) => write!(f, "cannot decode message: {error}"),
            InputError::InvalidValue(what) => write!(f, "invalid {what}"),
        }
    }
}

impl std::error::Error for InputError {}

/// The most pongs that wait to be taken. A ping beyond it is not answered,
/// as if it were lost.
const MAX_PONGS: usize = 8;

/// One app connected to one display, independent of the transport.
///
/// The transport passes each message from the display to
/// [`Session::handle_message`] and sends whatever
/// [`Session::take_message`] returns, until it returns none.
///
/// The session answers the display's pings itself: the app never sees
/// them, and so never forwards them to an app it embeds.
pub struct Session {
    app: Box<dyn SceneGraphApp>,
    ui: SceneProxy,
    started: bool,
    /// The ids of the pings not answered yet, oldest first.
    pongs: VecDeque<u32>,
}

impl Session {
    pub fn new(app: Box<dyn SceneGraphApp>) -> Self {
        Session {
            app,
            ui: SceneProxy::new(),
            started: false,
            pongs: VecDeque::new(),
        }
    }

    /// Lets the app build its initial UI, ideally after the display's first
    /// message, which reports its viewport. Later calls do nothing.
    pub fn start(&mut self) {
        if !self.started {
            self.started = true;
            self.app.start(&mut self.ui);
        }
    }

    /// Decodes, validates, and dispatches one message from the display.
    ///
    /// Everything from the display is untrusted, so an invalid message is
    /// dropped and reported, and the session continues.
    pub fn handle_message(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let message = DisplayToApp::decode(bytes).map_err(InputError::Decode)?;
        match message.body {
            Some(display_to_app::Body::Viewport(viewport)) => {
                let valid = |v: f32| v.is_finite() && v >= 0.0;
                if !valid(viewport.width) || !valid(viewport.height) {
                    return Err(InputError::InvalidValue("viewport size"));
                }
                let size = (viewport.width, viewport.height);
                if !valid(viewport.soft_keyboard_height) {
                    return Err(InputError::InvalidValue("soft keyboard height"));
                }
                let keyboard = viewport
                    .soft_keyboard
                    .then_some(viewport.soft_keyboard_height);
                let changed = self.ui.viewport() != size || self.ui.soft_keyboard() != keyboard;
                self.ui.set_viewport(size.0, size.1);
                self.ui.set_soft_keyboard(keyboard);
                // A display may report the same size again, for example
                // after it reconnects.
                if self.started && changed {
                    self.app.viewport_changed(&mut self.ui);
                }
            }
            Some(display_to_app::Body::Pointer(pointer)) => {
                if !pointer.x.is_finite() || !pointer.y.is_finite() {
                    return Err(InputError::InvalidValue("pointer position"));
                }
                if let Some(what) = pointer::invalid_button(&pointer) {
                    return Err(InputError::InvalidValue(what));
                }
                let phase = match pointer.phase() {
                    Phase::Down => PointerPhase::Down,
                    Phase::Up => PointerPhase::Up,
                    Phase::Cancel => PointerPhase::Cancel,
                    Phase::Move => PointerPhase::Move,
                    Phase::Leave => PointerPhase::Leave,
                    Phase::ButtonDown => PointerPhase::ButtonDown,
                    Phase::ButtonUp => PointerPhase::ButtonUp,
                    // Unknown phases come from a newer display.
                    Phase::Unspecified => return Ok(()),
                };
                if self.started {
                    let event = PointerEvent {
                        phase,
                        pointer_id: pointer.pointer_id,
                        x: pointer.x,
                        y: pointer.y,
                        layer: LayerId::from_wire(pointer.layer_id),
                        button: pointer.button,
                        buttons: pointer.buttons,
                        shift: pointer.shift,
                        control: pointer.control,
                        alt: pointer.alt,
                        meta: pointer.meta,
                    };
                    self.app.pointer(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Gesture(gesture)) => {
                if !(0.0..=1.0).contains(&gesture.value) {
                    return Err(InputError::InvalidValue("gesture value"));
                }
                let phase = match gesture.phase() {
                    gesture_event::Phase::Began => GesturePhase::Began,
                    gesture_event::Phase::Changed => GesturePhase::Changed,
                    gesture_event::Phase::Ended => GesturePhase::Ended,
                    // Unknown phases come from a newer display.
                    gesture_event::Phase::Unspecified => return Ok(()),
                };
                let Some(layer) = LayerId::from_wire(gesture.layer_id) else {
                    return Err(InputError::InvalidValue("gesture layer"));
                };
                if self.started {
                    let event = GestureEvent {
                        phase,
                        layer,
                        value: gesture.value,
                        span: gesture.span,
                    };
                    self.app.gesture(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Key(key)) => {
                if let Some(what) = keys::invalid(&key) {
                    return Err(InputError::InvalidValue(what));
                }
                let phase = match key.phase() {
                    key_event::Phase::Down => KeyPhase::Down,
                    key_event::Phase::Up => KeyPhase::Up,
                    // Unknown phases come from a newer display.
                    key_event::Phase::Unspecified => return Ok(()),
                };
                let Some(layer) = LayerId::from_wire(key.layer_id) else {
                    return Err(InputError::InvalidValue("key layer"));
                };
                if self.started {
                    let event = KeyEvent {
                        phase,
                        layer,
                        code: key.code,
                        key: key.key,
                        shift: key.shift,
                        control: key.control,
                        alt: key.alt,
                        meta: key.meta,
                        repeat: key.repeat,
                        text: key.text,
                    };
                    self.app.key(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Capabilities(message)) => {
                if let Some(what) = capabilities::invalid(&message) {
                    return Err(InputError::InvalidValue(what));
                }
                let capabilities = Capabilities::from_message(message);
                let changed = self.ui.capabilities() != Some(&capabilities);
                self.ui.set_capabilities(capabilities);
                // A display may send the same again, as after a resize.
                if self.started && changed {
                    self.app.capabilities_changed(&mut self.ui);
                }
            }
            Some(display_to_app::Body::TextSize(size)) => {
                if let Some(what) = text_size::invalid(&size) {
                    return Err(InputError::InvalidValue(what));
                }
                let Some(layer) = LayerId::from_wire(size.layer_id) else {
                    return Err(InputError::InvalidValue("text size layer"));
                };
                if self.started {
                    let event = TextSizeEvent {
                        layer,
                        width: size.width,
                        height: size.height,
                        baseline: size.baseline,
                    };
                    self.app.text_size(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::TextField(field)) => {
                if let Some(what) = text_field::invalid(&field) {
                    return Err(InputError::InvalidValue(what));
                }
                let kind = match field.kind() {
                    text_field_event::Kind::Change => TextFieldEventKind::Change,
                    text_field_event::Kind::Focus => TextFieldEventKind::Focus,
                    text_field_event::Kind::Blur => TextFieldEventKind::Blur,
                    text_field_event::Kind::Submit => TextFieldEventKind::Submit,
                    // Unknown kinds come from a newer display.
                    text_field_event::Kind::Unspecified => return Ok(()),
                };
                let Some(layer) = LayerId::from_wire(field.layer_id) else {
                    return Err(InputError::InvalidValue("text field layer"));
                };
                match kind {
                    TextFieldEventKind::Focus => self.ui.text_field_focused(layer, true),
                    TextFieldEventKind::Blur => self.ui.text_field_focused(layer, false),
                    _ => {}
                }
                if self.started {
                    let event = TextFieldEvent {
                        layer,
                        kind,
                        value: field.value,
                        revision: field.revision,
                        selection: (field.selection_start, field.selection_end),
                    };
                    self.app.text_field(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Wheel(wheel)) => {
                if let Some(what) = pointer::invalid_wheel(&wheel) {
                    return Err(InputError::InvalidValue(what));
                }
                let Some(layer) = LayerId::from_wire(wheel.layer_id) else {
                    return Err(InputError::InvalidValue("wheel layer"));
                };
                // An unknown unit comes from a newer display, and an app
                // cannot scroll by it.
                let delta_mode = match wheel_event::DeltaMode::try_from(wheel.delta_mode) {
                    Ok(wheel_event::DeltaMode::Pixel) => DeltaMode::Pixel,
                    Ok(wheel_event::DeltaMode::Line) => DeltaMode::Line,
                    Ok(wheel_event::DeltaMode::Page) => DeltaMode::Page,
                    Err(_) => return Ok(()),
                };
                if self.started {
                    let event = WheelEvent {
                        layer,
                        x: wheel.x,
                        y: wheel.y,
                        delta_x: wheel.delta_x,
                        delta_y: wheel.delta_y,
                        delta_mode,
                        shift: wheel.shift,
                        control: wheel.control,
                        alt: wheel.alt,
                        meta: wheel.meta,
                    };
                    self.app.wheel(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Ping(ping)) => {
                // Answered before the app starts too.
                if self.pongs.len() < MAX_PONGS {
                    self.pongs.push_back(ping.id);
                }
            }
            // A message from a newer display.
            None => {}
        }
        Ok(())
    }

    /// Advances the app's timer. Call it every [`Session::tick_interval`].
    pub fn tick(&mut self) {
        if self.started {
            self.app.tick(&mut self.ui);
        }
    }

    pub fn tick_interval(&self) -> Option<Duration> {
        self.app.tick_interval()
    }

    /// The next encoded message to send to the display: the answer to a
    /// ping first, then a transaction if the app changed anything. Call it
    /// until it returns none.
    pub fn take_message(&mut self) -> Option<Vec<u8>> {
        if let Some(id) = self.pongs.pop_front() {
            let message = AppToDisplay {
                body: Some(app_to_display::Body::Pong(Pong { id })),
            };
            return Some(message.encode_to_vec());
        }
        let transaction = self.ui.take_transaction()?;
        let message = AppToDisplay {
            body: Some(app_to_display::Body::Transaction(transaction)),
        };
        Some(message.encode_to_vec())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use viewwire_protocol::v1::{self, Viewport};

    use super::*;
    use crate::{Props, rect};

    /// Records what it receives.
    struct Recorder(Arc<Mutex<Vec<String>>>);

    impl SceneGraphApp for Recorder {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (w, h) = ui.viewport();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, w, h)));
            ui.set_root(root);
            self.0.lock().unwrap().push(format!("start {w}x{h}"));
        }
        fn viewport_changed(&mut self, ui: &mut SceneProxy) {
            let (w, h) = ui.viewport();
            let keyboard = match ui.soft_keyboard() {
                Some(height) => format!(" keyboard {height}"),
                None => String::new(),
            };
            self.0
                .lock()
                .unwrap()
                .push(format!("viewport {w}x{h}{keyboard}"));
        }
        fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{:?} {:?}", event.phase, event.layer));
        }
        fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
            self.0.lock().unwrap().push(format!(
                "{:?} {:?} {}",
                event.phase, event.layer, event.value
            ));
        }
        fn wheel(&mut self, _ui: &mut SceneProxy, event: &WheelEvent) {
            let WheelEvent {
                layer,
                delta_x,
                delta_y,
                delta_mode,
                control,
                ..
            } = event;
            let line = format!("wheel {layer:?} {delta_x} {delta_y} {delta_mode:?} {control}");
            self.0.lock().unwrap().push(line);
        }
        fn key(&mut self, _ui: &mut SceneProxy, event: &KeyEvent) {
            let KeyEvent {
                phase,
                layer,
                code,
                key,
                text,
                ..
            } = event;
            let flags = [
                event.shift,
                event.control,
                event.alt,
                event.meta,
                event.repeat,
            ];
            let flags = flags.map(|flag| if flag { "1" } else { "0" }).concat();
            let line = format!("{phase:?} {layer:?} {code} {key} {flags} [{text}]");
            self.0.lock().unwrap().push(line);
        }
    }

    impl Recorder {
        fn line(&self, line: String) {
            self.0.lock().unwrap().push(line);
        }
    }

    /// What a recorder hears of capabilities and text sizes.
    struct Measured(Recorder);

    impl SceneGraphApp for Measured {
        fn start(&mut self, ui: &mut SceneProxy) {
            let features = ui.capabilities().map(|c| c.features.join(","));
            self.0.line(format!("start {features:?}"));
        }
        fn capabilities_changed(&mut self, ui: &mut SceneProxy) {
            let capabilities = ui.capabilities().expect("told");
            let monospace = capabilities.font("monospace").map(|f| f.zero_advance);
            let line = format!(
                "capabilities {} x{} {:?} {monospace:?}",
                capabilities.features.join(","),
                capabilities.screen_pixels_per_logical_pixel,
                capabilities.screen_pixels_per_inch,
            );
            self.0.line(line);
        }
        fn text_size(&mut self, _ui: &mut SceneProxy, event: &TextSizeEvent) {
            let TextSizeEvent {
                layer,
                width,
                height,
                baseline,
            } = event;
            self.0
                .line(format!("text {layer:?} {width}x{height} {baseline}"));
        }
    }

    fn measured() -> (Session, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app: Box<dyn SceneGraphApp> = Box::new(Measured(Recorder(log.clone())));
        (Session::new(app), log)
    }

    fn capabilities(features: &[&str], ppi: Option<f32>) -> Vec<u8> {
        let monospace = v1::FontMetrics {
            family: "monospace".into(),
            zero_advance: 0.6,
            ascent: 0.9,
            descent: 0.25,
            line_height: 1.15,
        };
        let capabilities = v1::Capabilities {
            features: features.iter().map(|&name| name.to_owned()).collect(),
            screen_pixels_per_logical_pixel: 2.0,
            screen_pixels_per_inch: ppi,
            fonts: vec![monospace],
            ..Default::default()
        };
        DisplayToApp {
            body: Some(display_to_app::Body::Capabilities(capabilities)),
        }
        .encode_to_vec()
    }

    fn text_size(layer_id: u32, width: f32, height: f32, baseline: f32) -> Vec<u8> {
        let size = v1::TextSizeEvent {
            layer_id,
            width,
            height,
            baseline,
        };
        DisplayToApp {
            body: Some(display_to_app::Body::TextSize(size)),
        }
        .encode_to_vec()
    }

    #[test]
    fn capabilities_are_kept_and_changes_dispatched() {
        let (mut session, log) = measured();
        // Before the start, they are there for it.
        session
            .handle_message(&capabilities(&["keys"], None))
            .unwrap();
        session.start();
        // The same again is no change; another density is.
        session
            .handle_message(&capabilities(&["keys"], None))
            .unwrap();
        session
            .handle_message(&capabilities(&["keys", "fixed-pitch-text"], Some(220.0)))
            .unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            [
                "start Some(\"keys\")",
                "capabilities keys,fixed-pitch-text x2 Some(220.0) Some(0.6)",
            ]
        );
    }

    #[test]
    fn capabilities_that_break_a_limit_are_dropped() {
        let (mut session, log) = measured();
        session.start();
        for (invalid, what) in [
            (capabilities(&["Keys"], None), "invalid capability features"),
            (
                capabilities(&["keys", "keys"], None),
                "invalid capability features",
            ),
            (
                capabilities(&[], Some(0.0)),
                "invalid screen pixels per inch",
            ),
        ] {
            let error = session.handle_message(&invalid).unwrap_err();
            assert_eq!(error.to_string(), what);
        }
        assert_eq!(*log.lock().unwrap(), ["start None"]);
    }

    #[test]
    fn text_sizes_are_dispatched_after_start_and_checked() {
        let (mut session, log) = measured();
        session
            .handle_message(&text_size(3, 1.0, 1.0, 1.0))
            .unwrap();
        session.start();
        session
            .handle_message(&text_size(3, 120.5, 18.0, 14.5))
            .unwrap();
        for (invalid, what) in [
            (
                text_size(0, 1.0, 1.0, 1.0),
                "invalid text size without a layer",
            ),
            (text_size(3, f32::NAN, 1.0, 1.0), "invalid text size"),
            (text_size(3, 1.0, 10.0, 11.0), "invalid text baseline"),
        ] {
            let error = session.handle_message(&invalid).unwrap_err();
            assert_eq!(error.to_string(), what);
        }
        assert_eq!(
            *log.lock().unwrap(),
            ["start None", "text LayerId(3) 120.5x18 14.5"]
        );
    }

    fn session() -> (Session, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app: Box<dyn SceneGraphApp> = Box::new(Recorder(log.clone()));
        (Session::new(app), log)
    }

    fn viewport(width: f32, height: f32) -> Vec<u8> {
        viewport_with_keyboard(width, height, None)
    }

    fn viewport_with_keyboard(width: f32, height: f32, keyboard: Option<f32>) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Viewport(Viewport {
                width,
                height,
                soft_keyboard: keyboard.is_some(),
                soft_keyboard_height: keyboard.unwrap_or(0.0),
            })),
        }
        .encode_to_vec()
    }

    fn pointer(phase: Phase, x: f32, layer_id: u32) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Pointer(v1::PointerEvent {
                phase: phase.into(),
                pointer_id: 1,
                x,
                y: 0.0,
                layer_id,
                ..Default::default()
            })),
        }
        .encode_to_vec()
    }

    #[test]
    fn start_sees_the_reported_viewport() {
        let (mut session, log) = session();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        assert_eq!(*log.lock().unwrap(), vec!["start 320x480"]);
        let bytes = session.take_message().expect("initial transaction");
        assert!(AppToDisplay::decode(bytes.as_slice()).is_ok());
        assert!(session.take_message().is_none());
    }

    #[test]
    fn the_same_viewport_again_is_not_a_change() {
        let (mut session, log) = session();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.handle_message(&viewport(640.0, 480.0)).unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            vec!["start 320x480", "viewport 640x480"]
        );
    }

    #[test]
    fn a_soft_keyboard_shown_or_hidden_is_a_change_of_the_viewport() {
        let (mut session, log) = session();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        session
            .handle_message(&viewport_with_keyboard(320.0, 200.0, Some(280.0)))
            .unwrap();
        // The same size, with the keyboard gone: still a change.
        session
            .handle_message(&viewport_with_keyboard(320.0, 200.0, None))
            .unwrap();
        // A height that is no height is refused.
        assert!(
            session
                .handle_message(&viewport_with_keyboard(320.0, 200.0, Some(f32::NAN)))
                .is_err()
        );
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                "start 320x480",
                "viewport 320x200 keyboard 280",
                "viewport 320x200"
            ]
        );
    }

    #[test]
    fn dispatches_viewport_changes_and_pointers_after_start() {
        let (mut session, log) = session();
        session
            .handle_message(&pointer(Phase::Down, 0.0, 1))
            .unwrap();
        session.start();
        session.handle_message(&viewport(100.0, 50.0)).unwrap();
        session.handle_message(&pointer(Phase::Up, 0.0, 0)).unwrap();
        session
            .handle_message(&pointer(Phase::Move, 0.0, 1))
            .unwrap();
        session
            .handle_message(&pointer(Phase::Leave, 0.0, 0))
            .unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                "start 800x600",
                "viewport 100x50",
                "Up None",
                "Move Some(LayerId(1))",
                "Leave None"
            ]
        );
    }

    #[test]
    fn rejects_invalid_input_and_keeps_going() {
        let (mut session, log) = session();
        session.start();
        assert!(matches!(
            session.handle_message(&[0xff, 0xff, 0xff]),
            Err(InputError::Decode(_))
        ));
        assert!(matches!(
            session.handle_message(&viewport(f32::NAN, 1.0)),
            Err(InputError::InvalidValue(_))
        ));
        assert!(matches!(
            session.handle_message(&pointer(Phase::Down, f32::INFINITY, 1)),
            Err(InputError::InvalidValue(_))
        ));
        session
            .handle_message(&pointer(Phase::Down, 1.0, 1))
            .unwrap();
        assert_eq!(log.lock().unwrap().last().unwrap(), "Down Some(LayerId(1))");
    }

    fn message(body: display_to_app::Body) -> Vec<u8> {
        DisplayToApp { body: Some(body) }.encode_to_vec()
    }

    #[test]
    fn dispatches_buttons_and_modifiers() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        struct Buttons(Arc<Mutex<Vec<PointerEvent>>>);
        impl SceneGraphApp for Buttons {
            fn start(&mut self, _ui: &mut SceneProxy) {}
            fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
                self.0.lock().unwrap().push(*event);
            }
        }
        let mut session = Session::new(Box::new(Buttons(heard.clone())));
        session.start();
        let right = v1::PointerEvent {
            phase: Phase::ButtonDown.into(),
            pointer_id: 1,
            layer_id: 1,
            button: crate::button::SECONDARY,
            buttons: 1 << crate::button::SECONDARY,
            shift: true,
            meta: true,
            ..Default::default()
        };
        session
            .handle_message(&message(display_to_app::Body::Pointer(right)))
            .unwrap();
        let event = heard.lock().unwrap()[0];
        assert_eq!(event.phase, PointerPhase::ButtonDown);
        assert_eq!((event.button, event.buttons), (2, 4));
        assert!(event.shift && event.meta && !event.control && !event.alt);
        // A button with a phase that has none, or one past the last.
        for invalid in [
            v1::PointerEvent {
                phase: Phase::Move.into(),
                button: 2,
                ..right
            },
            v1::PointerEvent {
                phase: Phase::ButtonDown.into(),
                button: 0,
                ..right
            },
            v1::PointerEvent {
                button: 32,
                ..right
            },
        ] {
            assert_eq!(
                session
                    .handle_message(&message(display_to_app::Body::Pointer(invalid)))
                    .unwrap_err()
                    .to_string(),
                InputError::InvalidValue("pointer button").to_string()
            );
        }
        assert_eq!(heard.lock().unwrap().len(), 1);
    }

    fn wheel(delta_y: f32, delta_mode: i32, layer_id: u32) -> Vec<u8> {
        message(display_to_app::Body::Wheel(v1::WheelEvent {
            layer_id,
            x: 10.0,
            y: 20.0,
            delta_y,
            delta_mode,
            control: delta_mode == 1,
            ..Default::default()
        }))
    }

    fn field(kind: i32, layer_id: u32, start: u32) -> Vec<u8> {
        message(display_to_app::Body::TextField(v1::TextFieldEvent {
            layer_id,
            kind,
            value: "héllo".into(),
            revision: 7,
            selection_start: start,
            selection_end: 5,
        }))
    }

    #[test]
    fn dispatches_text_field_events_and_follows_the_focus() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        struct Field(Arc<Mutex<Vec<String>>>);
        impl SceneGraphApp for Field {
            fn start(&mut self, ui: &mut SceneProxy) {
                let root = ui.create_layer(Props::new());
                ui.set_root(root);
            }
            fn text_field(&mut self, ui: &mut SceneProxy, event: &TextFieldEvent) {
                let focus = ui.keyboard_focus().map(LayerId::get);
                self.0.lock().unwrap().push(format!(
                    "{:?} {} {} {:?} {focus:?}",
                    event.kind, event.value, event.revision, event.selection
                ));
            }
        }
        let mut session = Session::new(Box::new(Field(heard.clone())));
        session.start();
        session.handle_message(&field(2, 1, 5)).unwrap();
        session.handle_message(&field(1, 1, 1)).unwrap();
        // A kind from a newer display.
        session.handle_message(&field(9, 1, 1)).unwrap();
        session.handle_message(&field(3, 1, 5)).unwrap();
        for (invalid, what) in [
            (field(1, 0, 0), "text field layer"),
            (field(1, 1, 6), "text field selection"),
        ] {
            assert_eq!(
                session.handle_message(&invalid).unwrap_err().to_string(),
                InputError::InvalidValue(what).to_string()
            );
        }
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "Focus héllo 7 (5, 5) Some(1)",
                "Change héllo 7 (1, 5) Some(1)",
                "Blur héllo 7 (5, 5) None"
            ]
        );
    }

    #[test]
    fn dispatches_wheels_and_rejects_invalid_ones() {
        let (mut session, log) = session();
        // Not before the app started.
        session.handle_message(&wheel(1.0, 0, 1)).unwrap();
        session.start();
        session.handle_message(&wheel(-12.5, 0, 1)).unwrap();
        session.handle_message(&wheel(3.0, 1, 2)).unwrap();
        // A unit from a newer display.
        session.handle_message(&wheel(3.0, 9, 2)).unwrap();
        for (invalid, what) in [
            (wheel(1.0, 0, 0), "wheel without a layer"),
            (wheel(f32::NAN, 0, 1), "wheel delta"),
            (wheel(2e6, 0, 1), "wheel delta"),
        ] {
            assert_eq!(
                session.handle_message(&invalid).unwrap_err().to_string(),
                InputError::InvalidValue(what).to_string()
            );
        }
        let log = log.lock().unwrap();
        let wheels: Vec<_> = log.iter().filter(|l| l.starts_with("wheel")).collect();
        assert_eq!(
            wheels,
            [
                "wheel LayerId(1) 0 -12.5 Pixel false",
                "wheel LayerId(2) 0 3 Line true"
            ]
        );
    }

    fn gesture(phase: gesture_event::Phase, layer_id: u32, value: f32) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Gesture(v1::GestureEvent {
                phase: phase.into(),
                layer_id,
                value,
                span: 100.0,
            })),
        }
        .encode_to_vec()
    }

    #[test]
    fn dispatches_gestures_and_rejects_invalid_ones() {
        let (mut session, log) = session();
        session.start();
        use gesture_event::Phase as G;
        session.handle_message(&gesture(G::Began, 1, 0.25)).unwrap();
        session.handle_message(&gesture(G::Ended, 1, 1.0)).unwrap();
        session
            .handle_message(&gesture(G::Unspecified, 1, 0.5))
            .unwrap();
        for invalid in [
            gesture(G::Changed, 1, 1.5),
            gesture(G::Changed, 1, f32::NAN),
        ] {
            assert_eq!(
                session.handle_message(&invalid).unwrap_err().to_string(),
                InputError::InvalidValue("gesture value").to_string()
            );
        }
        assert!(
            session
                .handle_message(&gesture(G::Changed, 0, 0.5))
                .is_err()
        );
        assert_eq!(
            log.lock().unwrap()[1..],
            ["Began LayerId(1) 0.25", "Ended LayerId(1) 1"]
        );
    }

    fn key(phase: key_event::Phase, key: &str, text: &str) -> v1::KeyEvent {
        v1::KeyEvent {
            phase: phase.into(),
            layer_id: 3,
            code: "KeyA".into(),
            key: key.into(),
            text: text.into(),
            ..Default::default()
        }
    }

    fn key_message(event: v1::KeyEvent) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Key(event)),
        }
        .encode_to_vec()
    }

    #[test]
    fn dispatches_keys_as_they_were_sent() {
        use key_event::Phase as K;
        let (mut session, log) = session();
        // Before the app has started, a key is dropped.
        session
            .handle_message(&key_message(key(K::Down, "a", "a")))
            .unwrap();
        session.start();
        let mut held = key(K::Down, "A", "A");
        (held.shift, held.repeat) = (true, true);
        let mut chord = key(K::Down, "c", "");
        (chord.control, chord.alt, chord.meta) = (true, true, true);
        for event in [held, chord, key(K::Up, "ArrowUp", "")] {
            session.handle_message(&key_message(event)).unwrap();
        }
        // A phase from a newer display is ignored.
        session
            .handle_message(&key_message(key(K::Unspecified, "a", "")))
            .unwrap();
        assert_eq!(
            log.lock().unwrap()[1..],
            [
                "Down LayerId(3) KeyA A 10001 [A]",
                "Down LayerId(3) KeyA c 01110 []",
                "Up LayerId(3) KeyA ArrowUp 00000 []",
            ]
        );
    }

    #[test]
    fn drops_keys_that_break_a_limit_without_quoting_them() {
        use key_event::Phase as K;
        let (mut session, log) = session();
        session.start();
        let mut no_layer = key(K::Down, "a", "a");
        no_layer.layer_id = 0;
        let mut odd_code = key(K::Down, "a", "a");
        odd_code.code = "Key A".into();
        for (invalid, what) in [
            (no_layer, "invalid key layer"),
            (odd_code, "invalid key code"),
            (key(K::Down, "", ""), "invalid key value"),
            (key(K::Down, &"k".repeat(65), ""), "invalid key value"),
            (key(K::Down, "Enter", "\r"), "invalid key text"),
            (key(K::Down, "s", &"secret".repeat(11)), "invalid key text"),
            (key(K::Up, "a", "a"), "invalid key up with text or repeat"),
        ] {
            let error = session.handle_message(&key_message(invalid)).unwrap_err();
            assert_eq!(error.to_string(), what);
            assert!(!format!("{error:?}").contains("secret"));
        }
        assert_eq!(log.lock().unwrap().len(), 1, "only the start");
    }

    #[test]
    fn a_key_event_is_debug_printed_without_what_was_typed() {
        let event = KeyEvent {
            phase: KeyPhase::Down,
            layer: LayerId::from_wire(3).unwrap(),
            code: "KeyS".into(),
            key: "s".into(),
            shift: false,
            control: false,
            alt: false,
            meta: false,
            repeat: false,
            text: "s".into(),
        };
        assert_eq!(
            format!("{event:?}"),
            "KeyEvent { phase: Down, layer: LayerId(3), .. }"
        );
    }

    #[test]
    fn ignores_unknown_phases() {
        let (mut session, log) = session();
        session.start();
        session
            .handle_message(&pointer(Phase::Unspecified, 0.0, 1))
            .unwrap();
        assert_eq!(log.lock().unwrap().len(), 1);
    }

    fn ping(id: u32) -> Vec<u8> {
        message(display_to_app::Body::Ping(v1::Ping { id }))
    }

    fn pong_id(bytes: &[u8]) -> Option<u32> {
        match AppToDisplay::decode(bytes).unwrap().body {
            Some(app_to_display::Body::Pong(pong)) => Some(pong.id),
            _ => None,
        }
    }

    #[test]
    fn answers_pings_itself_ahead_of_transactions() {
        let (mut session, log) = session();
        // Before the app starts too.
        session.handle_message(&ping(7)).unwrap();
        assert_eq!(pong_id(&session.take_message().unwrap()), Some(7));
        assert!(session.take_message().is_none());

        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        session.handle_message(&ping(8)).unwrap();
        session.handle_message(&ping(9)).unwrap();
        assert_eq!(pong_id(&session.take_message().unwrap()), Some(8));
        assert_eq!(pong_id(&session.take_message().unwrap()), Some(9));
        assert_eq!(pong_id(&session.take_message().unwrap()), None);
        assert!(session.take_message().is_none());
        // The app never sees a ping, so it cannot forward one to an app
        // it embeds.
        assert_eq!(*log.lock().unwrap(), vec!["start 320x480"]);
    }

    #[test]
    fn bounds_the_pongs_that_wait() {
        let (mut session, _) = session();
        for id in 0..MAX_PONGS as u32 + 5 {
            session.handle_message(&ping(id)).unwrap();
        }
        let mut answered = Vec::new();
        while let Some(bytes) = session.take_message() {
            answered.push(pong_id(&bytes).unwrap());
        }
        assert_eq!(answered, (0..MAX_PONGS as u32).collect::<Vec<_>>());
    }
}
