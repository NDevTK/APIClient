//! The chrome document: the host's tab strip and toolbar as a script-free HTML document, composed by the zone
//! from the view state it keeps and handed to the chrome process, which lays it out and paints it with the
//! engine's own layout. Every string in it is text the zone produced or validated, escaped as HTML text, so no
//! page byte can add markup to the chrome. Its markup and style are engine/host/fixture/uichrome.h's and
//! uichromeedit.h's, whose rows Chrome for Testing 155.0.8059.84 measured, so the fixtures are this document's
//! layout oracle. An element the person can act on carries `data-intent`, naming what acting on it asks of the
//! zone.

/// The chrome's height in CSS pixels: the strip's 34, the bar's 40 and its 1px bottom border.
pub const HEIGHT: u32 = 75;

/// What the chrome shows: the zone's state of the person's top-level traversable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChromeState {
    /// The active document's title, or its address where it has none.
    pub title: String,
    /// The active document's address, as the omnibox shows it while not editing.
    pub address: String,
    /// Whether a navigation of the traversable is in progress (the tab's spinner).
    pub loading: bool,
    /// Whether the session history has an entry before the current one.
    pub can_back: bool,
    /// Whether the session history has an entry after the current one.
    pub can_forward: bool,
    /// The omnibox's edit: its text and the caret's position in it, in chars; None while not editing.
    pub editing: Option<(String, usize)>,
}

const STYLE: &str = "html, body { margin: 0; padding: 0; background: #dee1e6; font-family: sans-serif; \
font-size: 13px; color: #202124; }\
#strip { height: 34px; display: flex; align-items: flex-end; padding-left: 8px; }\
#tab { width: 240px; height: 28px; background: #ffffff; border-radius: 8px 8px 0 0; display: flex; \
align-items: center; padding: 0 10px; }\
#tab-title { overflow: hidden; white-space: nowrap; }\
#spinner { width: 10px; height: 10px; border-radius: 5px; background: #1a73e8; margin-right: 8px; }\
#spinner.idle { background: #9aa0a6; }\
#bar { height: 40px; background: #ffffff; display: flex; align-items: center; padding: 0 6px; \
border-bottom: 1px solid #dadce0; }\
.button { width: 32px; height: 32px; line-height: 32px; text-align: center; font-size: 18px; color: #3c4043; }\
.button.off { color: #bdc1c6; }\
#omnibox { flex-grow: 1; height: 30px; line-height: 30px; margin-left: 6px; padding: 0 14px; \
background: #f1f3f4; border-radius: 15px; white-space: nowrap; overflow: hidden; }\
#omnibox.editing { background: #ffffff; border: 2px solid #1a73e8; line-height: 26px; }\
#caret { display: inline-block; width: 1px; height: 16px; vertical-align: top; background: #1a73e8; }";

/// `s` as HTML text content (HTML §13.1.3 Text: no `<` or `&` that starts markup), the escaping Chromium's
/// own `base::EscapeForHTML` applies to its WebUI strings.
fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The chrome document for `state`.
pub fn document(state: &ChromeState) -> String {
    let off = |enabled: bool| if enabled { "button" } else { "button off" };
    let omnibox = match &state.editing {
        None => format!(
            "<div id=\"omnibox\" data-intent=\"address\">{}</div>",
            text(&state.address)
        ),
        Some((t, caret)) => {
            assert!(
                *caret <= t.chars().count(),
                "the omnibox's caret is at {caret}, past its {} chars",
                t.chars().count()
            );
            let at = t.char_indices().nth(*caret).map_or(t.len(), |(i, _)| i);
            format!(
                "<div id=\"omnibox\" class=\"editing\" data-intent=\"address\">{}<span id=\"caret\"></span>{}</div>",
                text(&t[..at]),
                text(&t[at..])
            )
        }
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>APIClient</title><style>{STYLE}</style></head>\
         <body><div id=\"strip\"><div id=\"tab\"><div id=\"spinner\"{}></div><div id=\"tab-title\">{}</div></div>\
         </div><div id=\"bar\"><div id=\"back\" class=\"{}\" data-intent=\"back\">&#x2190;</div>\
         <div id=\"forward\" class=\"{}\" data-intent=\"forward\">&#x2192;</div>\
         <div id=\"reload\" class=\"button\" data-intent=\"reload\">&#x21BB;</div>{omnibox}</div></body></html>",
        if state.loading { "" } else { " class=\"idle\"" },
        text(&state.title),
        off(state.can_back),
        off(state.can_forward),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> ChromeState {
        ChromeState {
            title: "Example Domain".to_owned(),
            address: "https://example.com/".to_owned(),
            loading: false,
            can_back: false,
            can_forward: false,
            editing: None,
        }
    }

    /// The idle state composes uichrome.h's elements, the spinner's idle class added.
    #[test]
    fn idle_is_the_fixture_body() {
        let d = document(&idle());
        assert!(d.contains(
            "<div id=\"strip\"><div id=\"tab\"><div id=\"spinner\" class=\"idle\"></div>\
             <div id=\"tab-title\">Example Domain</div></div></div>"
        ));
        assert!(
            d.contains("<div id=\"back\" class=\"button off\" data-intent=\"back\">&#x2190;</div>")
        );
        assert!(
            d.contains("<div id=\"omnibox\" data-intent=\"address\">https://example.com/</div>")
        );
        assert!(!d.contains("<script"));
    }

    /// Page-chosen text cannot add markup: a title is text.
    #[test]
    fn a_title_is_text() {
        let mut s = idle();
        s.title = "<img src=x onerror=alert(1)>&".to_owned();
        let d = document(&s);
        assert!(d.contains("&lt;img src=x onerror=alert(1)&gt;&amp;"));
        assert!(!d.contains("<img"));
    }

    /// The caret splits the edit at a char boundary.
    #[test]
    fn the_caret_splits_the_edit() {
        let mut s = idle();
        s.editing = Some(("héllo".to_owned(), 2));
        let d = document(&s);
        assert!(d.contains(
            "<div id=\"omnibox\" class=\"editing\" data-intent=\"address\">hé<span id=\"caret\"></span>llo</div>"
        ));
    }
}
