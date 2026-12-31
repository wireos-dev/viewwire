//! The on-screen keyboard for a layer that takes keys and is no text
//! field, such as a terminal's.
//!
//! A phone or a tablet shows its keyboard only for a control of the
//! page's that has the browser's focus, and gives a control that focus
//! from a script only in a handler of the user's tap. So the display
//! keeps a hidden `<textarea>`, and gives it the focus when a tap with a
//! finger or a pen lands where keys go (see
//! [`Scene::takes_keys_at`](viewwire_display::Scene::takes_keys_at)).
//! What is typed into it goes to the app as the keys a physical keyboard
//! sends, and the control is kept empty:
//!
//! - A key that the browser reports with its `key`, as iOS reports the
//!   keys of its keyboard, goes the way of any other key on the page,
//!   and its default action is cancelled, so it types nothing here.
//! - Text that comes without such a key, from autocorrect, dictation,
//!   an input method's composition, or a keyboard that reports its keys
//!   as `Unidentified`, as Android's do, comes as an input event, and
//!   each of its characters is sent as a key; see [`translate`].
//!
//! With a mouse the control never takes the focus, and keys reach the
//! app from the page as before.
//!
//! While the control has the focus, the canvas ends where the visual
//! viewport does, above the keyboard, so that the app is told of the
//! smaller viewport and keeps what it is typing into in view, as a
//! terminal keeps its cursor line; see [`height_above_keyboard`].

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    CompositionEvent, Document, Element, EventTarget, FocusOptions, HtmlElement,
    HtmlTextAreaElement, InputEvent, Window,
};

use viewwire_display::input_thresholds::TOUCH_TAP_SLOP;
use viewwire_protocol::capabilities::MAX_TAP_SLOP;

use crate::fields::LEAST_UNZOOMED_FONT;

/// CSS pixels by which the visual viewport must be narrower than the
/// layout viewport for the page to be pinch-zoomed, and a visual viewport
/// shorter than the layout viewport to be a zoom and not a keyboard.
/// Not the visual viewport's `scale`: Safari's page zoom, set for a site
/// in its settings, gives a scale other than 1 with no pinch, such as
/// 1.15 in a web app on an iPad's home screen running iPadOS 26, where
/// the visual viewport stays as wide as the layout viewport, 1052 CSS
/// pixels, as `?debug=viewport` showed. A pinch makes it narrower by the
/// layout width times (1 - 1/scale), 10 pixels for a pinch of 1.01 on
/// the narrowest phone, 320 wide; picked above the rounding of
/// fractional widths and below that.
pub const PINCH_SLACK: f64 = 1.0;

/// Whether the page is pinch-zoomed: whether the visual viewport,
/// `visual_width` CSS pixels wide, is narrower than the layout viewport,
/// `layout_width`, by more than [`PINCH_SLACK`].
pub fn pinch_zoomed(layout_width: f64, visual_width: f64) -> bool {
    visual_width < layout_width - PINCH_SLACK
}

/// The height in CSS pixels that the canvas, whose top is at
/// `canvas_top` in the layout viewport, may have while the on-screen
/// keyboard is up, so that it ends where the visual viewport, at
/// `visual_top` in the layout viewport and `visual_height` high, does:
/// `None` while the page is pinch-zoomed (see [`pinch_zoomed`]), when
/// the visual viewport is smaller for another reason.
///
/// Safari on iOS shows its keyboard over the page and shrinks only the
/// visual viewport, never the layout viewport that the canvas fills, and
/// offers no way to ask otherwise: Chrome on Android's
/// `interactive-widget=resizes-content` is not supported there. A
/// height that is more than the canvas has limits nothing.
pub fn height_above_keyboard(
    canvas_top: f64,
    visual_top: f64,
    visual_height: f64,
    zoomed: bool,
) -> Option<f64> {
    if zoomed {
        return None;
    }
    Some((visual_top + visual_height - canvas_top).max(0.0))
}

/// CSS pixels by which the visual viewport must end above the bottom of
/// the layout viewport for a soft keyboard to be taken as up. Picked
/// between the bar of shortcuts that iPadOS shows over the page while a
/// physical keyboard is attached, under 80 points high, and the smallest
/// soft keyboard, an iPhone's in landscape, about 200 with its row of
/// suggestions: a physical keyboard is no soft keyboard, and an app need
/// not show keys that it has.
pub const SOFT_KEYBOARD_LEAST: f64 = 120.0;

/// How far, in logical pixels, a finger or a pen may move and still tap,
/// for `Capabilities.touch_tap_slop`, with `css_to_logical` logical
/// pixels to a CSS pixel: [`TOUCH_TAP_SLOP`], which is in CSS pixels,
/// within the protocol's limit, which a page zoomed far on a dense screen
/// could pass.
pub fn touch_tap_slop(css_to_logical: f64) -> f32 {
    let logical = (TOUCH_TAP_SLOP * css_to_logical) as f32;
    logical.clamp(f32::MIN_POSITIVE, MAX_TAP_SLOP)
}

/// The height in CSS pixels of a soft keyboard up below the visual
/// viewport, at `visual_top` and `visual_height` high, unless `zoomed`,
/// in a layout viewport `layout_height` high: what the visual viewport
/// leaves of the layout viewport's bottom, if it is at least
/// [`SOFT_KEYBOARD_LEAST`], while the page is not zoomed; `None` if no
/// keyboard is up.
pub fn soft_keyboard_height(
    layout_height: f64,
    visual_top: f64,
    visual_height: f64,
    zoomed: bool,
) -> Option<f64> {
    let covered = layout_height - (visual_top + visual_height);
    (!zoomed && covered >= SOFT_KEYBOARD_LEAST).then_some(covered)
}

/// A key to send the app for something typed into the control: its W3C
/// `key` and `code` values, and the text it enters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedKey {
    pub key: String,
    pub code: &'static str,
    pub text: String,
}

impl TypedKey {
    /// A named key, such as Enter, which enters no text, as a physical
    /// keyboard's does not (see [`crate::keys::text`]). Its code is its
    /// name, as on a physical keyboard.
    fn named(name: &'static str) -> TypedKey {
        TypedKey {
            key: name.to_owned(),
            code: name,
            text: String::new(),
        }
    }

    /// A character. The key that enters it depends on the layout, which
    /// the display does not know, so the code is empty and the app goes
    /// by the key.
    fn character(character: char) -> TypedKey {
        TypedKey {
            key: character.to_string(),
            code: "",
            text: character.to_string(),
        }
    }
}

/// The keys for an input event of type `input_type`, with `data`, that the
/// control is about to take: `None` for one that the browser is left to
/// do, such as a step of a composition, which ends in text that
/// [`keys_for_text`] turns into keys.
pub fn translate(input_type: &str, data: Option<&str>) -> Option<Vec<TypedKey>> {
    match input_type {
        "insertText"
        | "insertReplacementText"
        | "insertFromPaste"
        | "insertFromDrop"
        | "insertFromYank"
        | "insertFromDictation" => Some(keys_for_text(data.unwrap_or(""))),
        "insertLineBreak" | "insertParagraph" => Some(vec![TypedKey::named("Enter")]),
        // A word or a line deleted backward, as holding the key does on
        // iOS, is one Backspace: the control is empty and knows no word.
        "deleteContentBackward"
        | "deleteWordBackward"
        | "deleteSoftLineBackward"
        | "deleteHardLineBackward" => Some(vec![TypedKey::named("Backspace")]),
        "deleteContentForward" | "deleteWordForward" => Some(vec![TypedKey::named("Delete")]),
        _ => None,
    }
}

/// The keys that type `text`, a key for each character: a line break, of
/// any kind, is Enter, and a tab is Tab. Other control characters, which
/// no key's text may carry, are left out.
pub fn keys_for_text(text: &str) -> Vec<TypedKey> {
    let mut keys = Vec::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                keys.push(TypedKey::named("Enter"));
            }
            '\n' => keys.push(TypedKey::named("Enter")),
            '\t' => keys.push(TypedKey::named("Tab")),
            _ if character.is_control() => {}
            _ => keys.push(TypedKey::character(character)),
        }
    }
    keys
}

/// The hidden control.
pub struct OnScreenKeyboard {
    document: Document,
    element: HtmlTextAreaElement,
    canvas: HtmlElement,
    /// The `max-height` last given the canvas, in CSS pixels, if any.
    canvas_limit: Option<f64>,
    /// The height in CSS pixels of the soft keyboard that was up below
    /// the canvas when it was last fitted, if one was.
    soft_keyboard: Option<f64>,
}

/// The class of the control, which `display.css` styles.
const CLASS: &str = "viewwire-keys";

impl OnScreenKeyboard {
    /// The control, placed after `canvas` in the page, at its top left
    /// corner, where Safari need not scroll the page to show it.
    pub fn new(document: &Document, canvas: &Element) -> Result<OnScreenKeyboard, JsValue> {
        let element: HtmlTextAreaElement = document.create_element("textarea")?.dyn_into()?;
        element.set_class_name(CLASS);
        // What is typed goes to the app as it was typed: nothing is
        // corrected, capitalized, suggested, or remembered.
        element.set_autocomplete("off");
        element.set_spellcheck(false);
        // Tab on a physical keyboard never lands here.
        element.set_tab_index(-1);
        // web-sys has no setter for these two, which Safari reads. The
        // names and values are these constants, never an app's data,
        // which the ban on setting attributes is for.
        #[allow(clippy::disallowed_methods)]
        for name in ["autocapitalize", "autocorrect"] {
            element.set_attribute(name, "off")?;
        }
        // A smaller font makes iOS's Safari zoom in on the control.
        element
            .style()
            .set_property("font-size", &format!("{LEAST_UNZOOMED_FONT}px"))?;
        canvas.insert_adjacent_element("afterend", &element)?;
        Ok(OnScreenKeyboard {
            document: document.clone(),
            element,
            canvas: canvas.clone().dyn_into()?,
            canvas_limit: None,
            soft_keyboard: None,
        })
    }

    /// Calls `on_typed` with the keys for each input to the control that
    /// no key of the page's reported, and keeps the control empty.
    pub fn listen(&self, on_typed: impl Fn(Vec<TypedKey>) + 'static) -> Result<(), JsValue> {
        let on_typed = std::rc::Rc::new(on_typed);
        // Input outside a composition is cancelled and sent as keys.
        let before_input = {
            let on_typed = on_typed.clone();
            Closure::<dyn FnMut(InputEvent)>::new(move |event: InputEvent| {
                if event.is_composing() {
                    return;
                }
                if let Some(keys) = translate(&event.input_type(), event.data().as_deref()) {
                    event.prevent_default();
                    if !keys.is_empty() {
                        on_typed(keys);
                    }
                }
            })
        };
        // What a browser does not let be cancelled, and what a
        // composition leaves, is taken out of the control once no
        // composition is in progress, and sent as keys.
        let take = {
            let element = self.element.clone();
            let on_typed = on_typed.clone();
            move || {
                let value = element.value();
                if value.is_empty() {
                    return;
                }
                element.set_value("");
                let keys = keys_for_text(&value);
                if !keys.is_empty() {
                    on_typed(keys);
                }
            }
        };
        let input = {
            let take = take.clone();
            Closure::<dyn FnMut(InputEvent)>::new(move |event: InputEvent| {
                if !event.is_composing() {
                    take();
                }
            })
        };
        let composition_end =
            Closure::<dyn FnMut(CompositionEvent)>::new(move |_: CompositionEvent| take());
        for (name, listener) in [
            ("beforeinput", before_input.as_ref()),
            ("input", input.as_ref()),
            ("compositionend", composition_end.as_ref()),
        ] {
            self.element
                .add_event_listener_with_callback(name, listener.unchecked_ref())?;
        }
        // The listeners live as long as the page.
        before_input.forget();
        input.forget();
        composition_end.forget();
        Ok(())
    }

    /// Whether `target`, an event's, is the control.
    pub fn is(&self, target: Option<&EventTarget>) -> bool {
        target == Some(self.element.as_ref())
    }

    /// Whether the control has the browser's focus, and so the on-screen
    /// keyboard is up, if the device has no physical one.
    pub fn is_focused(&self) -> bool {
        self.document.active_element().as_ref() == Some(self.element.as_ref())
    }

    /// Gives the control the focus, which brings up the on-screen
    /// keyboard if it is called in the handler of a tap. A control that
    /// has the focus already is blurred first: an iPad's key that hides
    /// the keyboard leaves the focus where it was, and only a focus given
    /// again brings the keyboard back. While a soft keyboard is up the
    /// focus is left as it is, so that a tap on keys that an app draws
    /// above the keyboard does not put it away and bring it back.
    pub fn focus(&self) {
        crate::viewport_probe::note(match (self.is_focused(), self.soft_keyboard.is_some()) {
            (true, true) => "display: input keeps the focus, keyboard up",
            (true, false) => "display: blur, focus input",
            (false, _) => "display: focus input",
        });
        if self.is_focused() {
            if self.soft_keyboard.is_some() {
                return;
            }
            let _ = self.element.blur();
        }
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = self.element.focus_with_options(&options);
    }

    /// Makes the canvas end above the on-screen keyboard while the control
    /// has the focus, and fill the page again once it has not, before the
    /// renderer measures the canvas for this frame. A browser without the
    /// visual viewport API leaves the canvas as it is. Returns whether a
    /// soft keyboard was shown, hidden, or resized since the last call,
    /// which [`OnScreenKeyboard::soft_keyboard`] then says.
    pub fn fit_canvas(&mut self, window: &Window) -> bool {
        let (limit, soft_keyboard) = match window.visual_viewport() {
            Some(visual) if self.is_focused() => {
                let layout_height = window
                    .inner_height()
                    .ok()
                    .and_then(|height| height.as_f64())
                    .unwrap_or(0.0);
                let layout_width = window
                    .document()
                    .and_then(|document| document.document_element())
                    .map_or(0.0, |element| f64::from(element.client_width()));
                let zoomed = pinch_zoomed(layout_width, visual.width());
                let (top, height) = (visual.offset_top(), visual.height());
                (
                    height_above_keyboard(
                        self.canvas.get_bounding_client_rect().top(),
                        top,
                        height,
                        zoomed,
                    ),
                    soft_keyboard_height(layout_height, top, height, zoomed),
                )
            }
            _ => (None, None),
        };
        let keyboard_changed = soft_keyboard != self.soft_keyboard;
        self.soft_keyboard = soft_keyboard;
        if limit == self.canvas_limit {
            return keyboard_changed;
        }
        self.canvas_limit = limit;
        crate::viewport_probe::note(&format!("display: canvas limit {limit:?}"));
        let style = self.canvas.style();
        let _ = match limit {
            Some(height) => style.set_property("max-height", &format!("{height}px")),
            None => style.remove_property("max-height").map(|_| ()),
        };
        keyboard_changed
    }

    /// The height in CSS pixels of the soft keyboard up below the canvas,
    /// as the last [`OnScreenKeyboard::fit_canvas`] found, if one is up:
    /// the control has the focus, and the visual viewport ends well above
    /// the page's bottom.
    pub fn soft_keyboard(&self) -> Option<f64> {
        self.soft_keyboard
    }

    /// The height the canvas is limited to for the keyboard, in CSS
    /// pixels, if it is.
    pub fn canvas_limit(&self) -> Option<f64> {
        self.canvas_limit
    }

    /// Takes the focus from the control, which puts the on-screen keyboard
    /// away; `why` is for the viewport diagnostic.
    pub fn blur(&self, why: &str) {
        if self.is_focused() {
            crate::viewport_probe::note(&format!("display: blur input, {why}"));
            let _ = self.element.blur();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_touch_tap_slop_is_sent_in_logical_pixels() {
        // A phone or a tablet, with as many device pixels to a CSS pixel
        // as to a logical one.
        assert_eq!(touch_tap_slop(1.0), 10.0);
        // A screen of one device pixel to a CSS pixel, at the default
        // scale of two to a logical pixel.
        assert_eq!(touch_tap_slop(0.5), 5.0);
        // Zoomed far on a dense screen, within the protocol's limit.
        assert_eq!(touch_tap_slop(7.5), MAX_TAP_SLOP);
        assert!(touch_tap_slop(0.0) > 0.0);
    }

    fn character(c: char) -> TypedKey {
        TypedKey::character(c)
    }

    fn named(name: &'static str) -> TypedKey {
        TypedKey::named(name)
    }

    #[test]
    fn the_canvas_ends_where_the_visual_viewport_does() {
        // An iPad Pro 11 upright, 1194 CSS pixels high, with a keyboard
        // of 400 over its bottom, a height picked for the test, and the
        // canvas below a status bar.
        assert_eq!(height_above_keyboard(24.0, 0.0, 794.0, false), Some(770.0));
        // Safari scrolled the page by 100 pixels for the keyboard.
        assert_eq!(
            height_above_keyboard(24.0, 100.0, 794.0, false),
            Some(870.0)
        );
        // No keyboard: as high as the page, which limits nothing.
        assert_eq!(height_above_keyboard(0.0, 0.0, 1194.0, false), Some(1194.0));
    }

    #[test]
    fn a_pinch_is_a_narrower_visual_viewport_and_a_page_zoom_is_not() {
        // A web app on an iPad's home screen, held sideways, on iPadOS 26,
        // with Safari's page zoom at 115%: the visual viewport is as wide
        // as the layout viewport, 1052, at a scale of 1.15, as the
        // viewport diagnostic showed on the device.
        assert!(!pinch_zoomed(1052.0, 1052.0));
        // A pinch to 1.15 on that page.
        assert!(pinch_zoomed(1052.0, 1052.0 / 1.15));
        // Fractional widths are rounding, and a pinch of 1.01 on a phone
        // 320 wide is not.
        assert!(!pinch_zoomed(1052.0, 1051.5));
        assert!(pinch_zoomed(320.0, 320.0 / 1.01));
    }

    #[test]
    fn the_canvas_ends_above_the_keyboard_of_a_page_zoomed_in_safari() {
        // That web app with its keyboard up: the visual viewport, 325.2
        // high, ends 371.8 above the bottom of the layout viewport, 697.
        let zoomed = pinch_zoomed(1052.0, 1052.0);
        assert_eq!(
            height_above_keyboard(0.0, 0.0, 325.203125, zoomed),
            Some(325.203125)
        );
        assert_eq!(
            soft_keyboard_height(697.0, 0.0, 325.203125, zoomed),
            Some(371.796875)
        );
    }

    #[test]
    fn a_zoom_limits_nothing_and_the_height_is_never_negative() {
        assert_eq!(height_above_keyboard(0.0, 300.0, 597.0, true), None);
        assert_eq!(height_above_keyboard(500.0, 0.0, 400.0, false), Some(0.0));
    }

    #[test]
    fn a_soft_keyboard_is_up_when_the_visual_viewport_ends_well_above_the_page() {
        // The iPad Pro 11 above, with its keyboard of 400.
        assert_eq!(soft_keyboard_height(1194.0, 0.0, 794.0, false), Some(400.0));
        // Safari scrolled the page for it: the keyboard is as high.
        assert_eq!(
            soft_keyboard_height(1194.0, 100.0, 694.0, false),
            Some(400.0)
        );
        // A physical keyboard, and iPadOS's bar of shortcuts over the
        // page's bottom, 55 pixels high, a height picked for the test.
        assert_eq!(soft_keyboard_height(1194.0, 0.0, 1194.0, false), None);
        assert_eq!(soft_keyboard_height(1194.0, 0.0, 1139.0, false), None);
        assert_eq!(
            soft_keyboard_height(1194.0, 0.0, 1194.0 - SOFT_KEYBOARD_LEAST, false),
            Some(SOFT_KEYBOARD_LEAST)
        );
        // A zoom is no keyboard.
        assert_eq!(soft_keyboard_height(1194.0, 300.0, 597.0, true), None);
    }

    #[test]
    fn typed_text_is_a_key_for_each_character() {
        assert_eq!(
            translate("insertText", Some("ls -l")),
            Some("ls -l".chars().map(character).collect())
        );
        let key = &keys_for_text("é")[0];
        assert_eq!(
            (key.key.as_str(), key.code, key.text.as_str()),
            ("é", "", "é")
        );
    }

    #[test]
    fn text_from_autocorrect_dictation_and_paste_is_typed_too() {
        for input_type in [
            "insertReplacementText",
            "insertFromDictation",
            "insertFromPaste",
            "insertFromDrop",
        ] {
            assert_eq!(
                translate(input_type, Some("hi")),
                Some(vec![character('h'), character('i')]),
                "{input_type}"
            );
        }
    }

    #[test]
    fn return_is_enter_and_delete_is_backspace() {
        for input_type in ["insertLineBreak", "insertParagraph"] {
            assert_eq!(translate(input_type, None), Some(vec![named("Enter")]));
        }
        for input_type in ["deleteContentBackward", "deleteWordBackward"] {
            assert_eq!(translate(input_type, None), Some(vec![named("Backspace")]));
        }
        assert_eq!(
            translate("deleteContentForward", None),
            Some(vec![named("Delete")])
        );
        let enter = &named("Enter");
        assert_eq!((enter.code, enter.text.as_str()), ("Enter", ""));
    }

    #[test]
    fn line_breaks_and_tabs_in_text_are_their_keys() {
        assert_eq!(
            keys_for_text("a\nb\r\nc\rd\te"),
            vec![
                character('a'),
                named("Enter"),
                character('b'),
                named("Enter"),
                character('c'),
                named("Enter"),
                character('d'),
                named("Tab"),
                character('e'),
            ]
        );
    }

    #[test]
    fn other_control_characters_are_left_out() {
        assert_eq!(
            keys_for_text("\u{1b}[A\u{7f}"),
            vec![character('['), character('A')]
        );
        assert_eq!(translate("insertText", None), Some(Vec::new()));
    }

    #[test]
    fn a_composition_is_left_to_the_browser_until_it_ends() {
        for input_type in [
            "insertCompositionText",
            "deleteCompositionText",
            "insertFromComposition",
            "historyUndo",
            "formatBold",
        ] {
            assert_eq!(translate(input_type, Some("x")), None, "{input_type}");
        }
    }
}
