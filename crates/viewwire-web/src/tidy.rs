//! Puts a rich text field's content back in the form that
//! [`crate::rich::build`] makes from its Markdown, after the browser's
//! editing commands left it otherwise: no style in a line that its block
//! cannot show or has already. What the field draws is then what its
//! Markdown says.

use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlElement, Node};

use crate::rich::{Exec, Kept, elements_in, exec};

/// Takes out of each line inside `element` the styles that its block
/// cannot show or has already, which the browser's commands leave there:
/// every style of code, which Markdown's code cannot hold, with the
/// browser's own command, so that undo takes it back; and the weight the
/// browser sets on text in a heading, which is bold already, as it takes
/// bold away. The selection stays where it was in the text. Returns
/// whether it changed the content besides the browser's commands.
pub fn styles(document: &Document, element: &HtmlElement) -> bool {
    let styled_code: Vec<Element> = elements_in(element, "pre")
        .into_iter()
        .filter(|pre| pre.query_selector("*:not(br)").ok().flatten().is_some())
        .collect();
    if !styled_code.is_empty()
        && let Some(selection) = document.get_selection().ok().flatten()
    {
        let kept = Offsets::now(document, element);
        for pre in &styled_code {
            if selection.select_all_children(pre).is_ok() {
                exec(document, Exec::RemoveFormat, "");
            }
        }
        kept.restore(document, element);
    }
    let weighted = elements_in(element, "h1 [style], h2 [style], h3 [style]");
    if weighted.is_empty() {
        return false;
    }
    let kept = Kept::now(document);
    let mut changed = false;
    for styled in weighted {
        let Ok(html) = styled.clone().dyn_into::<HtmlElement>() else {
            continue;
        };
        let style = html.style();
        if style
            .get_property_value("font-weight")
            .unwrap_or_default()
            .is_empty()
        {
            continue;
        }
        let _ = style.remove_property("font-weight");
        changed = true;
        let bare = matches!(
            styled.tag_name().to_ascii_uppercase().as_str(),
            "SPAN" | "FONT"
        ) && style.length() == 0;
        if bare {
            unwrap(&styled);
        }
    }
    kept.restore(document);
    changed
}

/// Puts the children of `element` where it is, and removes it.
fn unwrap(element: &Element) {
    let Some(parent) = element.parent_node() else {
        return;
    };
    while let Some(child) = element.first_child() {
        if parent.insert_before(&child, Some(element)).is_err() {
            return;
        }
    }
    element.remove();
}

/// Where the selection is in the text of a field, counted in UTF-16 code
/// units from its start, kept while the browser's commands make its
/// nodes anew.
struct Offsets(Option<(u32, u32)>);

impl Offsets {
    fn now(document: &Document, element: &HtmlElement) -> Offsets {
        let units = |node: &Node, offset: u32| {
            let range = document.create_range().ok()?;
            range.set_start(element, 0).ok()?;
            range.set_end(node, offset).ok()?;
            Some(String::from(range.to_string()).encode_utf16().count() as u32)
        };
        Offsets(
            document
                .get_selection()
                .ok()
                .flatten()
                .and_then(|selection| {
                    Some((
                        units(&selection.anchor_node()?, selection.anchor_offset())?,
                        units(&selection.focus_node()?, selection.focus_offset())?,
                    ))
                }),
        )
    }

    fn restore(&self, document: &Document, element: &HtmlElement) {
        let Some((anchor, focus)) = self.0 else {
            return;
        };
        let texts = text_nodes(element);
        let point = |mut units: u32| -> Option<(Node, u32)> {
            for text in &texts {
                let length = text
                    .text_content()
                    .unwrap_or_default()
                    .encode_utf16()
                    .count() as u32;
                if units <= length {
                    return Some((text.clone(), units));
                }
                units -= length;
            }
            None
        };
        if let (Some((a, at)), Some((f, to)), Some(selection)) = (
            point(anchor),
            point(focus),
            document.get_selection().ok().flatten(),
        ) {
            let _ = selection.set_base_and_extent(&a, at, &f, to);
        }
    }
}

/// The text nodes inside `node`, in order.
fn text_nodes(node: &Node) -> Vec<Node> {
    let mut out = Vec::new();
    let children = node.child_nodes();
    for index in 0..children.length() {
        if let Some(child) = children.item(index) {
            if child.node_type() == Node::TEXT_NODE {
                out.push(child);
            } else {
                out.extend(text_nodes(&child));
            }
        }
    }
    out
}
