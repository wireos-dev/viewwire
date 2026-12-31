//! A rich text field's selection while the field has not the focus,
//! drawn in gray, as macOS draws the selection of a window that is not
//! the key window. An editing command sent to such a field applies at
//! that selection (see [`Fields::command`](crate::fields::Fields::command)),
//! and a selection nobody can see would make it act at a place nobody
//! can see: an iPad, for one, draws no selection or caret outside the
//! field with the focus.
//!
//! A selected range is drawn with the CSS Custom Highlight API, which
//! paints a background under the range's text without touching the
//! content, and follows the text as it scrolls, wraps, or changes.
//! Safari has it since 17.2, Chrome since 105; a browser without it
//! draws no range. A collapsed selection, a caret, has no text to paint,
//! so it is an element of its own, over the field.

use std::cell::{Cell, RefCell};

use viewwire_display::Color;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, Range};

/// The highlight of a range on a light page, which `display.css` paints
/// in a light gray.
const LIGHT_HIGHLIGHT: &str = "viewwire-unfocused-light";
/// The highlight of a range on a dark page, painted in a dark gray.
const DARK_HIGHLIGHT: &str = "viewwire-unfocused-dark";

/// The width of the gray caret, in CSS pixels on the screen: that of
/// the caret of UIKit's text views, 2 points, which iPad users see in
/// every other field.
const CARET_WIDTH: f64 = 2.0;

/// The line height of a field's control, as a multiple of its font size:
/// `line-height` of `.viewwire-field` in `display.css`. For a caret in
/// an empty line, where the browser gives a collapsed range no box.
const LINE_HEIGHT: f64 = 1.25;

/// Whether a field's text, of color `text`, is drawn on a dark page:
/// light text is. The gray of its unfocused selection must read on that
/// page, so a dark page has a dark gray, as macOS's dark appearance does.
pub fn on_dark_page(text: Color) -> bool {
    // Relative luminance as WCAG 2 defines it, from sRGB: the transfer
    // function of IEC 61966-2-1 and the weights of ITU-R BT.709.
    let linear = |value: f32| {
        let value = value.clamp(0.0, 1.0);
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(text.red) + 0.7152 * linear(text.green) + 0.0722 * linear(text.blue);
    // Half way between black and white text.
    luminance > 0.5
}

/// A rectangle, in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// Where the caret is drawn, in the field's own CSS pixels, from its
/// place on the screen: `caret` is the collapsed range's box on the
/// screen, `field` the field's, and `size` the field's own size, which
/// its transform scales to `field`'s. A transform that rotates the field
/// is not undone. Nothing when the caret is outside the field, as when
/// the field has scrolled it out of view.
pub fn caret_place(caret: Rect, field: Rect, size: (f64, f64)) -> Option<Rect> {
    if size.0 <= 0.0 || size.1 <= 0.0 || field.width <= 0.0 || field.height <= 0.0 {
        return None;
    }
    let (scale_x, scale_y) = (field.width / size.0, field.height / size.1);
    let place = Rect {
        left: (caret.left - field.left) / scale_x,
        top: (caret.top - field.top) / scale_y,
        width: CARET_WIDTH / scale_x,
        height: caret.height / scale_y,
    };
    let inside = place.left + place.width > 0.0
        && place.left < size.0
        && place.top + place.height > 0.0
        && place.top < size.1;
    inside.then_some(place)
}

/// What a rich text field draws of its selection while it has not the
/// focus.
pub struct Unfocused {
    /// A box over the field, laid out as the field is, that clips the
    /// caret to it.
    overlay: HtmlElement,
    caret: HtmlElement,
    /// The range drawn as a highlight, and the highlight's name.
    range: RefCell<Option<(Range, &'static str)>>,
    /// The collapsed range drawn as a caret.
    collapsed: RefCell<Option<Range>>,
    dark: Cell<bool>,
}

impl Unfocused {
    /// Nothing drawn yet, with its overlay after `editor`, in `wrapper`.
    pub fn new(document: &Document, wrapper: &HtmlElement) -> Result<Unfocused, JsValue> {
        let overlay: HtmlElement = document.create_element("div")?.dyn_into()?;
        overlay.set_class_name("viewwire-rich-unfocused");
        let caret: HtmlElement = document.create_element("div")?.dyn_into()?;
        caret.set_class_name("viewwire-rich-caret");
        overlay.append_child(&caret)?;
        wrapper.append_child(&overlay)?;
        Ok(Unfocused {
            overlay,
            caret,
            range: RefCell::default(),
            collapsed: RefCell::default(),
            dark: Cell::new(false),
        })
    }

    /// Says whether the field's page is dark, from its text color.
    pub fn set_text_color(&self, text: Color) {
        self.dark.set(on_dark_page(text));
    }

    /// Draws `range`, the selection `editor` had when it lost the focus.
    pub fn show(&self, editor: &HtmlElement, range: Option<&Range>) {
        self.hide();
        let Some(range) = range else {
            return;
        };
        if range.collapsed() {
            *self.collapsed.borrow_mut() = Some(range.clone());
            self.place(editor);
            return;
        }
        let name = if self.dark.get() {
            DARK_HIGHLIGHT
        } else {
            LIGHT_HIGHLIGHT
        };
        if let Some(highlight) = highlight(name) {
            highlight.add(range);
            *self.range.borrow_mut() = Some((range.clone(), name));
        }
    }

    /// Draws nothing, as when the field takes the focus, its content is
    /// replaced, or it is removed.
    pub fn hide(&self) {
        if let Some((range, name)) = self.range.borrow_mut().take()
            && let Some(highlight) = highlight(name)
        {
            highlight.delete(&range);
        }
        self.collapsed.borrow_mut().take();
        set(&self.overlay, "display", "none");
    }

    /// Places the caret over `editor` again, if one is drawn, as after
    /// the field scrolled or was laid out anew.
    pub fn place(&self, editor: &HtmlElement) {
        let Some(range) = self.collapsed.borrow().clone() else {
            return;
        };
        let style = editor.style();
        for property in ["transform", "width", "height"] {
            let value = style.get_property_value(property).unwrap_or_default();
            set(&self.overlay, property, &value);
        }
        set(&self.overlay, "display", "block");
        let field = rect(&editor.get_bounding_client_rect());
        let size = (
            f64::from(editor.offset_width()),
            f64::from(editor.offset_height()),
        );
        match caret_box(editor, &range).and_then(|caret| caret_place(caret, field, size)) {
            Some(place) => {
                set(&self.caret, "display", "block");
                set(&self.caret, "left", &px(place.left));
                set(&self.caret, "top", &px(place.top));
                set(&self.caret, "width", &px(place.width));
                set(&self.caret, "height", &px(place.height));
            }
            None => set(&self.caret, "display", "none"),
        }
    }
}

/// The box of the caret at collapsed `range` inside `editor`, on the
/// screen. A browser gives a collapsed range in an empty line, or in an
/// empty field, no box; the caret is then at the start of the element
/// there, a line high.
fn caret_box(editor: &HtmlElement, range: &Range) -> Option<Rect> {
    let own = rect(&range.get_bounding_client_rect());
    if own.height > 0.0 {
        return Some(own);
    }
    let container = range.start_container().ok()?;
    let offset = range.start_offset().ok()?;
    let node = container
        .child_nodes()
        .item(offset)
        .filter(|child| child.dyn_ref::<Element>().is_some())
        .unwrap_or(container);
    let element: Element = match node.dyn_into::<Element>() {
        Ok(element) => element,
        Err(node) => node.parent_element()?,
    };
    let mut place = rect(&element.get_bounding_client_rect());
    let style = web_sys::window()?.get_computed_style(&element).ok()??;
    let length = |name: &str| {
        style
            .get_property_value(name)
            .ok()
            .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    // The field's own CSS pixels to the screen's.
    let scale =
        editor.get_bounding_client_rect().height() / f64::from(editor.offset_height().max(1));
    if editor.is_same_node(Some(&element)) {
        place.left += length("padding-left") * scale;
        place.top += length("padding-top") * scale;
    }
    place.height = length("font-size") * LINE_HEIGHT * scale;
    Some(place)
}

/// The highlight named `name`, registered the first time it is asked
/// for, or nothing in a browser without the CSS Custom Highlight API.
fn highlight(name: &str) -> Option<web_sys::Highlight> {
    let global = js_sys::global();
    let css = js_sys::Reflect::get(&global, &"CSS".into()).ok()?;
    let registry = js_sys::Reflect::get(&css, &"highlights".into()).ok()?;
    if !registry.is_object() || !js_sys::Reflect::has(&global, &"Highlight".into()).ok()? {
        return None;
    }
    let registry: web_sys::HighlightRegistry = registry.unchecked_into();
    if let Some(highlight) = registry.get(name) {
        return Some(highlight);
    }
    let highlight = web_sys::Highlight::new(&[]).ok()?;
    registry.set(name, &highlight);
    Some(highlight)
}

fn rect(rect: &web_sys::DomRect) -> Rect {
    Rect {
        left: rect.left(),
        top: rect.top(),
        width: rect.width(),
        height: rect.height(),
    }
}

fn set(element: &HtmlElement, property: &str, value: &str) {
    let _ = element.style().set_property(property, value);
}

fn px(value: f64) -> String {
    format!("{value}px")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(red: f32, green: f32, blue: f32) -> Color {
        Color {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }

    #[test]
    fn light_text_is_on_a_dark_page() {
        assert!(!on_dark_page(color(0.0, 0.0, 0.0)));
        assert!(!on_dark_page(color(0.2, 0.2, 0.2)));
        assert!(on_dark_page(color(1.0, 1.0, 1.0)));
        assert!(on_dark_page(color(0.9, 0.9, 0.85)));
    }

    #[test]
    fn the_caret_is_placed_in_the_fields_own_pixels() {
        let field = Rect {
            left: 100.0,
            top: 50.0,
            width: 200.0,
            height: 100.0,
        };
        // The field laid out twice as large as it is shown.
        let caret = Rect {
            left: 150.0,
            top: 60.0,
            width: 0.0,
            height: 10.0,
        };
        assert_eq!(
            caret_place(caret, field, (400.0, 200.0)),
            Some(Rect {
                left: 100.0,
                top: 20.0,
                width: CARET_WIDTH * 2.0,
                height: 20.0,
            })
        );
    }

    #[test]
    fn a_caret_outside_the_field_is_not_drawn() {
        let field = Rect {
            left: 0.0,
            top: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let above = Rect {
            left: 10.0,
            top: -30.0,
            width: 0.0,
            height: 20.0,
        };
        assert_eq!(caret_place(above, field, (100.0, 100.0)), None);
        let below = Rect {
            top: 100.0,
            ..above
        };
        assert_eq!(caret_place(below, field, (100.0, 100.0)), None);
        let field_hidden = Rect {
            width: 0.0,
            ..field
        };
        assert_eq!(caret_place(above, field_hidden, (100.0, 100.0)), None);
    }
}
