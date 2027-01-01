//! Puts a rich text field's content back in the form that
//! [`crate::rich::build`] makes from its Markdown, after the browser's
//! editing commands left it otherwise: each line a block of its own, and
//! no style in a line that its block cannot show or has already. What the
//! field draws is then what its Markdown says.

use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlElement, Node};

use crate::rich::{Exec, Kept, elements_in, exec};

/// Makes each line of a block that holds several, which the browser
/// makes as it gives several lines one block, a block of its own, as
/// [`crate::rich::build`] makes them from the same Markdown: the browser's block
/// commands on one line of such a block would nest another block in it,
/// whose lines are drawn as the outer block's but read as their own.
/// The selection stays where it was. Returns whether it changed the
/// content.
pub fn lines(document: &Document, element: &HtmlElement) -> bool {
    let joined: Vec<Element> = elements_in(element, "h1, h2, h3, h4, h5, h6, pre, div, p")
        .into_iter()
        .filter(|block| separator(block).is_some())
        .filter(|block| block.closest("li").ok().flatten().is_none())
        .collect();
    if joined.is_empty() {
        return false;
    }
    let kept = Kept::now(document);
    for block in joined {
        let mut block = block;
        while let Some(brk) = separator(&block) {
            let Some(rest) = split_after(document, &block, &brk) else {
                break;
            };
            brk.remove();
            // An empty line holds the caret with a line break.
            for line in [&block, &rest] {
                if !shows(line.as_ref())
                    && let Ok(hold) = document.create_element("br")
                {
                    let _ = line.append_child(&hold);
                }
            }
            block = rest;
        }
    }
    kept.restore(document);
    true
}

/// Moves what follows `brk` in `block` into a new block of the same tag
/// after it, splitting the spans that hold both, and returns the new
/// block. The nodes that move whole are the same nodes, so that a
/// selection kept with them can be restored.
fn split_after(document: &Document, block: &Element, brk: &Element) -> Option<Element> {
    let range = document.create_range().ok()?;
    range.set_start_after(brk).ok()?;
    range.set_end(block, block.child_nodes().length()).ok()?;
    let rest = range.extract_contents().ok()?;
    let next = document
        .create_element(&block.tag_name().to_ascii_lowercase())
        .ok()?;
    next.append_child(&rest).ok()?;
    block.after_with_node_1(&next).ok()?;
    Some(next)
}

/// The first line break in `block`, outside the blocks within it, that
/// ends a line and not the block: one that something follows.
fn separator(block: &Element) -> Option<Element> {
    elements_in(block, "br").into_iter().find(|brk| {
        line_of(brk.as_ref()).as_ref() == Some(block.as_ref()) && followed(brk.as_ref(), block)
    })
}

/// The element of the line that `node` is in: the nearest block, list
/// item, or list around it.
pub fn line_of(node: &Node) -> Option<Node> {
    let mut at = node.parent_node();
    while let Some(parent) = at {
        if let Some(element) = parent.dyn_ref::<Element>()
            && matches!(
                element.tag_name().to_ascii_uppercase().as_str(),
                "DIV" | "P" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "PRE" | "LI" | "UL" | "OL"
            )
        {
            return Some(parent);
        }
        at = parent.parent_node();
    }
    None
}

/// Whether anything that shows follows `node` before the end of `line`,
/// an element around it.
pub fn followed(node: &Node, line: &Node) -> bool {
    let mut at = node.clone();
    while &at != line {
        let mut next = at.next_sibling();
        while let Some(sibling) = next {
            if shows(&sibling) {
                return true;
            }
            next = sibling.next_sibling();
        }
        match at.parent_node() {
            Some(parent) => at = parent,
            None => return false,
        }
    }
    false
}

/// Whether `node` shows anything: text, or a line break.
pub fn shows(node: &Node) -> bool {
    if node.node_type() == Node::TEXT_NODE {
        return !node.text_content().unwrap_or_default().is_empty();
    }
    node.dyn_ref::<Element>().is_some_and(|element| {
        element.tag_name().eq_ignore_ascii_case("br")
            || !element.text_content().unwrap_or_default().is_empty()
            || element.query_selector("br").ok().flatten().is_some()
    })
}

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
        .filter(|pre| pre.query_selector(STYLED).ok().flatten().is_some())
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

/// The elements that style text, which the browser's commands make, as
/// the reader in `rich.rs` takes them; a bare `span` styles nothing.
const STYLED: &str = "b, strong, i, em, u, s, strike, del, font, [style]";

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
/// nodes anew. Each end also keeps whether it was at the start of what
/// follows, rather than at the end of what precedes, which the count
/// alone cannot tell where one line ends and the next starts.
pub(crate) struct Offsets(Option<((u32, bool), (u32, bool))>);

impl Offsets {
    pub(crate) fn now(document: &Document, element: &HtmlElement) -> Offsets {
        let point = |node: &Node, offset: u32| {
            let range = document.create_range().ok()?;
            range.set_start(element, 0).ok()?;
            range.set_end(node, offset).ok()?;
            let units = String::from(range.to_string()).encode_utf16().count() as u32;
            let at_start = if node.node_type() == Node::TEXT_NODE {
                offset == 0
            } else {
                offset < node.child_nodes().length()
            };
            Some((units, at_start))
        };
        Offsets(
            document
                .get_selection()
                .ok()
                .flatten()
                .and_then(|selection| {
                    Some((
                        point(&selection.anchor_node()?, selection.anchor_offset())?,
                        point(&selection.focus_node()?, selection.focus_offset())?,
                    ))
                }),
        )
    }

    pub(crate) fn restore(&self, document: &Document, element: &HtmlElement) {
        let Some((anchor, focus)) = self.0 else {
            return;
        };
        let texts = text_nodes(element);
        let point = |(mut units, at_start): (u32, bool)| -> Option<(Node, u32)> {
            for text in &texts {
                let length = text
                    .text_content()
                    .unwrap_or_default()
                    .encode_utf16()
                    .count() as u32;
                if units < length || (units == length && !at_start) {
                    return Some((text.clone(), units));
                }
                units -= length;
            }
            let last = texts.last()?;
            let length = last
                .text_content()
                .unwrap_or_default()
                .encode_utf16()
                .count();
            Some((last.clone(), length as u32))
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
