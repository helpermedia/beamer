//! Where a URL goes that the page of the editor asks for.
//!
//! The web view is the editor, not a browser: another site in it would take
//! the place of the plugin's controls, without a way back and with the
//! plugin's runtime in reach of its scripts. So only the plugin's own pages
//! load in the web view. What belongs elsewhere, such as a website or a
//! mail address, opens in the app the system has for it.

// Only the WebView of macOS and iOS asks so far.
#![cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(dead_code))]

/// Who asks for a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AskedBy {
    /// The page itself.
    Page,
    /// An `<iframe>` of the page, which may show another site.
    Iframe,
}

/// Where the page asks for a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// In place of the page itself: a link, a form or `location`.
    MainFrame,
    /// In an `<iframe>` of the page.
    Subframe,
    /// In a window of its own: `target="_blank"` or `window.open()`.
    NewWindow,
}

/// What happens to a URL the page asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    /// The web view loads it.
    Load,
    /// The system opens it in the app that belongs to it.
    OpenOutside,
    /// Nothing opens it.
    Refuse,
}

/// Decide where `url` goes. `page_url` is the page the editor starts with.
/// Both are absolute.
pub(crate) fn decide(url: &str, page_url: &str, target: Target, asked_by: AskedBy) -> Decision {
    let Some(origin) = Origin::of(url) else {
        return Decision::Refuse;
    };
    if Origin::of(page_url).as_ref() == Some(&origin) {
        // An editor has no second window to show its own pages in.
        return match target {
            Target::MainFrame | Target::Subframe => Decision::Load,
            Target::NewWindow => Decision::Refuse,
        };
    }
    match (origin.scheme.as_str(), target) {
        // An iframe shows what the page put there.
        ("http" | "https", Target::Subframe) => Decision::Load,
        ("http" | "https", _) => Decision::OpenOutside,
        // These mean something inside a page only, or reach the files of
        // the user. They never leave the web view.
        ("about" | "beamer" | "blob" | "data" | "file" | "javascript", Target::Subframe) => {
            Decision::Load
        }
        ("about" | "beamer" | "blob" | "data" | "file" | "javascript", _) => Decision::Refuse,
        // Mail addresses, phone numbers and the schemes of other apps. Not
        // for another site in an iframe: nothing would ask the user before
        // it starts an app.
        _ => match asked_by {
            AskedBy::Page => Decision::OpenOutside,
            AskedBy::Iframe => Decision::Refuse,
        },
    }
}

/// The part of a URL that says whose page it is.
#[derive(Debug, PartialEq, Eq)]
struct Origin {
    scheme: String,
    /// Host and port, without the port the scheme has by default. Empty for
    /// a URL without a host.
    host: String,
}

impl Origin {
    /// The origin of an absolute URL, `None` for text without a scheme.
    fn of(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once(':')?;
        let mut characters = scheme.chars();
        if !characters.next()?.is_ascii_alphabetic()
            || !characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return None;
        }
        let scheme = scheme.to_ascii_lowercase();

        let authority = rest
            .strip_prefix("//")
            .and_then(|rest| rest.split(['/', '\\', '?', '#']).next())
            .unwrap_or_default();
        // A user name in front of the host is no part of it, so that
        // `http://localhost@example.com` is a page of example.com.
        let host = authority.rsplit('@').next().unwrap_or_default();
        // As in WebKit, the case of the host counts in other schemes.
        let host = match scheme.as_str() {
            "http" => without_port(&host.to_ascii_lowercase(), ":80"),
            "https" => without_port(&host.to_ascii_lowercase(), ":443"),
            _ => host.to_string(),
        };

        Some(Self { scheme, host })
    }
}

/// A host without the port its scheme has by default.
fn without_port(host: &str, default_port: &str) -> String {
    host.strip_suffix(default_port).unwrap_or(host).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What happens to a URL the page itself asks for.
    fn decide(url: &str, page_url: &str, target: Target) -> Decision {
        super::decide(url, page_url, target, AskedBy::Page)
    }

    /// What happens to a URL an iframe of the page asks for.
    fn decide_for_iframe(url: &str, target: Target) -> Decision {
        super::decide(url, EMBEDDED, target, AskedBy::Iframe)
    }

    const EMBEDDED: &str = "beamer://localhost/index.html";
    const DEV_SERVER: &str = "http://localhost:5173";

    #[test]
    fn the_pages_of_the_plugin_load_in_the_web_view() {
        for (url, page_url) in [
            (EMBEDDED, EMBEDDED),
            ("beamer://localhost/help.html?topic=mix#top", EMBEDDED),
            ("http://localhost:5173/", DEV_SERVER),
            ("HTTP://LocalHost:5173/help.html", DEV_SERVER),
            ("http://localhost:5173/@example.com/", DEV_SERVER),
            ("http://localhost/", "http://localhost:80"),
            ("https://localhost/", "https://localhost:443"),
            ("http://[::1]:5173/help.html", "http://[::1]:5173"),
        ] {
            assert_eq!(decide(url, page_url, Target::MainFrame), Decision::Load, "{url}");
            assert_eq!(decide(url, page_url, Target::Subframe), Decision::Load, "{url}");
        }
    }

    #[test]
    fn other_sites_and_apps_open_outside() {
        for url in [
            "https://example.com/manual",
            "http://example.com",
            "mailto:support@example.com",
            "tel:+31201234567",
            "example-app://activate?key=1",
        ] {
            for page_url in [EMBEDDED, DEV_SERVER] {
                for target in [Target::MainFrame, Target::NewWindow] {
                    assert_eq!(decide(url, page_url, target), Decision::OpenOutside, "{url}");
                }
            }
        }
    }

    #[test]
    fn a_url_that_only_looks_like_the_dev_server_opens_outside() {
        for url in [
            "http://localhost:5174/",
            "https://localhost:5173/",
            "http://localhost:5173.example.com/",
            "http://localhost:5173@example.com/",
            "http://example.com/http://localhost:5173/",
            "http://example.com\\@localhost:5173/",
        ] {
            for target in [Target::MainFrame, Target::NewWindow] {
                assert_eq!(decide(url, DEV_SERVER, target), Decision::OpenOutside, "{url}");
            }
        }
    }

    #[test]
    fn what_belongs_inside_a_page_opens_nowhere_else() {
        for url in [
            "about:blank",
            "beamer://elsewhere/index.html",
            "beamer://LOCALHOST/index.html",
            "blob:beamer://localhost/0b6a",
            "data:text/html,hello",
            "file:///etc/hosts",
            "javascript:void(0)",
        ] {
            for target in [Target::MainFrame, Target::NewWindow] {
                assert_eq!(decide(url, EMBEDDED, target), Decision::Refuse, "{url}");
            }
        }
        let blob = "blob:http://localhost:5173/0b6a";
        assert_eq!(decide(blob, DEV_SERVER, Target::MainFrame), Decision::Refuse);
    }

    #[test]
    fn an_iframe_loads_what_belongs_inside_a_page() {
        for url in ["about:srcdoc", "blob:beamer://localhost/0b6a", "data:text/html,hello"] {
            assert_eq!(decide(url, EMBEDDED, Target::Subframe), Decision::Load, "{url}");
        }
    }

    #[test]
    fn an_iframe_opens_websites_but_no_other_apps() {
        for target in [Target::MainFrame, Target::NewWindow] {
            let decision = decide_for_iframe("https://example.com/", target);
            assert_eq!(decision, Decision::OpenOutside);
        }
        for url in ["mailto:support@example.com", "example-app://run"] {
            for target in [Target::MainFrame, Target::Subframe, Target::NewWindow] {
                assert_eq!(decide_for_iframe(url, target), Decision::Refuse, "{url}");
            }
        }
    }

    #[test]
    fn an_iframe_shows_another_site() {
        assert_eq!(
            decide("https://example.com/", EMBEDDED, Target::Subframe),
            Decision::Load
        );
    }

    #[test]
    fn a_page_of_the_plugin_gets_no_second_window() {
        assert_eq!(decide(EMBEDDED, EMBEDDED, Target::NewWindow), Decision::Refuse);
    }

    #[test]
    fn text_without_a_scheme_opens_nowhere() {
        for url in ["", "index.html", "://example.com", "1st:rest"] {
            assert_eq!(decide(url, EMBEDDED, Target::MainFrame), Decision::Refuse, "{url}");
        }
    }
}
