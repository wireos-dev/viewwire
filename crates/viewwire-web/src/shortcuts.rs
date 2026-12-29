//! What typed into a rich text field makes it a list, as in Apple Notes:
//! the Markdown of a list item at the start of a line. Only what decides
//! is here, apart from the page, so that it can be tested natively;
//! [`crate::rich`] does it to the page.

use viewwire_display::EditCommand;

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
