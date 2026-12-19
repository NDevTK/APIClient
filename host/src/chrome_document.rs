//! The chrome document: the host's tab strip and toolbar as a script-free HTML document the chrome process seats
//! once, and the view-state records (engine/host/browser/core/frame/view_state.h) that the zone hands it for each
//! state it keeps. The document is a constant: no string of the state is ever markup, since a record's text
//! becomes an element's one Text node and its attribute values are the zone's own words. Its markup and style
//! are engine/host/fixture/uichrome.h's and uichromeedit.h's, whose rows Chrome for Testing 155.0.8059.84
//! measured, so the fixtures are this document's layout oracle; the omnibox holds its text in two spans around
//! the caret. An element the person can act on carries `data-intent`, naming what acting on it asks of the zone.
//! The solver panel's toggle after the omnibox is a fixed-size flex item as the history buttons are, a construct
//! the fixtures' rows cover.

use crate::chrome::Shown;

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
    /// Whether the active document's instance is gone (Chromium's sad tab), until the person reloads or
    /// navigates.
    pub crashed: bool,
    /// Whether the session history has an entry before the current one.
    pub can_back: bool,
    /// Whether the session history has an entry after the current one.
    pub can_forward: bool,
    /// The omnibox's edit: its text and the caret's position in it, in chars; None while not editing.
    pub editing: Option<(String, usize)>,
    /// Whether the solver panel is open, and the record store's count of records and of findings and the DFAIL
    /// constructs runs crossed, which its toggle shows as they land.
    pub panel_open: bool,
    pub records: usize,
    pub findings: usize,
    pub gaps: usize,
}

/// What an element of the chrome asks of the zone when the person acts on it, as its `data-intent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Back,
    Forward,
    Reload,
    Address,
    /// The solver panel opened or closed.
    Panel,
}

impl Shown for ChromeState {
    type Intent = Intent;
    /// The toolbar's intents are validated against the zone's own latest state.
    type Seen = ();

    fn records(&self) -> String {
        records(self)
    }

    fn intent(v: &[u8]) -> Option<Intent> {
        Some(match v {
            b"back" => Intent::Back,
            b"forward" => Intent::Forward,
            b"reload" => Intent::Reload,
            b"address" => Intent::Address,
            b"panel" => Intent::Panel,
            _ => return None,
        })
    }

    fn seen(&self) {}
}

const STYLE: &str = "html, body { margin: 0; padding: 0; background: #dee1e6; font-family: sans-serif; \
font-size: 13px; color: #202124; }\
#strip { height: 34px; display: flex; align-items: flex-end; padding-left: 8px; }\
#tab { width: 240px; height: 28px; background: #ffffff; border-radius: 8px 8px 0 0; display: flex; \
align-items: center; padding: 0 10px; }\
#tab-title { overflow: hidden; white-space: nowrap; }\
#spinner { width: 10px; height: 10px; border-radius: 5px; background: #1a73e8; margin-right: 8px; }\
#spinner.idle { background: #9aa0a6; }\
#spinner.crashed { background: #d93025; }\
#crashed { height: 28px; line-height: 28px; margin-left: 12px; color: #5f6368; }\
#crashed.off { display: none; }\
#bar { height: 40px; background: #ffffff; display: flex; align-items: center; padding: 0 6px; \
border-bottom: 1px solid #dadce0; }\
.button { width: 32px; height: 32px; line-height: 32px; text-align: center; font-size: 18px; color: #3c4043; }\
.button.off { color: #bdc1c6; }\
#omnibox { flex-grow: 1; height: 30px; line-height: 30px; margin-left: 6px; padding: 0 14px; \
background: #f1f3f4; border-radius: 15px; white-space: nowrap; overflow: hidden; }\
#omnibox.editing { background: #ffffff; border: 2px solid #1a73e8; line-height: 26px; }\
#caret { display: inline-block; width: 1px; height: 16px; vertical-align: top; background: #1a73e8; }\
#caret.off { display: none; }\
#panel { height: 28px; line-height: 28px; margin-left: 8px; padding: 0 10px; border-radius: 14px; \
white-space: nowrap; color: #3c4043; background: #f1f3f4; }\
#panel.open { background: #d3e3fd; color: #041e49; }\
#panel-findings { margin-left: 6px; color: #d93025; }\
#panel-findings.off { display: none; }\
#panel-gaps { margin-left: 6px; color: #d93025; }\
#panel-gaps.off { display: none; }";

/// The chrome document, whose elements the records of `records` name by ID.
pub fn document() -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>APIClient</title><style>{STYLE}</style></head>\
         <body><div id=\"strip\"><div id=\"tab\"><div id=\"spinner\"></div><div id=\"tab-title\"></div></div>\
         <div id=\"crashed\" class=\"off\">This page crashed. Reload to try again.</div></div><div id=\"bar\"><div id=\"back\" class=\"button\" data-intent=\"back\">&#x2190;</div>\
         <div id=\"forward\" class=\"button\" data-intent=\"forward\">&#x2192;</div>\
         <div id=\"reload\" class=\"button\" data-intent=\"reload\">&#x21BB;</div>\
         <div id=\"omnibox\" data-intent=\"address\"><span id=\"address\"></span><span id=\"caret\"></span>\
         <span id=\"address-after\"></span></div><div id=\"panel\" data-intent=\"panel\"><span id=\"panel-records\">\
         </span><span id=\"panel-findings\" class=\"off\"></span><span id=\"panel-gaps\" class=\"off\"></span></div></div>\
         </body></html>"
    )
}

/// `s` as a record's value: a tab or a line break, which end a record's field, becomes a space, and a NUL, which
/// the ABI's string cannot carry, U+FFFD, as the HTML parser replaces one in a title (HTML §13.2.5.2 RCDATA state).
fn field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' => ' ',
            '\0' => '\u{FFFD}',
            c => c,
        })
        .collect()
}

/// `n` things, as the panel's toggle counts them.
fn count(n: usize, thing: &str) -> String {
    if n == 1 {
        format!("1 {thing}")
    } else {
        format!("{n} {thing}s")
    }
}

/// The view-state records that make the chrome document show `state`: every bound element's text or class.
pub fn records(state: &ChromeState) -> String {
    let button = |enabled: bool| if enabled { "button" } else { "button off" };
    let (omnibox, before, caret, after) = match &state.editing {
        None => ("", field(&state.address), "off", String::new()),
        Some((t, at)) => {
            assert!(
                *at <= t.chars().count(),
                "the omnibox's caret is at {at}, past its {} chars",
                t.chars().count()
            );
            let split = t.char_indices().nth(*at).map_or(t.len(), |(i, _)| i);
            ("editing", field(&t[..split]), "", field(&t[split..]))
        }
    };
    [
        (
            "spinner",
            "class",
            match (state.crashed, state.loading) {
                (true, _) => "crashed",
                (false, true) => "",
                (false, false) => "idle",
            },
        ),
        ("tab-title", "#text", &field(&state.title)),
        ("crashed", "class", if state.crashed { "" } else { "off" }),
        ("back", "class", button(state.can_back)),
        ("forward", "class", button(state.can_forward)),
        ("omnibox", "class", omnibox),
        ("address", "#text", &before),
        ("caret", "class", caret),
        ("address-after", "#text", &after),
        ("panel", "class", if state.panel_open { "open" } else { "" }),
        ("panel-records", "#text", &count(state.records, "record")),
        (
            "panel-findings",
            "class",
            if state.findings == 0 { "off" } else { "" },
        ),
        ("panel-findings", "#text", &count(state.findings, "finding")),
        (
            "panel-gaps",
            "class",
            if state.gaps == 0 { "off" } else { "" },
        ),
        ("panel-gaps", "#text", &count(state.gaps, "engine gap")),
    ]
    .iter()
    .map(|(id, name, value)| format!("{id}\t{name}\t{value}\n"))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> ChromeState {
        ChromeState {
            title: "Example Domain".to_owned(),
            address: "https://example.com/".to_owned(),
            loading: false,
            crashed: false,
            can_back: false,
            can_forward: false,
            editing: None,
            panel_open: false,
            records: 0,
            findings: 0,
            gaps: 0,
        }
    }

    /// The document is uichrome.h's elements, with the omnibox's spans, and no script.
    #[test]
    fn the_document_is_the_fixtures() {
        let d = document();
        assert!(d.contains(
            "<div id=\"strip\"><div id=\"tab\"><div id=\"spinner\"></div><div id=\"tab-title\"></div></div>"
        ));
        assert!(
            d.contains("<div id=\"reload\" class=\"button\" data-intent=\"reload\">&#x21BB;</div>")
        );
        assert!(!d.contains("<script"));
    }

    /// The idle state names every bound element once, in its own words.
    #[test]
    fn the_idle_records() {
        assert_eq!(
            records(&idle()),
            "spinner\tclass\tidle\ntab-title\t#text\tExample Domain\ncrashed\tclass\toff\n\
             back\tclass\tbutton off\n\
             forward\tclass\tbutton off\nomnibox\tclass\t\naddress\t#text\thttps://example.com/\n\
             caret\tclass\toff\naddress-after\t#text\t\npanel\tclass\t\n\
             panel-records\t#text\t0 records\npanel-findings\tclass\toff\n\
             panel-findings\t#text\t0 findings\npanel-gaps\tclass\toff\npanel-gaps\t#text\t0 engine gaps\n"
        );
    }

    /// A page-chosen title is a record's text, whatever it spells; a field's separators cannot enter it.
    #[test]
    fn a_title_is_text() {
        let mut s = idle();
        s.title = "<img src=x onerror=alert(1)>\tx\ny\0".to_owned();
        assert!(
            records(&s).contains("tab-title\t#text\t<img src=x onerror=alert(1)> x y\u{FFFD}\n")
        );
    }

    /// Each intent the document writes parses, and nothing else does.
    #[test]
    fn the_documents_intents() {
        let d = document();
        for (word, i) in [
            ("back", Intent::Back),
            ("forward", Intent::Forward),
            ("reload", Intent::Reload),
            ("address", Intent::Address),
            ("panel", Intent::Panel),
        ] {
            assert!(d.contains(&format!("data-intent=\"{word}\"")));
            assert_eq!(ChromeState::intent(word.as_bytes()), Some(i));
        }
        assert_eq!(ChromeState::intent(b"x"), None);
    }

    /// A crashed tab shows the crashed dot and the notice, whatever its load.
    #[test]
    fn a_crashed_tab() {
        let mut s = idle();
        s.crashed = true;
        s.loading = true;
        let r = records(&s);
        assert!(r.starts_with("spinner\tclass\tcrashed\n"));
        assert!(r.contains("crashed\tclass\t\n"));
        assert!(document().contains("<div id=\"crashed\" class=\"off\">"));
    }

    /// The caret splits the edit at a char boundary.
    #[test]
    fn the_caret_splits_the_edit() {
        let mut s = idle();
        s.editing = Some(("héllo".to_owned(), 2));
        let r = records(&s);
        assert!(r.contains("omnibox\tclass\tediting\naddress\t#text\thé\ncaret\tclass\t\naddress-after\t#text\tllo\n"));
    }
}
