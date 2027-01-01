//! The limits of `LayerProperties.link`, which the display checks when a
//! transaction sets one and the app checks before it sends one.

/// The most bytes of a link: 2048, the longest URL that the Sitemaps
/// protocol allows (sitemaps.org, "Sitemap XML format"), which every
/// browser opens. An address that is longer is not one a person would
/// follow from a home screen.
pub const MAX_LINK_BYTES: usize = 2048;

/// The only scheme a link may have. A link leaves the session for the
/// web, and `https:` is the one scheme that gets there without running
/// anything on the page (`javascript:`), reading the device (`file:`),
/// or starting another program (`mailto:`, `tel:`, custom schemes).
pub const LINK_SCHEME: &str = "https://";

/// Whether `link` may be set as a layer's link: empty, which removes it,
/// or an absolute `https:` address with a host, of visible ASCII
/// characters without a backslash, at most [`MAX_LINK_BYTES`]. A user
/// name or password before the host is refused, since one can pass for
/// the host, as in `https://example.com@other.example/`. Nothing else
/// of the address is checked: the browser parses it, and shows the user
/// where it went.
pub fn valid_link(link: &str) -> bool {
    if link.is_empty() {
        return true;
    }
    let Some(rest) = link.strip_prefix(LINK_SCHEME) else {
        return false;
    };
    // A browser reads a backslash in an https: address as a slash, so it
    // could end the host where a reader of the text would not see it.
    let allowed = |c: char| c.is_ascii_graphic() && c != '\\';
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    link.len() <= MAX_LINK_BYTES
        && link.chars().all(allowed)
        && !authority.is_empty()
        && !authority.contains('@')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_https_address_with_a_host_is_a_link() {
        assert!(valid_link("https://github.com/wireos-dev/wireos"));
        assert!(valid_link("https://example.com"));
        assert!(valid_link("https://example.com:8443/a?b=c#d"));
        assert!(valid_link("https://xn--nxasmq6b.example/%E2%9C%93"));
    }

    #[test]
    fn the_empty_string_removes_the_link() {
        assert!(valid_link(""));
    }

    #[test]
    fn no_other_scheme_is_a_link() {
        for link in [
            "http://example.com",
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "file:///etc/passwd",
            "mailto:someone@example.com",
            "data:text/html,hi",
            "HTTPS://example.com",
            "/images/fuji.jpg",
            "//example.com",
            "example.com",
        ] {
            assert!(!valid_link(link), "{link}");
        }
    }

    #[test]
    fn a_link_needs_a_host_and_no_user_name() {
        assert!(!valid_link("https://"));
        assert!(!valid_link("https:///path"));
        assert!(!valid_link("https://?q"));
        assert!(!valid_link("https://github.com@evil.example/"));
        assert!(!valid_link("https://user:pass@example.com/"));
        // An at sign after the host is part of the path.
        assert!(valid_link("https://example.com/@someone"));
    }

    #[test]
    fn a_link_is_visible_ascii_without_a_backslash() {
        assert!(!valid_link("https://example.com/a b"));
        assert!(!valid_link("https://example.com/\n"));
        assert!(!valid_link("https://example.com/\u{e9}"));
        assert!(!valid_link("https:\\\\example.com"));
        assert!(!valid_link("https://example.com\\@evil.example"));
    }

    #[test]
    fn a_link_is_at_most_max_link_bytes() {
        let at_most = format!("https://example.com/{}", "a".repeat(MAX_LINK_BYTES - 20));
        assert_eq!(at_most.len(), MAX_LINK_BYTES);
        assert!(valid_link(&at_most));
        assert!(!valid_link(&format!("{at_most}a")));
    }
}
