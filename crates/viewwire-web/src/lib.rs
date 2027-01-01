//! The ViewWire web display.
//!
//! Connects to the app over a WebSocket at `/ws` on the page's own host,
//! applies the transactions it receives to a [`Scene`], and draws the scene
//! into the canvas with ID `viewwire`, with WebGPU or WebGL 2, on every
//! animation frame in which something changed, always at the same number of
//! device pixels per logical pixel, 3 on a phone and 2 elsewhere (see [`scale`]), and keeps the browser from zooming the
//! page (see [`zoom`]). Reports the canvas size, what the display has and
//! the size of text that asks for it (see [`fonts`]), and
//! pointer presses of every button and movement back to the app, with the
//! modifiers, movement at most once per pointer for each frame, wheels
//! over layers that ask for them, added up for each frame (see
//! [`wheels`]), and keys while a layer has the keyboard focus
//! (see [`keys`]). Text fields are edited by the browser's own controls,
//! placed over their layers (see [`fields`]); a tap with a finger where
//! keys go brings up the on-screen keyboard for the app's keys (see
//! [`onscreen`]). The page's query string is passed on to
//! the WebSocket URL, so that the server can use it, for example to choose
//! an app.

mod blocks;
mod build;
mod debug;
mod fields;
mod fonts;
mod held;
mod keys;
mod links;
mod locale;
mod markdown;
mod moves;
mod onscreen;
mod presses;
mod renderer;
mod rich;
mod scale;
mod shortcuts;
mod tidy;
mod unfocused;
mod viewport_probe;
mod wheels;
mod zoom;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use prost::Message;
use viewwire_display::input_thresholds::{TAP_SLOP, TOUCH_TAP_SLOP};
use viewwire_display::{DrawCommand, GesturePhase, PointerPhase, RoundTrips, Scene};
use viewwire_protocol::v1::{
    AppToDisplay, Capabilities, DisplayToApp, GestureEvent as GestureMessage,
    KeyEvent as KeyMessage, Ping, PointerEvent as PointerMessage, TextFieldEvent, Viewport,
    app_to_display, display_to_app, gesture_event, key_event, operation, pointer_event::Phase,
    text_field_event, wheel_event::DeltaMode,
};
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, BinaryType, CloseEvent, HtmlCanvasElement, KeyboardEvent,
    MessageEvent, MouseEvent, PointerEvent, WebSocket, WheelEvent, Window,
};

use debug::{DebugInfo, FrameCounter, Traffic};
use fields::{FieldEvent, Fields};
use fonts::Fonts;
use held::{HeldKey, HeldKeys};
use moves::{Modifiers, Move, PendingMoves};
use onscreen::{OnScreenKeyboard, TypedKey};
use presses::{Presses, buttons_from_web};
use renderer::Renderer;
use viewport_probe::ViewportProbe;
use wheels::{PendingWheel, Wheel};

/// CSS pixels that a wheel which counts in lines scrolls per line.
const WHEEL_LINE: f64 = 40.0;
/// CSS pixels that a wheel which counts in pages scrolls per page.
const WHEEL_PAGE: f64 = 800.0;

const CANVAS_ID: &str = "viewwire";
const STATUS_ID: &str = "viewwire-status";
/// The message shown over the scene while the connection is lost.
const OFFLINE_ID: &str = "viewwire-offline";
const OFFLINE_MESSAGE: &str = "Connection lost. Trying to reconnect\u{2026}";
const DEBUG_ID: &str = "viewwire-debug";
const RECONNECT_DELAY_MS: i32 = 1000;
/// While more than this many bytes wait to be sent, pointer movement is held
/// back, so that a slow connection does not queue stale positions.
const MOVE_BACKLOG_BYTES: u32 = 4096;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    // Setting up WebGPU waits for the browser, so the display starts
    // asynchronously.
    js_sys::futures::spawn_local(async {
        if let Err(error) = run().await {
            set_status(&format!(
                "Cannot start the display: {}",
                renderer::describe(&error)
            ));
            web_sys::console::error_1(&error);
        }
    });
}

async fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let canvas: HtmlCanvasElement = window
        .document()
        .ok_or("no document")?
        .get_element_by_id(CANVAS_ID)
        .ok_or("no canvas element with ID viewwire")?
        .dyn_into()?;

    let choice = renderer_choice(&window);
    let scale = scale::detect(&window);
    let renderer = Renderer::new(canvas.clone(), choice.as_deref(), scale).await?;
    web_sys::console::info_1(&format!("ViewWire: display build {}", build::name()).into());
    web_sys::console::info_1(&format!("ViewWire: drawing with {}", renderer.api()).into());

    let document = window.document().ok_or("no document")?;
    let shortcut_modifier = keys::shortcut_modifier(&platform(&window));
    let mac = shortcut_modifier == viewwire_protocol::v1::capabilities::ShortcutModifier::Meta;
    let display = Rc::new(RefCell::new(WebDisplay {
        renderer,
        scene: Scene::new(),
        draw_list: Vec::new(),
        dirty: true,
        animating: false,
        connection: None,
        frame_counter: FrameCounter::default(),
        traffic: Traffic::default(),
        round_trips: RoundTrips::default(),
        sent_since_frame: Cell::new(false),
        moves: PendingMoves::default(),
        presses: Presses::default(),
        pending_wheel: PendingWheel::default(),
        fonts: Fonts::new(scale)?,
        shortcut_modifier,
        capabilities: None,
        fields: Fields::new(&document, &canvas, mac)?,
        onscreen: OnScreenKeyboard::new(&document, &canvas)?,
        tap: None,
        tap_decision: None,
        link_press: None,
        link_to_open: None,
        held: HeldKeys::default(),
        canvas: canvas.clone(),
        viewport_probe: ViewportProbe::new(&window)?,
    }));
    {
        let display_for_typing = display.clone();
        display.borrow().onscreen.listen(move |typed| {
            display_for_typing.borrow_mut().typed(&typed);
        })?;
    }

    listen_for_pointers(&canvas, &display)?;
    listen_for_keys(&window, &display)?;
    zoom::block(&window)?;
    let url = websocket_url(&window)?;
    connect(&display, url)?;
    run_frame_loop(display)
}

struct WebDisplay {
    renderer: Renderer,
    scene: Scene,
    draw_list: Vec<DrawCommand>,
    /// The scene changed since it was last drawn.
    dirty: bool,
    /// An animation was running at the last draw, so the next frame must be
    /// drawn too.
    animating: bool,
    connection: Option<Connection>,
    frame_counter: FrameCounter,
    traffic: Traffic,
    /// The pings sent on this connection and the round trips they measured.
    round_trips: RoundTrips,
    /// A message other than a ping was sent since the last frame, so the
    /// radio of a mobile network is on and a ping may ride along.
    sent_since_frame: Cell<bool>,
    /// Pointer movement not reported yet.
    moves: PendingMoves,
    /// The buttons each pointer holds.
    presses: Presses,
    /// Turns of a wheel not reported yet.
    pending_wheel: PendingWheel,
    fonts: Fonts,
    /// The modifier of the platform's shortcuts, which the capabilities
    /// carry.
    shortcut_modifier: viewwire_protocol::v1::capabilities::ShortcutModifier,
    /// The capabilities last sent on this connection.
    capabilities: Option<Capabilities>,
    /// The browser's controls that edit the text fields.
    fields: Fields,
    /// The hidden control that brings up the on-screen keyboard.
    onscreen: OnScreenKeyboard,
    /// Where a finger or a pen that may tap went down: its pointer, and
    /// the place in CSS pixels.
    tap: Option<(i32, f64, f64)>,
    /// What a finger's tap decided for the on-screen keyboard, to be done
    /// in the `touchend` that follows its `pointerup`: iOS's Safari brings
    /// the keyboard up for a focus given in the handler of a touch event,
    /// and a `pointerup` was not enough on an iPad.
    tap_decision: Option<bool>,
    /// The press of the primary button that went down on a link, if
    /// one did and has not come up.
    link_press: Option<links::LinkPress>,
    /// The link that a finger's tap decided to open, in the `touchend`
    /// that follows its `pointerup`, as `tap_decision`.
    link_to_open: Option<std::sync::Arc<str>>,
    /// Keys typed after a press while no layer takes them, until the app
    /// focuses one (see [`held`]).
    held: HeldKeys,
    canvas: HtmlCanvasElement,
    /// The viewport diagnostic, off by default.
    viewport_probe: ViewportProbe,
}

impl WebDisplay {
    fn handle_message(&mut self, bytes: &[u8]) {
        self.traffic.received(bytes.len());
        let message = match AppToDisplay::decode(bytes) {
            Ok(message) => message,
            Err(error) => {
                warn(&format!("cannot decode message: {error}"));
                return;
            }
        };
        match message.body {
            Some(app_to_display::Body::Transaction(transaction)) => {
                // A field's control may have lost the focus, to a press,
                // since the last frame. The app's request for the focus
                // came after, and must not be undone at the next frame by
                // the blur: the scene hears of the blur first.
                let focuses = transaction.operations.iter().any(|operation| {
                    matches!(operation.kind, Some(operation::Kind::SetKeyboardFocus(_)))
                });
                if focuses {
                    self.send_field_events();
                }
                match self.scene.apply(&transaction, now()) {
                    Ok(()) => self.dirty = true,
                    Err(error) => warn(&format!("rejected transaction: {error}")),
                }
                // The app's answer to the presses: the keys typed since
                // follow the commands that came with it (see `held`).
                if focuses {
                    self.held.answered();
                }
            }
            // A pong for no ping that waits is ignored.
            Some(app_to_display::Body::Pong(pong)) => {
                self.round_trips.pong(pong.id, now());
            }
            // A message from a newer protocol version.
            None => {}
        }
    }

    fn connected(&self) -> bool {
        self.connection
            .as_ref()
            .is_some_and(|connection| connection.socket.ready_state() == WebSocket::OPEN)
    }

    /// Sends a ping if one is due, to measure the round-trip time: the
    /// first of a connection on its own, and after it only in a frame in
    /// which another message was sent, never on an idle connection, to
    /// spare the radio and the data of a mobile network
    /// (`viewwire_display::round_trip` says why).
    fn send_ping(&mut self, now: f64) {
        let piggyback = self.sent_since_frame.replace(false);
        if !self.connected() {
            return;
        }
        if let Some(id) = self.round_trips.ping_due(now, piggyback) {
            self.send(display_to_app::Body::Ping(Ping { id }));
        }
    }

    /// Sends a message to the app if the connection is open; otherwise the
    /// message is dropped. Returns whether it was sent.
    fn send(&self, body: display_to_app::Body) -> bool {
        let Some(connection) = &self.connection else {
            return false;
        };
        if connection.socket.ready_state() != WebSocket::OPEN {
            return false;
        }
        if !matches!(body, display_to_app::Body::Ping(_)) {
            self.sent_since_frame.set(true);
        }
        let bytes = DisplayToApp { body: Some(body) }.encode_to_vec();
        match connection.socket.send_with_u8_array(&bytes) {
            Ok(()) => {
                self.traffic.sent(bytes.len());
                true
            }
            Err(error) => {
                warn(&format!("cannot send message: {error:?}"));
                false
            }
        }
    }

    /// Reports a key to the app if a layer has the keyboard focus and the
    /// key is not one the browser keeps. Returns whether it was sent: only
    /// then is the key the app's, and its default action cancelled.
    ///
    /// What was typed is never logged, here or where the message is sent.
    fn key(&mut self, phase: key_event::Phase, event: &KeyboardEvent) -> bool {
        // Keys held while the focus moved come before this one, if the
        // focus landed on a layer; a field's control has them at the
        // next frame, and this one after them.
        self.deliver_held(false);
        if self.hold(phase, event) {
            return true;
        }
        let field_kind = self.fields.kind_of(event.target().as_ref());
        // Before the event is read at all.
        if self.scene.keyboard_focus().is_none() {
            return false;
        }
        let key = event.key();
        let (control, meta) = (event.ctrl_key(), event.meta_key());
        if let Some(kind) = field_kind {
            use viewwire_protocol::v1::capabilities::ShortcutModifier;
            let shortcut = match self.shortcut_modifier {
                ShortcutModifier::Meta => meta,
                _ => control,
            };
            let rich = kind == viewwire_display::TextFieldKind::Rich;
            if event.is_composing() || !keys::field_key_to_app(&key, shortcut, rich) {
                return false;
            }
        }
        if keys::left_to_browser(&key, meta, event.is_composing()) {
            return false;
        }
        // A key of an on-screen keyboard that says not which it is, as
        // Android's do, types into the hidden control, which sends it.
        if key == "Unidentified" && self.onscreen.is(event.target().as_ref()) {
            return false;
        }
        let down = phase == key_event::Phase::Down;
        let text = if down {
            keys::text(&key, control, meta, event.get_modifier_state("AltGraph")).to_owned()
        } else {
            String::new()
        };
        let message = KeyMessage {
            phase: phase.into(),
            // The scene fills in the focused layer.
            layer_id: 0,
            code: event.code(),
            key,
            shift: event.shift_key(),
            control,
            alt: event.alt_key(),
            meta,
            repeat: down && event.repeat(),
            text,
        };
        let Some(message) = self.scene.key_event(message) else {
            // An event beyond the protocol's limits is not sent.
            return false;
        };
        self.send_field_changes();
        self.send(display_to_app::Body::Key(message))
    }

    /// Holds a key that types or edits text, typed after a press that
    /// the app has not answered with a focus yet, behind keys held that
    /// wait for the focus to land, or before a field's control takes the
    /// focus the app gave it, while no layer but a text field may take
    /// it. Its release is swallowed too. Returns whether the key was
    /// held.
    ///
    /// What was typed is never logged.
    fn hold(&mut self, phase: key_event::Phase, event: &KeyboardEvent) -> bool {
        if event.is_composing() || self.onscreen.is(event.target().as_ref()) {
            return false;
        }
        let focus = self.scene.keyboard_focus();
        let field = focus.filter(|&id| self.scene.text_field(id).is_some());
        if focus.is_some() && field.is_none() {
            return false;
        }
        // A field the app has focused whose control the next frame will
        // focus: the keys wait for it too, behind those held.
        let landing = field.is_some_and(|id| !self.fields.has_focus(id));
        let now = now();
        if !(self.held.holding(now) || landing && self.held.within(now)) {
            return false;
        }
        let key = event.key();
        let (control, alt, meta) = (event.ctrl_key(), event.alt_key(), event.meta_key());
        let text = keys::text(&key, control, meta, event.get_modifier_state("AltGraph"));
        if !held::holds(&key, text, control, alt, meta) {
            return false;
        }
        if phase == key_event::Phase::Down {
            self.held.hold(HeldKey {
                text: text.to_owned(),
                key,
                code: event.code(),
                shift: event.shift_key(),
            });
        }
        true
    }

    /// Types the keys held while the focus moved where it landed: to a
    /// layer that takes keys, each down and up, or, if `into_fields`,
    /// into a text field's control that has the browser's focus. That is
    /// only once the frame has focused it and run the commands that came
    /// with the focus: before, WebKit may still call a control focused
    /// whose selection a press took away, and the keys would go nowhere.
    fn deliver_held(&mut self, into_fields: bool) {
        if !self.held.ready() {
            return;
        }
        let Some(id) = self.scene.keyboard_focus() else {
            return;
        };
        if self.scene.text_field(id).is_some() {
            if into_fields && self.fields.has_focus(id) {
                let keys = self.held.take();
                self.fields.type_keys(id, &keys);
            }
            return;
        }
        let keys = self.held.take();
        self.send_field_changes();
        for held in keys {
            for phase in [key_event::Phase::Down, key_event::Phase::Up] {
                let down = phase == key_event::Phase::Down;
                let message = KeyMessage {
                    phase: phase.into(),
                    // The scene fills in the focused layer.
                    layer_id: 0,
                    code: held.code.clone(),
                    key: held.key.clone(),
                    shift: held.shift,
                    text: if down {
                        held.text.clone()
                    } else {
                        String::new()
                    },
                    ..Default::default()
                };
                if let Some(message) = self.scene.key_event(message) {
                    self.send(display_to_app::Body::Key(message));
                }
            }
        }
    }

    /// Sends the keys for what was typed into the on-screen keyboard's
    /// control, each down and up, while a layer has the keyboard focus.
    fn typed(&mut self, typed: &[TypedKey]) {
        if self.scene.keyboard_focus().is_none() {
            return;
        }
        self.send_field_changes();
        for typed in typed {
            for phase in [key_event::Phase::Down, key_event::Phase::Up] {
                let message = KeyMessage {
                    phase: phase.into(),
                    // The scene fills in the focused layer.
                    layer_id: 0,
                    code: typed.code.to_owned(),
                    key: typed.key.clone(),
                    text: if phase == key_event::Phase::Down {
                        typed.text.clone()
                    } else {
                        String::new()
                    },
                    ..Default::default()
                };
                if let Some(message) = self.scene.key_event(message) {
                    self.send(display_to_app::Body::Key(message));
                }
            }
        }
    }

    /// Follows a finger or a pen from press to release, and on a tap
    /// where keys go gives the on-screen keyboard's control the focus,
    /// in the handler of the release, which iOS asks for; a tap anywhere
    /// else puts the keyboard away. A mouse leaves it as it is, and so
    /// a physical keyboard is used as before.
    fn follow_tap(&mut self, event: &PointerEvent, presses: &[presses::Press]) {
        if !matches!(event.pointer_type().as_str(), "touch" | "pen") {
            return;
        }
        let Some(press) = presses.iter().find(|press| press.is_primary()) else {
            return;
        };
        let (x, y) = (event.client_x(), event.client_y());
        if press.down {
            self.tap = Some((event.pointer_id(), x, y));
            return;
        }
        let Some((pointer, start_x, start_y)) = self.tap.take() else {
            viewport_probe::note("tap: a release with no press");
            return;
        };
        let moved = (x - start_x).hypot(y - start_y);
        if pointer != event.pointer_id() || moved > TOUCH_TAP_SLOP {
            viewport_probe::note(&format!("tap: none, moved {moved:.0} px"));
            return;
        }
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        let layer = self.scene.hit_test(x, y, now());
        let wants_keys = self.scene.takes_keys_at(layer);
        viewport_probe::note(&format!("tap: layer {layer:?} takes keys: {wants_keys}"));
        if event.pointer_type() == "touch" {
            // Done in the `touchend` that comes after this event.
            self.tap_decision = Some(wants_keys);
        } else {
            self.apply_tap(wants_keys);
        }
    }

    /// Follows the primary button from press to release, and opens the
    /// link it went down and came up on, if it did not move farther
    /// than a tap: at once, in the handler of the release, for a mouse
    /// or a pen, and in the `touchend` after it for a finger, as iOS's
    /// Safari asks of a page that opens a window.
    fn follow_link(&mut self, event: &PointerEvent, presses: &[presses::Press]) {
        let Some(press) = presses.iter().find(|press| press.is_primary()) else {
            return;
        };
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        let under = self.scene.link_at(self.scene.hit_test(x, y, now()));
        if press.down {
            // A finger's link that no `touchend` opened is not opened
            // by the next one.
            self.link_to_open = None;
            let slop = match event.pointer_type().as_str() {
                "touch" | "pen" => onscreen::touch_tap_slop(self.renderer.css_to_logical()),
                _ => TAP_SLOP,
            };
            self.link_press = under.map(|(layer, link)| links::LinkPress {
                pointer: event.pointer_id(),
                layer,
                link,
                x,
                y,
                slop,
            });
            return;
        }
        let Some(link_press) = self.link_press.take() else {
            return;
        };
        let Some(link) = link_press.released(event.pointer_id(), x, y, under) else {
            return;
        };
        if event.pointer_type() == "touch" {
            self.link_to_open = Some(link);
        } else {
            links::open(&link);
        }
    }

    /// Brings the on-screen keyboard up for a tap where keys go, or puts
    /// it away for a tap anywhere else.
    fn apply_tap(&mut self, wants_keys: bool) {
        if wants_keys {
            self.onscreen.focus();
        } else {
            self.onscreen.blur("a tap where no keys go");
        }
    }

    /// Does what the tap that just ended decided, in the handler of its
    /// `touchend`.
    fn touch_ended(&mut self) {
        if let Some(link) = self.link_to_open.take() {
            links::open(&link);
        }
        match self.tap_decision.take() {
            Some(wants_keys) => self.apply_tap(wants_keys),
            None => viewport_probe::note("touchend: no tap decided"),
        }
    }

    /// Whether the hidden control for the on-screen keyboard has the focus.
    fn keys_focused(&self) -> bool {
        self.onscreen.is_focused()
    }

    fn send_viewport(&self) {
        let (width, height) = self.renderer.logical_size();
        let keyboard = self.onscreen.soft_keyboard();
        // The keyboard's height, in the logical pixels of the canvas.
        let keyboard_height = keyboard.map_or(0.0, |css| self.renderer.to_logical(0.0, css).1);
        self.send(display_to_app::Body::Viewport(Viewport {
            width,
            height,
            soft_keyboard: keyboard.is_some(),
            soft_keyboard_height: keyboard_height,
        }));
    }

    /// Sends the display's capabilities if they differ from those last
    /// sent on this connection, as they do when it opens. Returns whether
    /// they did.
    fn send_capabilities(&mut self) -> bool {
        let region = locale::region();
        let capabilities = Capabilities {
            shortcut_modifier: self.shortcut_modifier.into(),
            time_zone: region.time_zone,
            locale: region.locale,
            first_day_of_week: region.first_day_of_week,
            hour_cycle: region.hour_cycle,
            tap_slop: Some(TAP_SLOP),
            touch_tap_slop: Some(onscreen::touch_tap_slop(self.renderer.css_to_logical())),
            ..self.fonts.capabilities()
        };
        if self.capabilities.as_ref() == Some(&capabilities) {
            return false;
        }
        let body = display_to_app::Body::Capabilities(capabilities.clone());
        if self.send(body) {
            self.capabilities = Some(capabilities);
        }
        true
    }

    /// Measures the text whose size the app asked for and that changed,
    /// and reports the sizes that differ from those last reported.
    fn send_text_sizes(&mut self) {
        for (layer, text) in self.scene.texts_to_measure() {
            let Some(size) = self.fonts.text(&text) else {
                continue;
            };
            if let Some(event) = self.scene.text_measured(layer, size) {
                self.send(display_to_app::Body::TextSize(event));
            }
        }
    }

    /// Reports a press, a cancel, or a pointer leaving, after any movement
    /// of the same pointer and any turn of a wheel that have not been
    /// reported yet. `button` is the button that went down or up.
    fn pointer(&mut self, phase: Phase, event: &PointerEvent, button: u32) {
        let pointer_id = event.pointer_id() as u32;
        let movement = self.movement(event);
        let pending = self.moves.take(pointer_id);
        self.send_wheel();
        if phase == Phase::Leave {
            // The leave carries the last position, and nothing is under it.
            self.send_pointer(phase, movement, 0, 0);
            return;
        }
        if let Some(pending) = pending {
            self.send_pointer_at(Phase::Move, pending, 0);
        }
        self.send_pointer_at(phase, movement, button);
    }

    /// Reports the buttons that went down or up if `event` shows any, and
    /// otherwise holds a movement for the next frame. The primary button
    /// goes down and up with the phases looks and gesture values follow,
    /// and the others with phases of their own. Returns whether a button
    /// went down.
    fn pointer_buttons(&mut self, event: &PointerEvent) -> bool {
        let pointer_id = event.pointer_id() as u32;
        let presses = self
            .presses
            .update(pointer_id, buttons_from_web(event.buttons()));
        if presses.is_empty() {
            if event.type_() == "pointermove" {
                self.pointer_moved(event);
            }
            return false;
        }
        if presses.iter().any(|press| press.down) {
            // The press is the canvas's, which takes no focus of the
            // browser's: a control would keep it.
            self.fields.blur();
        }
        // The app may answer the press, or its release, by focusing a
        // layer: keys typed until it does wait for it.
        let now = now();
        let round_trip = self.round_trips.round_trip(now).map(|trip| trip.median);
        let hold_ms = held::hold_for(round_trip);
        if presses.iter().any(|press| press.is_primary() && press.down) {
            self.held.press(now, hold_ms);
        } else {
            self.held.extend(now, hold_ms);
        }
        for press in &presses {
            let phase = match (press.is_primary(), press.down) {
                (true, true) => Phase::Down,
                (true, false) => Phase::Up,
                (false, true) => Phase::ButtonDown,
                (false, false) => Phase::ButtonUp,
            };
            self.pointer(phase, event, press.button);
        }
        self.follow_tap(event, &presses);
        self.follow_link(event, &presses);
        presses.iter().any(|press| press.down)
    }

    /// Reports a wheel over a layer that asks for wheel events, or else
    /// moves the gesture values that take the wheel under the pointer by
    /// `event`'s scrolling. Returns whether either happened, so that the
    /// page does not scroll.
    fn wheel(&mut self, event: &WheelEvent) -> bool {
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        let now = now();
        let layer = self.scene.hit_test(x, y, now);
        let modifiers = modifiers(event);
        if let Some(target) = self.scene.wheel_events_layer(layer, modifiers.control) {
            let (mode, (delta_x, delta_y)) = match event.delta_mode() {
                WheelEvent::DOM_DELTA_LINE => (
                    DeltaMode::Line,
                    (event.delta_x() as f32, event.delta_y() as f32),
                ),
                WheelEvent::DOM_DELTA_PAGE => (
                    DeltaMode::Page,
                    (event.delta_x() as f32, event.delta_y() as f32),
                ),
                _ => (
                    DeltaMode::Pixel,
                    self.renderer.to_logical(event.delta_x(), event.delta_y()),
                ),
            };
            let turn = Wheel {
                layer: target,
                x,
                y,
                delta_x,
                delta_y,
                mode,
                modifiers,
            };
            if let Some(before) = self.pending_wheel.turned(turn) {
                self.send_wheel_now(before);
            }
            return true;
        }
        // A wheel that zooms is the zoom blocker's.
        if modifiers.control {
            return false;
        }
        let unit = match event.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => WHEEL_LINE,
            WheelEvent::DOM_DELTA_PAGE => WHEEL_PAGE,
            _ => 1.0,
        };
        let delta = self
            .renderer
            .to_logical(event.delta_x() * unit, event.delta_y() * unit);
        if !self.scene.wheel(layer, delta, now) {
            return false;
        }
        self.dirty = true;
        self.send_gestures();
        true
    }

    /// Reports the turns of a wheel not reported yet, unless the
    /// connection is backed up.
    fn send_wheels(&mut self) {
        if !self.backed_up() {
            self.send_wheel();
        }
    }

    /// Reports the turns of a wheel not reported yet.
    fn send_wheel(&mut self) {
        if let Some(wheel) = self.pending_wheel.take() {
            self.send_wheel_now(wheel);
        }
    }

    fn send_wheel_now(&mut self, wheel: Wheel) {
        let message = wheel.message();
        if viewwire_protocol::pointer::invalid_wheel(&message).is_none() {
            self.send(display_to_app::Body::Wheel(message));
        }
    }

    /// Whether the browser would show its context menu over the layer
    /// under `event`, which the app may suppress.
    fn context_menu_suppressed(&self, event: &MouseEvent) -> bool {
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        let layer = self.scene.hit_test(x, y, now());
        self.scene.context_menu_suppressed(layer)
    }

    fn pointer_cancelled(&mut self, event: &PointerEvent) {
        self.presses.cancel(event.pointer_id() as u32);
        self.link_press = None;
        self.pointer(Phase::Cancel, event, 0);
    }

    fn pointer_moved(&mut self, event: &PointerEvent) {
        let movement = self.movement(event);
        self.moves.moved(movement);
    }

    /// Where `event` happened, in logical pixels relative to the canvas,
    /// with the buttons held after it and the modifiers.
    fn movement(&self, event: &PointerEvent) -> Move {
        let pointer_id = event.pointer_id() as u32;
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        Move {
            pointer_id,
            x,
            y,
            buttons: self.presses.held(pointer_id),
            modifiers: modifiers(event),
        }
    }

    /// Whether more is waiting to be sent than movement may queue behind.
    fn backed_up(&self) -> bool {
        self.connection
            .as_ref()
            .is_some_and(|connection| connection.socket.buffered_amount() > MOVE_BACKLOG_BYTES)
    }

    /// Reports the latest movement of each pointer, unless the connection is
    /// backed up.
    fn send_moves(&mut self) {
        if self.moves.is_empty() {
            return;
        }
        if self.backed_up() {
            // Looks follow the pointer even while the app cannot hear it.
            let moves = self.moves.pending().to_vec();
            for Move {
                pointer_id, x, y, ..
            } in moves
            {
                let layer = self.scene.hit_test(x, y, now());
                if self
                    .scene
                    .pointer(PointerPhase::Move, pointer_id, layer, (x, y), now())
                {
                    self.dirty = true;
                }
            }
            return;
        }
        let moves: Vec<_> = self.moves.drain().collect();
        for movement in moves {
            self.send_pointer_at(Phase::Move, movement, 0);
        }
    }

    /// Reports a pointer event with the layer under the pointer.
    fn send_pointer_at(&mut self, phase: Phase, movement: Move, button: u32) {
        let layer_id = self
            .scene
            .hit_test(movement.x, movement.y, now())
            .unwrap_or(0);
        self.send_pointer(phase, movement, layer_id, button);
    }

    /// Reports a pointer event to the app, and to the scene, which shows
    /// the hover and pressed looks it calls for at once.
    fn send_pointer(&mut self, phase: Phase, movement: Move, layer_id: u32, button: u32) {
        self.send_field_changes();
        let Move {
            pointer_id,
            x,
            y,
            buttons,
            modifiers,
        } = movement;
        let looks_phase = match phase {
            Phase::Down => Some(PointerPhase::Down),
            Phase::Move => Some(PointerPhase::Move),
            Phase::Up => Some(PointerPhase::Up),
            Phase::Cancel => Some(PointerPhase::Cancel),
            Phase::Leave => Some(PointerPhase::Leave),
            Phase::ButtonDown | Phase::ButtonUp | Phase::Unspecified => None,
        };
        let layer = (layer_id != 0).then_some(layer_id);
        if let Some(looks_phase) = looks_phase
            && self
                .scene
                .pointer(looks_phase, pointer_id, layer, (x, y), now())
        {
            self.dirty = true;
        }
        let Modifiers {
            shift,
            control,
            alt,
            meta,
        } = modifiers;
        self.send(display_to_app::Body::Pointer(PointerMessage {
            phase: phase.into(),
            pointer_id,
            x,
            y,
            layer_id,
            button,
            buttons,
            shift,
            control,
            alt,
            meta,
        }));
        self.send_gestures();
    }

    /// Reports the gesture values that pointers changed, after the pointer
    /// events that changed them.
    fn send_gestures(&mut self) {
        for event in self.scene.take_gesture_events() {
            let phase = match event.phase {
                GesturePhase::Began => gesture_event::Phase::Began,
                GesturePhase::Changed => gesture_event::Phase::Changed,
                GesturePhase::Ended => gesture_event::Phase::Ended,
            };
            self.send(display_to_app::Body::Gesture(GestureMessage {
                phase: phase.into(),
                layer_id: event.layer,
                value: event.value,
                span: event.span,
            }));
        }
    }

    fn frame(&mut self) {
        let window = web_sys::window().expect("no window");
        let keyboard_changed = self.onscreen.fit_canvas(&window);
        let resized = self.renderer.resize(window.device_pixel_ratio());
        if resized || keyboard_changed {
            self.send_viewport();
        }
        if resized {
            // The window may have moved to another screen, whose fonts
            // may differ.
            if self.send_capabilities() {
                self.scene.measure_texts_again();
            }
        }
        self.send_moves();
        self.send_wheels();
        if self.scene.settle_wheels(now()) {
            self.dirty = true;
            self.send_gestures();
        }
        self.send_text_sizes();
        let fields_moved = self.send_field_events();
        // Keys held too long are dropped; a layer that takes keys and is
        // no text field has them at once, and a field's control once it
        // is placed and focused, below.
        if self.held.holding(now()) {
            self.deliver_held(false);
            if self.held.ready() {
                self.dirty = true;
            }
        }
        // The keyboard goes away when no layer takes keys any more, and a
        // text field's control takes the focus on its own.
        let focus = self.scene.keyboard_focus();
        if focus.is_none_or(|id| self.scene.text_field(id).is_some()) {
            self.onscreen.blur(if focus.is_none() {
                "no layer takes keys"
            } else {
                "a text field has the focus"
            });
        }
        let now = now();
        self.send_ping(now);
        // A picture that has loaded is drawn as soon as it is uploaded, and
        // one that failed is downloaded again when its retry is due.
        let pictures = self.renderer.pictures_need_frame(now);
        // A renderer that lost the GPU draws once it is set up again.
        if self.renderer.is_lost() {
            self.dirty = true;
        } else if self.dirty || self.animating || resized || pictures {
            self.draw_list.clear();
            self.animating = self.scene.draw(now, &mut self.draw_list);
            self.renderer.render(&self.draw_list, now);
            self.dirty = false;
            self.frame_counter.drawn();
            self.follow_fields(now);
        } else if fields_moved {
            self.follow_fields(now);
        }
        if let Some(frames_per_second) = self.frame_counter.report(now) {
            self.show_debug_info(now, frames_per_second);
        }
    }

    /// Places the browser's controls over the text fields as the scene
    /// shows them at `now`, and gives the focused one the browser's focus.
    fn follow_fields(&mut self, now: f64) {
        let placed = self.scene.text_fields(now);
        // The canvas's place in the page, not in the window: the controls'
        // container is placed in the page too, so the two move together
        // when the browser scrolls the page, as iOS's Safari does when its
        // keyboard comes up, which draws nothing and calls no frame here.
        let rect = self.canvas.get_bounding_client_rect();
        let (scroll_x, scroll_y) = web_sys::window()
            .map(|window| {
                (
                    window.scroll_x().unwrap_or(0.0),
                    window.scroll_y().unwrap_or(0.0),
                )
            })
            .unwrap_or((0.0, 0.0));
        let scene = &self.scene;
        self.fields.follow(
            &placed,
            1.0 / self.renderer.css_to_logical(),
            (rect.left() + scroll_x, rect.top() + scroll_y),
            |id| scene.text_field(id).is_some(),
            scene.keyboard_focus(),
        );
        for (id, command) in self.scene.take_text_field_commands() {
            self.fields.command(id, command);
        }
        self.deliver_held(true);
    }

    /// Sends what the controls did since the last frame: a change at most
    /// once a field, and a field's change before anything else of it.
    /// Returns whether anything moved the focus.
    fn send_field_events(&mut self) -> bool {
        let mut changed: Vec<u32> = Vec::new();
        let mut moved = false;
        for event in self.fields.take_events() {
            let (id, kind) = match event {
                FieldEvent::Changed(id) => {
                    if !changed.contains(&id) {
                        changed.push(id);
                    }
                    continue;
                }
                FieldEvent::Focused(id) => {
                    self.scene.focus_text_field(id);
                    // The focus landed, by the app's request or the
                    // user's press on the control: the keys held go there.
                    self.held.answered();
                    (id, text_field_event::Kind::Focus)
                }
                FieldEvent::Blurred(id) => {
                    self.scene.blur_text_field(id);
                    (id, text_field_event::Kind::Blur)
                }
                FieldEvent::Submitted(id) => (id, text_field_event::Kind::Submit),
            };
            moved = true;
            if let Some(index) = changed.iter().position(|&other| other == id) {
                changed.remove(index);
                self.send_field(id, text_field_event::Kind::Change);
            }
            self.send_field(id, kind);
        }
        for id in changed {
            self.send_field(id, text_field_event::Kind::Change);
        }
        moved
    }

    /// Sends the changes of fields not reported yet, before an event of
    /// the user's that is sent at once rather than at the next frame. The
    /// user edited the text before the press or the key, and the app must
    /// see it so: a tap that closes a note right after typing would
    /// otherwise remove the field before its last change arrives, and the
    /// change would be lost. The focus and the other events of the fields
    /// wait for the frame.
    fn send_field_changes(&mut self) {
        for id in self.fields.take_changes() {
            self.send_field(id, text_field_event::Kind::Change);
        }
    }

    fn send_field(&self, id: u32, kind: text_field_event::Kind) {
        let Some(state) = self.fields.state(id) else {
            return;
        };
        let event = TextFieldEvent {
            layer_id: id,
            kind: kind.into(),
            value: state.value,
            revision: state.revision,
            selection_start: state.selection.0,
            selection_end: state.selection.1,
        };
        // A text longer than the protocol allows is not sent.
        if let Some(event) = self.scene.text_field_event(event) {
            self.send(display_to_app::Body::TextField(event));
        }
    }

    fn show_debug_info(&self, now: f64, frames_per_second: u32) {
        let (download, upload) = self.traffic.report(now);
        let text = match self.viewport_probe.mode() {
            // An empty overlay is hidden by the page's style.
            viewport_probe::Mode::Off => String::new(),
            viewport_probe::Mode::Info => DebugInfo {
                build: build::name(),
                api: self.renderer.api(),
                fallback_reason: self.renderer.fallback_reason().map(str::to_owned),
                hdr: self.renderer.hdr(),
                logical_size: self.renderer.logical_size(),
                scale: self.renderer.scale(),
                frames_per_second,
                download,
                upload,
                round_trip: self.round_trips.round_trip(now),
            }
            .text(),
            // The diagnostic alone, so that the box covers less of the
            // screen it is read off.
            viewport_probe::Mode::Viewport => {
                let window = web_sys::window().expect("a window");
                self.viewport_probe
                    .lines(
                        &window,
                        &self.canvas,
                        self.onscreen.canvas_limit(),
                        self.onscreen.is_focused(),
                    )
                    .unwrap_or_default()
            }
        };
        set_text(DEBUG_ID, &text);
    }
}

/// A WebSocket and the event handlers attached to it. Dropping it detaches
/// the handlers, so it must not be dropped from inside one of them.
struct Connection {
    socket: WebSocket,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

fn connect(display: &Rc<RefCell<WebDisplay>>, url: String) -> Result<(), JsValue> {
    set_status(&format!("Connecting to {url}"));
    let socket = WebSocket::new(&url)?;
    socket.set_binary_type(BinaryType::Arraybuffer);

    let on_open = {
        let display = display.clone();
        Closure::<dyn FnMut()>::new(move || {
            // Each connection is a new session that builds its scene from
            // scratch.
            let mut display = display.borrow_mut();
            display.scene = Scene::new();
            display.fields.clear();
            display.dirty = true;
            // The viewport must be the first message on the connection.
            let window = web_sys::window().expect("no window");
            display.renderer.resize(window.device_pixel_ratio());
            display.send_viewport();
            // Then what it has, before anything else.
            display.capabilities = None;
            display.send_capabilities();
            // The next frame pings this connection's app.
            display.round_trips.reset();
            set_status("");
            set_text(OFFLINE_ID, "");
            // A server that restarted may offer a newer display.
            js_sys::futures::spawn_local(build::reload_if_outdated(window));
        })
    };

    let on_message = {
        let display = display.clone();
        Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| match event
            .data()
            .dyn_into::<js_sys::ArrayBuffer>(
        ) {
            Ok(buffer) => {
                let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                display.borrow_mut().handle_message(&bytes);
            }
            Err(_) => warn("ignoring a non-binary message"),
        })
    };

    let on_close = {
        let display = display.clone();
        let url = url.clone();
        Closure::<dyn FnMut(CloseEvent)>::new(move |_: CloseEvent| {
            // The old scene stays on screen but nothing in it responds, so
            // the page says why, over the scene.
            set_status("");
            set_text(OFFLINE_ID, OFFLINE_MESSAGE);
            schedule_reconnect(display.clone(), url.clone());
        })
    };

    socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    // Replacing the previous connection drops its handlers. This runs from
    // a timer or from start(), never from one of those handlers.
    display.borrow_mut().connection = Some(Connection {
        socket,
        _on_open: on_open,
        _on_message: on_message,
        _on_close: on_close,
    });
    Ok(())
}

fn schedule_reconnect(display: Rc<RefCell<WebDisplay>>, url: String) {
    let callback = Closure::once_into_js(move || {
        if let Err(error) = connect(&display, url) {
            warn(&format!("cannot reconnect: {error:?}"));
        }
    });
    let window = web_sys::window().expect("no window");
    if let Err(error) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        callback.unchecked_ref(),
        RECONNECT_DELAY_MS,
    ) {
        warn(&format!("cannot schedule reconnect: {error:?}"));
    }
}

/// Reports pointer presses, movement, and leaving on the canvas to the app.
fn listen_for_pointers(
    canvas: &HtmlCanvasElement,
    display: &Rc<RefCell<WebDisplay>>,
) -> Result<(), JsValue> {
    // Any of these events can press or release a button, since a button
    // changed while another is held comes as a move. Other movement is held
    // until the next frame. A captured pointer, one that is down, keeps
    // reporting movement outside the canvas and does not leave. A button
    // that goes down has its default action cancelled, so that the middle
    // button does not start the browser's autoscroll.
    for event_name in ["pointerdown", "pointerup", "pointermove"] {
        let display = display.clone();
        let canvas_for_capture = canvas.clone();
        let handler = Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            if display.borrow_mut().pointer_buttons(&event) {
                event.prevent_default();
                // Keeps the release coming to the canvas even if the pointer
                // leaves it.
                let _ = canvas_for_capture.set_pointer_capture(event.pointer_id());
            }
        });
        canvas.add_event_listener_with_callback(event_name, handler.as_ref().unchecked_ref())?;
        // The listeners live as long as the page.
        handler.forget();
    }
    // A finger's tap brings the on-screen keyboard up here, after its
    // `pointerup` decided whether it should: see `tap_decision`.
    let on_touch_end = {
        let display = display.clone();
        Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            display.borrow_mut().touch_ended();
        })
    };
    canvas.add_event_listener_with_callback("touchend", on_touch_end.as_ref().unchecked_ref())?;
    on_touch_end.forget();
    // The `mousedown` that WebKit sends after a tap moves the focus to the
    // canvas, which takes none, and so takes it from the control for the
    // on-screen keyboard: on an iPad, in Chrome, the control lost the
    // focus 40 ms after the canvas was made smaller for the keyboard, to
    // no element, and the keyboard went away, as the viewport diagnostic
    // showed. Its default is cancelled while the control has the focus.
    // Not the `touchend`'s: cancelling it cancels the tap, and iPadOS then
    // often leaves the keyboard down for the focus that the tap gave.
    let on_mouse_down = {
        let display = display.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
            if display.borrow().keys_focused() {
                viewport_probe::note("mousedown: kept the control's focus");
                event.prevent_default();
            }
        })
    };
    canvas.add_event_listener_with_callback("mousedown", on_mouse_down.as_ref().unchecked_ref())?;
    on_mouse_down.forget();
    let on_cancel = {
        let display = display.clone();
        Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            display.borrow_mut().pointer_cancelled(&event);
        })
    };
    canvas.add_event_listener_with_callback("pointercancel", on_cancel.as_ref().unchecked_ref())?;
    on_cancel.forget();
    let on_leave = {
        let display = display.clone();
        Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            display.borrow_mut().pointer(Phase::Leave, &event, 0);
        })
    };
    canvas.add_event_listener_with_callback("pointerleave", on_leave.as_ref().unchecked_ref())?;
    on_leave.forget();
    // A wheel that is reported or moves a gesture value does not scroll
    // the page; one that zooms and is not reported is the zoom blocker's.
    let on_wheel = {
        let display = display.clone();
        Closure::<dyn FnMut(WheelEvent)>::new(move |event: WheelEvent| {
            if display.borrow_mut().wheel(&event) {
                event.prevent_default();
            }
        })
    };
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    canvas.add_event_listener_with_callback_and_add_event_listener_options(
        "wheel",
        on_wheel.as_ref().unchecked_ref(),
        &options,
    )?;
    on_wheel.forget();
    // The browser's context menu, over layers that do not suppress it.
    let on_context_menu = {
        let display = display.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
            if display.borrow().context_menu_suppressed(&event) {
                event.prevent_default();
            }
        })
    };
    canvas.add_event_listener_with_callback(
        "contextmenu",
        on_context_menu.as_ref().unchecked_ref(),
    )?;
    on_context_menu.forget();
    Ok(())
}

/// The modifier keys held during `event`.
fn modifiers(event: &MouseEvent) -> Modifiers {
    Modifiers {
        shift: event.shift_key(),
        control: event.ctrl_key(),
        alt: event.alt_key(),
        meta: event.meta_key(),
    }
}

/// Reports the keys pressed on the page to the app while a layer has the
/// keyboard focus, and cancels the browser's default action for each key
/// that was sent. While no layer has the focus the listeners do nothing,
/// and every key is the browser's.
/// The name the browser gives its platform: `navigator.userAgentData`'s,
/// where there is one, which web-sys does not know, or else the older
/// `navigator.platform`.
fn platform(window: &Window) -> String {
    let navigator = window.navigator();
    js_sys::Reflect::get(&navigator, &"userAgentData".into())
        .ok()
        .filter(|data| data.is_object())
        .and_then(|data| js_sys::Reflect::get(&data, &"platform".into()).ok())
        .and_then(|platform| platform.as_string())
        .filter(|platform| !platform.is_empty())
        .or_else(|| navigator.platform().ok())
        .unwrap_or_default()
}

fn listen_for_keys(window: &Window, display: &Rc<RefCell<WebDisplay>>) -> Result<(), JsValue> {
    for (event_name, phase) in [
        ("keydown", key_event::Phase::Down),
        ("keyup", key_event::Phase::Up),
    ] {
        let display = display.clone();
        let handler = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            if display.borrow_mut().key(phase, &event) {
                event.prevent_default();
            }
        });
        window.add_event_listener_with_callback(event_name, handler.as_ref().unchecked_ref())?;
        // The listeners live as long as the page.
        handler.forget();
    }
    Ok(())
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn run_frame_loop(display: Rc<RefCell<WebDisplay>>) -> Result<(), JsValue> {
    // The callback must re-register itself, so it holds a reference to the
    // cell that holds it.
    let callback: FrameCallback = Rc::new(RefCell::new(None));
    let next = callback.clone();
    *callback.borrow_mut() = Some(Closure::new(move || {
        display.borrow_mut().frame();
        recover_renderer(&display);
        if let Some(callback) = next.borrow().as_ref() {
            request_animation_frame(callback);
        }
    }));
    request_animation_frame(callback.borrow().as_ref().expect("just set"));
    Ok(())
}

/// If the renderer lost the GPU, sets it up again when it is time to try.
fn recover_renderer(display: &Rc<RefCell<WebDisplay>>) {
    let Some(recovering) = display.borrow_mut().renderer.start_recovery(now()) else {
        return;
    };
    if recovering.first {
        warn("the renderer lost the GPU; setting it up again");
        set_status("The GPU was reset; setting up the renderer again");
    }
    let display = display.clone();
    js_sys::futures::spawn_local(async move {
        let recovered = recovering.run().await;
        let mut display = display.borrow_mut();
        match display.renderer.finish_recovery(recovered, now()) {
            Ok(()) => {
                web_sys::console::info_1(&"ViewWire: the renderer was set up again".into());
                set_status("");
            }
            Err(error) => warn(&format!(
                "cannot set the renderer up again yet: {}",
                renderer::describe(&error)
            )),
        }
    });
}

fn request_animation_frame(callback: &Closure<dyn FnMut()>) {
    let window = web_sys::window().expect("no window");
    if let Err(error) = window.request_animation_frame(callback.as_ref().unchecked_ref()) {
        warn(&format!("requestAnimationFrame failed: {error:?}"));
    }
}

/// The WebSocket URL on the page's own host, using `wss:` when the page was
/// loaded over HTTPS, with the page's query string.
fn websocket_url(window: &Window) -> Result<String, JsValue> {
    let location = window.location();
    let scheme = if location.protocol()? == "https:" {
        "wss"
    } else {
        "ws"
    };
    Ok(format!(
        "{scheme}://{}/ws{}",
        location.host()?,
        location.search()?
    ))
}

/// The renderer that the page's query string asks for with `renderer=`.
fn renderer_choice(window: &Window) -> Option<String> {
    let search = window.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("renderer")
}

/// Milliseconds on the display's clock.
fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

/// Shows `text` in the page's status line.
fn set_status(text: &str) {
    set_text(STATUS_ID, text);
}

/// Sets the text of the page's element with ID `id`, if it has one.
fn set_text(id: &str, text: &str) {
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id));
    if let Some(element) = element {
        element.set_text_content(Some(text));
    }
}

fn warn(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}
