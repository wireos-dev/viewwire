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

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    CompositionEvent, Document, Element, EventTarget, FocusOptions, HtmlTextAreaElement, InputEvent,
};

use crate::fields::LEAST_UNZOOMED_FONT;

/// CSS pixels that a finger may move between pressing and lifting and
/// still tap, which brings up the keyboard; a longer move is a drag,
/// such as one that scrolls. Picked: a finger that taps moves a few
/// pixels, and one that scrolls a line of text moves more than this.
pub const TAP_SLOP: f64 = 10.0;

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
    /// again brings the keyboard back.
    pub fn focus(&self) {
        if self.is_focused() {
            let _ = self.element.blur();
        }
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = self.element.focus_with_options(&options);
    }

    /// Takes the focus from the control, which puts the on-screen keyboard
    /// away.
    pub fn blur(&self) {
        if self.is_focused() {
            let _ = self.element.blur();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(c: char) -> TypedKey {
        TypedKey::character(c)
    }

    fn named(name: &'static str) -> TypedKey {
        TypedKey::named(name)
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
