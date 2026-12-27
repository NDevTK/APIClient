//! What the solver panel shows: the state the zone keeps of it, which the window draws as text (screen.rs), and what the person
//! asks of it by an act on a part of it. The list is virtual: the zone shows the rows from its scroll offset that there is
//! room for, and a selected record's detail replaces the list in lines of a fixed width (record_detail.rs).

use apiclient_view::surface::{Construct, RowKey};

use crate::record_detail::{self, CopyForm, DetailLine};

/// What the panel's area holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// The rows its list shows, each of `ROW` lines.
    pub slots: usize,
    /// The columns of a detail's values.
    pub columns: usize,
}

/// The lines of a row: what it is, and what is known of it.
pub const ROW: usize = 2;

impl Room {
    /// Of an area with so many columns and lines of text for the list or a detail.
    pub fn of(columns: usize, lines: usize) -> Room {
        Room {
            slots: (lines / ROW).max(1),
            columns: record_detail::columns_in(columns),
        }
    }

    /// The lines of a detail that it holds.
    pub fn lines(self) -> usize {
        self.slots * ROW
    }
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
pub const TABS: [(Tab, &str); 4] = [
    (Tab::Findings, "Findings"),
    (Tab::Api, "API"),
    (Tab::NotSent, "Not sent"),
    (Tab::Gaps, "Gaps"),
];

/// A part of a tab's list, under a heading of its own that folds it, in the order the tab lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Proven,
    Requests,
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
        Section::Requests => ("Requests", "what the page's code asks its own site"),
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

/// What a row slot shows: a row of the store, the refused requests at one origin that one signal value refused, a gap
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
    /// The selected row's detail, shown in place of the list; None while the list is shown.
    pub detail: Option<Detail>,
    pub solver: Solver,
}

/// Where the work on the page in view stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Solver {
    Running,
    /// The solver ran what it could reach.
    Done,
    /// Every engine that solved is gone.
    Stopped,
    /// The solver gave its memory back before it had run what it could.
    Paused,
    /// The solver had more to run than there is memory for.
    Full,
}

impl PanelState {
    /// `tab`'s list with `rows` in its slots, the whole of it; what the panel shows on every tab is the session's to
    /// state.
    pub fn of(tab: Tab, rows: Vec<RowView>) -> PanelState {
        PanelState {
            tab,
            counts: [(0, 0); 4],
            filter: String::new(),
            typing: None,
            sort: None,
            attacker: None,
            selected: None,
            first: 0,
            total: rows.len(),
            rows,
            detail: None,
            solver: Solver::Done,
        }
    }
}

/// What an element of the panel asks of the zone, as its `data-intent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelIntent {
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

#[cfg(test)]
pub fn room(slots: usize) -> Room {
    Room::of(TEST_COLUMNS, slots * ROW)
}

/// The columns of the area that the tests of a detail's lines are written for.
#[cfg(test)]
pub const TEST_COLUMNS: usize = 64;
