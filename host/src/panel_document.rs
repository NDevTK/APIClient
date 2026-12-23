//! The solver panel's document: what the solver found, beside the page, a script-free HTML document the panel's chrome
//! process seats once (chrome.rs), and the view-state records the zone hands it for each state it keeps. As the
//! toolbar's, the document is a constant for its number of row slots: every page-derived string (an address, a
//! method, an origin, a source's name) becomes one element's Text node through the DOM's own textContent setter,
//! and every attribute value is the zone's own word. The list is virtual: the document holds as many row slots as
//! the panel's height fits, and the zone shows the rows from its scroll offset in them. A selected record's detail
//! replaces the list in the same area, in fixed-height lines (record_detail.rs) the zone pages through. Each
//! element the person can act on carries `data-intent`.

use apiclient_view::surface::{Construct, RowKey};

use crate::chrome::Shown;
use crate::record_detail::{self, COPY_FORMS, CopyForm, DetailLine, Tone};

/// The panel's width in CSS pixels, docked at the right of the page's area, until the person gives it another; and the
/// least it and the page beside it can be given.
pub const WIDTH: u32 = 440;
pub const MIN_WIDTH: u32 = 320;

/// The heights the document's style gives its fixed parts and one row slot, in CSS pixels: the head, the filter and the foot.
const FILTER: u32 = 28;
const HEAD: u32 = 28 + FILTER + 26;
/// `.row`'s height, top padding and bottom border.
const ROW: u32 = 33 + 1 + 1;
/// A detail's head, its row of copy buttons and one of its lines.
const DETAIL_HEAD: u32 = 24;
const COPY: u32 = 26;
const LINE: u32 = 16;

/// What the panel's area holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// The rows its list shows.
    pub slots: usize,
    /// The columns of a detail's values.
    pub columns: usize,
    /// The width of a row's text, in CSS pixels.
    pub width: u32,
}

impl Room {
    pub fn of(width: u32, height: u32) -> Room {
        Room {
            slots: slots(height),
            columns: record_detail::columns_in(width),
            width: width.saturating_sub(1 + 2 * 8),
        }
    }

    /// How many of `rows`, from the first, the list has the height for; at least one. A row with no lead wraps its text
    /// (`.row.wide`), which 12px sans-serif text of an average width decides here and the panel's layout there.
    pub fn holds<'a>(self, rows: impl Iterator<Item = &'a RowView>) -> usize {
        let mut left = self.slots as u32 * ROW;
        let fits = |r: &&RowView| {
            let wraps = r.lead.is_empty() && r.main.chars().count() as u32 * 6 > self.width;
            let tall = ROW + if wraps { LINE } else { 0 };
            let fits = tall <= left;
            left = left.saturating_sub(tall);
            fits
        };
        rows.take_while(fits).count().max(1)
    }
}

/// How many row slots a panel `height` CSS pixels tall holds below its fixed parts; at least one.
pub fn slots(height: u32) -> usize {
    (height.saturating_sub(HEAD) / ROW).max(1) as usize
}

/// How many detail lines the area of `slots` row slots and the filter it hides holds; at least one.
pub fn lines(slots: usize) -> usize {
    ((slots as u32 * ROW + FILTER).saturating_sub(DETAIL_HEAD + COPY) / LINE).max(1) as usize
}

/// The height of what the panel's view moves by: a detail's line, or a row.
pub fn step(detail: bool) -> u32 {
    if detail { LINE } else { ROW }
}

/// Which list the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// What was proven, and what an attacker's input reached without a proof.
    Findings,
    /// The requests the page's code composes, and the ways another party hands it input.
    Api,
    /// The requests the egress decision held back.
    NotSent,
    /// The engine code runs crossed that is not built, which what they computed after it rests on.
    Gaps,
}

/// Each tab with the word its elements carry and its name.
pub const TABS: [(Tab, &str, &str); 4] = [
    (Tab::Findings, "findings", "Findings"),
    (Tab::Api, "api", "API"),
    (Tab::NotSent, "held", "Not sent"),
    (Tab::Gaps, "gaps", "Gaps"),
];

/// A part of a tab's list, under a heading of its own that folds it, in the order the tab lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Proven,
    Unproven,
    /// A payload ran only with something forced that no attacker's page does. No finding, and counted nowhere.
    Forced,
    Requests,
    EntryPoints,
    /// Listeners only a path no attacker reaches met: no way in, and counted nowhere.
    Unreached,
    Pages,
    Undetermined,
    Assets,
}

/// Whose servers a section's requests go to, the page's own first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Site {
    Own,
    /// The registrable domain of another, or its host where that has none.
    Other(String),
    /// The address begins with what no run worked out.
    Unknown,
}

/// What one heading of a list stands over: a section, or of the requests those to one site.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Heading {
    pub section: Section,
    pub site: Site,
}

/// A section's name and what it holds.
pub fn section_words(s: Section) -> (&'static str, &'static str) {
    match s {
        Section::Proven => ("Proven", "the solver ran each of these in this browser"),
        Section::Unproven => (
            "Reached, not proven",
            "input gets there and nothing is proven yet, which does not mean it is safe",
        ),
        Section::Forced => (
            "Not attacker reachable",
            "a payload ran only with something an attacker's page cannot bring about",
        ),
        Section::Requests => ("Requests", "what the page's code asks its own site"),
        Section::EntryPoints => (
            "Ways in",
            "events the page listens for that someone else can cause",
        ),
        Section::Unreached => (
            "Not attacker reachable",
            "events the page listens for only where it does what it did not do on this visit",
        ),
        Section::Pages => ("Pages", "documents the page was or can be taken to"),
        Section::Undetermined => (
            "Address unknown",
            "requests whose address no run worked out",
        ),
        Section::Assets => ("Files", "scripts, styles, images and fonts the page loads"),
    }
}

/// What the API list sorts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Address,
    /// The order the product learned the rows in.
    Learned,
}

/// What a row slot shows: a row of the store, the refused requests at one origin that one signal value refused, a DFAIL
/// construct runs crossed, or a section's heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowRef {
    Row(RowKey),
    Refusal {
        origin: String,
        signal: String,
        value: String,
    },
    Gap(Construct),
    Section(Heading),
}

/// What a row's colour says beside its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTone {
    Plain,
    Heading,
    Proven,
    /// An attacker chooses part of it.
    Attacker,
}

/// One row as a slot shows it, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub key: RowRef,
    /// The request's method or an event's act, in a column of its own; empty leaves the column to `main`.
    pub lead: String,
    pub main: String,
    /// The line under it.
    pub sub: String,
    pub tone: RowTone,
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

/// How many rows a tab holds, and how many of them the filter passes.
pub type Count = (usize, usize);

/// What the panel shows: a tab's rows in its slots and where they stand in its list, or a selected row's detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelState {
    pub tab: Tab,
    /// Per tab in TABS' order.
    pub counts: [Count; 4],
    /// How many searches stand under the findings unproven.
    pub unproven: usize,
    /// The filter's text, and the text around the caret while the person types it.
    pub filter: String,
    pub typing: Option<(String, String)>,
    /// What the list sorts by, where the tab offers it.
    pub sort: Option<Sort>,
    /// Whether the list holds only what an attacker chooses a part of, where the tab offers that.
    pub attacker: Option<bool>,
    /// The rows in the slots, from the first; never more than the document's slots.
    pub rows: Vec<RowView>,
    /// The slot of the selected row, where it is in view.
    pub selected: Option<usize>,
    /// The list's position of the first slot's row, and how many rows it shows.
    pub first: usize,
    pub total: usize,
    /// The first row of the view that ends with the last one, where the rows are of several heights.
    pub last: Option<usize>,
    /// The selected row's detail, shown in place of the list; None while the list is shown.
    pub detail: Option<Detail>,
    pub solver: Solver,
    /// How many of the page's requests the solver has made again and how many the page made, while it is behind.
    pub behind: Option<(u64, u64)>,
}

/// Where the work on the page in view stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Solver {
    /// It waits for the last session's host to write its own solving down.
    Waiting,
    Running,
    /// The solver ran what it could reach, and the page itself is loading or at work on a task or a frame.
    Page,
    /// The solver ran what it could reach, and the page rests.
    Done,
    /// Every engine that solved is gone.
    Stopped,
    /// The solver gave its memory to the page before it had run what it could.
    Paused,
}

impl Solver {
    /// Whether it may still find what it has not.
    pub fn works(self) -> bool {
        matches!(self, Solver::Waiting | Solver::Running)
    }
}

impl PanelState {
    /// `tab`'s list with `rows` in its slots, the whole of it; what the panel shows on every tab is the session's to
    /// state.
    pub fn of(tab: Tab, rows: Vec<RowView>) -> PanelState {
        PanelState {
            tab,
            counts: [(0, 0); 4],
            unproven: 0,
            filter: String::new(),
            typing: None,
            sort: None,
            attacker: None,
            selected: None,
            first: 0,
            last: None,
            total: rows.len(),
            rows,
            detail: None,
            solver: Solver::Done,
            behind: None,
        }
    }
}

/// What an element of the panel asks of the zone, as its `data-intent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelIntent {
    Close,
    Tab(Tab),
    /// The text filter typed into, or emptied.
    Filter,
    FilterClear,
    /// The list sorted by the other of its two orders.
    Sort,
    /// Only what an attacker chooses a part of or makes the page send, or everything again.
    Attacker,
    /// The row in a slot, by the slot's number: its detail opened, or a section folded or unfolded.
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
    PageUp,
    PageDown,
}

/// A label stands beside its value by a negative margin of its own height: two blocks and no flex layout for each of the
/// document's many lines.
const STYLE: &str = "html, body { cursor: default; margin: 0; padding: 0; background: #ffffff; font-family: sans-serif; \
font-size: 12px; color: #202124; }\
html { overflow: hidden; }body { height: 100vh; border-left: 1px solid #dadce0; }\
#head { height: 28px; display: flex; align-items: center; padding: 0 8px; background: #f1f3f4; \
border-bottom: 1px solid #dadce0; }\
#close { width: 24px; height: 24px; line-height: 24px; text-align: center; font-size: 16px; color: #5f6368; }\
.tab { margin-right: 12px; color: #5f6368; }\
.tab.on { color: #202124; font-weight: bold; }\
.tab.debt { color: #b3261e; }\
#tabs { flex-grow: 1; display: flex; }\
.tab.found { color: #b3261e; }\
.chips { height: 26px; display: flex; align-items: center; padding: 0 6px; }\
.chip { height: 20px; line-height: 20px; margin-right: 4px; padding: 0 7px; border-radius: 10px; \
font-size: 11px; white-space: nowrap; color: #5f6368; border: 1px solid #dadce0; }\
.chip.go { color: #ffffff; background: #1a73e8; border-color: #1a73e8; }\
.chip.on { color: #041e49; background: #d3e3fd; border-color: #d3e3fd; }\
.chip.off { display: none; }\
#filter { height: 28px; display: flex; align-items: center; padding: 0 6px; }\
#filter.off { display: none; }\
#filter-box { flex-grow: 1; height: 20px; line-height: 20px; overflow: hidden; white-space: pre; padding: 0 8px; \
margin-right: 4px; font-size: 12px; color: #202124; background: #f1f3f4; border: 1px solid #f1f3f4; \
border-radius: 4px; }\
#filter-box.empty { color: #5f6368; }\
#filter-box.editing { background: #ffffff; border-color: #1a73e8; }\
#empty { padding: 12px 10px; color: #5f6368; }\
#empty.off { display: none; }\
#detail-head { height: 24px; display: flex; align-items: center; padding: 0 8px; \
border-bottom: 1px solid #dadce0; }\
#to-list { flex-shrink: 0; margin-right: 10px; color: #1a73e8; }\
#detail-title { flex-grow: 1; overflow: hidden; white-space: nowrap; font-weight: bold; }\
#grant { flex-shrink: 0; margin-left: 8px; padding: 0 8px; height: 18px; line-height: 18px; color: #ffffff; \
background: #1a73e8; border-radius: 4px; }\
#grant.off { display: none; }\
.chips.off, #list.off, #detail.off, .dl.off { display: none; }\
.dl { height: 16px; line-height: 16px; white-space: nowrap; padding: 0 8px; }\
.dl.unknown .dk, .dl.unknown .dv { color: #5f6368; }.dl.unknown .dv { background: #f1f3f4; }\
.dl.attacker .dv { color: #b06000; }\
.dl.input .dv { background: #f8f9fa; box-shadow: inset 0 -1px #80868b; }\
.dl.input.editing .dv { background: #ffffff; box-shadow: inset 0 0 0 1px #1a73e8; }\
.dl.link .dv { color: #1a73e8; }\
#copies-label { margin: 0 6px 0 2px; font-size: 11px; color: #5f6368; }\
#copies-said { flex-grow: 1; overflow: hidden; white-space: nowrap; font-size: 11px; color: #188038; }\
.dl.heading { font-weight: bold; color: #1a73e8; }\
.dk { height: 16px; margin-bottom: -16px; overflow: hidden; color: #5f6368; font-family: monospace; font-size: 11px; }\
.dl.heading .dk { width: auto; font-family: sans-serif; }\
.dv { height: 16px; overflow: hidden; white-space: pre; font-family: monospace; font-size: 11px; }\
.row { min-height: 33px; padding: 1px 8px 0 8px; border-bottom: 1px solid #f1f3f4; }\
.row.selected { background: #e8f0fe; }\
.row.off { display: none; }\
.method, .address, .facts { height: 16px; line-height: 16px; overflow: hidden; white-space: nowrap; }\
.method { width: 54px; margin-bottom: -16px; color: #3c4043; font-weight: bold; font-size: 11px; }\
.address { margin-left: 60px; }\
.row.wide .method { display: none; }\
.row.wide .address { margin-left: 0; white-space: normal; height: auto; max-height: 32px; }\
.facts { color: #5f6368; font-size: 11px; }\
.row.heading { background: #f8f9fa; }\
.row.heading .address { font-weight: bold; }\
.row.proven .address { color: #b3261e; }\
.row.attacker .address { color: #8a4b00; }\
#foot { position: fixed; bottom: 0; left: 1px; right: 0; height: 25px; display: flex; align-items: center; padding: 0 8px; border-top: 1px solid #dadce0; \
background: #f1f3f4; }\
#range { flex-grow: 1; color: #5f6368; }\
#run { margin-right: 8px; color: #5f6368; }\
.pager { width: 24px; height: 22px; line-height: 22px; text-align: center; color: #3c4043; }\
.pager.off { color: #bdc1c6; }\
#head, .chip, #to-list, #grant, #copies-label, #foot { user-select: none; }";

/// The panel's document with `slots` row slots, as many as the panel ever shows, whose elements the records of `records` name
/// by ID; the foot stands at the panel's bottom whatever is shown.
pub fn document(slots: usize) -> String {
    let mut tabs = String::new();
    for (_, word, name) in TABS {
        tabs.push_str(&format!(
            "<div id=\"tab-{word}\" class=\"tab\" data-intent=\"tab-{word}\">{name}</div>"
        ));
    }
    let filter = "<div id=\"filter\"><div id=\"filter-box\" data-intent=\"filter\"></div><div id=\"filter-clear\" \
                  class=\"chip off\" data-intent=\"filter-clear\">clear</div><div id=\"attacker\" class=\"chip off\" \
                  data-intent=\"attacker\">attacker</div><div id=\"sort\" class=\"chip off\" \
                  data-intent=\"sort\"></div></div>";
    let mut rows = String::from("<div id=\"list\">");
    for k in 0..slots {
        rows.push_str(&format!(
            "<div id=\"r{k}\" class=\"row off\" data-intent=\"row-{k}\"><div id=\"r{k}-method\" class=\"method\">\
             </div><div id=\"r{k}-address\" class=\"address\"></div><div id=\"r{k}-facts\" class=\"facts\"></div></div>"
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
    // A label is wrapped in the label column record_detail.rs counts, so the column is as wide as it says.
    let sizes = format!(
        "#list, #detail {{ overflow: hidden; }}.dk {{ width: {}px; }}.dv {{ margin-left: {}px; }}",
        record_detail::LABEL_WIDTH,
        record_detail::LABEL_WIDTH + record_detail::LABEL_GAP
    );
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Solver</title><style>{STYLE}{sizes}</style></head>\
         <body><div id=\"head\"><div id=\"tabs\">{tabs}</div><div id=\"close\" data-intent=\"close\">&#xD7;</div>\
         </div>{filter}<div id=\"empty\" class=\"off\"></div>{rows}<div id=\"foot\">\
         <div id=\"range\"></div><div id=\"run\"></div><div id=\"page-up\" class=\"pager off\" \
         data-intent=\"page-up\">&#x25B2;</div>\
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

/// The view-state records that make a panel document of `slots` slots show `state` in an area that holds `room`: the list
/// is as tall as the rows it has room for, and a detail, which takes the filter's place too, as tall as both.
pub fn records(state: &PanelState, slots: usize, room: Room) -> String {
    assert!(
        room.slots <= slots,
        "the panel has room for {} rows and its document holds {slots}",
        room.slots
    );
    assert!(
        state.rows.len() <= room.slots,
        "the zone shows {} rows in {} slots",
        state.rows.len(),
        room.slots
    );
    let mut r: Vec<(String, &str, String)> = Vec::new();
    for (k, (tab, word, name)) in TABS.iter().enumerate() {
        let (held, passed) = state.counts[k];
        let mut class = "tab".to_owned();
        // What was proven, and unbuilt code everything beside it rests on, stand in red on every tab.
        if held > 0 && *tab == Tab::Findings {
            class += " found";
        }
        if held > 0 && *tab == Tab::Gaps {
            class += " debt";
        }
        if *tab == state.tab {
            class += " on";
        }
        let count = if state.filter.is_empty() {
            held.to_string()
        } else {
            format!("{passed}/{held}")
        };
        let open = if *tab == Tab::Findings && state.unproven > 0 {
            format!(", {} open", state.unproven)
        } else {
            String::new()
        };
        r.push((format!("tab-{word}"), "class", class));
        r.push((
            format!("tab-{word}"),
            "#text",
            format!("{name} {count}{open}"),
        ));
    }
    let list = state.detail.is_none();
    let off = |shown: bool| if shown { "" } else { "off" }.to_owned();
    r.push(("filter".to_owned(), "class", off(list)));
    let (class, text) = match &state.typing {
        Some((before, after)) => (
            "editing",
            format!("{}\u{2502}{}", field(before), field(after)),
        ),
        None if state.filter.is_empty() => (
            "empty",
            "Filter: an address, a field, a value, a source".to_owned(),
        ),
        None => ("", field(&state.filter)),
    };
    r.push(("filter-box".to_owned(), "class", class.to_owned()));
    r.push(("filter-box".to_owned(), "#text", text));
    let chip = |shown: bool| if shown { "chip" } else { "chip off" }.to_owned();
    r.push((
        "filter-clear".to_owned(),
        "class",
        chip(!state.filter.is_empty()),
    ));
    let only = match state.attacker {
        None => "chip off",
        Some(false) => "chip",
        Some(true) => "chip on",
    };
    r.push(("attacker".to_owned(), "class", only.to_owned()));
    r.push(("sort".to_owned(), "class", chip(state.sort.is_some())));
    let sort = match state.sort {
        None => "",
        Some(Sort::Address) => "by address",
        Some(Sort::Learned) => "as found",
    };
    r.push(("sort".to_owned(), "#text", sort.to_owned()));
    r.push(("list".to_owned(), "class", off(list)));
    r.push(("detail".to_owned(), "class", off(!list)));
    let tall = room.slots as u32 * ROW;
    r.push(("list".to_owned(), "style", format!("height:{tall}px")));
    let tall = tall + FILTER;
    r.push(("detail".to_owned(), "style", format!("height:{tall}px")));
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
    let (_, _, back) = TABS
        .iter()
        .find(|(t, _, _)| *t == state.tab)
        .expect("TABS lists every tab");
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
    let empty = match (state.tab, state.solver.works()) {
        _ if state.total > 0 || !list => String::new(),
        _ if !state.filter.is_empty() => {
            format!("Nothing here holds \u{201c}{}\u{201d}.", field(&state.filter))
        }
        (Tab::Findings, true) => format!(
            "Nothing proven yet. The solver is still looking.{}",
            state.behind.map_or(String::new(), |(made, of)| format!(
                " It loads the page again on its own and has made {made} of the {of} requests this page made."
            ))
        ),
        (Tab::Findings | Tab::Api, false) if state.solver == Solver::Stopped => {
            "The solver's engine ended before it was done, so this says nothing about the page. Reload to try again.".to_owned()
        }
        (Tab::Findings | Tab::Api, false) if state.solver == Solver::Paused => {
            "The solver gave its memory to the page before it was done, so this says nothing about the page. Reload to go on.".to_owned()
        }
        (Tab::Findings, false) => {
            "The solver has run everything it could reach and proved nothing. That does not make the page safe."
                .to_owned()
        }
        (Tab::Api, true) => "No request found yet. The solver is still looking.".to_owned(),
        (Tab::Api, false) => {
            "The solver has run everything it could reach and found no request.".to_owned()
        }
        (Tab::NotSent, _) => {
            "No request has been held back. One the solver would send where you have not allowed it is listed here."
                .to_owned()
        }
        (Tab::Gaps, _) => {
            "No run has met a part of the browser this engine has not built. One that does is listed here, since \
             what it computed after that rests on it."
                .to_owned()
        }
    };
    r.push((
        "empty".into(),
        "class",
        if empty.is_empty() { "off" } else { "" }.to_owned(),
    ));
    r.push(("empty".into(), "#text", empty));
    for k in 0..slots {
        let row = state.rows.get(k);
        let mut class = match row.map(|v| v.tone) {
            None => "row off",
            Some(RowTone::Plain) => "row",
            Some(RowTone::Heading) => "row heading",
            Some(RowTone::Proven) => "row proven",
            Some(RowTone::Attacker) => "row attacker",
        }
        .to_owned();
        if state.selected == Some(k) {
            class += " selected";
        }
        // A row with no lead gives its column to the address.
        if row.is_some_and(|v| v.lead.is_empty()) {
            class += " wide";
        }
        r.push((format!("r{k}"), "class", class));
        let text = |f: fn(&RowView) -> &str| row.map_or(String::new(), |v| field(f(v)));
        r.push((format!("r{k}-method"), "#text", text(|v| &v.lead)));
        r.push((format!("r{k}-address"), "#text", text(|v| &v.main)));
        r.push((format!("r{k}-facts"), "#text", text(|v| &v.sub)));
    }
    // The pager pages the view shown: the detail's lines, or the list's rows.
    let (first, shown, total, unit) = match &state.detail {
        Some(d) => (d.first, d.lines.len(), d.total, "lines"),
        None => (state.first, state.rows.len(), state.total, "rows"),
    };
    let range = if total == 0 {
        String::new()
    } else {
        format!("{unit} {}\u{2013}{} of {total}", first + 1, first + shown)
    };
    r.push(("range".into(), "#text", range));
    let behind = state
        .behind
        .map(|(made, of)| format!("solver running, at {made} of the page's {of} requests"));
    let run = match state.solver {
        Solver::Waiting => "solver waits: the last visit is being saved",
        Solver::Running => behind.as_deref().unwrap_or("solver running"),
        Solver::Page => "solver done, the page still works",
        Solver::Done => "solver done",
        Solver::Stopped => "solver stopped: its engine ended",
        Solver::Paused => "solver paused: the page needs the memory",
    };
    r.push(("run".into(), "#text", run.to_owned()));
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
        "filter" => PanelIntent::Filter,
        "filter-clear" => PanelIntent::FilterClear,
        "sort" => PanelIntent::Sort,
        "attacker" => PanelIntent::Attacker,
        "list" => PanelIntent::List,
        "open" => PanelIntent::Open,
        "grant" => PanelIntent::Grant,
        "send" => PanelIntent::Send,
        "page-up" => PanelIntent::PageUp,
        "page-down" => PanelIntent::PageDown,
        _ => {
            if let Some(w) = named("tab-") {
                PanelIntent::Tab(TABS.iter().find(|(_, x, _)| *x == w)?.0)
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
    pub room: Room,
}

#[cfg(test)]
pub fn room(slots: usize) -> Room {
    Room {
        slots,
        ..Room::of(WIDTH, 0)
    }
}

impl Shown for Panel {
    type Intent = PanelIntent;
    /// A panel intent is validated against the state the person clicked on: a slot names the record it showed.
    type Seen = PanelState;

    fn records(&self) -> String {
        records(&self.state, self.slots, self.room)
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

    fn row(main: &str, tone: RowTone) -> RowView {
        RowView {
            key: RowRef::Section(Heading {
                section: Section::Requests,
                site: Site::Own,
            }),
            lead: "GET".to_owned(),
            main: main.to_owned(),
            sub: "sent on this visit".to_owned(),
            tone,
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
        // The tabs, the close, the filter's four, the rows, a detail's own (back, grant, open, send, its copies and
        // lines) and the pager's two.
        assert_eq!(
            words.len(),
            TABS.len() + 1 + 4 + 3 + 4 + COPY_FORMS.len() + lines(3) + 2
        );
        for w in &words {
            assert!(intent(w.as_bytes()).is_some(), "{w}");
        }
        assert_eq!(intent(b"row-2"), Some(PanelIntent::Row(2)));
        assert_eq!(intent(b"tab-held"), Some(PanelIntent::Tab(Tab::NotSent)));
        for refused in [
            &b"row-02"[..],
            b"row-",
            b"copy-5",
            b"row-+1",
            b"tab-x",
            b"x",
        ] {
            assert_eq!(intent(refused), None);
        }
    }

    /// Every record names an ID one element of the document has, and a page-chosen address is a record's text whatever it
    /// spells; a field's separators cannot enter it.
    #[test]
    fn records_name_the_documents_ids() {
        let d = document(2);
        let hostile = row("<img src=x onerror=alert(1)>\tx\ny", RowTone::Attacker);
        let r = records(&PanelState::of(Tab::Api, vec![hostile]), 2, room(2));
        for line in r.lines() {
            let id = line.split('\t').next().unwrap();
            assert_eq!(d.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
        }
        assert!(r.contains("r0-address\t#text\t<img src=x onerror=alert(1)> x y\n"));
        assert!(r.contains("r0\tclass\trow attacker\n") && r.contains("r1\tclass\trow off\n"));
        assert!(r.contains("range\t#text\trows 1\u{2013}1 of 1\n"));
        assert!(r.contains("page-down\tclass\tpager off\n"));
    }

    /// The list is as tall as the rows the panel's area holds, whatever its document could show, and a wider area holds longer
    /// values.
    #[test]
    fn a_panel_holds_what_its_area_does() {
        let small = Room::of(WIDTH, HEAD + 2 * ROW + 9);
        assert_eq!(small.slots, 2);
        assert!(Room::of(WIDTH + 100, 400).columns > small.columns);
        let rows = vec![row("/a", RowTone::Plain), row("/b", RowTone::Plain)];
        let r = records(&PanelState::of(Tab::Api, rows), 4, small);
        assert!(r.contains(&format!("list\tstyle\theight:{}px\n", 2 * ROW)));
        assert!(r.contains("r1\tclass\trow\n") && r.contains("r3\tclass\trow off\n"));
    }

    /// An empty list says whether the solver is still looking, never that the page is safe, and one the filter empties
    /// says that; what is not proven is counted beside what is on every tab.
    #[test]
    fn an_empty_list() {
        let mut s = PanelState::of(Tab::Findings, vec![]);
        s.solver = Solver::Running;
        assert!(
            records(&s, 1, room(1))
                .contains("empty\t#text\tNothing proven yet. The solver is still looking.\n")
        );
        s.behind = Some((40, 62));
        let r = records(&s, 1, room(1));
        assert!(r.contains("run\t#text\tsolver running, at 40 of the page's 62 requests\n"));
        assert!(r.contains(" has made 40 of the 62 requests this page made.\n"));
        s.solver = Solver::Done;
        s.unproven = 2;
        let r = records(&s, 1, room(1));
        assert!(r.contains("That does not make the page safe.\n"));
        assert!(r.contains("tab-findings\t#text\tFindings 0, 2 open\n"));
        s.filter = "a\tb".to_owned();
        s.counts[1] = (3, 1);
        let r = records(&s, 1, room(1));
        assert!(r.contains("empty\t#text\tNothing here holds \u{201c}a b\u{201d}.\n"));
        assert!(r.contains("tab-api\t#text\tAPI 1/3\n"));
        assert!(r.contains("filter-clear\tclass\tchip\n"));
    }

    #[test]
    fn slots_fit_the_height() {
        assert_eq!(slots(HEAD + 3 * ROW + 5), 3);
        assert_eq!(slots(10), 1);
    }
}
