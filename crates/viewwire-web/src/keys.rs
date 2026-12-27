//! Which keys the web display sends the app, and the text a key enters.
//!
//! While a layer has the keyboard focus, every key on the page goes to the
//! app, and the browser's default action for it is cancelled, so that Tab
//! does not leave the page and Ctrl+R searches a shell's history instead
//! of reloading. A few keys stay the browser's; see [`left_to_browser`].
//! Nothing a key carries is logged.

/// Whether a key stays with the browser and the system: the app hears
/// neither its down nor its up, and its default action is not cancelled.
///
/// - Any key while Meta (Command, or the Windows key) is held, other than
///   Meta itself: the shortcuts of the system and, on a Mac, of the
///   browser, such as Cmd+T, Cmd+W, Cmd+R, Cmd+L, and Cmd+Q.
/// - F5, F11, and F12, with any modifiers, so that a page can always be
///   reloaded, left full screen, and inspected.
/// - Keys that an input method takes for a composition, which this
///   display does not report yet.
///
/// Ctrl+T, Ctrl+N, Ctrl+W, and Ctrl+Tab are not on the list, because the
/// display need not withhold them: a browser that keeps them for its tabs
/// and windows does not show them to the page at all, and one that does
/// show them, as in an installed app's window or with the keyboard locked
/// in full screen, lets a terminal emulator have its Ctrl+W.
pub fn left_to_browser(key: &str, meta: bool, composing: bool) -> bool {
    composing || key == "Process" || (meta && key != "Meta") || matches!(key, "F5" | "F11" | "F12")
}

/// The text that pressing a key enters, given the W3C `key` value: the
/// value itself if it is characters and not the name of a key, unless
/// Control or Meta makes the press a shortcut. AltGr, which some
/// platforms report as Control with Alt, chooses a character and does
/// not.
pub fn text(key: &str, control: bool, meta: bool, alt_graph: bool) -> &str {
    if is_named(key) || meta || (control && !alt_graph) {
        ""
    } else {
        key
    }
}

/// Whether a W3C `key` value is the name of a key, such as `Enter`, and
/// not what a key produces. A name is two or more ASCII letters and
/// digits; what a key produces is one character, which may be followed
/// by combining characters, none of them ASCII.
fn is_named(key: &str) -> bool {
    key.len() > 1 && key.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printable_keys_enter_themselves() {
        for key in ["a", "A", " ", "1", "é", "\u{20ac}", "e\u{301}", "\u{1f600}"] {
            assert_eq!(text(key, false, false, false), key);
        }
    }

    #[test]
    fn named_keys_enter_nothing() {
        for key in [
            "Enter",
            "Tab",
            "Backspace",
            "ArrowUp",
            "Shift",
            "Dead",
            "Unidentified",
            "F1",
        ] {
            assert_eq!(text(key, false, false, false), "", "{key}");
        }
    }

    #[test]
    fn shortcuts_enter_nothing_but_alt_graph_chooses_a_character() {
        assert_eq!(text("c", true, false, false), "");
        assert_eq!(text("c", false, true, false), "");
        // AltGr+Q on a German layout, reported as Control with Alt.
        assert_eq!(text("@", true, false, true), "@");
        assert_eq!(text("@", true, true, true), "");
    }

    #[test]
    fn the_browser_keeps_meta_shortcuts_and_three_function_keys() {
        for key in ["t", "w", "r", "l", "q", "c", "v", "ArrowLeft"] {
            assert!(left_to_browser(key, true, false), "Meta {key}");
        }
        for key in ["F5", "F11", "F12"] {
            assert!(left_to_browser(key, false, false), "{key}");
        }
        assert!(left_to_browser("a", false, true), "composing");
        assert!(left_to_browser("Process", false, false));
    }

    #[test]
    fn everything_else_is_the_apps() {
        // Control with a letter is a terminal's, and Meta alone is a key.
        for key in [
            "c", "d", "l", "r", "w", "t", "n", "Tab", "Escape", "F1", "F4", "F6", "F10", "Meta",
            "Control", "Alt", "ArrowUp", " ",
        ] {
            assert!(!left_to_browser(key, false, false), "{key}");
        }
        assert!(!left_to_browser("Meta", true, false));
    }
}
