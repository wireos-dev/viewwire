//! Rich text fields: a `contenteditable` element whose content the
//! display builds from Markdown with `createElement` and text nodes only,
//! never from markup, and reads back into Markdown. The browser edits it;
//! the app's commands are the browser's own editing commands, so that
//! they join its undo history.

use std::cell::RefCell;
use std::rc::Rc;

use viewwire_display::EditCommand;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, Node, Range};

use crate::blocks::{self, Step};
use crate::markdown::{self, Block, BlockKind, Marks};
use crate::shortcuts;
use crate::tidy;

/// Replaces the content of `element` with what `markdown` says. Empty
/// Markdown leaves it empty, so that its placeholder shows.
pub fn build(document: &Document, element: &HtmlElement, markdown: &str) -> Result<(), JsValue> {
    element.set_text_content(None);
    if markdown.is_empty() {
        return Ok(());
    }
    // The lists open, outermost first, each with the kind of its items.
    let mut lists: Vec<(Element, BlockKind)> = Vec::new();
    for block in markdown::parse(markdown) {
        let line: Element = if block.kind.is_list() {
            let depth = block.depth as usize;
            while lists.len() > depth + 1
                || (lists.len() == depth + 1
                    && lists
                        .last()
                        .is_some_and(|(_, kind)| !same_list(*kind, block.kind)))
            {
                lists.pop();
            }
            while lists.len() < depth + 1 {
                let tag = if block.kind == BlockKind::Numbered {
                    "ol"
                } else {
                    "ul"
                };
                let list = document.create_element(tag)?;
                if let Some(marker) = marker(block.kind) {
                    dataset(&list)?.set("marker", marker)?;
                }
                let parent: Node = match lists.last() {
                    Some((outer, _)) => outer
                        .last_element_child()
                        .map_or_else(|| outer.clone().into(), Into::into),
                    None => element.clone().into(),
                };
                parent.append_child(&list)?;
                lists.push((list, block.kind));
            }
            let item = document.create_element("li")?;
            if let BlockKind::Check(checked) = block.kind {
                dataset(&item)?.set("checked", if checked { "true" } else { "false" })?;
            }
            lists.last().expect("made above").0.append_child(&item)?;
            item
        } else {
            lists.clear();
            let tag = match block.kind {
                BlockKind::Title => "h1",
                BlockKind::Heading => "h2",
                BlockKind::Subheading => "h3",
                BlockKind::Code => "pre",
                _ => "div",
            };
            let line = document.create_element(tag)?;
            element.append_child(&line)?;
            line
        };
        fill(document, &line, &block)?;
    }
    Ok(())
}

fn same_list(a: BlockKind, b: BlockKind) -> bool {
    marker(a) == marker(b) && (a == BlockKind::Numbered) == (b == BlockKind::Numbered)
}

/// The `data-marker` of a list of `kind`, which tells the three kinds of
/// unordered list apart.
fn marker(kind: BlockKind) -> Option<&'static str> {
    match kind {
        BlockKind::Bulleted => Some("bulleted"),
        BlockKind::Dashed => Some("dashed"),
        BlockKind::Check(_) => Some("check"),
        _ => None,
    }
}

fn dataset(element: &Element) -> Result<web_sys::DomStringMap, JsValue> {
    Ok(element.clone().dyn_into::<HtmlElement>()?.dataset())
}

/// Puts the styled text of `block` in `line`, or a line break if it has
/// none, so that the empty line can hold the caret.
fn fill(document: &Document, line: &Element, block: &Block) -> Result<(), JsValue> {
    if block.spans.is_empty() {
        let brk: Node = document.create_element("br")?.into();
        line.append_child(&brk)?;
    }
    for span in &block.spans {
        let mut parent: Node = line.clone().into();
        let marks = span.marks;
        for (on, tag) in [
            (marks.bold, "b"),
            (marks.italic, "i"),
            (marks.strike, "s"),
            (marks.underline, "u"),
        ] {
            if on {
                let styled = document.create_element(tag)?;
                parent.append_child(&styled)?;
                parent = styled.into();
            }
        }
        parent.append_child(&document.create_text_node(&span.text))?;
    }
    Ok(())
}

/// The Markdown of what `element` shows.
pub fn read(element: &Element) -> String {
    let mut reader = Reader::default();
    children(element.as_ref(), &mut reader, Marks::default(), None, false);
    reader.end();
    markdown::write(&reader.blocks)
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    current: Option<Block>,
    /// Whether the current block was started by an element, such as a
    /// `div`, and not by a line break: the browser wraps lists and other
    /// blocks in a `div` of its own, which is no line while it holds no
    /// text.
    wrapper: bool,
}

impl Reader {
    fn end(&mut self) {
        if let Some(block) = self.current.take() {
            self.blocks.push(block);
        }
    }

    fn start(&mut self, kind: BlockKind, depth: u32) {
        self.end();
        let mut block = Block::new(kind);
        block.depth = depth;
        self.current = Some(block);
        self.wrapper = false;
    }

    /// Ends the current block as a block element starts within it,
    /// dropping it if it is an empty paragraph that only wraps what
    /// follows.
    fn end_for_block(&mut self) {
        let wraps = self.wrapper
            && self
                .current
                .as_ref()
                .is_some_and(|block| block.kind == BlockKind::Paragraph && block.spans.is_empty());
        if wraps {
            self.current = None;
        }
        self.end();
    }

    /// Starts a block of an element's.
    fn start_element(&mut self, kind: BlockKind, depth: u32) {
        self.end_for_block();
        self.start(kind, depth);
        self.wrapper = true;
    }

    fn text(&mut self, text: &str, marks: Marks) {
        let block = self
            .current
            .get_or_insert_with(|| Block::new(BlockKind::Paragraph));
        block.push(text, marks);
    }
}

fn children(
    node: &Node,
    reader: &mut Reader,
    marks: Marks,
    list: Option<(BlockKind, u32)>,
    in_item: bool,
) {
    let nodes = node.child_nodes();
    for index in 0..nodes.length() {
        if let Some(child) = nodes.item(index) {
            walk(&child, reader, marks, list, in_item);
        }
    }
}

/// Reads `node` into `reader`: `list` is the kind and depth of the list
/// it is in, and `in_item` whether it is within a list item.
fn walk(
    node: &Node,
    reader: &mut Reader,
    marks: Marks,
    list: Option<(BlockKind, u32)>,
    in_item: bool,
) {
    if node.node_type() == Node::TEXT_NODE {
        let text = node.text_content().unwrap_or_default();
        let code = reader
            .current
            .as_ref()
            .is_some_and(|block| block.kind == BlockKind::Code);
        // A line break in code starts a line of its own; elsewhere the
        // browser shows it as a space.
        let mut lines = text.split('\n');
        if let Some(first) = lines.next() {
            reader.text(first, marks);
        }
        for line in lines {
            if code {
                reader.start(BlockKind::Code, 0);
                reader.text(line, marks);
            } else {
                reader.text(" ", marks);
                reader.text(line, marks);
            }
        }
        return;
    }
    let Some(element) = node.dyn_ref::<Element>() else {
        return;
    };
    let tag = element.tag_name().to_ascii_uppercase();
    let mut marks = marks;
    match tag.as_str() {
        "B" | "STRONG" => marks.bold = true,
        "I" | "EM" => marks.italic = true,
        "U" => marks.underline = true,
        "S" | "STRIKE" | "DEL" => marks.strike = true,
        "BR" => {
            // The last line break of a line only holds an empty line
            // open: one that nothing follows in its line, even outside
            // a span the browser wrapped it in.
            if tidy::line_of(node).is_some_and(|line| tidy::followed(node, &line))
                && let Some(block) = &reader.current
            {
                let (kind, depth) = (block.kind, block.depth);
                reader.start(kind, depth);
            }
            return;
        }
        "UL" | "OL" => {
            let kind = if tag == "OL" {
                BlockKind::Numbered
            } else {
                match element.get_attribute("data-marker").as_deref() {
                    Some("dashed") => BlockKind::Dashed,
                    Some("check") => BlockKind::Check(false),
                    _ => BlockKind::Bulleted,
                }
            };
            let depth = list.map_or(0, |(_, depth)| (depth + 1).min(markdown::MAX_DEPTH));
            reader.end_for_block();
            children(node, reader, Marks::default(), Some((kind, depth)), false);
            reader.end();
            return;
        }
        "LI" => {
            let (kind, depth) = list.unwrap_or((BlockKind::Bulleted, 0));
            let kind = match kind {
                BlockKind::Check(_) => BlockKind::Check(
                    element.get_attribute("data-checked").as_deref() == Some("true"),
                ),
                other => other,
            };
            reader.start(kind, depth);
            children(node, reader, Marks::default(), list, true);
            reader.end();
            return;
        }
        "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "PRE" | "DIV" | "P" if !in_item => {
            // A block with neither text nor a line break, which the
            // browser leaves behind, takes no room: it is no line.
            if !tidy::shows(node) {
                return;
            }
            let kind = match tag.as_str() {
                "H1" => BlockKind::Title,
                "H2" => BlockKind::Heading,
                "H3" | "H4" | "H5" | "H6" => BlockKind::Subheading,
                "PRE" => BlockKind::Code,
                _ => BlockKind::Paragraph,
            };
            reader.start_element(kind, 0);
            children(node, reader, Marks::default(), None, false);
            reader.end();
            return;
        }
        _ => {
            // A span or font of the browser's own, which says its style
            // in CSS.
            if let Some(style) = element.dyn_ref::<HtmlElement>().map(HtmlElement::style) {
                let property = |name: &str| style.get_property_value(name).unwrap_or_default();
                let weight = property("font-weight");
                // 600, semibold, and above: the weights that CSS's
                // `bolder` and browsers' bold commands reach.
                if weight == "bold" || weight.parse::<u32>().is_ok_and(|w| w >= 600) {
                    marks.bold = true;
                }
                if property("font-style") == "italic" {
                    marks.italic = true;
                }
                let line = property("text-decoration") + &property("text-decoration-line");
                marks.underline |= line.contains("underline");
                marks.strike |= line.contains("line-through");
            }
        }
    }
    children(node, reader, marks, list, in_item);
}

/// The selection inside a rich text field, kept while the field has not
/// the browser's focus, as when a toolbar on the canvas is pressed.
pub type Saved = Rc<RefCell<Option<Range>>>;

/// The selection's range, if it is inside `element`.
fn selection_in(document: &Document, element: &HtmlElement) -> Option<Range> {
    document
        .get_selection()
        .ok()
        .flatten()
        .filter(|selection| selection.range_count() > 0)
        .and_then(|selection| selection.get_range_at(0).ok())
        .filter(|range| {
            range
                .common_ancestor_container()
                .is_ok_and(|node| element.contains(Some(&node)))
        })
}

/// Keeps a copy of the selection, if it is inside `element`, and the
/// one kept before otherwise: WebKit takes the selection out of a field
/// that loses the focus to a touch before the field hears of it, so the
/// selection is kept as it changes, not only as the focus leaves. The
/// copy follows the content as it changes.
pub fn save(document: &Document, element: &HtmlElement, saved: &Saved) {
    if let Some(range) = selection_in(document, element) {
        *saved.borrow_mut() = Some(range.clone_range());
    }
}

/// The browser's editing commands that the display uses, and no other:
/// none of them inserts markup. `HtmlDocument`, whose `exec_command`
/// takes any name, such as `insertHTML`, is not used, and clippy refuses
/// it.
#[derive(Clone, Copy)]
pub(crate) enum Exec {
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    StrikeThrough,
    RemoveFormat,
    FormatBlock(&'static str),
    InsertOrderedList,
    InsertUnorderedList,
    Indent,
    Outdent,
    InsertText,
    InsertParagraph,
    InsertLineBreak,
    Delete,
    ForwardDelete,
}

impl Exec {
    fn name(self) -> &'static str {
        match self {
            Exec::Undo => "undo",
            Exec::Redo => "redo",
            Exec::Bold => "bold",
            Exec::Italic => "italic",
            Exec::Underline => "underline",
            Exec::StrikeThrough => "strikeThrough",
            Exec::RemoveFormat => "removeFormat",
            Exec::FormatBlock(_) => "formatBlock",
            Exec::InsertOrderedList => "insertOrderedList",
            Exec::InsertUnorderedList => "insertUnorderedList",
            Exec::Indent => "indent",
            Exec::Outdent => "outdent",
            Exec::InsertText => "insertText",
            Exec::InsertParagraph => "insertParagraph",
            Exec::InsertLineBreak => "insertLineBreak",
            Exec::Delete => "delete",
            Exec::ForwardDelete => "forwardDelete",
        }
    }
}

/// `document.execCommand(command, false, value)`. A block tag of
/// `FormatBlock` is one of the display's own; the value of `InsertText`
/// is text, which the browser inserts as text.
pub(crate) fn exec(document: &Document, command: Exec, value: &str) {
    let value = match command {
        Exec::FormatBlock(tag) => tag,
        _ => value,
    };
    let Ok(method) = js_sys::Reflect::get(document, &"execCommand".into()) else {
        return;
    };
    if let Some(method) = method.dyn_ref::<js_sys::Function>() {
        let _ = method.call3(
            document,
            &command.name().into(),
            &false.into(),
            &value.into(),
        );
    }
}

/// Inserts `text` at the selection, as text, as typing it would.
pub fn insert_text(document: &Document, text: &str) {
    exec(document, Exec::InsertText, text);
}

/// Starts a paragraph at the selection, as Enter does in a rich text
/// field, or a line, as it does in a `<textarea>`, in the control that
/// has the focus. The browser fires no `beforeinput` for it, so a rich
/// text field's caller keeps its list items first (see [`keep_items`]).
pub fn insert_break(document: &Document, paragraph: bool) {
    exec(
        document,
        if paragraph {
            Exec::InsertParagraph
        } else {
            Exec::InsertLineBreak
        },
        "",
    );
}

/// Deletes backward, as Backspace does, or forward, as Delete does, in
/// the control that has the focus.
pub fn delete(document: &Document, forward: bool) {
    exec(
        document,
        if forward {
            Exec::ForwardDelete
        } else {
            Exec::Delete
        },
        "",
    );
}

/// Applies `command` to `element` at its selection, or at the selection
/// it had when it lost the focus, with the browser's editing commands.
/// Returns whether it may have changed the content besides them, as it
/// marks lists, which no input event reports.
pub fn apply(
    document: &Document,
    element: &HtmlElement,
    saved: &Saved,
    command: EditCommand,
) -> bool {
    let focused = document.active_element().as_ref() == Some(element.as_ref());
    if !focused {
        let _ = element.focus();
    }
    // Focusing the field may have put the caret at its start, and the
    // selection may have left it without its losing the focus.
    if !focused || selection_in(document, element).is_none() {
        restore(document, saved);
    }
    let run = |command| exec(document, command, "");
    match command {
        EditCommand::Undo => run(Exec::Undo),
        EditCommand::Redo => run(Exec::Redo),
        EditCommand::Indent | EditCommand::Outdent => {
            let checks = checks_at_selection(document, element);
            run(if command == EditCommand::Indent {
                Exec::Indent
            } else {
                Exec::Outdent
            });
            mark_nested(element);
            keep_checks(document, element, &checks);
            return true;
        }
        _ => {}
    }
    // The line at the caret is a block of its own before the command
    // looks at it, or a block command would nest a block in it.
    let mut changed = tidy::lines(document, element);
    let lines = lines_at_selection(document, element);
    for step in blocks::plan(command, &lines) {
        match step {
            Step::LeaveLists => leave_lists(document, element),
            Step::Format(tag) => format(document, element, tag),
            Step::List(EditCommand::NumberedList) | Step::Unlist(EditCommand::NumberedList) => {
                run(Exec::InsertOrderedList);
            }
            Step::Unlist(_) => run(Exec::InsertUnorderedList),
            Step::List(list) => {
                let marker = match list {
                    EditCommand::DashedList => "dashed",
                    EditCommand::Checklist => "check",
                    _ => "bulleted",
                };
                unordered(document, element, marker, &lines);
                changed = true;
            }
            Step::Style(style) => run(match style {
                EditCommand::Bold => Exec::Bold,
                EditCommand::Italic => Exec::Italic,
                EditCommand::Underline => Exec::Underline,
                _ => Exec::StrikeThrough,
            }),
            Step::Tidy => changed |= tidy::styles(document, element),
        }
        changed |= tidy::lines(document, element);
    }
    changed
}

/// Makes the lines of the selection blocks of `tag`, with the browser's
/// `formatBlock`, on each run of lines that are not such blocks already.
/// On a selection that holds one, the browser skips it and gathers the
/// lines of the others into one block where the first of them was: body
/// on a title, body text, and code made `<div>title<br>code</div>`, the
/// code before the body text. The runs are formatted from the last, so
/// that the lines of those before stay where they were.
fn format(document: &Document, element: &HtmlElement, tag: &'static str) {
    let Some(range) = selection_in(document, element) else {
        return;
    };
    let mut nodes = Vec::new();
    line_nodes(element.as_ref(), &range, &mut nodes);
    let kinds: Vec<BlockKind> = nodes.iter().map(|node| kind_of(node, element)).collect();
    let runs = blocks::runs(&kinds, blocks::kind_of_tag(tag));
    if nodes.is_empty() || runs == [(0, nodes.len() - 1)] {
        exec(document, Exec::FormatBlock(tag), "");
        return;
    }
    let kept = tidy::Offsets::now(document, element);
    for &(first, last) in runs.iter().rev() {
        let Some(part) = run_part(document, &range, &nodes[first], &nodes[last]) else {
            continue;
        };
        if let Ok(Some(selection)) = document.get_selection() {
            let _ = selection.remove_all_ranges();
            let _ = selection.add_range(&part);
            exec(document, Exec::FormatBlock(tag), "");
        }
    }
    kept.restore(document, element);
}

/// The part of `range` from `first`, a text or a line break, to `last`:
/// from where `range` starts, if in `first`, or else from its start; to
/// where `range` ends, if in `last`, or else to its end.
fn run_part(document: &Document, range: &Range, first: &Node, last: &Node) -> Option<Range> {
    if !first.is_connected() || !last.is_connected() {
        return None;
    }
    let part = document.create_range().ok()?;
    let start = range.start_container().ok()?;
    if &start == first {
        part.set_start(&start, range.start_offset().ok()?).ok()?;
    } else {
        part.set_start_before(first).ok()?;
    }
    let end = range.end_container().ok()?;
    if &end == last {
        part.set_end(&end, range.end_offset().ok()?).ok()?;
    } else {
        part.set_end_after(last).ok()?;
    }
    Some(part)
}

/// The blocks of the lines that the selection touches inside `element`,
/// in order, a line once for each of its pieces of text: those of the
/// line the caret is on, for a caret.
fn lines_at_selection(document: &Document, element: &HtmlElement) -> Vec<BlockKind> {
    let Some(range) = selection_in(document, element) else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    line_nodes(element.as_ref(), &range, &mut nodes);
    let mut kinds: Vec<BlockKind> = nodes.iter().map(|node| kind_of(node, element)).collect();
    if kinds.is_empty()
        && let Ok(start) = range.start_container()
    {
        // A caret on an empty line touches no text, only its element.
        kinds.push(kind_of(&start, element));
    }
    kinds
}

/// The text and the line breaks inside `node` that `range` touches, in
/// order.
fn line_nodes(node: &Node, range: &Range, out: &mut Vec<Node>) {
    let children = node.child_nodes();
    for index in 0..children.length() {
        let Some(child) = children.item(index) else {
            continue;
        };
        if !range.intersects_node(&child).unwrap_or(false) {
            continue;
        }
        let text = child.node_type() == Node::TEXT_NODE;
        let brk = child
            .dyn_ref::<Element>()
            .is_some_and(|child| child.tag_name().eq_ignore_ascii_case("br"));
        if text || brk {
            out.push(child);
        } else {
            line_nodes(&child, range, out);
        }
    }
}

/// The block of the line that `node` is on, inside `element`.
fn kind_of(node: &Node, element: &HtmlElement) -> BlockKind {
    let start = match node.dyn_ref::<Element>() {
        Some(start) => start.clone(),
        None => match node.parent_element() {
            Some(parent) => parent,
            None => return BlockKind::Paragraph,
        },
    };
    let within = |selector: &str| {
        start.closest(selector).ok().flatten().filter(|found| {
            AsRef::<Element>::as_ref(element) != found && element.contains(Some(found))
        })
    };
    if let Some(item) = within("li") {
        let list = item.parent_element();
        let tag = list
            .as_ref()
            .map(|list| list.tag_name().to_ascii_uppercase());
        if tag.as_deref() == Some("OL") {
            return BlockKind::Numbered;
        }
        return match list
            .and_then(|list| list.get_attribute("data-marker"))
            .as_deref()
        {
            Some("dashed") => BlockKind::Dashed,
            Some("check") => {
                BlockKind::Check(item.get_attribute("data-checked").as_deref() == Some("true"))
            }
            _ => BlockKind::Bulleted,
        };
    }
    match within("h1, h2, h3, h4, h5, h6, pre")
        .map(|block| block.tag_name().to_ascii_uppercase())
        .as_deref()
    {
        Some("H1") => BlockKind::Title,
        Some("H2") => BlockKind::Heading,
        Some("PRE") => BlockKind::Code,
        Some(_) => BlockKind::Subheading,
        None => BlockKind::Paragraph,
    }
}

/// The checklist items that the selection touches, in order, inside
/// `element`.
fn checklist_items_at_selection(document: &Document, element: &HtmlElement) -> Vec<Element> {
    let Some(range) = selection_in(document, element) else {
        return Vec::new();
    };
    elements(element, "ul[data-marker=check] > li")
        .into_iter()
        .filter(|item| range.intersects_node(item).unwrap_or(false))
        .collect()
}

/// Whether each checklist item that the selection touches is checked.
fn checks_at_selection(document: &Document, element: &HtmlElement) -> Vec<bool> {
    checklist_items_at_selection(document, element)
        .iter()
        .map(|item| item.get_attribute("data-checked").as_deref() == Some("true"))
        .collect()
}

/// Checks the checklist items that the selection touches as `checks`
/// says, if there are as many: the browser makes an item anew as it
/// nests it, or takes it out of a nested list, without its state.
fn keep_checks(document: &Document, element: &HtmlElement, checks: &[bool]) {
    let items = checklist_items_at_selection(document, element);
    if items.len() != checks.len() {
        return;
    }
    for (item, &checked) in items.iter().zip(checks) {
        let value = if checked { "true" } else { "false" };
        let _ = dataset(item).and_then(|data| data.set("checked", value));
    }
}

/// Selects what `saved` holds, if anything.
pub fn restore(document: &Document, saved: &Saved) {
    if let (Some(range), Ok(Some(selection))) = (saved.borrow().as_ref(), document.get_selection())
    {
        let _ = selection.remove_all_ranges();
        let _ = selection.add_range(&range.clone_range());
    }
}

/// Takes the lines of the selection out of the lists they are in, as
/// Apple Notes does before it gives them another block: a list item is
/// no heading.
///
/// The browser's list commands act on the whole selection, and one that
/// also touches lines of no list makes them all items instead. So each
/// list is taken out of on its own: the selection is narrowed to its
/// part in the list of the first item it touches, the command run, and
/// the selection put back, until it touches no item. An item holds the
/// lists nested in it, so the innermost list goes first, and a nested item
/// leaves one list at a time.
fn leave_lists(document: &Document, element: &HtmlElement) {
    let touched = |range: &Range| {
        elements(element, "li")
            .into_iter()
            .filter(|item| range.intersects_node(item).unwrap_or(false))
            .collect::<Vec<_>>()
    };
    let Some(range) = selection_in(document, element) else {
        return;
    };
    // Each command takes at least one item out of one list.
    let most = touched(&range).len() * (markdown::MAX_DEPTH as usize + 1);
    let kept = tidy::Offsets::now(document, element);
    for _ in 0..most {
        let Some(range) = selection_in(document, element) else {
            break;
        };
        // The innermost: an item that holds none of the others.
        let items = touched(&range);
        let Some(list) = items
            .iter()
            .find(|item| {
                !items
                    .iter()
                    .any(|other| other != *item && item.contains(Some(other)))
            })
            .and_then(|item| item.parent_element())
        else {
            break;
        };
        let Some(part) = part_in(document, &range, &list) else {
            break;
        };
        if let Ok(Some(selection)) = document.get_selection() {
            let _ = selection.remove_all_ranges();
            let _ = selection.add_range(&part);
        }
        if list.tag_name().eq_ignore_ascii_case("ol") {
            exec(document, Exec::InsertOrderedList, "");
        } else {
            exec(document, Exec::InsertUnorderedList, "");
        }
        kept.restore(document, element);
    }
}

/// The part of `range` inside `node`: each end of it, or the start or
/// the end of `node` where that end is outside it.
fn part_in(document: &Document, range: &Range, node: &Element) -> Option<Range> {
    let part = document.create_range().ok()?;
    part.select_node_contents(node).ok()?;
    let (start, start_offset) = (range.start_container().ok()?, range.start_offset().ok()?);
    if node.contains(Some(&start)) {
        part.set_start(&start, start_offset).ok()?;
    }
    let (end, end_offset) = (range.end_container().ok()?, range.end_offset().ok()?);
    if node.contains(Some(&end)) {
        part.set_end(&end, end_offset).ok()?;
    }
    Some(part)
}

/// Gives each unordered list without a marker, which only the browser
/// makes, as when it nests an item, the marker of the list it is in, so
/// that a nested item keeps its kind.
fn mark_nested(element: &HtmlElement) {
    for list in elements(element, "ul:not([data-marker])") {
        let marker = list
            .parent_element()
            .and_then(|parent| parent.closest("ul[data-marker]").ok().flatten())
            .and_then(|outer| outer.get_attribute("data-marker"));
        if let Some(marker) = marker {
            let _ = dataset(&list).and_then(|data| data.set("marker", &marker));
        }
    }
}

/// Makes the lines of the selection, whose blocks are `lines`, items of
/// lists marked `wanted`: the browser's command makes a list of those in
/// none, and the items of the unordered lists they are in are marked
/// anew.
fn unordered(document: &Document, element: &HtmlElement, wanted: &str, lines: &[BlockKind]) {
    let marker_of = |list: &Element| {
        list.get_attribute("data-marker")
            .unwrap_or_else(|| "bulleted".to_owned())
    };
    // The marker of each item of an unordered list before, since the
    // browser joins a list it makes to one next to it.
    let before: Vec<(Element, String)> = elements(element, "ul > li")
        .into_iter()
        .filter_map(|item| {
            let list = item.parent_element()?;
            Some((item, marker_of(&list)))
        })
        .collect();
    let unordered_item = |kind: &BlockKind| {
        matches!(
            kind,
            BlockKind::Bulleted | BlockKind::Dashed | BlockKind::Check(_)
        )
    };
    if lines.is_empty() || !lines.iter().all(unordered_item) {
        exec(document, Exec::InsertUnorderedList, "");
    }
    for list in lists_at_selection(document, element) {
        if list.tag_name().eq_ignore_ascii_case("ul") {
            mark_items(document, &list, wanted, &before);
        }
    }
}

/// The innermost lists of the lines that the selection touches inside
/// `element`, in order, each once.
fn lists_at_selection(document: &Document, element: &HtmlElement) -> Vec<Element> {
    let mut lists: Vec<Element> = Vec::new();
    let mut add = |list: Element| {
        if !lists.contains(&list) {
            lists.push(list);
        }
    };
    if let Some(range) = selection_in(document, element) {
        let mut nodes = Vec::new();
        line_nodes(element.as_ref(), &range, &mut nodes);
        for node in nodes {
            let start = node.parent_element();
            if let Some(list) = start.and_then(|start| start.closest("ul, ol").ok().flatten())
                && element.contains(Some(&list))
            {
                add(list);
            }
        }
    }
    if let Some(list) = list_at_selection(document, element) {
        add(list);
    }
    lists
}

/// Marks the items of `list` that the selection touches, or that it did
/// not hold `before`, `wanted`, and the others as they were, splitting it
/// into lists of one marker each.
fn mark_items(document: &Document, list: &Element, wanted: &str, before: &[(Element, String)]) {
    let range = document
        .get_selection()
        .ok()
        .flatten()
        .filter(|selection| selection.range_count() > 0)
        .and_then(|selection| selection.get_range_at(0).ok());
    // Runs of the list's children of one marker; a nested list goes with
    // the item before it.
    let mut runs: Vec<(String, Vec<Element>)> = Vec::new();
    let mut next = list.first_element_child();
    while let Some(child) = next {
        next = child.next_element_sibling();
        let item = child.tag_name().eq_ignore_ascii_case("li");
        let marker = if !item {
            None
        } else if range
            .as_ref()
            .is_some_and(|range| range.intersects_node(&child).unwrap_or(false))
        {
            Some(wanted.to_owned())
        } else {
            before
                .iter()
                .find(|(old, _)| *old == child)
                .map(|(_, marker)| marker.clone())
                .or_else(|| Some(wanted.to_owned()))
        };
        match (marker, runs.last_mut()) {
            (Some(marker), Some((last, nodes))) if *last == marker => nodes.push(child),
            (Some(marker), _) => runs.push((marker, vec![child])),
            (None, Some((_, nodes))) => nodes.push(child),
            (None, None) => runs.push((wanted.to_owned(), vec![child])),
        }
    }
    let kept = Kept::now(document);
    let mut runs = runs.into_iter();
    let first = runs
        .next()
        .map_or_else(|| wanted.to_owned(), |(marker, _)| marker);
    let _ = dataset(list).and_then(|data| data.set("marker", &first));
    let mut after = list.clone();
    for (marker, nodes) in runs {
        let Ok(next) = document.create_element("ul") else {
            return;
        };
        let _ = dataset(&next).and_then(|data| data.set("marker", &marker));
        for node in &nodes {
            let _ = next.append_child(node);
        }
        if after.after_with_node_1(&next).is_err() {
            return;
        }
        after = next;
    }
    kept.restore(document);
}

/// Where the selection is, kept while nodes it is in move, which takes
/// it out of them.
pub(crate) struct Kept(Option<(Node, u32, Node, u32)>);

impl Kept {
    pub(crate) fn now(document: &Document) -> Kept {
        Kept(
            document
                .get_selection()
                .ok()
                .flatten()
                .and_then(|selection| {
                    Some((
                        selection.anchor_node()?,
                        selection.anchor_offset(),
                        selection.focus_node()?,
                        selection.focus_offset(),
                    ))
                }),
        )
    }

    pub(crate) fn restore(&self, document: &Document) {
        if let (Some((anchor, at, focus, to)), Some(selection)) =
            (&self.0, document.get_selection().ok().flatten())
        {
            let _ = selection.set_base_and_extent(anchor, *at, focus, *to);
        }
    }
}

/// The innermost list inside `element` that holds the selection's start.
fn list_at_selection(document: &Document, element: &HtmlElement) -> Option<Element> {
    let node = document.get_selection().ok()??.anchor_node()?;
    let start = match node.dyn_ref::<Element>() {
        Some(element) => element.clone(),
        None => node.parent_element()?,
    };
    let list = start.closest("ul, ol").ok()??;
    element.contains(Some(&list)).then_some(list)
}

/// Checks or unchecks the checklist item a press at `client_x` is on, if
/// it is on the item's box, in its padding at the start. Returns whether
/// it did.
pub fn toggle_check(target: &Element, client_x: f64) -> bool {
    let Ok(Some(item)) = target.closest("ul[data-marker=check] > li") else {
        return false;
    };
    let rect = item.get_bounding_client_rect();
    let padding = web_sys::window()
        .and_then(|window| window.get_computed_style(&item).ok().flatten())
        .and_then(|style| style.get_property_value("padding-left").ok())
        .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok())
        // Without a computed style, the item's padding in `display.css`
        // without a touch screen, 1.9em, at a font of 15 CSS pixels.
        .unwrap_or(28.5);
    // The padding is in the item's own CSS pixels, which the field's
    // transform scales on the screen (see fields::enlargement).
    let width = item.client_width() as f64;
    let on_screen = if width > 0.0 {
        rect.width() / width
    } else {
        1.0
    };
    if client_x - rect.left() > padding * on_screen {
        return false;
    }
    let checked = item.get_attribute("data-checked").as_deref() == Some("true");
    dataset(&item)
        .and_then(|data| data.set("checked", if checked { "false" } else { "true" }))
        .is_ok()
}

/// The list items inside `element` before the browser starts a new
/// paragraph, to tell the items it makes from them afterwards.
pub type Items = Rc<RefCell<Vec<Element>>>;

/// Keeps the list items of `element`, before the browser starts a
/// paragraph.
pub fn keep_items(element: &HtmlElement, items: &Items) {
    *items.borrow_mut() = elements(element, "li");
}

/// Unchecks each checklist item that the browser made since
/// [`keep_items`]: a new item starts unchecked, as in Apple Notes, while
/// the browser copies the checked state of the item it splits.
pub fn uncheck_new_items(element: &HtmlElement, items: &Items) {
    let kept = std::mem::take(&mut *items.borrow_mut());
    for item in elements(element, "ul[data-marker=check] > li") {
        if !kept.contains(&item) {
            let _ = dataset(&item).and_then(|data| data.set("checked", "false"));
        }
    }
}

/// The elements inside `element` that `selector` matches.
fn elements(element: &HtmlElement, selector: &str) -> Vec<Element> {
    elements_in(element, selector)
}

/// The elements inside `element` that `selector` matches.
pub(crate) fn elements_in(element: &Element, selector: &str) -> Vec<Element> {
    let Ok(list) = element.query_selector_all(selector) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|index| list.item(index)?.dyn_into::<Element>().ok())
        .collect()
}

/// Makes the line the caret is on a list, if what was typed at its start
/// says so (see [`shortcuts::list_from_typed`]): takes what was typed
/// away and applies the list's command, both as the browser's editing
/// commands, so that undo takes the list back. Only a line of body text
/// becomes a list. Returns whether it did.
pub fn auto_list(document: &Document, element: &HtmlElement, saved: &Saved) -> bool {
    let Some(selection) = document.get_selection().ok().flatten() else {
        return false;
    };
    if !selection.is_collapsed() {
        return false;
    }
    let Some(node) = selection.anchor_node() else {
        return false;
    };
    if node.node_type() != Node::TEXT_NODE || !starts_line(&node) {
        return false;
    }
    let Some(parent) = node.parent_element() else {
        return false;
    };
    let body = AsRef::<Element>::as_ref(element) == &parent
        || (matches!(parent.tag_name().to_ascii_uppercase().as_str(), "DIV" | "P")
            && element.contains(Some(&parent))
            && parent.closest("li, ul, ol").ok().flatten().is_none());
    if !body {
        return false;
    }
    let offset = selection.anchor_offset();
    let text = node.text_content().unwrap_or_default();
    // The offset counts UTF-16 code units.
    let units: Vec<u16> = text.encode_utf16().take(offset as usize).collect();
    let typed = String::from_utf16_lossy(&units);
    let Some(command) = shortcuts::list_from_typed(&typed) else {
        return false;
    };
    // Selects what was typed, and deletes it.
    if selection
        .set_base_and_extent(&node, 0, &node, offset)
        .is_err()
    {
        return false;
    }
    exec(document, Exec::Delete, "");
    apply(document, element, saved, command);
    true
}

/// Whether nothing comes before `node` on its line: it is the first
/// child of its parent, or follows a line break or a block.
fn starts_line(node: &Node) -> bool {
    match node.previous_sibling() {
        None => true,
        Some(before) => before.dyn_ref::<Element>().is_some_and(|before| {
            matches!(
                before.tag_name().to_ascii_uppercase().as_str(),
                "BR" | "DIV" | "P" | "UL" | "OL" | "H1" | "H2" | "H3" | "PRE"
            )
        }),
    }
}

/// The list item that holds the selection's start, inside `element`.
fn item_at_selection(document: &Document, element: &HtmlElement) -> Option<Element> {
    let node = document.get_selection().ok()??.anchor_node()?;
    let start = match node.dyn_ref::<Element>() {
        Some(element) => element.clone(),
        None => node.parent_element()?,
    };
    let item = start.closest("li").ok()??;
    element.contains(Some(&item)).then_some(item)
}

/// Whether the selection's start is in a list inside `element`.
pub fn in_list(document: &Document, element: &HtmlElement) -> bool {
    item_at_selection(document, element).is_some()
}

/// Checks the checklist items that the selection touches, or unchecks
/// them if all are checked. Returns whether it changed any.
pub fn toggle_checks(document: &Document, element: &HtmlElement) -> bool {
    let Some(range) = document
        .get_selection()
        .ok()
        .flatten()
        .filter(|selection| selection.range_count() > 0)
        .and_then(|selection| selection.get_range_at(0).ok())
    else {
        return false;
    };
    let items: Vec<Element> = elements(element, "ul[data-marker=check] > li")
        .into_iter()
        .filter(|item| range.intersects_node(item).unwrap_or(false))
        .collect();
    if items.is_empty() {
        return false;
    }
    let checked = |item: &Element| item.get_attribute("data-checked").as_deref() == Some("true");
    let value = if items.iter().all(checked) {
        "false"
    } else {
        "true"
    };
    for item in &items {
        let _ = dataset(item).and_then(|data| data.set("checked", value));
    }
    true
}

/// Moves the list item at the caret, with the lists nested in it, above
/// the item before it or below the item after it, in the same list.
/// Returns whether it moved. The browser's undo does not take a move
/// back, since no editing command moves an item.
pub fn move_item(document: &Document, element: &HtmlElement, up: bool) -> bool {
    let Some(item) = item_at_selection(document, element) else {
        return false;
    };
    let Some(list) = item.parent_node() else {
        return false;
    };
    let mine = unit(&item);
    let target = if up {
        sibling_item(&item, true)
    } else {
        mine.last()
            .and_then(|last| sibling_item(last, false))
            .and_then(|next| unit(&next).last().cloned())
    };
    let Some(target) = target else {
        return false;
    };
    let kept = Kept::now(document);
    let before: Option<Node> = if up {
        Some(target.clone().into())
    } else {
        target.next_sibling()
    };
    for node in &mine {
        if list.insert_before(node.as_ref(), before.as_ref()).is_err() {
            return false;
        }
    }
    kept.restore(document);
    true
}

/// `item` and the lists after it that the browser nests in it as its
/// siblings, up to the next item.
fn unit(item: &Element) -> Vec<Element> {
    let mut nodes = vec![item.clone()];
    let mut next = item.next_element_sibling();
    while let Some(sibling) = next {
        if sibling.tag_name().eq_ignore_ascii_case("li") {
            break;
        }
        next = sibling.next_element_sibling();
        nodes.push(sibling);
    }
    nodes
}

/// The item before `node` in its list, or after it.
fn sibling_item(node: &Element, before: bool) -> Option<Element> {
    let mut next = if before {
        node.previous_element_sibling()
    } else {
        node.next_element_sibling()
    };
    while let Some(sibling) = next {
        if sibling.tag_name().eq_ignore_ascii_case("li") {
            return Some(sibling);
        }
        next = if before {
            sibling.previous_element_sibling()
        } else {
            sibling.next_element_sibling()
        };
    }
    None
}
