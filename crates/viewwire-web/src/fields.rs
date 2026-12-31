//! Text fields: the browser's own controls, an `<input>`, a
//! `<textarea>`, or for rich text a `contenteditable` element (see
//! [`rich`](crate::rich)), placed over the layers that are text fields, where the
//! screen shows them. The browser edits the text, with its input
//! methods, clipboard, spell checking, and soft keyboard; the display
//! reports what changed.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use viewwire_display::{
    Color, EditCommand, HorizontalAlignment, Mat4, PlacedTextField, TextField, TextFieldKind,
    TextFieldPurpose,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use crate::held::HeldKey;
use crate::rich;
use crate::shortcuts::{self, Held, Shortcut};
use crate::unfocused::Unfocused;

/// What a control did, which the display passes on at its next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    /// The text or the selection changed.
    Changed(u32),
    Focused(u32),
    Blurred(u32),
    /// Enter in a single line.
    Submitted(u32),
}

/// A field's text and selection as its control has them.
pub struct FieldState {
    pub value: String,
    /// In Unicode scalar values.
    pub selection: (u32, u32),
    /// The last of the app's revisions the control showed.
    pub revision: u64,
}

/// The controls of the text fields, in a layer of the page over the
/// canvas.
pub struct Fields {
    document: Document,
    container: HtmlElement,
    controls: HashMap<u32, Control>,
    events: Rc<RefCell<Vec<FieldEvent>>>,
    /// Whether shortcuts are made with Command, as on Apple's platforms.
    mac: bool,
}

struct Control {
    /// Clips the control to the layer that clips the field.
    wrapper: HtmlElement,
    element: HtmlElement,
    field: Arc<TextField>,
    /// The revision of the app's whose value the control shows.
    shown: Option<u64>,
    /// A rich text field's selection while it has not the focus.
    saved: rich::Saved,
    /// A rich text field's selection drawn while it has not the focus.
    unfocused: Option<Rc<Unfocused>>,
    /// A rich text field's list items before a paragraph is started.
    items: rich::Items,
    /// Whether keys held while the focus moved are being typed into the
    /// control, which does what typing them does after each itself.
    replaying: Rc<Cell<bool>>,
    _listeners: Vec<Listener>,
    /// Listeners on the document, removed with the control.
    document_listeners: Vec<(&'static str, Listener)>,
}

/// An event listener, kept as long as it is attached.
type Listener = Closure<dyn FnMut(web_sys::Event)>;

impl Drop for Control {
    fn drop(&mut self) {
        if let Some(unfocused) = &self.unfocused {
            unfocused.hide();
        }
        let Some(document) = self.element.owner_document() else {
            return;
        };
        for (name, listener) in &self.document_listeners {
            let _ = document
                .remove_event_listener_with_callback(name, listener.as_ref().unchecked_ref());
        }
    }
}

/// The class of each control, which `display.css` styles and the key
/// handler tells controls by.
pub const CONTROL_CLASS: &str = "viewwire-field";

impl Fields {
    /// An empty layer of controls, placed after `canvas` in the page.
    /// `mac` is whether shortcuts are made with Command.
    pub fn new(document: &Document, canvas: &Element, mac: bool) -> Result<Fields, JsValue> {
        let container: HtmlElement = document.create_element("div")?.dyn_into()?;
        container.set_class_name("viewwire-fields");
        canvas.insert_adjacent_element("afterend", &container)?;
        Ok(Fields {
            document: document.clone(),
            container,
            controls: HashMap::new(),
            events: Rc::default(),
            mac,
        })
    }

    /// What the controls did since this was last called, in order.
    pub fn take_events(&self) -> Vec<FieldEvent> {
        std::mem::take(&mut self.events.borrow_mut())
    }

    /// The fields whose text or selection changed since their changes
    /// were last taken, each once, in order; the other events wait for
    /// `take_events`.
    pub fn take_changes(&self) -> Vec<u32> {
        take_changes(&mut self.events.borrow_mut())
    }

    /// Removes every control, as when a new session starts.
    pub fn clear(&mut self) {
        for (_, control) in self.controls.drain() {
            control.wrapper.remove();
        }
    }

    /// Places a control over each field in `placed`, which the scene shows
    /// in this order, `css_per_logical` CSS pixels to a logical pixel, the
    /// canvas at `origin` in the page. A field that is not listed but
    /// `is_field` still says is one keeps its control, hidden; any other
    /// control is removed. The control of `focus` takes the browser's
    /// focus, and any other control loses it.
    pub fn follow(
        &mut self,
        placed: &[PlacedTextField],
        css_per_logical: f64,
        origin: (f64, f64),
        is_field: impl Fn(u32) -> bool,
        focus: Option<u32>,
    ) {
        let page = Mat4::translation(origin.0 as f32, origin.1 as f32, 0.0)
            .mul(&Mat4::scale(css_per_logical as f32, css_per_logical as f32));
        let mut shown = Vec::with_capacity(placed.len());
        for (order, field) in placed.iter().enumerate() {
            let Some(control) = self.control(field) else {
                continue;
            };
            control.show(field, &page, order);
            shown.push(field.id);
        }
        self.controls.retain(|&id, control| {
            if shown.contains(&id) {
                return true;
            }
            if is_field(id) {
                set(&control.wrapper, "display", "none");
                return true;
            }
            control.wrapper.remove();
            false
        });
        let active = self.document.active_element();
        for (&id, control) in &self.controls {
            let has = active.as_ref() == Some(control.element.as_ref());
            if Some(id) == focus && !has {
                let options = web_sys::FocusOptions::new();
                options.set_prevent_scroll(true);
                let _ = control.element.focus_with_options(&options);
                // A rich text field that the app focuses takes up the
                // selection it had, where a command that follows applies:
                // WebKit puts the caret at the start of a focused
                // contenteditable instead.
                if control.field.kind == TextFieldKind::Rich {
                    rich::restore(&self.document, &control.saved);
                }
            } else if Some(id) != focus && has {
                let _ = control.element.blur();
            }
        }
    }

    /// Takes the browser's focus from the control that has it, as a press
    /// elsewhere on the canvas does.
    pub fn blur(&self) {
        let active = self.document.active_element();
        if let Some(control) = self
            .controls
            .values()
            .find(|control| active.as_ref() == Some(control.element.as_ref()))
        {
            let _ = control.element.blur();
        }
    }

    /// The kind of the field whose control `target` is, if it is one.
    pub fn kind_of(&self, target: Option<&EventTarget>) -> Option<TextFieldKind> {
        let target = target?;
        self.controls
            .values()
            .find(|control| AsRef::<EventTarget>::as_ref(&control.element) == target)
            .map(|control| control.field.kind)
    }

    /// Applies `command` to rich text field `id`, if it has a control.
    /// A field without the focus is left without it, and whatever had
    /// the focus keeps it: formatting needs no keyboard, and the focus
    /// would bring up an on-screen one. The browser's editing commands
    /// work only in the element with the focus, which a selection set
    /// in a field gives it, so the field has it while the command runs,
    /// and the app is not told.
    pub fn command(&self, id: u32, command: EditCommand) {
        if let Some(control) = self.controls.get(&id)
            && control.field.kind == TextFieldKind::Rich
        {
            let active = self.document.active_element();
            let focused = active.as_ref() == Some(control.element.as_ref());
            let before = self.events.borrow().len();
            let changed = rich::apply(&self.document, &control.element, &control.saved, command);
            if !focused {
                // The blur keeps the selection the command left.
                let _ = control.element.blur();
                if let Some(active) = active.and_then(|one| one.dyn_into::<HtmlElement>().ok())
                    && Some(&active) != self.document.body().as_ref()
                {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = active.focus_with_options(&options);
                }
                forget_focus(&mut self.events.borrow_mut(), before);
            }
            // The browser's commands report their change with an input
            // event; a change of the page's own does not.
            if changed {
                self.events.borrow_mut().push(FieldEvent::Changed(id));
            }
        }
    }

    /// Whether field `id`'s control has the browser's focus.
    pub fn has_focus(&self, id: u32) -> bool {
        let active = self.document.active_element();
        self.controls
            .get(&id)
            .is_some_and(|control| active.as_ref() == Some(control.element.as_ref()))
    }

    /// Types `keys` into field `id`'s control, which has the focus, as
    /// the browser types them, with its editing commands: they were held
    /// while the focus moved (see [`crate::held`]). Enter in a single
    /// line submits it.
    pub fn type_keys(&self, id: u32, keys: &[HeldKey]) {
        let Some(control) = self.controls.get(&id) else {
            return;
        };
        let kind = control.field.kind;
        control.replaying.set(true);
        for key in keys {
            if !key.text.is_empty() {
                rich::insert_text(&self.document, &key.text);
                if kind == TextFieldKind::Rich && key.text == " " {
                    rich::auto_list(&self.document, &control.element, &control.saved);
                }
                continue;
            }
            match key.key.as_str() {
                "Enter" if kind == TextFieldKind::SingleLine => {
                    self.events.borrow_mut().push(FieldEvent::Submitted(id));
                }
                "Enter" => {
                    let paragraph = kind == TextFieldKind::Rich;
                    if paragraph {
                        rich::keep_items(&control.element, &control.items);
                    }
                    rich::insert_break(&self.document, paragraph);
                }
                "Backspace" => rich::delete(&self.document, false),
                "Delete" => rich::delete(&self.document, true),
                _ => {}
            }
        }
        control.replaying.set(false);
    }

    /// The text and selection of field `id`'s control.
    pub fn state(&self, id: u32) -> Option<FieldState> {
        let control = self.controls.get(&id)?;
        if control.field.kind == TextFieldKind::Rich {
            return Some(FieldState {
                value: rich::read(&control.element),
                selection: (0, 0),
                revision: control.shown.unwrap_or(0),
            });
        }
        let (value, start, end) = if let Some(input) = control.element.dyn_ref::<HtmlInputElement>()
        {
            let start = input.selection_start().ok().flatten().unwrap_or(0);
            let end = input.selection_end().ok().flatten().unwrap_or(start);
            (input.value(), start, end)
        } else {
            let area = control.element.dyn_ref::<HtmlTextAreaElement>()?;
            let start = area.selection_start().ok().flatten().unwrap_or(0);
            let end = area.selection_end().ok().flatten().unwrap_or(start);
            (area.value(), start, end)
        };
        let start = scalar_offset(&value, start);
        let end = scalar_offset(&value, end).max(start);
        Some(FieldState {
            value,
            selection: (start, end),
            revision: control.shown.unwrap_or(0),
        })
    }

    /// The control of `placed`, made if it has none, or made again if its
    /// kind or purpose changed.
    fn control(&mut self, placed: &PlacedTextField) -> Option<&mut Control> {
        let field = &placed.field;
        let stale = self.controls.get(&placed.id).is_some_and(|control| {
            control.field.kind != field.kind || control.field.purpose != field.purpose
        });
        if stale && let Some(control) = self.controls.remove(&placed.id) {
            control.wrapper.remove();
        }
        if !self.controls.contains_key(&placed.id) {
            match self.make(placed.id, field) {
                Ok(control) => {
                    self.controls.insert(placed.id, control);
                }
                Err(error) => {
                    web_sys::console::warn_1(&error);
                    return None;
                }
            }
        }
        self.controls.get_mut(&placed.id)
    }

    fn make(&self, id: u32, field: &Arc<TextField>) -> Result<Control, JsValue> {
        let wrapper: HtmlElement = self.document.create_element("div")?.dyn_into()?;
        let element: HtmlElement = match field.kind {
            TextFieldKind::SingleLine => {
                let input: HtmlInputElement = self.document.create_element("input")?.dyn_into()?;
                let (kind, mode) = match field.purpose {
                    TextFieldPurpose::Text => ("text", "text"),
                    TextFieldPurpose::Number => ("text", "decimal"),
                    TextFieldPurpose::Search => ("search", "search"),
                    TextFieldPurpose::Email => ("email", "email"),
                    TextFieldPurpose::Url => ("url", "url"),
                };
                input.set_type(kind);
                input.set_autocomplete("off");
                let _ = js_sys::Reflect::set(&input, &"inputMode".into(), &mode.into());
                input.into()
            }
            TextFieldKind::Rich => {
                let editor: HtmlElement = self.document.create_element("div")?.dyn_into()?;
                editor.set_content_editable("true");
                editor.set_spellcheck(true);
                editor
            }
            TextFieldKind::MultiLine => {
                let area: HtmlTextAreaElement =
                    self.document.create_element("textarea")?.dyn_into()?;
                area.set_autocomplete("off");
                area.into()
            }
        };
        if field.kind == TextFieldKind::Rich {
            element.set_class_name(&format!("{CONTROL_CLASS} viewwire-rich"));
        } else {
            element.set_class_name(CONTROL_CLASS);
        }
        let saved = rich::Saved::default();
        wrapper.set_class_name("viewwire-field-clip");
        wrapper.append_child(&element)?;
        self.container.append_child(&wrapper)?;
        let mut listeners = Vec::new();
        let submits = field.kind == TextFieldKind::SingleLine;
        for (name, event) in [
            ("input", FieldEvent::Changed(id)),
            ("select", FieldEvent::Changed(id)),
            ("selectionchange", FieldEvent::Changed(id)),
            ("focus", FieldEvent::Focused(id)),
            ("blur", FieldEvent::Blurred(id)),
            ("keydown", FieldEvent::Submitted(id)),
        ] {
            let events = self.events.clone();
            let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
                if let FieldEvent::Submitted(_) = event {
                    let Some(key) = e.dyn_ref::<web_sys::KeyboardEvent>() else {
                        return;
                    };
                    if !submits || key.key() != "Enter" || key.is_composing() {
                        return;
                    }
                }
                events.borrow_mut().push(event);
            });
            element.add_event_listener_with_callback(name, listener.as_ref().unchecked_ref())?;
            listeners.push(listener);
        }
        let mut document_listeners = Vec::new();
        let mut unfocused = None;
        let items = rich::Items::default();
        let replaying = Rc::new(Cell::new(false));
        if field.kind == TextFieldKind::Rich {
            let drawn = Rc::new(Unfocused::new(&self.document, &wrapper)?);
            let shared = (&items, &replaying);
            self.listen_rich(id, &element, &saved, &drawn, shared, &mut listeners)?;
            unfocused = Some(drawn);
            // The document hears every change of the selection, a field
            // none of them.
            let (document, editor, kept) = (self.document.clone(), element.clone(), saved.clone());
            let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                rich::save(&document, &editor, &kept);
            });
            self.document.add_event_listener_with_callback(
                "selectionchange",
                listener.as_ref().unchecked_ref(),
            )?;
            document_listeners.push(("selectionchange", listener));
        }
        Ok(Control {
            wrapper,
            element,
            field: field.clone(),
            shown: None,
            saved,
            unfocused,
            items,
            replaying,
            _listeners: listeners,
            document_listeners,
        })
    }

    /// What a rich text field's control does besides a plain one's: keeps
    /// its selection when it loses the focus, as it does as the selection
    /// changes, and draws it in gray until it has the focus again, pastes
    /// and drops plain text
    /// only, checks a checklist item pressed on its box, starts a new
    /// checklist item unchecked, makes a list of a line that starts with
    /// its Markdown, and handles its shortcuts.
    fn listen_rich(
        &self,
        id: u32,
        element: &HtmlElement,
        saved: &rich::Saved,
        unfocused: &Rc<Unfocused>,
        (items, replaying): (&rich::Items, &Rc<Cell<bool>>),
        listeners: &mut Vec<Closure<dyn FnMut(web_sys::Event)>>,
    ) -> Result<(), JsValue> {
        let mut on = |name: &str, handler: Box<dyn FnMut(web_sys::Event)>| {
            let listener = Closure::<dyn FnMut(web_sys::Event)>::new(handler);
            let added =
                element.add_event_listener_with_callback(name, listener.as_ref().unchecked_ref());
            listeners.push(listener);
            added
        };
        let (document, editor, kept) = (self.document.clone(), element.clone(), saved.clone());
        let drawn = unfocused.clone();
        on(
            "blur",
            Box::new(move |_| {
                rich::save(&document, &editor, &kept);
                drawn.show(&editor, kept.borrow().as_ref());
            }),
        )?;
        let drawn = unfocused.clone();
        on("focus", Box::new(move |_| drawn.hide()))?;
        let (editor, drawn) = (element.clone(), unfocused.clone());
        on("scroll", Box::new(move |_| drawn.place(&editor)))?;
        let document = self.document.clone();
        on(
            "paste",
            Box::new(move |event: web_sys::Event| {
                // Pasted markup never reaches the content: only its text.
                event.prevent_default();
                let text = event
                    .dyn_ref::<web_sys::ClipboardEvent>()
                    .and_then(web_sys::ClipboardEvent::clipboard_data)
                    .and_then(|data| data.get_data("text/plain").ok())
                    .unwrap_or_default();
                rich::insert_text(&document, &text);
            }),
        )?;
        for name in ["dragover", "drop"] {
            on(
                name,
                Box::new(|event: web_sys::Event| event.prevent_default()),
            )?;
        }
        let (items, replaying) = (items.clone(), replaying.clone());
        let (editor, kept) = (element.clone(), items.clone());
        on(
            "beforeinput",
            Box::new(move |event: web_sys::Event| {
                if input_type(&event) == "insertParagraph" {
                    rich::keep_items(&editor, &kept);
                }
            }),
        )?;
        let (document, editor, selection) = (self.document.clone(), element.clone(), saved.clone());
        on(
            "input",
            Box::new(
                move |event: web_sys::Event| match input_type(&event).as_str() {
                    "insertParagraph" => rich::uncheck_new_items(&editor, &items),
                    "insertText" => {
                        let space = event
                            .dyn_ref::<web_sys::InputEvent>()
                            .and_then(web_sys::InputEvent::data)
                            .is_some_and(|data| data == " ");
                        // Keys typed from held ones make their lists
                        // themselves: an editing command run inside the
                        // input event of another is ignored.
                        if space && !replaying.get() {
                            rich::auto_list(&document, &editor, &selection);
                        }
                    }
                    _ => {}
                },
            ),
        )?;
        for name in ["keydown", "keyup"] {
            let (document, editor, selection) =
                (self.document.clone(), element.clone(), saved.clone());
            let (events, mac, down) = (self.events.clone(), self.mac, name == "keydown");
            on(
                name,
                Box::new(move |event: web_sys::Event| {
                    let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>() else {
                        return;
                    };
                    if key.is_composing() {
                        return;
                    }
                    let held = Held {
                        shift: key.shift_key(),
                        control: key.ctrl_key(),
                        alt: key.alt_key(),
                        meta: key.meta_key(),
                    };
                    let Some(shortcut) = shortcuts::shortcut(&key.key(), &key.code(), held, mac)
                    else {
                        return;
                    };
                    if let Shortcut::InList(_) = shortcut
                        && !rich::in_list(&document, &editor)
                    {
                        return;
                    }
                    // The key is the field's: neither the browser nor the
                    // app has it, its release included.
                    event.prevent_default();
                    event.stop_propagation();
                    if !down {
                        return;
                    }
                    let changed = match shortcut {
                        Shortcut::Command(command) | Shortcut::InList(command) => {
                            rich::apply(&document, &editor, &selection, command)
                        }
                        Shortcut::ToggleCheck => rich::toggle_checks(&document, &editor),
                        Shortcut::MoveItem { up } => rich::move_item(&document, &editor, up),
                    };
                    // The browser's commands report their change with an
                    // input event; a change of the page's own does not.
                    if changed {
                        events.borrow_mut().push(FieldEvent::Changed(id));
                    }
                }),
            )?;
        }
        let events = self.events.clone();
        on(
            "pointerdown",
            Box::new(move |event: web_sys::Event| {
                let Some(pointer) = event.dyn_ref::<web_sys::PointerEvent>() else {
                    return;
                };
                let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
                if let Some(target) = target
                    && rich::toggle_check(&target, pointer.client_x())
                {
                    // The caret stays where it was.
                    event.prevent_default();
                    events.borrow_mut().push(FieldEvent::Changed(id));
                }
            }),
        )?;
        Ok(())
    }
}

/// The `inputType` of an input event, or nothing.
fn input_type(event: &web_sys::Event) -> String {
    event
        .dyn_ref::<web_sys::InputEvent>()
        .map(web_sys::InputEvent::input_type)
        .unwrap_or_default()
}

impl Control {
    fn show(&mut self, placed: &PlacedTextField, page: &Mat4, order: usize) {
        let field = &placed.field;
        let wrapper = &self.wrapper;
        set(wrapper, "display", "block");
        set(wrapper, "opacity", &placed.opacity.to_string());
        set(wrapper, "z-index", &(order + 1).to_string());
        let inner = match &placed.clip {
            Some(clip) => {
                set(wrapper, "transform", &matrix3d(&page.mul(&clip.transform)));
                set(wrapper, "width", &px(clip.width));
                set(wrapper, "height", &px(clip.height));
                set(wrapper, "overflow", "hidden");
                clip.field
            }
            None => {
                set(wrapper, "transform", &matrix3d(page));
                set(wrapper, "width", "0");
                set(wrapper, "height", "0");
                set(wrapper, "overflow", "visible");
                placed.transform
            }
        };
        let element = &self.element;
        // Laid out `k` times as large, and scaled down as much.
        let k = enlargement(field.font.size);
        set(
            element,
            "transform",
            &matrix3d(&inner.mul(&Mat4::scale(1.0 / k, 1.0 / k))),
        );
        set(element, "width", &px(placed.width * k));
        set(element, "height", &px(placed.height * k));
        let restyled = !Arc::ptr_eq(&self.field, field) || self.shown.is_none();
        if restyled {
            self.style(field);
        }
        if self.shown.is_none_or(|shown| field.revision > shown) {
            self.set_value(&field.value);
            self.shown = Some(field.revision);
        }
        if let Some(unfocused) = &self.unfocused {
            if restyled {
                unfocused.set_text_color(field.color);
            }
            // A caret drawn follows the field as it moves, and its text
            // as it is laid out anew.
            unfocused.place(element);
        }
        self.field = field.clone();
    }

    fn style(&self, field: &TextField) {
        let element = &self.element;
        let font = &field.font;
        let generic = matches!(
            font.family.as_str(),
            "serif" | "sans-serif" | "monospace" | "system-ui" | "cursive" | "fantasy"
        );
        // The family has only letters, digits, spaces, and hyphens.
        let family = if generic {
            font.family.clone()
        } else {
            format!("\"{}\"", font.family)
        };
        let style = if font.italic { "italic" } else { "normal" };
        let k = enlargement(font.size);
        set(
            element,
            "font",
            &format!(
                "{style} {} {} {family}",
                font.weight,
                px(control_font(font.size))
            ),
        );
        set(element, "color", &css_color(field.color));
        set(element, "caret-color", &css_color(field.color));
        // What `display.css` draws a checked checklist item's box with.
        set(element, "--viewwire-accent", &css_color(field.accent));
        set(
            element,
            "padding",
            &format!("{} {}", px(field.padding_y * k), px(field.padding_x * k)),
        );
        let align = match field.alignment {
            HorizontalAlignment::Left => "start",
            HorizontalAlignment::Center => "center",
            HorizontalAlignment::Right => "end",
        };
        set(element, "text-align", align);
        if field.kind == TextFieldKind::Rich {
            let _ = element.dataset().set("placeholder", &field.placeholder);
        } else {
            let _ = js_sys::Reflect::set(
                element,
                &"placeholder".into(),
                &field.placeholder.as_str().into(),
            );
        }
    }

    fn set_value(&self, value: &str) {
        if self.field.kind == TextFieldKind::Rich {
            // The selection was in the content replaced.
            self.saved.borrow_mut().take();
            if let Some(unfocused) = &self.unfocused {
                unfocused.hide();
            }
            if let Some(document) = self.element.owner_document()
                && let Err(error) = rich::build(&document, &self.element, value)
            {
                web_sys::console::warn_1(&error);
            }
        } else if let Some(input) = self.element.dyn_ref::<HtmlInputElement>() {
            input.set_value(value);
        } else if let Some(area) = self.element.dyn_ref::<HtmlTextAreaElement>() {
            area.set_value(value);
        }
    }
}

/// The smallest font, in CSS pixels, at which iOS's Safari does not zoom
/// the page in on a text field that takes the focus.
///
/// Apple documents no such number: 16 is Safari's behavior as web
/// developers have long reported it, and as it was seen on an iPhone in
/// December 2026, where the home screen's field, at 14, zoomed the page
/// in and left it zoomed. The tests pin it as a literal, so that a change
/// here is a change to them too.
pub(crate) const LEAST_UNZOOMED_FONT: f32 = 16.0;

/// How many times as large a field's control is laid out, and its font
/// set, so that the font is at least [`LEAST_UNZOOMED_FONT`]; its
/// transform scales it down as much, so that it looks the same. Safari
/// on iOS zooms in on a smaller font and stays zoomed after the
/// keyboard is dismissed, clipping the scene on every side. The viewport
/// meta tag's `maximum-scale=1` stops that too; this is for a page
/// without it, or a browser that ignores it.
fn enlargement(font_size: f32) -> f32 {
    if font_size > 0.0 && font_size < LEAST_UNZOOMED_FONT {
        LEAST_UNZOOMED_FONT / font_size
    } else {
        1.0
    }
}

/// The font size, in CSS pixels, that a field's control is given: its
/// own enlarged by [`enlargement`], and never under
/// [`LEAST_UNZOOMED_FONT`], even for a size that is zero or not a
/// number, which no enlargement can bring up.
fn control_font(font_size: f32) -> f32 {
    let size = font_size * enlargement(font_size);
    if size.is_finite() {
        size.max(LEAST_UNZOOMED_FONT)
    } else {
        LEAST_UNZOOMED_FONT
    }
}

fn set(element: &HtmlElement, property: &str, value: &str) {
    let _ = element.style().set_property(property, value);
}

fn px(value: f32) -> String {
    format!("{value}px")
}

/// A CSS color for one of the scene's, clamped to the SDR range.
fn css_color(color: Color) -> String {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "rgba({}, {}, {}, {})",
        byte(color.red),
        byte(color.green),
        byte(color.blue),
        color.alpha
    )
}

/// The CSS `matrix3d` of `m`, which CSS also writes column by column,
/// with its column of z made that of the identity.
///
/// A control and its clip are flat: every point of them has z 0, so
/// that column moves none of them. But a browser hit-tests an element
/// through the inverse of its transform, and an element whose transform
/// has none takes no tap at all: a field in a scrolled view, whose
/// layers drop z, had a column of zeros, and on an iPad a tap on it
/// brought up no keyboard and a long press offered no Paste.
fn matrix3d(m: &Mat4) -> String {
    let mut m = m.0;
    m[8..12].copy_from_slice(&[0.0, 0.0, 1.0, 0.0]);
    let values: Vec<String> = m.iter().map(|value| value.to_string()).collect();
    format!("matrix3d({})", values.join(", "))
}

/// The number of Unicode scalar values in `text` before its UTF-16 offset
/// `utf16`, as a browser counts a selection, clamped to the text.
/// Removes the changes from `events` and returns the fields they are of,
/// each once, in the order they first changed.
fn take_changes(events: &mut Vec<FieldEvent>) -> Vec<u32> {
    let mut changed = Vec::new();
    events.retain(|event| match *event {
        FieldEvent::Changed(id) => {
            if !changed.contains(&id) {
                changed.push(id);
            }
            false
        }
        _ => true,
    });
    changed
}

/// Drops the focus and blur events from index `from` on, of a focus
/// that came and went in between and that no one is to hear of.
fn forget_focus(events: &mut Vec<FieldEvent>, from: usize) {
    let mut index = 0;
    events.retain(|event| {
        index += 1;
        index <= from || !matches!(event, FieldEvent::Focused(_) | FieldEvent::Blurred(_))
    });
}

pub fn scalar_offset(text: &str, utf16: u32) -> u32 {
    let mut units = 0;
    let mut scalars = 0;
    for c in text.chars() {
        if units >= utf16 as usize {
            break;
        }
        units += c.len_utf16();
        scalars += 1;
    }
    scalars
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_taken_alone_and_once() {
        let mut events = vec![
            FieldEvent::Changed(2),
            FieldEvent::Focused(1),
            FieldEvent::Changed(1),
            FieldEvent::Changed(2),
            FieldEvent::Blurred(1),
        ];
        assert_eq!(take_changes(&mut events), [2, 1]);
        assert_eq!(events, [FieldEvent::Focused(1), FieldEvent::Blurred(1)]);
        assert_eq!(take_changes(&mut events), [] as [u32; 0]);
    }

    #[test]
    fn a_focus_that_came_and_went_is_forgotten() {
        let mut events = vec![FieldEvent::Blurred(2), FieldEvent::Focused(1)];
        events.extend([
            FieldEvent::Blurred(3),
            FieldEvent::Focused(1),
            FieldEvent::Changed(1),
            FieldEvent::Blurred(1),
            FieldEvent::Focused(3),
        ]);
        forget_focus(&mut events, 2);
        assert_eq!(
            events,
            [
                FieldEvent::Blurred(2),
                FieldEvent::Focused(1),
                FieldEvent::Changed(1)
            ]
        );
    }

    #[test]
    fn offsets_count_scalar_values() {
        assert_eq!(scalar_offset("abc", 2), 2);
        // An emoji is two UTF-16 units and one scalar value.
        assert_eq!(scalar_offset("a\u{1f600}b", 3), 2);
        assert_eq!(scalar_offset("\u{4f60}\u{597d}", 1), 1);
        assert_eq!(scalar_offset("ab", 9), 2);
    }

    #[test]
    fn colors_and_matrices_are_css() {
        let color = Color {
            red: 1.0,
            green: 0.5,
            blue: 2.0,
            alpha: 0.25,
        };
        assert_eq!(css_color(color), "rgba(255, 128, 255, 0.25)");
        assert_eq!(
            matrix3d(&Mat4::translation(3.0, 4.0, 0.0)),
            "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 3, 4, 0, 1)"
        );
    }

    #[test]
    fn a_matrix_that_drops_z_is_still_invertible_in_css() {
        let mut flat = Mat4::translation(3.0, 4.0, 5.0);
        flat.0[8..12].fill(0.0);
        assert_eq!(
            matrix3d(&flat),
            "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 3, 4, 5, 1)"
        );
    }

    // 16 below is iOS Safari's threshold, written out rather than taken
    // from LEAST_UNZOOMED_FONT, whose comment says where it comes from.
    #[test]
    fn a_small_font_is_laid_out_at_16_css_pixels_and_scaled_down() {
        assert_eq!(enlargement(8.0), 2.0);
        assert_eq!(enlargement(15.0) * 15.0, 16.0);
        assert_eq!(enlargement(16.0), 1.0);
        assert_eq!(enlargement(34.0), 1.0);
        assert_eq!(enlargement(0.0), 1.0);
    }

    #[test]
    fn a_controls_font_is_never_under_the_size_safari_zooms_at() {
        for size in [
            0.0,
            -3.0,
            0.5,
            8.0,
            14.0,
            15.9,
            16.0,
            34.0,
            f32::NAN,
            f32::INFINITY,
        ] {
            let font = control_font(size);
            assert!(
                font >= LEAST_UNZOOMED_FONT && font.is_finite(),
                "{size} gave {font}"
            );
        }
        assert_eq!(control_font(14.0), 16.0);
        assert_eq!(control_font(34.0), 34.0);
    }
}
