//! What the debug overlay shows, [`Mode`], and the viewport diagnostic:
//! lines the overlay shows in place of its own that say what the browser
//! says of the page's size and the on-screen keyboard, and the last
//! events that changed it, for a person to read off a device that the display
//! misjudges, such as an iPad whose keyboard covers the canvas. The
//! overlay is shown by default, without the diagnostic.
//!
//! The page's query chooses: `?debug=off` hides the overlay, `?debug=on`
//! shows it, and `?debug=viewport` shows the diagnostic in it; the
//! choice is kept in `localStorage`, so later visits without the query
//! keep it. A web app added to the home screen has no address bar, and on
//! iOS its storage is not Safari's, so a touch with three fingers at once
//! also goes to the next, from no overlay to the overlay, to the
//! diagnostic, and back, and is kept as well.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Event, PointerEvent, Window};

/// The `localStorage` key that keeps the diagnostic on.
const STORAGE_KEY: &str = "viewwire-debug";
/// Fingers on the screen at once that go to the next [`Mode`]: three,
/// since one is a tap and two a pinch, which apps and the browser take.
const TOGGLE_FINGERS: usize = 3;
/// Events kept to show, the newest first: enough for the order of a
/// keyboard that comes up and goes away again, its focus, blur, resizes,
/// and scrolls, in one screenshot. Picked.
const EVENTS_KEPT: usize = 10;

thread_local! {
    /// The diagnostic's state, for [`note`].
    static CURRENT: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}

/// Logs what the display itself did, such as giving the hidden control
/// the focus or taking it, if the diagnostic is on.
pub fn note(what: &str) {
    CURRENT.with(|current| {
        let Some(state) = current.borrow().clone() else {
            return;
        };
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if state.mode == Mode::Viewport {
            let at = web_sys::window().map_or(0.0, |window| now(&window));
            state.log(at, what.to_owned());
        }
    });
}

/// What the debug overlay shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Nothing: the overlay is hidden.
    Off,
    /// The display's build, renderer, frame rate, and traffic.
    #[default]
    Info,
    /// The viewport diagnostic in place of that, which would make the
    /// box larger.
    Viewport,
}

impl Mode {
    /// The value of `debug=` in the query, and in [`STORAGE_KEY`], that
    /// chooses it.
    fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Info => "on",
            Mode::Viewport => "viewport",
        }
    }

    /// The mode a value of `debug=` names; one it does not know shows the
    /// overlay, as it is by default.
    fn named(value: &str) -> Mode {
        match value {
            "off" => Mode::Off,
            "viewport" => Mode::Viewport,
            _ => Mode::Info,
        }
    }

    /// The mode that three fingers go to from this one.
    pub fn next(self) -> Mode {
        match self {
            Mode::Off => Mode::Info,
            Mode::Info => Mode::Viewport,
            Mode::Viewport => Mode::Off,
        }
    }
}

/// The diagnostic's state, shared with its event listeners.
#[derive(Default)]
struct State {
    mode: Mode,
    /// Pointers of touches that are down.
    touches: HashSet<i32>,
    /// Each event: its time in milliseconds since the page loaded, and
    /// what it said.
    events: VecDeque<(f64, String)>,
}

impl State {
    fn log(&mut self, now_ms: f64, what: String) {
        self.events.push_front((now_ms, what));
        self.events.truncate(EVENTS_KEPT);
    }
}

/// Listens for what changes the viewport, and writes the lines.
pub struct ViewportProbe {
    state: Rc<RefCell<State>>,
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
}

/// The mode the page's query names with its last `debug=`, or `None`
/// without one.
pub fn asked_in_query(search: &str) -> Option<Mode> {
    let query = search.strip_prefix('?').unwrap_or(search);
    query
        .split('&')
        .filter_map(|pair| pair.strip_prefix("debug="))
        .next_back()
        .map(Mode::named)
}

impl ViewportProbe {
    pub fn new(window: &Window) -> Result<ViewportProbe, JsValue> {
        let storage = window.local_storage().ok().flatten();
        let search = window.location().search().unwrap_or_default();
        let mode = match asked_in_query(&search) {
            Some(mode) => {
                keep(storage.as_ref(), mode);
                mode
            }
            None => storage
                .as_ref()
                .and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten())
                .map_or(Mode::default(), |value| Mode::named(&value)),
        };
        let state = Rc::new(RefCell::new(State {
            mode,
            ..State::default()
        }));
        CURRENT.with(|current| *current.borrow_mut() = Some(state.clone()));
        let mut listeners = Vec::new();

        // Every event that can change the viewport, logged with what the
        // visual viewport says after it.
        let logger = |source: &'static str, name: &'static str| {
            let state = state.clone();
            let window = window.clone();
            Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                let mut state = state.borrow_mut();
                if state.mode != Mode::Viewport {
                    return;
                }
                let what = match name {
                    "focusin" | "focusout" => {
                        let tag = |target: Option<web_sys::EventTarget>| {
                            target
                                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                                .map_or("none".to_owned(), |element| {
                                    element.tag_name().to_lowercase()
                                })
                        };
                        let related = event
                            .dyn_ref::<web_sys::FocusEvent>()
                            .map_or("?".to_owned(), |focus| tag(focus.related_target()));
                        format!("{source}.{name} {} (other {related})", tag(event.target()))
                    }
                    _ => format!("{source}.{name} {}", visual_summary(&window)),
                };
                state.log(now(&window), what);
            })
        };
        if let Some(visual) = window.visual_viewport() {
            for name in ["resize", "scroll"] {
                let listener = logger("vv", name);
                visual.add_event_listener_with_callback(name, listener.as_ref().unchecked_ref())?;
                listeners.push(listener);
            }
        }
        // Captured, so that what an element or the display does with an
        // event cannot hide it.
        let captured = web_sys::AddEventListenerOptions::new();
        captured.set_capture(true);
        for name in [
            "resize",
            "scroll",
            "orientationchange",
            "focusin",
            "focusout",
        ] {
            let listener = logger("win", name);
            window.add_event_listener_with_callback_and_add_event_listener_options(
                name,
                listener.as_ref().unchecked_ref(),
                &captured,
            )?;
            listeners.push(listener);
        }

        // Three fingers down at once go to the next mode.
        let toggle = {
            let state = state.clone();
            let storage = storage.clone();
            let window = window.clone();
            Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                let Ok(event) = event.dyn_into::<PointerEvent>() else {
                    return;
                };
                if event.pointer_type() != "touch" {
                    return;
                }
                let mut state = state.borrow_mut();
                if event.type_() != "pointerdown" {
                    state.touches.remove(&event.pointer_id());
                    return;
                }
                state.touches.insert(event.pointer_id());
                if state.touches.len() == TOGGLE_FINGERS {
                    state.mode = state.mode.next();
                    keep(storage.as_ref(), state.mode);
                    let what = format!("{TOGGLE_FINGERS} fingers: {}", state.mode.name());
                    state.log(now(&window), what);
                }
            })
        };
        for name in ["pointerdown", "pointerup", "pointercancel"] {
            window.add_event_listener_with_callback_and_add_event_listener_options(
                name,
                toggle.as_ref().unchecked_ref(),
                &captured,
            )?;
        }
        listeners.push(toggle);

        Ok(ViewportProbe {
            state,
            _listeners: listeners,
        })
    }

    /// What the overlay shows now.
    pub fn mode(&self) -> Mode {
        self.state.borrow().mode
    }

    /// The lines to add to the overlay, or none while it is off, given the
    /// canvas, the limit the display set on its height for the keyboard,
    /// and whether the hidden control for the keyboard has the focus.
    pub fn lines(
        &self,
        window: &Window,
        canvas: &web_sys::Element,
        limit: Option<f64>,
        input_focused: bool,
    ) -> Option<String> {
        let state = self.state.borrow();
        if state.mode != Mode::Viewport {
            return None;
        }
        let number = |value: Result<JsValue, JsValue>| {
            value.ok().and_then(|v| v.as_f64()).unwrap_or(f64::NAN)
        };
        let inner = (number(window.inner_width()), number(window.inner_height()));
        let client_height = window
            .document()
            .and_then(|document| document.document_element())
            .map_or(0, |element| element.client_height());
        let rect = canvas.get_bounding_client_rect();
        let standalone_query = window
            .match_media("(display-mode: standalone)")
            .ok()
            .flatten()
            .is_some_and(|query| query.matches());
        let navigator = window.navigator();
        let standalone_navigator =
            js_sys::Reflect::get(&navigator, &JsValue::from_str("standalone"))
                .ok()
                .and_then(|value| value.as_bool());
        let mut lines = vec![
            "\u{2014} viewport (?debug=off or 3 fingers to hide) \u{2014}".to_owned(),
            format!("inner: {}x{}  html: {client_height}", inner.0, inner.1),
            format!("visual: {}", visual_summary(window)),
            format!(
                "canvas: top {} h {}  limit {}",
                rect.top(),
                rect.height(),
                format_limit(limit)
            ),
            format!(
                "input focused: {}  standalone: {} / navigator {}",
                yes(input_focused),
                yes(standalone_query),
                standalone_navigator.map_or("\u{2014}", yes),
            ),
            format!(
                "touch points: {}  UA: {}",
                navigator.max_touch_points(),
                navigator.user_agent().unwrap_or_default()
            ),
        ];
        lines.push(format!("now {:.0} ms; events, newest first:", now(window)));
        for (time, what) in &state.events {
            lines.push(format!("{time:.0} {what}"));
        }
        Some(lines.join("\n"))
    }
}

/// The visual viewport's size, offsets, and scale.
fn visual_summary(window: &Window) -> String {
    match window.visual_viewport() {
        Some(visual) => format!(
            "{}x{} top {} pageTop {} scale {}",
            visual.width(),
            visual.height(),
            visual.offset_top(),
            visual.page_top(),
            visual.scale()
        ),
        None => "none".to_owned(),
    }
}

fn format_limit(limit: Option<f64>) -> String {
    limit.map_or("none".to_owned(), |height| format!("{height}"))
}

fn yes(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn now(window: &Window) -> f64 {
    window
        .performance()
        .map_or(0.0, |performance| performance.now())
}

/// Keeps `mode` in `storage`, for later visits; the default is kept as
/// no value.
fn keep(storage: Option<&web_sys::Storage>, mode: Mode) {
    let Some(storage) = storage else {
        return;
    };
    let _ = if mode == Mode::default() {
        storage.remove_item(STORAGE_KEY)
    } else {
        storage.set_item(STORAGE_KEY, mode.name())
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_names_a_mode_or_says_nothing() {
        assert_eq!(asked_in_query("?debug=viewport"), Some(Mode::Viewport));
        assert_eq!(
            asked_in_query("?app=terminal&debug=viewport"),
            Some(Mode::Viewport)
        );
        assert_eq!(asked_in_query("?debug=off"), Some(Mode::Off));
        assert_eq!(asked_in_query("?debug=on"), Some(Mode::Info));
        assert_eq!(asked_in_query("?debug=viewport&debug=off"), Some(Mode::Off));
        assert_eq!(asked_in_query("?debug=what"), Some(Mode::Info));
        assert_eq!(asked_in_query("?app=terminal"), None);
        assert_eq!(asked_in_query(""), None);
        assert_eq!(asked_in_query("?nodebug=viewport"), None);
    }

    #[test]
    fn three_fingers_go_from_no_overlay_to_the_overlay_to_the_diagnostic_and_back() {
        assert_eq!(Mode::default(), Mode::Info);
        assert_eq!(Mode::Off.next(), Mode::Info);
        assert_eq!(Mode::Info.next(), Mode::Viewport);
        assert_eq!(Mode::Viewport.next(), Mode::Off);
        for mode in [Mode::Off, Mode::Info, Mode::Viewport] {
            assert_eq!(Mode::named(mode.name()), mode);
        }
    }
}
