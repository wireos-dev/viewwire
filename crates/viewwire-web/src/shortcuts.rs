//! The keyboard shortcuts of a rich text field, which are Apple Notes'
//! on a Mac, with Command, and the same with Control elsewhere, and the
//! Markdown that typed at the start of a line makes it a list item. The
//! field's control handles them itself, so that the app never hears
//! their keys; see [`crate::fields`].
//!
//! Only what decides is here, apart from the page, so that it can be
//! tested natively; [`crate::rich`] does it to the page.

use viewwire_display::EditCommand;

/// What a shortcut does to a rich text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// One of the commands an app can send, wherever the caret is.
    Command(EditCommand),
    /// A command only while the caret is in a list: Tab and Shift-Tab
    /// nest an item, and are the app's elsewhere.
    InList(EditCommand),
    /// Checks the checklist items of the selection, or unchecks them if
    /// all are checked.
    ToggleCheck,
    /// Moves the list item at the caret above the one before it, or below
    /// the one after it.
    MoveItem { up: bool },
}

/// The keys held with a key, as a `KeyboardEvent` has them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

/// The shortcut that `key`, the W3C `key` value, pressed at `code`, the
/// physical key, with `held`, makes, if any. `mac` is whether shortcuts
/// are made with Command, as on Apple's platforms, rather than Control.
///
/// Letters are told by `key`, so that they follow the layout; digits by
/// `code`, since Shift changes what they type.
pub fn shortcut(key: &str, code: &str, held: Held, mac: bool) -> Option<Shortcut> {
    use EditCommand as C;
    let Held {
        shift,
        control,
        alt,
        meta,
    } = held;
    let plain = !(control || alt || meta);
    if key == "Tab" && plain {
        return Some(Shortcut::InList(if shift { C::Outdent } else { C::Indent }));
    }
    // Moving an item: Control-Command on a Mac, as Apple Notes, and
    // Alt-Shift elsewhere, as Google Docs, since Control-Alt with an
    // arrow switches workspaces on many desktops.
    let moves = if mac {
        control && meta && !alt && !shift
    } else {
        alt && shift && !control && !meta
    };
    if moves {
        return match key {
            "ArrowUp" => Some(Shortcut::MoveItem { up: true }),
            "ArrowDown" => Some(Shortcut::MoveItem { up: false }),
            _ => None,
        };
    }
    let primary = if mac {
        meta && !control
    } else {
        control && !meta
    };
    if !primary || alt {
        return None;
    }
    let letter = key.to_ascii_lowercase();
    let command = if shift {
        match (letter.as_str(), code) {
            ("t", _) => C::Title,
            ("h", _) => C::Heading,
            ("j", _) => C::Subheading,
            ("b", _) => C::Body,
            ("m", _) => C::Monospaced,
            ("l", _) => C::Checklist,
            ("u", _) => return Some(Shortcut::ToggleCheck),
            (_, "Digit7") => C::BulletedList,
            (_, "Digit8") => C::DashedList,
            (_, "Digit9") => C::NumberedList,
            _ => return None,
        }
    } else {
        match (letter.as_str(), code) {
            ("b", _) => C::Bold,
            ("i", _) => C::Italic,
            ("u", _) => C::Underline,
            ("]", _) | (_, "BracketRight") => C::Indent,
            ("[", _) | (_, "BracketLeft") => C::Outdent,
            _ => return None,
        }
    };
    Some(Shortcut::Command(command))
}

/// The list that a line becomes when what was typed at its start is
/// `typed`, ending in the space just typed, as Apple Notes does: `- `
/// a dashed list, `* ` a bulleted list, and a number and `. ` a numbered
/// list. The browser types a space at the end of text as a no-break
/// space, which counts as one.
pub fn list_from_typed(typed: &str) -> Option<EditCommand> {
    let marker = typed
        .strip_suffix(' ')
        .or_else(|| typed.strip_suffix('\u{a0}'))?;
    match marker {
        "-" => Some(EditCommand::DashedList),
        "*" => Some(EditCommand::BulletedList),
        _ => {
            let digits = marker.strip_suffix('.')?;
            (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
                .then_some(EditCommand::NumberedList)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use EditCommand as C;

    const SHIFT: Held = Held {
        shift: true,
        control: false,
        alt: false,
        meta: false,
    };

    fn cmd(shift: bool) -> Held {
        Held {
            meta: true,
            shift,
            ..Held::default()
        }
    }

    fn ctrl(shift: bool) -> Held {
        Held {
            control: true,
            shift,
            ..Held::default()
        }
    }

    #[test]
    fn apple_notes_shortcuts_are_made_with_command_on_a_mac() {
        let cases = [
            ("b", "KeyB", false, C::Bold),
            ("i", "KeyI", false, C::Italic),
            ("u", "KeyU", false, C::Underline),
            ("T", "KeyT", true, C::Title),
            ("H", "KeyH", true, C::Heading),
            ("J", "KeyJ", true, C::Subheading),
            ("B", "KeyB", true, C::Body),
            ("M", "KeyM", true, C::Monospaced),
            ("L", "KeyL", true, C::Checklist),
            ("&", "Digit7", true, C::BulletedList),
            ("*", "Digit8", true, C::DashedList),
            ("(", "Digit9", true, C::NumberedList),
            ("]", "BracketRight", false, C::Indent),
            ("[", "BracketLeft", false, C::Outdent),
        ];
        for (key, code, shift, command) in cases {
            assert_eq!(
                shortcut(key, code, cmd(shift), true),
                Some(Shortcut::Command(command)),
                "Cmd {key}"
            );
            // Elsewhere, the same with Control.
            assert_eq!(
                shortcut(key, code, ctrl(shift), false),
                Some(Shortcut::Command(command)),
                "Ctrl {key}"
            );
            // And not with the other platform's modifier.
            assert_eq!(shortcut(key, code, ctrl(shift), true), None, "{key}");
            assert_eq!(shortcut(key, code, cmd(shift), false), None, "{key}");
        }
        assert_eq!(
            shortcut("U", "KeyU", cmd(true), true),
            Some(Shortcut::ToggleCheck)
        );
    }

    #[test]
    fn tab_nests_only_in_a_list() {
        assert_eq!(
            shortcut("Tab", "Tab", Held::default(), true),
            Some(Shortcut::InList(C::Indent))
        );
        assert_eq!(
            shortcut("Tab", "Tab", SHIFT, false),
            Some(Shortcut::InList(C::Outdent))
        );
        // Option-Tab enters a tab in Apple Notes, and Ctrl-Tab is the
        // browser's.
        let alt = Held {
            alt: true,
            ..Held::default()
        };
        assert_eq!(shortcut("Tab", "Tab", alt, true), None);
        assert_eq!(shortcut("Tab", "Tab", ctrl(false), false), None);
    }

    #[test]
    fn items_move_with_control_command_or_alt_shift() {
        let mac = Held {
            control: true,
            meta: true,
            ..Held::default()
        };
        let other = Held {
            alt: true,
            shift: true,
            ..Held::default()
        };
        assert_eq!(
            shortcut("ArrowUp", "ArrowUp", mac, true),
            Some(Shortcut::MoveItem { up: true })
        );
        assert_eq!(
            shortcut("ArrowDown", "ArrowDown", other, false),
            Some(Shortcut::MoveItem { up: false })
        );
        assert_eq!(shortcut("ArrowUp", "ArrowUp", other, true), None);
        assert_eq!(shortcut("ArrowUp", "ArrowUp", mac, false), None);
        assert_eq!(shortcut("ArrowLeft", "ArrowLeft", mac, true), None);
    }

    #[test]
    fn other_keys_are_no_shortcut() {
        for (key, code, held) in [
            ("b", "KeyB", Held::default()),
            ("b", "KeyB", SHIFT),
            ("c", "KeyC", cmd(false)),
            ("v", "KeyV", cmd(false)),
            ("z", "KeyZ", cmd(true)),
            ("7", "Digit7", cmd(false)),
            ("Enter", "Enter", cmd(false)),
        ] {
            assert_eq!(shortcut(key, code, held, true), None, "{key}");
            let held = Held {
                control: held.meta,
                meta: false,
                ..held
            };
            assert_eq!(shortcut(key, code, held, false), None, "{key}");
        }
        // Option changes what a letter is on a Mac: no shortcut has it.
        let option = Held {
            alt: true,
            ..cmd(false)
        };
        assert_eq!(shortcut("b", "KeyB", option, true), None);
    }

    #[test]
    fn a_marker_typed_at_the_start_makes_a_list() {
        assert_eq!(list_from_typed("- "), Some(C::DashedList));
        assert_eq!(list_from_typed("*\u{a0}"), Some(C::BulletedList));
        assert_eq!(list_from_typed("1. "), Some(C::NumberedList));
        assert_eq!(list_from_typed("12.\u{a0}"), Some(C::NumberedList));
        for typed in [
            "-", " - ", "x- ", "--  ", "-- ", ". ", "1 ", "1.", "a. ", "1.x ", "", " ", "1) ",
        ] {
            assert_eq!(list_from_typed(typed), None, "{typed:?}");
        }
    }
}
