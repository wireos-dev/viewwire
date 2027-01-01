//! What a command of a rich text field does to the lines it applies to,
//! decided apart from the page so that it can be tested natively;
//! [`crate::rich`] does it with the browser's editing commands.
//!
//! A line is one block, as in Apple Notes: a title, a heading, a
//! subheading, body text, a line of code, or an item of one kind of
//! list. A command that gives a line a block replaces the block it had,
//! so that no heading is a list item and no list is in a heading, which
//! the Markdown could not say: the browser's own commands nest one in
//! the other. A list's command on lines that are all of that list takes
//! them out of it. And a line holds no style that its block cannot show
//! or already has: code holds none, since Markdown's code holds none, and
//! a heading is bold already.

use viewwire_display::EditCommand;

use crate::markdown::BlockKind;

/// One of the steps a command takes, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Takes the lines out of the lists they are in.
    LeaveLists,
    /// Makes the lines blocks of this tag, as the browser's
    /// `formatBlock` does.
    Format(&'static str),
    /// Makes the lines items of the list of this command.
    List(EditCommand),
    /// Takes the lines out of the list of this command, whose items they
    /// all are.
    Unlist(EditCommand),
    /// Applies the style of this command with the browser's command.
    Style(EditCommand),
    /// Takes out of each line the styles that its block cannot show or
    /// already has, which the browser's commands leave there.
    Tidy,
}

/// The tag of the block that a command of a block gives a line.
pub fn tag(command: EditCommand) -> Option<&'static str> {
    Some(match command {
        EditCommand::Title => "h1",
        EditCommand::Heading => "h2",
        EditCommand::Subheading => "h3",
        EditCommand::Body => "div",
        EditCommand::Monospaced => "pre",
        _ => return None,
    })
}

/// The block of a line that the browser's `formatBlock` with `tag`
/// makes.
pub fn kind_of_tag(tag: &str) -> BlockKind {
    match tag {
        "h1" => BlockKind::Title,
        "h2" => BlockKind::Heading,
        "h3" => BlockKind::Subheading,
        "pre" => BlockKind::Code,
        _ => BlockKind::Paragraph,
    }
}

/// The runs of `lines`, the blocks of the pieces of the lines that a
/// selection touches, that are not `target`, each as the index of its
/// first piece and of its last. The browser's `formatBlock` is given
/// each on its own: on a selection that holds a line of `target`, it
/// skips that line and gathers the others into one block where the
/// first of them was, out of order.
pub fn runs(lines: &[BlockKind], target: BlockKind) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (index, &kind) in lines.iter().enumerate() {
        if kind == target {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.1 + 1 == index => run.1 = index,
            _ => runs.push((index, index)),
        }
    }
    runs
}

/// Whether `kind` is a line of the list that `command` makes.
fn of_list(kind: BlockKind, command: EditCommand) -> bool {
    matches!(
        (kind, command),
        (BlockKind::Bulleted, EditCommand::BulletedList)
            | (BlockKind::Dashed, EditCommand::DashedList)
            | (BlockKind::Numbered, EditCommand::NumberedList)
            | (BlockKind::Check(_), EditCommand::Checklist)
    )
}

fn is_heading(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Title | BlockKind::Heading | BlockKind::Subheading
    )
}

/// Whether a line of `kind` can hold the style of `command` and does not
/// have it already.
fn takes_style(kind: BlockKind, command: EditCommand) -> bool {
    match kind {
        BlockKind::Code => false,
        _ if is_heading(kind) => command != EditCommand::Bold,
        _ => true,
    }
}

/// The steps that `command` takes on `lines`, the blocks of the lines
/// the selection touches, in order. Commands that change no line's block
/// or style, such as undo and indenting, take none here.
pub fn plan(command: EditCommand, lines: &[BlockKind]) -> Vec<Step> {
    use EditCommand as C;
    match command {
        C::Title | C::Heading | C::Subheading | C::Body | C::Monospaced => {
            let mut steps = Vec::new();
            if lines.iter().any(|kind| kind.is_list()) {
                steps.push(Step::LeaveLists);
            }
            steps.push(Step::Format(tag(command).expect("a block's command")));
            steps.push(Step::Tidy);
            steps
        }
        C::BulletedList | C::DashedList | C::NumberedList | C::Checklist => {
            if !lines.is_empty() && lines.iter().all(|&kind| of_list(kind, command)) {
                return vec![Step::Unlist(command)];
            }
            let mut steps = Vec::new();
            if lines
                .iter()
                .any(|&kind| is_heading(kind) || kind == BlockKind::Code)
            {
                // The browser's `formatBlock` on lines of which some are
                // items puts the list inside the block.
                if lines.iter().any(|kind| kind.is_list()) {
                    steps.push(Step::LeaveLists);
                }
                steps.push(Step::Format("div"));
            }
            steps.push(Step::List(command));
            steps
        }
        C::Bold | C::Italic | C::Underline | C::Strikethrough => {
            if lines.iter().any(|&kind| takes_style(kind, command)) || lines.is_empty() {
                vec![Step::Style(command), Step::Tidy]
            } else {
                Vec::new()
            }
        }
        C::Undo | C::Redo | C::Indent | C::Outdent => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use BlockKind as K;
    use EditCommand as C;

    const KINDS: [BlockKind; 9] = [
        K::Title,
        K::Heading,
        K::Subheading,
        K::Paragraph,
        K::Code,
        K::Bulleted,
        K::Dashed,
        K::Numbered,
        K::Check(false),
    ];

    /// The command that gives a line `kind`.
    fn command_of(kind: BlockKind) -> EditCommand {
        match kind {
            K::Title => C::Title,
            K::Heading => C::Heading,
            K::Subheading => C::Subheading,
            K::Paragraph => C::Body,
            K::Code => C::Monospaced,
            K::Bulleted => C::BulletedList,
            K::Dashed => C::DashedList,
            K::Numbered => C::NumberedList,
            K::Check(_) => C::Checklist,
        }
    }

    /// What a line of `kind` becomes after `steps`, as the page does
    /// them: a line is one block, and a list's step on its own list takes
    /// the line out of it.
    fn run(kind: BlockKind, steps: &[Step]) -> BlockKind {
        let mut kind = kind;
        for step in steps {
            kind = match *step {
                Step::LeaveLists if kind.is_list() => K::Paragraph,
                Step::Format(tag) => match tag {
                    "h1" => K::Title,
                    "h2" => K::Heading,
                    "h3" => K::Subheading,
                    "pre" => K::Code,
                    _ => K::Paragraph,
                },
                Step::Unlist(command) => {
                    assert!(of_list(kind, command), "{command:?} off a line of {kind:?}");
                    K::Paragraph
                }
                Step::List(command) => {
                    // The browser nests a list in a heading or code, which
                    // a line of either may never reach.
                    assert!(
                        !is_heading(kind) && kind != K::Code,
                        "{command:?} on a line of {kind:?}"
                    );
                    match command {
                        C::BulletedList => K::Bulleted,
                        C::DashedList => K::Dashed,
                        C::NumberedList => K::Numbered,
                        _ => K::Check(false),
                    }
                }
                _ => kind,
            };
        }
        kind
    }

    #[test]
    fn every_block_becomes_every_other() {
        for from in KINDS {
            for to in KINDS {
                let command = command_of(to);
                let wanted = if from == to && to.is_list() {
                    K::Paragraph
                } else {
                    to
                };
                assert_eq!(
                    run(from, &plan(command, &[from])),
                    wanted,
                    "{from:?} given {command:?}"
                );
            }
        }
    }

    #[test]
    fn a_checklist_on_a_heading_is_body_text_first() {
        // The reported bug: the browser made a list inside the heading.
        assert_eq!(
            plan(C::Checklist, &[K::Title]),
            [Step::Format("div"), Step::List(C::Checklist)]
        );
    }

    #[test]
    fn a_list_on_lines_partly_of_it_makes_them_all_its_items() {
        assert_eq!(
            plan(C::DashedList, &[K::Dashed, K::Heading]),
            [
                Step::LeaveLists,
                Step::Format("div"),
                Step::List(C::DashedList)
            ]
        );
        assert_eq!(
            plan(C::DashedList, &[K::Dashed, K::Paragraph]),
            [Step::List(C::DashedList)]
        );
        // Found by the matrix: WebKit took both out of the bulleted list
        // the selection started in.
        assert_eq!(
            plan(C::BulletedList, &[K::Bulleted, K::Dashed]),
            [Step::List(C::BulletedList)]
        );
        assert_eq!(
            plan(C::Checklist, &[K::Check(true), K::Check(false)]),
            [Step::Unlist(C::Checklist)]
        );
    }

    #[test]
    fn every_command_on_lines_of_every_kind_makes_them_one_kind() {
        // Found by the scenario of four kinds of lines in
        // test-rich-text.py: the browser's block command on lines of
        // which some were items put the list in the block.
        let lines = [K::Title, K::Paragraph, K::Bulleted, K::Code];
        for to in KINDS {
            let command = command_of(to);
            let steps = plan(command, &lines);
            if steps.contains(&Step::Format("div")) || tag(command).is_some() {
                assert_eq!(
                    steps[0],
                    Step::LeaveLists,
                    "{command:?} leaves the list first"
                );
            }
            for from in lines {
                assert_eq!(
                    run(from, &steps),
                    to,
                    "{from:?} among others given {command:?}"
                );
            }
        }
    }

    #[test]
    fn a_block_is_given_to_each_run_of_lines_not_of_it() {
        // Found by the scenario of four kinds of lines: body on a title,
        // body text, and code put the code before the body text.
        assert_eq!(
            runs(&[K::Title, K::Paragraph, K::Code], K::Paragraph),
            [(0, 0), (2, 2)]
        );
        // A line of several pieces of text, as bold makes, is one run.
        assert_eq!(
            runs(&[K::Title, K::Paragraph, K::Paragraph, K::Code], K::Title),
            [(1, 3)]
        );
        assert_eq!(runs(&[K::Heading, K::Heading], K::Heading), []);
        assert_eq!(runs(&[], K::Code), []);
        for tag in ["h1", "h2", "h3", "div", "pre"] {
            assert_eq!(
                Step::Format(tag),
                plan(command_of(kind_of_tag(tag)), &[kind_of_tag(tag)])[0]
            );
        }
    }

    #[test]
    fn a_block_takes_lines_out_of_their_lists_and_tidies_them() {
        assert_eq!(
            plan(C::Monospaced, &[K::Check(true)]),
            [Step::LeaveLists, Step::Format("pre"), Step::Tidy]
        );
        assert_eq!(
            plan(C::Heading, &[K::Paragraph]),
            [Step::Format("h2"), Step::Tidy]
        );
    }

    #[test]
    fn a_style_applies_where_a_line_can_show_it() {
        for style in [C::Bold, C::Italic, C::Underline, C::Strikethrough] {
            assert_eq!(plan(style, &[K::Code]), [], "{style:?} in code");
            assert_eq!(
                plan(style, &[K::Code, K::Paragraph]),
                [Step::Style(style), Step::Tidy]
            );
            assert_eq!(
                plan(style, &[]),
                [Step::Style(style), Step::Tidy],
                "{style:?} at an empty field's caret"
            );
        }
        assert_eq!(plan(C::Bold, &[K::Title, K::Subheading]), []);
        assert_eq!(
            plan(C::Italic, &[K::Title]),
            [Step::Style(C::Italic), Step::Tidy]
        );
        assert_eq!(
            plan(C::Bold, &[K::Heading, K::Bulleted]),
            [Step::Style(C::Bold), Step::Tidy]
        );
    }

    #[test]
    fn other_commands_change_no_block() {
        for command in [C::Undo, C::Redo, C::Indent, C::Outdent] {
            assert_eq!(plan(command, &[K::Bulleted]), []);
        }
    }
}
