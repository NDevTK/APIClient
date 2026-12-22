//! The solver panel's document: the Surface list beside the page, a script-free HTML document the panel's chrome
//! process seats once (chrome.rs), and the view-state records the zone hands it for each state it keeps. As the
//! toolbar's, the document is a constant for its number of row slots: every page-derived string (an address, a
//! method, an origin, a source's name) becomes one element's Text node through the DOM's own textContent setter,
//! and every attribute value is the zone's own word. The list is virtual: the document holds as many row slots as
//! the panel's height fits, and the zone shows the rows from its scroll offset in them. A selected record's detail
//! replaces the list in the same area, in fixed-height lines (record_detail.rs) the zone pages through. Each
//! element the person can act on carries `data-intent`.

use apiclient_view::identity::Identity;
use apiclient_view::surface::{Construct, RecordClass, Search};

use crate::chrome::Shown;
use crate::record_detail::{self, COPY_FORMS, CopyForm, DetailLine, Tone};

/// The panel's width in CSS pixels, docked at the right of the page's area.
pub const WIDTH: u32 = 440;

/// The heights the document's style gives its fixed parts and one row slot, in CSS pixels: the chip rows are the
/// classes, the facts, the value filters and the sorts.
const CHIPS: u32 = 26 + 26 + 26 + 24;
const HEAD: u32 = 28 + CHIPS + 26;
const ROW: u32 = 34;
/// A detail's head, its row of copy buttons and one of its lines.
const DETAIL_HEAD: u32 = 24;
const COPY: u32 = 26;
const LINE: u32 = 16;

/// How many row slots a panel `height` CSS pixels tall holds below its fixed parts; at least one.
pub fn slots(height: u32) -> usize {
    (height.saturating_sub(HEAD) / ROW).max(1) as usize
}

/// How many detail lines the area of `slots` row slots and the chips it hides holds; at least one.
pub fn lines(slots: usize) -> usize {
    ((slots as u32 * ROW + CHIPS).saturating_sub(DETAIL_HEAD + COPY) / LINE).max(1) as usize
}

/// The four record classes in CLAUDE.md's order, which groups the list, with the words the document names them by.
pub const CLASSES: [(RecordClass, &str, &str); 4] = [
    (RecordClass::PlainApi, "plain", "Plain API"),
    (RecordClass::SecurityApi, "security", "Security API"),
    (RecordClass::RequestFinding, "request", "Request findings"),
    (RecordClass::SinkFinding, "sink", "Sink findings"),
];

/// A computed fact the list filters by: a row is shown only when every fact turned on holds of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fact {
    /// A witness was fire-verified (a finding always is).
    Verified,
    /// A producer stated the credentials mode `include`.
    Credentialed,
    /// The sighting was minted in a drive of a function the page never called.
    Orphan,
    /// The path needs a victim's act.
    VictimAct,
    /// A sighting's path rested on an assumption about absent state.
    Assumes,
}

pub const FACTS: [(Fact, &str, &str); 5] = [
    (Fact::Verified, "verified", "verified"),
    (Fact::Credentialed, "credentialed", "credentialed"),
    (Fact::Orphan, "orphan", "orphan drive"),
    (Fact::VictimAct, "victim", "victim act"),
    (Fact::Assumes, "assumes", "assumes state"),
];

/// A computed fact whose values the list filters by: a record is shown only when, for every facet the person
/// chose values of, it holds one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Facet {
    /// An attacker source the record depends on or whose bytes it carries, as the engine spells it.
    Source,
    /// A finding's sink.
    Sink,
    Method,
    /// A request's Fetch §2.2.5 Requests destination, as the egress policy's destination signal.
    Destination,
    /// Fetch §4.1 Main fetch's same-origin test of an API record's address (endpoint.h's `destinations`).
    SameOrigin,
    /// A producer's Fetch credentials mode.
    Credentials,
    /// The authority marker the address carries (the URL-authority egress signal).
    Authority,
    /// The attacker's route to the page's window (`opener`, `frame` or `none`).
    Route,
    /// The kind of an act on the record's path.
    Act,
    /// The strongest minimal input class the record needs of its attacker sources.
    Input,
}

/// Each facet with the tag its values show and the words the document names it by.
pub const FACETS: [(Facet, &str, &str); 10] = [
    (Facet::Source, "SRC", "attacker source"),
    (Facet::Sink, "SINK", "sink"),
    (Facet::Method, "METH", "method"),
    (Facet::Destination, "DEST", "destination"),
    (Facet::SameOrigin, "SAME", "same-origin test"),
    (Facet::Credentials, "CRED", "credentials"),
    (Facet::Authority, "AUTH", "URL authority"),
    (Facet::Route, "ROUTE", "attacker route"),
    (Facet::Act, "ACT", "act"),
    (Facet::Input, "INPUT", "input class"),
];

/// The tag and the label of facet `f`.
pub fn facet_words(f: Facet) -> (&'static str, &'static str) {
    FACETS
        .iter()
        .find(|(k, _, _)| *k == f)
        .map(|(_, t, l)| (*t, *l))
        .expect("FACETS lists every facet")
}

/// A column the list sorts by within each class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sort {
    /// The order the product learned the rows in.
    Learned,
    Address,
    Method,
    Origin,
    /// The strongest of the minimal input classes the record needs of its attacker sources.
    Input,
    Verification,
}

pub const SORTS: [(Sort, &str, &str); 6] = [
    (Sort::Learned, "learned", "learned"),
    (Sort::Address, "address", "address"),
    (Sort::Method, "method", "method"),
    (Sort::Origin, "origin", "origin"),
    (Sort::Input, "input", "input class"),
    (Sort::Verification, "verification", "verification"),
];

/// What a row slot shows: a record of the store, the refused requests at one origin that one signal value
/// refused, a DFAIL construct runs crossed, a sink search at an origin that has fired no breakout, or a facet's
/// value the list can be filtered by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowRef {
    Record(String, Identity),
    Refusal {
        origin: String,
        signal: String,
        value: String,
    },
    Gap(Construct),
    Parked(String, Search),
    Facet(Facet, String),
}

/// Which list the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The solver's records in CLAUDE.md's four classes.
    Surface,
    /// The requests the egress decision refused, recorded and not sent.
    Egress,
    /// The DFAIL constructs runs crossed, which the surface computed past.
    Gaps,
    /// The sinks an attacker source reached whose searches have fired no breakout.
    Parked,
}

/// One row as a slot shows it, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub key: RowRef,
    /// The tag's text and its class's word.
    pub tag: &'static str,
    pub tag_class: &'static str,
    /// The origin the row is at.
    pub origin: String,
    /// The request's method, or what stands in its column for an entry point (its act) or a finding (`sink`).
    pub method: String,
    /// The request's address, an entry point's event at its target, or a finding's sink.
    pub address: String,
    /// The computed facts, as one line.
    pub facts: String,
    /// Whether the row is a value the person chose to filter by.
    pub chosen: bool,
}

/// A record's detail as the panel shows it in place of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    pub title: String,
    /// The lines in view, from the first; never more than the document's detail lines.
    pub lines: Vec<DetailLine>,
    /// The detail's position of the first line in view, and how many lines it has.
    pub first: usize,
    pub total: usize,
    /// Whether the record has left the store since it was selected.
    pub gone: bool,
    /// The refusal group whose grant the detail's Grant control asks the zone to confirm; None hides it.
    pub grant: Option<RowRef>,
    /// The forms its request can be copied in; none hides the row of buttons.
    pub copies: Vec<CopyForm>,
    /// The Send button's word; None hides it.
    pub send: Option<&'static str>,
    /// Whether the detail shows the Send form, which goes back to the request.
    pub form: bool,
    /// Whether its proof is an address the person's page can be taken to.
    pub open: bool,
    /// What the last copy did, or empty.
    pub said: String,
}

/// What the panel shows: the Surface list's controls, the rows in its slots and where they stand in the list,
/// or a selected record's detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelState {
    pub tab: Tab,
    /// How many requests the egress decision refused, which the Egress tab counts.
    pub refused: usize,
    /// How many DFAIL constructs runs crossed, which the Gaps tab counts on every tab.
    pub gaps: usize,
    /// How many sink searches stand parked, which the Unsolved tab counts on every tab.
    pub parked: usize,
    /// Per class in CLAUDE.md's order: whether it is shown, and how many records of it the store holds.
    pub classes: [(bool, usize); 4],
    /// Per fact in FACTS' order: whether the filter requires it.
    pub facts: [bool; 5],
    pub sort: Sort,
    pub descending: bool,
    /// The rows in the slots, from the first; never more than the document's slots.
    pub rows: Vec<RowView>,
    /// The slot of the selected record, where it is in view.
    pub selected: Option<usize>,
    /// The list's position of the first slot's row, and how many rows the filters pass.
    pub first: usize,
    pub total: usize,
    /// The selected record's detail, shown in place of the list; None while the list is shown.
    pub detail: Option<Detail>,
    /// Whether the rows are the facets' values to filter by, in place of the records.
    pub picker: bool,
    /// The values the person chose per facet, which filter the list.
    pub chosen: Vec<(Facet, Vec<String>)>,
}

/// What an element of the panel asks of the zone, as its `data-intent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelIntent {
    Close,
    Tab(Tab),
    Class(RecordClass),
    Fact(Fact),
    Sort(Sort),
    /// The record in a slot, by the slot's number: its detail opened.
    Row(usize),
    /// Back from a detail to the list.
    List,
    /// The grant a refusal group's detail offers, which the zone confirms on its own surface.
    Grant,
    /// The person's page navigated to the address that proves the shown finding, as if they had typed it.
    Open,
    /// The shown record's request put on the clipboard.
    Copy(CopyForm),
    /// The Send form opened, or its request sent.
    Send,
    /// The act of a detail's line, by its slot.
    Line(usize),
    /// The facets' values shown in place of the records, to choose filters from.
    Where,
    /// Every chosen value filter dropped.
    WhereClear,
    PageUp,
    PageDown,
}

const STYLE: &str = "html, body { margin: 0; padding: 0; background: #ffffff; font-family: sans-serif; \
font-size: 12px; color: #202124; }\
body { border-left: 1px solid #dadce0; }\
#head { height: 28px; display: flex; align-items: center; padding: 0 8px; background: #f1f3f4; \
border-bottom: 1px solid #dadce0; }\
#close { width: 24px; height: 24px; line-height: 24px; text-align: center; font-size: 16px; color: #5f6368; }\
.tab { margin-right: 12px; color: #5f6368; }\
.tab.on { color: #202124; font-weight: bold; }\
.tab.debt { color: #d93025; }\
#tabs { flex-grow: 1; display: flex; }\
.tag.refused { color: #b06000; }\
.tag.gap { color: #d93025; }\
.tag.parked { color: #b06000; }\
.chips { height: 26px; display: flex; align-items: center; padding: 0 6px; }\
.chip { height: 20px; line-height: 20px; margin-right: 4px; padding: 0 7px; border-radius: 10px; \
font-size: 11px; white-space: nowrap; color: #5f6368; border: 1px solid #dadce0; }\
.chip.go { color: #ffffff; background: #1a73e8; border-color: #1a73e8; }\
.chip.on { color: #041e49; background: #d3e3fd; border-color: #d3e3fd; }\
.chip.off, #picker-head.off { display: none; }\
#where-text { flex-grow: 1; overflow: hidden; white-space: nowrap; font-size: 11px; color: #041e49; \
margin-right: 4px; }\
#sorts { height: 24px; border-bottom: 1px solid #dadce0; }\
#sort-label { margin-right: 4px; font-size: 11px; color: #5f6368; }\
.sort { margin-right: 8px; font-size: 11px; color: #5f6368; white-space: nowrap; }\
.sort.on { color: #1a73e8; font-weight: bold; }\
#empty { padding: 12px 10px; color: #5f6368; }\
#empty.off { display: none; }\
#detail-head, #picker-head { height: 24px; display: flex; align-items: center; padding: 0 8px; \
border-bottom: 1px solid #dadce0; }\
#to-list, #picker-back { flex-shrink: 0; margin-right: 10px; color: #1a73e8; }\
#detail-title, #picker-title { flex-grow: 1; overflow: hidden; white-space: nowrap; font-weight: bold; }\
#grant { flex-shrink: 0; margin-left: 8px; padding: 0 8px; height: 18px; line-height: 18px; color: #ffffff; \
background: #1a73e8; border-radius: 4px; }\
#grant.off { display: none; }\
.chips.off, #list.off, #detail.off, .dl.off { display: none; }\
.dl { height: 16px; line-height: 16px; display: flex; white-space: nowrap; padding: 0 8px; }\
.dl.unknown .dk, .dl.unknown .dv { color: #5f6368; }.dl.unknown .dv { background: #f1f3f4; }\
.dl.attacker .dv { color: #b06000; }\
.dl.input .dv { background: #f8f9fa; box-shadow: inset 0 -1px #80868b; }\
.dl.input.editing .dv { background: #ffffff; box-shadow: inset 0 0 0 1px #1a73e8; }\
.dl.link .dv { color: #1a73e8; }\
#copies-label { margin: 0 6px 0 2px; font-size: 11px; color: #5f6368; }\
#copies-said { flex-grow: 1; overflow: hidden; white-space: nowrap; font-size: 11px; color: #188038; }\
.dl.heading { font-weight: bold; color: #1a73e8; }\
.dk { flex-shrink: 0; overflow: hidden; color: #5f6368; font-family: monospace; font-size: 11px; }\
.dl.heading .dk { width: auto; flex-grow: 1; margin-right: 0; font-family: sans-serif; }\
.dv { flex-grow: 1; overflow: hidden; white-space: pre; font-family: monospace; font-size: 11px; }\
.row { height: 33px; padding: 1px 8px 0 8px; border-bottom: 1px solid #f1f3f4; }\
.row.selected { background: #e8f0fe; }\
.row.off { display: none; }\
.line { height: 16px; line-height: 16px; display: flex; white-space: nowrap; }\
.tag { width: 34px; flex-shrink: 0; font-size: 10px; font-weight: bold; }\
.tag.plain { color: #5f6368; }\
.tag.security { color: #b06000; }\
.tag.request { color: #8430ce; }\
.tag.sink { color: #d93025; }\
.tag.facet { color: #1a73e8; }\
.method { width: 58px; flex-shrink: 0; color: #3c4043; overflow: hidden; }\
.address { flex-grow: 1; overflow: hidden; }\
.sub { color: #5f6368; font-size: 11px; }\
.origin { flex-shrink: 0; margin-left: 34px; margin-right: 8px; }\
.facts { flex-grow: 1; overflow: hidden; }\
#foot { height: 25px; display: flex; align-items: center; padding: 0 8px; border-top: 1px solid #dadce0; \
background: #f1f3f4; }\
#range { flex-grow: 1; color: #5f6368; }\
.pager { width: 24px; height: 22px; line-height: 22px; text-align: center; color: #3c4043; }\
.pager.off { color: #bdc1c6; }";

/// The panel's document with `slots` row slots, whose elements the records of `records` name by ID. The list
/// is as tall as the slots, and the Egress, Gaps and Unsolved lists and a detail, which take the chips' place
/// too, as tall as both, so the foot stands at the panel's bottom whatever is shown.
pub fn document(slots: usize) -> String {
    let chips = |id: &str, chips: &mut dyn Iterator<Item = (&str, &str, &str)>| {
        let mut s = format!("<div id=\"{id}\" class=\"chips\">");
        for (prefix, word, label) in chips {
            s.push_str(&format!(
                "<div id=\"{prefix}-{word}\" class=\"chip\" data-intent=\"{prefix}-{word}\">{label}</div>"
            ));
        }
        s + "</div>"
    };
    let classes = chips(
        "classes",
        &mut CLASSES.iter().map(|(_, w, l)| ("class", *w, *l)),
    );
    let facts = chips("facts", &mut FACTS.iter().map(|(_, w, l)| ("fact", *w, *l)));
    let filters = "<div id=\"where\" class=\"chips\"><div id=\"where-open\" class=\"chip\" \
                   data-intent=\"where\">filter by value&#x2026;</div><div id=\"where-text\"></div><div \
                   id=\"where-clear\" class=\"chip off\" data-intent=\"where-clear\">clear</div></div>";
    let mut sorts =
        String::from("<div id=\"sorts\" class=\"chips\"><div id=\"sort-label\">sort</div>");
    for (_, word, label) in SORTS {
        sorts.push_str(&format!(
            "<div id=\"sort-{word}\" class=\"sort\" data-intent=\"sort-{word}\">{label}</div>"
        ));
    }
    sorts.push_str("</div>");
    let mut rows = String::from(
        "<div id=\"picker-head\" class=\"off\"><div id=\"picker-back\" data-intent=\"list\">&#x2190; \
         Surface</div><div id=\"picker-title\">Filter by a computed fact</div></div><div id=\"list\">",
    );
    for k in 0..slots {
        rows.push_str(&format!(
            "<div id=\"r{k}\" class=\"row off\" data-intent=\"row-{k}\"><div class=\"line\">\
             <div id=\"r{k}-tag\" class=\"tag\"></div><div id=\"r{k}-method\" class=\"method\"></div>\
             <div id=\"r{k}-address\" class=\"address\"></div></div><div class=\"line sub\">\
             <div id=\"r{k}-origin\" class=\"origin\"></div><div id=\"r{k}-facts\" class=\"facts\"></div></div></div>"
        ));
    }
    rows.push_str(
        "</div><div id=\"detail\" class=\"off\"><div id=\"detail-head\"><div id=\"to-list\" \
         data-intent=\"list\"></div><div id=\"detail-title\"></div><div id=\"grant\" \
         class=\"off\" data-intent=\"grant\">Grant&#x2026;</div></div><div id=\"copies\" class=\"chips off\"><div id=\"copies-label\">Copy</div>",
    );
    for (k, (_, word)) in COPY_FORMS.iter().enumerate() {
        rows.push_str(&format!(
            "<div id=\"copy-{k}\" class=\"chip off\" data-intent=\"copy-{k}\">{word}</div>"
        ));
    }
    rows.push_str(
        "<div id=\"open\" class=\"chip off\" data-intent=\"open\">Open it in the page</div>\
         <div id=\"copies-said\"></div><div id=\"send\" class=\"chip off\" data-intent=\"send\"></div></div>",
    );
    for k in 0..lines(slots) {
        rows.push_str(&format!(
            "<div id=\"d{k}\" class=\"dl off\" data-intent=\"line-{k}\"><div id=\"d{k}-k\" class=\"dk\"></div>\
             <div id=\"d{k}-v\" class=\"dv\"></div></div>"
        ));
    }
    rows.push_str("</div>");
    let list = slots as u32 * ROW;
    // A label is wrapped in the label column record_detail.rs counts, so the column is as wide as it says.
    let sizes = format!(
        "#list {{ height: {list}px; overflow: hidden; }}#list.tall, #detail {{ height: {}px; overflow: hidden; }}\
         #list.picked {{ height: {}px; overflow: hidden; }}.dk {{ width: {}px; margin-right: {}px; }}",
        list + CHIPS,
        list + CHIPS - DETAIL_HEAD,
        record_detail::LABEL_WIDTH,
        record_detail::LABEL_GAP
    );
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Solver</title><style>{STYLE}{sizes}</style></head>\
         <body><div id=\"head\"><div id=\"tabs\"><div id=\"tab-surface\" \
         class=\"tab on\" data-intent=\"tab-surface\">Surface</div><div id=\"tab-egress\" class=\"tab\" \
         data-intent=\"tab-egress\">Egress</div><div id=\"tab-gaps\" class=\"tab\" \
         data-intent=\"tab-gaps\">Gaps</div><div id=\"tab-parked\" class=\"tab\" \
         data-intent=\"tab-parked\">Unsolved</div></div><div id=\"close\" data-intent=\"close\">&#xD7;</div>\
         </div>{classes}{facts}{filters}{sorts}<div id=\"empty\" class=\"off\"></div>{rows}<div id=\"foot\">\
         <div id=\"range\"></div><div id=\"page-up\" class=\"pager off\" data-intent=\"page-up\">&#x25B2;</div>\
         <div id=\"page-down\" class=\"pager off\" data-intent=\"page-down\">&#x25BC;</div></div></body></html>"
    )
}

/// `s` as a record's value: a tab or a line break, which end a record's field, becomes a space, and a NUL, which
/// the ABI's string cannot carry, U+FFFD.
fn field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' => ' ',
            '\0' => '\u{FFFD}',
            c => c,
        })
        .collect()
}

pub fn class_word(c: RecordClass) -> &'static str {
    CLASSES
        .iter()
        .find(|(k, _, _)| *k == c)
        .map(|(_, w, _)| *w)
        .expect("CLASSES lists every record class")
}

/// The tag a row's class shows.
pub fn tag(c: RecordClass) -> &'static str {
    match c {
        RecordClass::PlainApi => "API",
        RecordClass::SecurityApi => "SEC",
        RecordClass::RequestFinding => "REQ",
        RecordClass::SinkFinding => "SINK",
    }
}

/// The view-state records that make a panel document of `slots` slots show `state`.
pub fn records(state: &PanelState, slots: usize) -> String {
    assert!(
        state.rows.len() <= slots,
        "the zone shows {} rows in {slots} slots",
        state.rows.len()
    );
    let on = |b: bool, base: &str| {
        if b {
            format!("{base} on")
        } else {
            base.to_owned()
        }
    };
    let mut r: Vec<(String, &str, String)> = Vec::new();
    let surface = state.tab == Tab::Surface;
    r.push(("tab-surface".to_owned(), "class", on(surface, "tab")));
    r.push((
        "tab-egress".to_owned(),
        "class",
        on(state.tab == Tab::Egress, "tab"),
    ));
    r.push((
        "tab-egress".to_owned(),
        "#text",
        format!("Egress {}", state.refused),
    ));
    // The crossed constructs stand in red on every tab: the surface beside them rests on unbuilt code.
    let debt = if state.gaps > 0 { "tab debt" } else { "tab" };
    r.push((
        "tab-gaps".to_owned(),
        "class",
        on(state.tab == Tab::Gaps, debt),
    ));
    r.push((
        "tab-gaps".to_owned(),
        "#text",
        format!("Gaps {}", state.gaps),
    ));
    r.push((
        "tab-parked".to_owned(),
        "class",
        on(state.tab == Tab::Parked, "tab"),
    ));
    r.push((
        "tab-parked".to_owned(),
        "#text",
        format!("Unsolved {}", state.parked),
    ));
    let list = state.detail.is_none();
    assert!(
        !state.picker || (list && surface),
        "the zone shows the value picker on {:?} with a detail open: {}",
        state.tab,
        !list
    );
    // The chips filter the Surface list.
    let chips = list && surface && !state.picker;
    for id in ["classes", "facts", "where", "sorts"] {
        r.push((
            id.to_owned(),
            "class",
            if chips { "chips" } else { "chips off" }.to_owned(),
        ));
    }
    let chosen: Vec<String> = state
        .chosen
        .iter()
        .map(|(f, vs)| format!("{} = {}", facet_words(*f).1, vs.join(" or ")))
        .collect();
    r.push((
        "where-text".to_owned(),
        "#text",
        field(&chosen.join(" \u{B7} ")),
    ));
    r.push((
        "where-clear".to_owned(),
        "class",
        if chosen.is_empty() {
            "chip off"
        } else {
            "chip"
        }
        .to_owned(),
    ));
    r.push((
        "picker-head".to_owned(),
        "class",
        if state.picker { "" } else { "off" }.to_owned(),
    ));
    // The Egress, Gaps and Unsolved lists take the chips' place too, so the foot stays at the bottom; the picker
    // takes it less its head.
    let list_class = match (list, surface, state.picker) {
        (false, _, _) => "off",
        (true, true, true) => "picked",
        (true, true, false) => "",
        (true, false, _) => "tall",
    };
    r.push(("list".to_owned(), "class", list_class.to_owned()));
    r.push((
        "detail".to_owned(),
        "class",
        if list { "off" } else { "" }.to_owned(),
    ));
    let n = lines(slots);
    let detail_lines = state.detail.as_ref().map_or(&[][..], |d| &d.lines[..]);
    assert!(
        detail_lines.len() <= n,
        "the zone shows {} detail lines in {n}",
        detail_lines.len()
    );
    let title = match &state.detail {
        None => String::new(),
        Some(d) if d.gone => format!("{} (no longer in the store)", field(&d.title)),
        Some(d) => field(&d.title),
    };
    r.push(("detail-title".to_owned(), "#text", title));
    // A detail goes back to the list of the tab it was opened on.
    let back = match state.tab {
        Tab::Surface => "Surface",
        Tab::Egress => "Egress",
        Tab::Gaps => "Gaps",
        Tab::Parked => "Unsolved",
    };
    let back = match &state.detail {
        Some(d) if d.form => "Request",
        _ => back,
    };
    r.push(("to-list".to_owned(), "#text", format!("\u{2190} {back}")));
    let grant = state
        .detail
        .as_ref()
        .is_some_and(|d| d.grant.is_some() && !d.gone);
    r.push((
        "grant".to_owned(),
        "class",
        if grant { "" } else { "off" }.to_owned(),
    ));
    let copies = state.detail.as_ref().map_or(&[][..], |d| &d.copies[..]);
    let send = state.detail.as_ref().and_then(|d| d.send);
    r.push((
        "copies-label".to_owned(),
        "#text",
        if copies.is_empty() { "" } else { "Copy" }.to_owned(),
    ));
    r.push((
        "send".to_owned(),
        "class",
        if send.is_some() {
            "chip go"
        } else {
            "chip off"
        }
        .to_owned(),
    ));
    r.push((
        "send".to_owned(),
        "#text",
        send.unwrap_or_default().to_owned(),
    ));
    r.push((
        "copies".to_owned(),
        "class",
        if copies.is_empty() && send.is_none() {
            "chips off"
        } else {
            "chips"
        }
        .to_owned(),
    ));
    for (k, (form, _)) in COPY_FORMS.iter().enumerate() {
        let class = if copies.contains(form) {
            "chip"
        } else {
            "chip off"
        };
        r.push((format!("copy-{k}"), "class", class.to_owned()));
    }
    let open = state.detail.as_ref().is_some_and(|d| d.open);
    let class = if open { "chip" } else { "chip off" };
    r.push(("open".to_owned(), "class", class.to_owned()));
    let said = state.detail.as_ref().map_or("", |d| d.said.as_str());
    r.push(("copies-said".to_owned(), "#text", field(said)));
    for k in 0..n {
        let (class, key, value) = match detail_lines.get(k) {
            None => ("dl off", String::new(), String::new()),
            Some(l) if l.heading => ("dl heading", field(&l.label), String::new()),
            Some(l) => (
                match l.tone {
                    Tone::Plain => "dl",
                    Tone::Attacker => "dl attacker",
                    Tone::Unknown => "dl unknown",
                    Tone::Input => "dl input",
                    Tone::Editing => "dl input editing",
                    Tone::Link => "dl link",
                },
                field(&l.label),
                field(&l.value),
            ),
        };
        r.push((format!("d{k}"), "class", class.to_owned()));
        r.push((format!("d{k}-k"), "#text", key));
        r.push((format!("d{k}-v"), "#text", value));
    }
    for (k, (_, word, label)) in CLASSES.iter().enumerate() {
        let (shown, n) = state.classes[k];
        r.push((format!("class-{word}"), "class", on(shown, "chip")));
        r.push((format!("class-{word}"), "#text", format!("{label} {n}")));
    }
    for (k, (_, word, _)) in FACTS.iter().enumerate() {
        r.push((format!("fact-{word}"), "class", on(state.facts[k], "chip")));
    }
    for (sort, word, label) in SORTS {
        let active = sort == state.sort;
        r.push((format!("sort-{word}"), "class", on(active, "sort")));
        let arrow = match (active, state.descending) {
            (false, _) => "",
            (true, false) => " \u{2191}",
            (true, true) => " \u{2193}",
        };
        r.push((format!("sort-{word}"), "#text", format!("{label}{arrow}")));
    }
    let records: usize = state.classes.iter().map(|(_, n)| n).sum();
    let empty = match (state.tab, state.total, records) {
        (Tab::Egress, 0, _) => {
            "No request has been refused. A request the egress decision refuses is listed here, \
                                not sent."
        }
        (Tab::Gaps, 0, _) => {
            "No run has reported crossing an engine gap. A DFAIL site a release run crosses is listed here, \
             since what the run computed past it rests on unbuilt code."
        }
        (Tab::Parked, 0, _) => {
            "No sink search stands unsolved. A sink an attacker source reached is listed here until a \
             breakout fires, since an unsolved search is not a verdict that the sink is safe."
        }
        (Tab::Surface, 0, _) if state.picker => "No record states a value to filter by yet.",
        (Tab::Surface, 0, 0) => {
            "No records yet. Solving fills this list as the product learns them."
        }
        (Tab::Surface, 0, _) => "No record passes the filters.",
        _ => "",
    };
    r.push((
        "empty".into(),
        "class",
        if empty.is_empty() { "off" } else { "" }.to_owned(),
    ));
    r.push(("empty".into(), "#text", empty.to_owned()));
    for k in 0..slots {
        let row = state.rows.get(k);
        let class = match (row, state.selected == Some(k)) {
            (None, _) => "row off",
            (Some(v), selected) if selected || v.chosen => "row selected",
            (Some(_), _) => "row",
        };
        r.push((format!("r{k}"), "class", class.to_owned()));
        let (tag_class, tag_text, method, address, origin, facts) = match row {
            None => (
                "tag".to_owned(),
                "",
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ),
            Some(v) => (
                format!("tag {}", v.tag_class),
                v.tag,
                field(&v.method),
                field(&v.address),
                field(&v.origin),
                field(&v.facts),
            ),
        };
        r.push((format!("r{k}-tag"), "class", tag_class));
        r.push((format!("r{k}-tag"), "#text", tag_text.to_owned()));
        r.push((format!("r{k}-method"), "#text", method));
        r.push((format!("r{k}-address"), "#text", address));
        r.push((format!("r{k}-origin"), "#text", origin));
        r.push((format!("r{k}-facts"), "#text", facts));
    }
    // The pager pages the view shown: the detail's lines, or the list's rows.
    let (first, shown, total, unit) = match (&state.detail, state.tab) {
        (Some(d), _) => (d.first, d.lines.len(), d.total, "lines"),
        (None, Tab::Surface) if state.picker => {
            (state.first, state.rows.len(), state.total, "values")
        }
        (None, Tab::Surface) => (state.first, state.rows.len(), state.total, "records"),
        (None, Tab::Egress) => (state.first, state.rows.len(), state.total, "groups"),
        (None, Tab::Gaps) => (state.first, state.rows.len(), state.total, "constructs"),
        (None, Tab::Parked) => (state.first, state.rows.len(), state.total, "searches"),
    };
    let range = if total == 0 {
        String::new()
    } else {
        format!("{unit} {}\u{2013}{} of {total}", first + 1, first + shown)
    };
    r.push(("range".into(), "#text", range));
    let pager = |on: bool| if on { "pager" } else { "pager off" }.to_owned();
    r.push(("page-up".into(), "class", pager(first > 0)));
    r.push(("page-down".into(), "class", pager(first + shown < total)));
    r.iter()
        .map(|(id, name, value)| format!("{id}\t{name}\t{value}\n"))
        .collect()
}

/// A decimal number in its one spelling.
fn slot_number(n: &str) -> Option<usize> {
    let canonical = n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'));
    n.parse().ok().filter(|_| canonical)
}

/// The intent a `data-intent` value of the panel's document names: a slot by its decimal number, which the zone
/// validates against the rows it showed.
pub fn intent(v: &[u8]) -> Option<PanelIntent> {
    let v = std::str::from_utf8(v).ok()?;
    let named = |prefix: &str| v.strip_prefix(prefix);
    Some(match v {
        "close" => PanelIntent::Close,
        "tab-surface" => PanelIntent::Tab(Tab::Surface),
        "tab-egress" => PanelIntent::Tab(Tab::Egress),
        "tab-gaps" => PanelIntent::Tab(Tab::Gaps),
        "tab-parked" => PanelIntent::Tab(Tab::Parked),
        "list" => PanelIntent::List,
        "open" => PanelIntent::Open,
        "grant" => PanelIntent::Grant,
        "send" => PanelIntent::Send,
        "where" => PanelIntent::Where,
        "where-clear" => PanelIntent::WhereClear,
        "page-up" => PanelIntent::PageUp,
        "page-down" => PanelIntent::PageDown,
        _ => {
            if let Some(w) = named("class-") {
                PanelIntent::Class(CLASSES.iter().find(|(_, x, _)| *x == w)?.0)
            } else if let Some(w) = named("fact-") {
                PanelIntent::Fact(FACTS.iter().find(|(_, x, _)| *x == w)?.0)
            } else if let Some(w) = named("sort-") {
                PanelIntent::Sort(SORTS.iter().find(|(_, x, _)| *x == w)?.0)
            } else if let Some(n) = named("line-") {
                PanelIntent::Line(slot_number(n)?)
            } else if let Some(n) = named("copy-") {
                PanelIntent::Copy(COPY_FORMS.get(slot_number(n)?)?.0)
            } else {
                PanelIntent::Row(slot_number(named("row-")?)?)
            }
        }
    })
}

/// The state a panel shows, with its document's number of slots, which every record names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub slots: usize,
    pub state: PanelState,
}

impl Shown for Panel {
    type Intent = PanelIntent;
    /// A panel intent is validated against the state the person clicked on: a slot names the record it showed.
    type Seen = PanelState;

    fn records(&self) -> String {
        records(&self.state, self.slots)
    }

    fn intent(word: &[u8]) -> Option<PanelIntent> {
        intent(word)
    }

    fn seen(&self) -> PanelState {
        self.state.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::identity::Kind;

    fn row(address: &str) -> RowView {
        RowView {
            key: RowRef::Record(
                "https://a.test".to_owned(),
                Identity {
                    kind: Kind::Endpoint,
                    digest: 1,
                },
            ),
            tag: "SEC",
            tag_class: "security",
            origin: "https://a.test".to_owned(),
            method: "GET".to_owned(),
            address: address.to_owned(),
            facts: "observed".to_owned(),
            chosen: false,
        }
    }

    fn state(rows: Vec<RowView>) -> PanelState {
        PanelState {
            tab: Tab::Surface,
            refused: 0,
            gaps: 0,
            parked: 0,
            classes: [(true, 0), (true, rows.len()), (true, 0), (true, 0)],
            facts: [false; 5],
            sort: Sort::Learned,
            descending: false,
            total: rows.len(),
            rows,
            selected: None,
            first: 0,
            detail: None,
            picker: false,
            chosen: vec![],
        }
    }

    /// The document writes no script, and every `data-intent` it writes parses to the intent it names.
    #[test]
    fn the_documents_intents() {
        let d = document(3);
        assert!(!d.contains("<script"));
        let words: Vec<&str> = d
            .split("data-intent=\"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap())
            .collect();
        assert_eq!(
            words.len(),
            4 + 1 + 4 + 5 + 2 + 6 + 3 + 1 + 1 + 1 + COPY_FORMS.len() + 1 + 1 + lines(3) + 2
        );
        for w in &words {
            assert!(intent(w.as_bytes()).is_some(), "{w}");
        }
        assert_eq!(intent(b"row-2"), Some(PanelIntent::Row(2)));
        assert_eq!(
            intent(b"class-sink"),
            Some(PanelIntent::Class(RecordClass::SinkFinding))
        );
        assert_eq!(intent(b"sort-input"), Some(PanelIntent::Sort(Sort::Input)));
        assert_eq!(intent(b"tab-parked"), Some(PanelIntent::Tab(Tab::Parked)));
        for refused in [
            &b"row-02"[..],
            b"row-",
            b"copy-4",
            b"row-+1",
            b"class-x",
            b"x",
        ] {
            assert_eq!(intent(refused), None);
        }
    }

    /// Every record names an ID the document holds, and a page-chosen address is a record's text whatever it
    /// spells; a field's separators cannot enter it.
    #[test]
    fn records_name_the_documents_ids() {
        let d = document(2);
        let r = records(&state(vec![row("<img src=x onerror=alert(1)>\tx\ny")]), 2);
        for line in r.lines() {
            let id = line.split('\t').next().unwrap();
            assert!(d.contains(&format!("id=\"{id}\"")), "{id}");
        }
        assert!(r.contains("r0-address\t#text\t<img src=x onerror=alert(1)> x y\n"));
        assert!(r.contains("r0\tclass\trow\n") && r.contains("r1\tclass\trow off\n"));
        assert!(r.contains("range\t#text\trecords 1\u{2013}1 of 1\n"));
        assert!(r.contains("page-down\tclass\tpager off\n"));
    }

    /// An empty store says so, and a list the filters empty says that instead; an empty Unsolved list says an
    /// unsolved search is no verdict, and its count stands in the head on every tab.
    #[test]
    fn the_empty_list() {
        let mut s = state(vec![]);
        assert!(records(&s, 1).contains("empty\t#text\tNo records yet."));
        s.classes[0] = (false, 4);
        assert!(records(&s, 1).contains("empty\t#text\tNo record passes the filters.\n"));
        s.parked = 2;
        assert!(records(&s, 1).contains("tab-parked\t#text\tUnsolved 2\n"));
        s.tab = Tab::Parked;
        s.parked = 0;
        let r = records(&s, 1);
        assert!(r.contains("empty\t#text\tNo sink search stands unsolved."));
        assert!(r.contains("to-list\t#text\t\u{2190} Unsolved\n"));
        assert!(r.contains("tab-parked\tclass\ttab on\n") && r.contains("list\tclass\ttall\n"));
    }

    /// The value picker takes the chips' place less its head, a chosen value's row is marked, and the chosen
    /// filters read as one line of the facets' labels and the page's values, which a field's separators cannot
    /// enter.
    #[test]
    fn the_value_picker() {
        let mut s = state(vec![RowView {
            key: RowRef::Facet(Facet::Source, "location.hash".to_owned()),
            tag: "SRC",
            tag_class: "facet",
            origin: "attacker source".to_owned(),
            method: String::new(),
            address: "location.hash".to_owned(),
            facts: "2 records".to_owned(),
            chosen: true,
        }]);
        s.chosen = vec![
            (
                Facet::Source,
                vec!["location.hash".to_owned(), "a\tb".to_owned()],
            ),
            (Facet::Method, vec!["POST".to_owned()]),
        ];
        let listed = records(&s, 2);
        assert!(listed.contains(
            "where-text\t#text\tattacker source = location.hash or a b \u{B7} method = POST\n"
        ));
        assert!(
            listed.contains("where-clear\tclass\tchip\n")
                && listed.contains("picker-head\tclass\toff\n")
        );
        s.picker = true;
        let picked = records(&s, 2);
        for line in [
            "where\tclass\tchips off\n",
            "picker-head\tclass\t\n",
            "list\tclass\tpicked\n",
            "r0\tclass\trow selected\n",
            "range\t#text\tvalues 1\u{2013}1 of 1\n",
        ] {
            assert!(picked.contains(line), "{line}");
        }
        assert!(document(2).contains("#list.picked { height: "));
    }

    #[test]
    fn slots_fit_the_height() {
        assert_eq!(slots(HEAD + 3 * ROW + 5), 3);
        assert_eq!(slots(10), 1);
    }
}
