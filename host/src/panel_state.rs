//! What the solver panel shows: the state the zone keeps of it, which panel_page.rs writes as a document, and what the person asks of it by
//! an act on a part of it. A selected record's detail stands in the place of the list (record_detail.rs).

use apiclient_view::surface::RowKey;

use apiclient_view::endpoint::Sender;

use crate::fetch::pace::Fetched;
use crate::record_detail::{CopyForm, DetailLine};

/// Which list the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// What was proven, and what an attacker's input reached without a proof.
    Findings,
    /// The requests the page's code composes, and the ways another party hands it input.
    Api,
    /// The engine code runs crossed that is not built, which what they computed after it rests on.
    Gaps,
}

/// Each tab with the word its elements carry and its name.
pub const TABS: [(Tab, &str); 3] = [
    (Tab::Findings, "Findings"),
    (Tab::Api, "API"),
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

/// Whose servers a section's requests go to, the page's own first, and of those apart what nobody is known to have the page send.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Site {
    Own,
    /// Its own too, of requests that stand behind a check which this visit did not pass.
    Checked,
    /// Any other: each address has its host.
    Other,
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
        Section::Requests => ("Requests", "what the page asks its own site as you use it"),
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
    /// First what an attacker has the page ask for, then what it asks for by itself, which the browser's network list shows too and which is less
    /// interesting for that, and last what no input is known to lead to: the user's judgment (29 December 2026). Those of each by their addresses.
    Asker,
    Address,
    /// The order the product learned the rows in.
    Learned,
}

/// What a row shows: a row of the store, a gap construct runs crossed, or a section's heading.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowRef {
    Row(RowKey),
    /// By its words.
    Gap(String),
    Section(Heading),
}

/// What a row's colour says beside its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTone {
    Plain,
    /// Whether the rows under it are not shown. Its lead is how many they are.
    Heading {
        folded: bool,
    },
    Proven,
}

/// A part of a request that has a name, with one value that can be sent there. None where no run saw one. Without a name it is all of a
/// `part`, of which something is an attacker's and nothing says what.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// `address`, `path`, `query` or `body`.
    pub part: &'static str,
    pub name: String,
    pub example: Option<String>,
    /// Where it is known to have several values, the first of them, and how many more there are.
    pub values: Vec<String>,
    pub more: usize,
    /// Each request may have several of them at once.
    pub is_list: bool,
    /// The sources of an attacker's that it is made of, in a few words, where it has some.
    pub attacker: Option<String>,
    /// Nobody has that value: see `unknown::Why::Made`.
    pub is_made: bool,
    /// It is an object of which nothing else is known.
    pub is_open: bool,
    /// The page leaves it out where it has none.
    pub is_left_out: bool,
    /// Where not each form of the request has it, how many have, and of how many.
    pub among: Option<(usize, usize)>,
}

/// Who had the request sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The first of the senders in the order of `Sender`, with what came back, each kind once.
    Sent(Sender, Vec<String>),
    /// Nobody did yet: `Send` does.
    NotYet,
}

/// One row, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub key: RowRef,
    /// The request's method or an event's act, in a column of its own; empty leaves the column to `main`.
    pub lead: String,
    pub main: String,
    /// What became of the request, as a mark beside it.
    pub mark: Option<Mark>,
    /// What else is known of it, under it.
    pub sub: String,
    /// The parts of a request that have a name.
    pub fields: Vec<Field>,
    /// Whether an attacker reaches it, and through what: information, which no finding is.
    pub reach: Option<String>,
    pub tone: RowTone,
}

/// A record's detail as the panel shows it in place of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    /// What was selected, and of an endpoint the request of it that is shown.
    pub of: Vec<RowRef>,
    pub title: String,
    pub lines: Vec<DetailLine>,
    /// The rows that `Act::List` lines go to.
    pub lists: Vec<RowKey>,
    /// Whether the record has left the store since it was selected.
    pub gone: bool,
    /// The forms its request can be copied in; none hides the row of buttons.
    pub copies: Vec<CopyForm>,
    /// The Send button's word; None hides it.
    pub send: Option<&'static str>,
    /// The word of the button that has the page's own code make the request again, or stops that, and whether it is the first.
    pub compose: Option<(&'static str, bool)>,
    /// Whether the detail shows the Send form, which goes back to the request.
    pub form: bool,
    /// Whether its proof is an address the person's page can be taken to.
    pub open: bool,
    /// What the last copy did, or empty.
    pub said: String,
    /// What is wrong with a request that the person may send all the same.
    pub warning: Option<String>,
}

/// How many rows a tab holds, and how many of them the filter passes.
pub type Count = (usize, usize);

/// What the panel shows: a tab's rows, or a selected row's detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelState {
    pub tab: Tab,
    /// Per tab in TABS' order.
    pub counts: [Count; TABS.len()],
    /// The filter's text, and the text around the caret while the person types it.
    pub filter: String,
    pub typing: Option<(String, String)>,
    /// What the list sorts by, where the tab offers it.
    pub sort: Option<Sort>,
    /// Whether the list holds only what an attacker chooses a part of, where the tab offers that.
    pub attacker: Option<bool>,
    pub rows: Vec<RowView>,
    /// The place of the selected row among them.
    pub selected: Option<usize>,
    /// The selected row's detail, shown in place of the list; None while the list is shown.
    pub detail: Option<Detail>,
    pub solver: Solver,
    /// What the solver had fetched for the page, once its budget for that is spent.
    pub spent: Option<Fetched>,
}

/// Where the work on the page in view stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Solver {
    /// The tab has no page that one could solve.
    None,
    Running,
    /// The solver ran what it could reach.
    Done,
    /// Every engine that solved is gone.
    Stopped,
    /// The solver gave its memory back before it had run what it could.
    Paused,
    /// The solver goes on once the person comes to the page: it has too little memory before.
    Stands,
    /// The solver had more to run than there is memory for, as it had so many bytes.
    Full(u64),
    /// The person has it off, everywhere or for the site of the page (solver_switch.rs).
    Off,
    OffHere,
    /// It is on again, and the page was opened, or its solver ended, while it was off.
    Unsolved,
}

impl Solver {
    /// Whether nobody solves the page, by the person's choice.
    pub fn is_off(self) -> bool {
        matches!(self, Solver::Off | Solver::OffHere | Solver::Unsolved)
    }

    /// Whether it ended before it had run what it could reach.
    pub fn is_early(self) -> bool {
        matches!(
            self,
            Solver::Stopped | Solver::Paused | Solver::Stands | Solver::Full(_)
        )
    }
}

impl PanelState {
    /// Whether a press on this state is one on `now` too. A detail's controls act on what it is of, and a line's on what stands at its place, so
    /// neither may reach another record's, whose detail came up in the meantime. A row has a name of its own.
    pub fn offers(&self, intent: PanelIntent, now: &PanelState) -> bool {
        let (was, is) = match (&self.detail, &now.detail) {
            (Some(was), Some(is)) => (was, is),
            (None, None) => return self.tab == now.tab,
            _ => return false,
        };
        let line = |of: &Detail| match intent {
            PanelIntent::Line(k) | PanelIntent::Choice(k, _) => of.lines.get(k).cloned(),
            _ => None,
        };
        self.tab == now.tab && (&was.of, was.form) == (&is.of, is.form) && line(was) == line(is)
    }

    /// `tab`'s list of `rows`; what the panel shows on every tab is the session's to
    /// state.
    pub fn of(tab: Tab, rows: Vec<RowView>) -> PanelState {
        PanelState {
            tab,
            counts: [(0, 0); TABS.len()],
            filter: String::new(),
            typing: None,
            sort: None,
            attacker: None,
            selected: None,
            rows,
            detail: None,
            solver: Solver::Done,
            spent: None,
        }
    }
}

/// What the person does with the solver by the head of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Turns it on or off everywhere.
    Everywhere(bool),
    /// Turns it on for the site of the page before them.
    Here,
    /// Loads that page again.
    Reload,
}

/// What a part of the panel asks of the zone.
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
    /// A row, by its place: its detail opened, or a section folded or unfolded.
    Row(usize),
    /// Back from a detail to the list.
    List,
    Switch(Switch),
    /// The person's page navigated to the address that proves the shown finding, as if they had typed it.
    Open,
    /// The shown record's request put on the clipboard.
    Copy(CopyForm),
    /// The Send form opened, or its request sent.
    Send,
    /// The page's own code makes the form's request again, or stops with it.
    Compose,
    /// The act of a detail's line, by its place.
    Line(usize),
    /// That of one of the values that a line offers, by the places of both.
    Choice(usize, usize),
}
