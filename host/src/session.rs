//! The host's one session: the person's visits, each a page in a renderer of its own (solving/), the requests of those pages and of
//! the person, and the records of both. Everything of it happens on one thread, in the order that the pump reports it, and
//! nothing of it waits in place: a page, a server and the person are each taken when they have something.

mod locking;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use apiclient_cookies::cookie_process;
use apiclient_messages::caches::{self, Done};
use apiclient_messages::cookies::SiteName;
use apiclient_messages::standing::Connects;
use apiclient_messages::visit::Place as At;
use apiclient_messages::visit::{
    Act as OfPointer, Area, Bounds, Brand, Browser, Clip, Copied as Clipped, Dialog, Did,
    Disposition, Dragged, Hints, How, Input, Key as OfKey, Keys, LONGEST, MARKUP, Menu,
    NavigationType, Opens, Owner, Permission, Permits, Permitted, Picks, Pointer, Policy, Rows,
    Size, Stores, Target, Window, Within, Zoom, effect,
};
use apiclient_messages::{Bytes, Document, List, On, Request, Str, custom_data};
use apiclient_net::NetProcess;
use apiclient_net::stream::FromStream;
use apiclient_net_stack::base::auth::{AuthChallengeInfo, AuthCredentials};
use apiclient_net_stack::base::values::{DictValue, Value};
use apiclient_net_stack::json_object;
use apiclient_sandbox::os_crypt;
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_seal::profile_files::{ProfileFiles, Standing, StoreFile};
use apiclient_view::attack::{Gesture, Place, Step};
use apiclient_view::body::NodeValue;
use apiclient_view::endpoint::{Outcome as ObservedOutcome, Part, Sender};
use apiclient_view::surface::{ApiRow, BROWSER, BodyContent, Construct, Param, Row, RowKey};
use apiclient_view::unknown::{self, Unknown, spelled};
use apiclient_window::clipboard::{self, Contents, Markup, Selection, Stamp};
use apiclient_window::{
    Composes, Cursor, CursorIcon, Display, Key, Modifiers, Rect, Spec, Windows,
};
use apiclient_zone::chrome_request::{self, CacheMode};
use apiclient_zone::followed_chromium;
use apiclient_zone::groups;
use apiclient_zone::json_fields;
use apiclient_zone::omnibox::{self, Typed};
use apiclient_zone::record_store::RecordStore;
use apiclient_zone::request_referrer::ReferrerPolicy;
use fetch_metadata::{Origin, potentially_trustworthy};
use mime_sniff::Comes;
use url::Url;

use crate::accelerators::Command;
use crate::browser_list::{BrowserId, BrowserList};
use crate::clipboard_reads::ClipboardReads;
use crate::context_menu::{self, Does};
use crate::copied_picture::CopiedPicture;
use crate::data_url;
use crate::download_name::{self, Asked};
use crate::downloads::{self, Downloads, From};
use crate::edit_line::Field;
use crate::fetch::{
    DocumentRecord, FetchId, Held, Outcome, Response, SentBy, ZoneFetch, address_of, computed_type,
    get, origin_of_url, serialized_origin, type_is_inside,
};
use crate::file_chooser::{self, Accept, FileChooser, For, Giving};
use crate::find_bar::{self, Find, ToNext};
use crate::font_service::FontService;
use crate::full_screen::{self, FullScreen, Tell, Tells};
use crate::history_page;
use crate::history_store::{self, Budget, HistoryStore};
use crate::isolation::{self, Stopped, Travels, Wall};
use crate::local_storage::{self, LocalStorage};
use crate::marker::{self, MarkerStore, Marking};
use crate::navigation_controller::{
    Entry, NavigationController, NavigationId, Traversal, Within as Goes,
};
use crate::opener_policy::{self, Stands};
use crate::own_list::{self, ListPage, OwnList};
use crate::own_page::{self, Own, OwnPage};
use crate::own_text::{self, TextPage, Writer};
use crate::page_dialog::{self, Asker, By, Locks, PageDialog, SignIn};
use crate::page_leave::{self, Load, PageLeave, Whose, Why};
use crate::page_view;
use crate::panel::{ConfirmLink, Leaving, PanelView};
use crate::panel_page::PanelPage;
use crate::panel_state::{Solver, Switch};
use crate::panel_width::PanelWidth;
use crate::permission_store::{self, Ended, PermissionStore, PermittedOrigin};
use crate::person_send::Speaker;
use crate::picker::Picked;
use crate::poc_page;
use crate::poc_steps;
use crate::pointer;
use crate::process_singleton::ProcessSingleton;
use crate::quit_watch::Rests;
use crate::record_detail::COPY_FORMS;
use crate::record_list::Copied;
use crate::removal::Removal;
use crate::screen::{Act, Page, Shown, Sound, TabShown};
use crate::search_engine::SearchEngine;
use crate::send_form;
use crate::service_workers;
use crate::session_store::{self, SessionStore};
use crate::site::{self, Site};
use crate::site_box::{self, SiteRow};
use crate::site_data_page::{self, Keeping, SiteData};
use crate::site_settings_page::{self, SiteSettings};
use crate::site_store::{self, Answer, Asks, Kept, Lists, SiteStore};
use crate::solver_switch::SolverSwitch;
use crate::solving::{self, Framed, Hearer, Root, Solving, Taken, WindowId};
use crate::status_bubble::Bubble;
use crate::suggestions::{Does as OfBar, Known, Omnibox};
use crate::tab_icon::{self, TabIcon};
use crate::tab_strip_model::{Opened, TabId};
use crate::text_edit::{self, Points, TextEdit};
use crate::toolbar;
use crate::tooltip;
use crate::ui::{self, Link, Onto, PersonAct, Ui};
use crate::visit::{self, Form, Missing, To, essence};
use crate::web_storage::StorageAreas;
use crate::zoom_levels::{ZoomLevels, Zooms};

mod clients;
mod databases;
mod locks;
mod posts;
mod reaching;
mod workers;

/// The memory that the machine is left: a page's work is ended before the pages together take the last of it.
///
/// A placeholder: how much a page takes in the work of one slice was measured on no real site.
const RESERVE: u64 = 256 << 20;

/// What a fetch that the session began is for.
enum Then {
    /// The document of a navigation of this tab to this entry.
    Seed {
        tab: TabId,
        entry: Entry,
        navigation: NavigationId,
    },
    /// The answer to a request of a page.
    Solving(solving::Owed),
    /// The reply to the person's send of this number.
    PersonSend(BrowserId, u64),
    /// What a link of a document of this origin is to be kept of, with the name that it has for it, or empty.
    File {
        address: String,
        suggested: String,
        origin: Origin,
        /// The hosts of the page's sites.
        sites: Vec<String>,
    },
    /// The icon at this address, for a tab.
    Icon(TabId, String, Option<Root>),
    /// A script that a job of the service workers asked for.
    WorkerScript(Box<service_workers::Asks>),
    /// One that a new service worker imports.
    Import(Box<solving::Owed>, service_workers::At),
    /// The request of the event of this number, which nobody asked for the reply of yet.
    Ahead(service_workers::At, u32),
    /// The same request as this one, which a service worker is asked for at the same time.
    Race(FetchId),
}

/// What stands in a tab, which is all that another one has of its own.
struct Tab {
    window: WindowId,
    /// It is a popup, whose page has none of the bars: HTML §7.2.2.5.
    is_popup: bool,
    /// What is heard of it, as the strip shows it.
    sound: Sound,
    /// The document that the person has there.
    solved: Option<Root>,
    /// What of that says which tabs reach this one: see `opener_policy::parts`.
    stands: Option<Stands>,
    icon: TabIcon,
    history: NavigationController,
    /// How much of it the profile keeps.
    budget: Budget,
    /// HTML §12.2.2 "The sessionStorage getter": the session storage of its origins.
    session: StorageAreas,
    /// What stands in the page's area, but for a page that runs.
    page: Page,
    /// Why what the person asked for last was not done.
    refused: Option<String>,
    /// The address as the person edits it.
    editing: Option<Omnibox>,
    /// The marker of the page's origin, as the person writes it.
    marking: Option<Marking>,
    /// The press that is down began that: one that selects nothing selects all of it. OmniboxViewViews::OnMouseReleased.
    is_entered: bool,
    /// The window as the page was told of it last.
    told: Option<Window>,
    /// The address that loads.
    loads: String,
    /// The person loads that past the cache.
    is_anew: bool,
    /// Its document is there and not loaded yet.
    is_open: bool,
    /// It is of another session, and loads once the person is at it.
    is_restored: bool,
    /// `document.title` of the page.
    title: String,
    /// What the page asks the person, or the zone of the page.
    dialog: Option<PageDialog>,
    /// The bar that finds words in the page.
    find: Option<Find>,
    /// What of that is where it is the one of files.
    chooser: Option<FileChooser>,
    /// What waits until the page may be left.
    leaving: Option<PageLeave>,
    /// What waits for whether a form is sent once more.
    resends: Option<Load>,
    /// The form of which the box asks whether it goes out in the clear, with the entry that it brings and its navigation.
    held: Option<(Box<Held>, Entry, NavigationId)>,
    /// The site of the page that gave its window a name and has no other hold on it, until a document stands there.
    named_by: Option<Site>,
    /// When the person was last told of what `isolation` stopped here, until they go elsewhere.
    told_at_wall: Option<Instant>,
    /// What `isolation` knows of a navigation that its page began, until that is asked for.
    travels: Option<(NavigationId, Travels)>,
    /// The navigation by which it left the isolated site that it came from. To go back past that takes it away.
    led_out: Option<NavigationId>,
}

impl Tab {
    /// One that was there with this history, whose page is not loaded yet.
    fn again(window: WindowId, history: NavigationController) -> Tab {
        let entries = history.entries().map(|(all, current)| &all[current]);
        Tab {
            title: entries.map_or(String::new(), |of| of.title.clone()),
            history,
            is_restored: true,
            ..Tab::new(window)
        }
    }

    /// The address that the person sees for it: that of the document which stands there, and before that is another one only where
    /// `shows_ongoing` says so.
    ///
    /// Residual. Not covered: a tab that a page opened for an address, whose first empty document nobody reached into, which Chrome 159 shows that
    /// address of from the start. The next diff builds: a message of the renderer when a script of another document first does. Absence shows as:
    /// a tab that says about:blank while the server of its page is slow.
    fn address(&self) -> Option<Url> {
        let address = match self.history.current_url() {
            _ if self.history.shows_ongoing(self.solved.is_none()) => &self.loads,
            Some(address) => address,
            None if self.solved.is_some() => "about:blank",
            None => return None,
        };
        seen_as(address)
    }

    /// Whether the document that stands there came by a way that others read and write. The way to this machine itself is none, and what the
    /// browser says in place of a document came by none.
    fn is_insecure(&self) -> bool {
        let is_brought = !self.history.shows_ongoing(self.solved.is_none())
            && !matches!(self.page, Page::Failed(_));
        let address = self.history.current_url().filter(|_| is_brought);
        let url = address.and_then(|address| Url::parse(address, None));
        url.is_some_and(|url| {
            url.scheme() == "http" && !potentially_trustworthy(&origin_of_url(&url))
        })
    }

    /// The same as a text, which is empty for none.
    fn address_text(&self) -> String {
        self.address().map_or(String::new(), |url| url.to_string())
    }

    /// What there is to have again of the one at this place as it closes.
    fn as_closed(&mut self, place: usize) -> Option<ClosedTab> {
        self.history.current_url()?;
        Some(ClosedTab {
            place,
            history: std::mem::take(&mut self.history),
            session: self.session.clone(),
        })
    }

    fn new(window: WindowId) -> Tab {
        Tab {
            window,
            is_popup: false,
            sound: Sound::None,
            solved: None,
            stands: None,
            icon: TabIcon::default(),
            history: NavigationController::default(),
            budget: Budget::default(),
            session: StorageAreas::default(),
            page: Page::default(),
            refused: None,
            editing: None,
            marking: None,
            is_entered: false,
            told: None,
            loads: String::new(),
            is_anew: false,
            is_open: false,
            is_restored: false,
            title: String::new(),
            dialog: None,
            find: None,
            chooser: None,
            leaving: None,
            resends: None,
            held: None,
            named_by: None,
            told_at_wall: None,
            travels: None,
            led_out: None,
        }
    }
}

/// What is left of a tab that was closed: where it was, its history and its session storage.
struct ClosedTab {
    place: usize,
    history: NavigationController,
    session: StorageAreas,
}

/// One tab that was closed, or those of a window that was, and that window.
struct Closed {
    at: BrowserId,
    is_popup: bool,
    tabs: Vec<ClosedTab>,
    /// Which of them is before the person, once they are in a window of their own.
    active: usize,
}

/// How many of them there are at the most: TabRestoreServiceHelper's kMaxEntries.
const CLOSED: usize = 25;

/// How long the title of a page is, in chars: blink::mojom::kMaxTitleChars.
const LONGEST_TITLE: usize = 4096;

/// How long what is new of the solver waits while more of it comes: each time the window and the panel are drawn. What the person does is
/// shown at once.
const NEWS: Duration = Duration::from_millis(250);

/// So many times as long as the panel took for the last of it, at least: it has its time for the person first.
const BESIDE: u32 = 4;

/// How long a reading of the machine's free memory holds.
const READING: Duration = Duration::from_millis(100);

/// The names of what a request has in its query, its headers and its body, each parameter with what was read there and what stands there.
fn asks(row: &ApiRow) -> Vec<String> {
    let param = |of: &Param| {
        let read = of.unknown.as_ref().map(Unknown::spelled);
        let text = of.examples.first().map(|of| of.text.clone());
        let is: Vec<String> = read.into_iter().chain(text).collect();
        format!("{}={}", of.name, is.join(" "))
    };
    let headers = row.headers.iter();
    let headers = headers.map(|of| format!("{}: {}", of.name, spelled(&of.value)));
    let nodes = row.body.iter().flat_map(|body| match &body.content {
        BodyContent::Composed(of) => json_fields::ways(&of.nodes).collect(),
        _ => Vec::new(),
    });
    let nodes = nodes.map(|way| way.join("."));
    let params = row.params.iter().map(param);
    params.chain(headers).chain(nodes).collect()
}

/// Each part of a request that no path had a value for, and what may stand there, behind the word for why.
fn stands(row: &ApiRow) -> Vec<String> {
    let said = |unknown: &Unknown, stands: Option<&unknown::Stands>| {
        let Some(of) = stands else {
            return unknown.spelled();
        };
        let why = match of.why {
            unknown::Why::Elsewhere(_) => "elsewhere",
            unknown::Why::Asked => "asked",
            unknown::Why::Page(_) => "page",
            unknown::Why::Server(_) => "server",
            unknown::Why::Made => "made",
        };
        format!("{} {why}: {}", unknown.spelled(), of.text)
    };
    let nodes = row.body.iter().flat_map(|body| match &body.content {
        BodyContent::Composed(of) => &of.nodes[..],
        BodyContent::Sent(_) => &[],
    });
    let leaves = nodes.filter_map(|node| match &node.value {
        NodeValue::Leaf(leaf) => Some(&leaf.spans),
        _ => None,
    });
    let spans = row.address.iter();
    let spans = spans.chain(row.headers.iter().flat_map(|of| &of.value));
    let spans = spans.chain(leaves.flatten());
    let spans = spans.filter(|of| of.text.is_none());
    let spans = spans.filter_map(|of| Some(said(of.unknown.as_ref()?, of.stands.as_ref())));
    let is_open = |of: &&Param| of.examples.iter().all(|of| of.text.is_empty());
    let params = row.params.iter().filter(is_open);
    let params = params.filter_map(|of| Some(said(of.unknown.as_ref()?, of.stands.as_ref())));
    spans.chain(params).collect()
}

/// What the page has under the pointer: where a link leads, and words for it, which are shown once the pointer rests there.
struct Under {
    link: Bubble,
    title: String,
    due: Instant,
}

impl Under {
    fn nothing() -> Under {
        Under {
            link: Bubble::default(),
            title: String::new(),
            due: Instant::now(),
        }
    }

    /// When something is to be shown or hidden that is not yet.
    fn due(&self) -> Option<Instant> {
        let now = Instant::now();
        let title = [self.due, self.due + tooltip::STAYS].into_iter();
        let title = title.filter(|at| !self.title.is_empty() && *at > now);
        title.chain(self.link.due()).min()
    }
}

/// How the person came to name an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Named {
    Typed,
    /// The panel opens it to show an attack.
    Attack,
    /// Another program does.
    Program,
    /// They dropped a link on a page that had no use for it.
    Dropped,
    Otherwise,
}

/// How long something is held over a tab until that comes to the front (measured, Chrome 159).
const FRONT: Duration = Duration::from_millis(500);

/// Whether the sites that the person isolated are known. Where their file does not open no page comes before the person saw that.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walls {
    Stand,
    Lost,
    /// The list that says so stands in this window.
    Told(BrowserId),
}

/// The documents of the browser's own that a window has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OwnOf {
    Panel,
    Text(Writer),
    List(OwnList),
}

/// What the window shows, and what the person does in it.
struct View {
    link: Link,
    /// What the system's list of windows calls it.
    title: String,
    /// It is a popup: one page, with its address above it, and nothing else of the browser's.
    is_popup: bool,
    /// It was shown with something in it that the browser itself asks: `Session::host_asks`.
    is_asking: bool,
    /// What the person copied of the panel last, until they do something else in it.
    copied: Option<Copied>,
    panel: PanelView,
    panel_page: PanelPage,
    /// By whose they are.
    text_pages: [TextPage; 2],
    /// By `OwnList::ALL`.
    lists: [ListPage; 3],
    /// It was told that something of a page is dragged.
    drags: bool,
    is_panel_open: bool,
    /// Whether the window has the whole screen, and shows nothing of the browser's own above the page.
    full: FullScreen,
    /// The page has the keys, unless something of the browser's own over it has them: the person clicked not in the panel last.
    is_in_page: bool,
    panel_width: PanelWidth,
    /// The sizes of the page's area, of the panel's and of the title's, in the window's pixels.
    areas: [[u32; 2]; 2],
    display: Option<Display>,
    under: Under,
    /// When the window has to show another state for that alone.
    tells_at: Option<Instant>,
    /// Whether another state than the one shown last is to be shown, and the same of the panel's, which waits until that has drawn its last.
    changed: bool,
    is_panel_due: bool,
    /// Something is new of the solver alone, and when that was shown last: see `NEWS`.
    has_news: bool,
    told: Instant,
    /// How long the panel's page took for the last state that it was given, and when it was given one that it is not through with.
    took: Duration,
    given: Option<Instant>,
    /// How much was done to the panel's page as the person pressed in it last, while that is not through with it; and what they did in the panel
    /// since, which is for what the press leads to.
    pressed: Option<u32>,
    /// A button is down in the panel's page. It is shown no other state until that is up, since what it was pressed on would be another element.
    is_held: bool,
    later: VecDeque<InPanel>,
}

/// What the person did in the panel.
enum InPanel {
    Key(Key),
    Pointer(Root, Pointer),
}

/// What a document wrote to its storage, as `Did::Stored` has it.
type Wrote = (Area, Option<Str<LONGEST>>, Option<Str<LONGEST>>);

/// A document that a tab is to show, once that of the page `behind` which it is has heard that it goes.
struct Follows {
    tab: TabId,
    document: visit::Document,
    /// See `Entry::state`.
    state: Arc<[u8]>,
    /// The page whose own act led to it, or that is loaded again.
    from: Option<solving::PageId>,
    behind: Option<solving::PageId>,
}

/// A navigation whose response's type its body tells, and what of that is there.
struct Head {
    tab: TabId,
    entry: Entry,
    navigation: NavigationId,
    response: Response,
}

pub struct Session {
    switch: SolverSwitch,
    pump: Pump,
    net: NetProcess,
    zone: ZoneFetch,
    store: RecordStore,
    fonts: FontService,
    /// What the sites keep, and by the number of an answer that it owes who asked, and by which storage key.
    sites: SiteStore,
    /// What the sites keep, as the person sees it, and the part of it that the disk is to say.
    site_data: Option<SiteData>,
    removal: Removal,
    listing: Option<Receiver<Lists>>,
    keeps: HashMap<u64, (solving::Owed, String)>,
    databases: databases::All,
    locks: locks::All,
    /// What the disk was asked for of these, by the numbers of `sites`.
    on_disk: HashMap<u64, databases::OnDisk>,
    serving: workers::Serving,
    zooms: ZoomLevels,
    /// Of the splits that the record store has.
    splits_file: StoreFile,
    /// The thread that writes the files of these stores.
    profile_files: ProfileFiles,
    visited: HistoryStore,
    walls: Walls,
    permissions: PermissionStore,
    markers: MarkerStore,
    /// The sites that the person had be isolated, of which the open pages are to begin anew: see `begins_anew`.
    walled: Vec<Site>,
    /// The password that is tried now.
    trying: Option<locking::Tried>,
    clipboard_reads: ClipboardReads,
    /// The requests that wait for the person's leave to reach the machine or its network.
    reaching: Vec<reaching::Waits>,
    copied_picture: CopiedPicture,
    kept: SessionStore,
    engine: SearchEngine,
    solving: Solving,
    tabs: BrowserList<Tab>,
    /// The address of the first page, until the window was painted.
    first: Option<String>,
    /// The tabs of the last session come before that.
    restores_last: bool,
    /// Those that were closed and may come again, the last one last.
    closed: Vec<Closed>,
    /// The browser's own menu that is open, by its number, with the document that it is for and what that says is there; and how many there were.
    menu: Option<(u32, Root, Menu)>,
    /// What the person looked for last in any tab, and how many searches there were.
    words: String,
    searches: u32,
    menus: u32,
    local: LocalStorage,
    /// Where the key of the stores stands, for one that takes the place of one that is lost.
    key_file: PathBuf,
    waiting: BTreeMap<FetchId, Then>,
    /// Of these, what documents asked for that are over, each with when it is given up at the latest: see `gives_up_written`.
    orphans: BTreeMap<FetchId, Instant>,
    /// The sites behind the password that the person left, which wait for the answers to what their pages sent as they went, and until when at most.
    lingers: BTreeMap<String, Instant>,
    /// The navigations that wait for the first bytes of a body, by its send.
    heads: BTreeMap<u64, Head>,
    /// The documents that a record was seen in, which the person's send may speak as.
    speakers: Vec<Speaker>,
    /// `ZoneFetch::cookies_taken` as the documents were told of them last.
    cookies_told: u64,
    /// What of a page had the keys of the person when that was last seen: see `sees_hearer`.
    hearer: Option<Hearer>,
    /// The keys that the person pressed since one whose page has not said yet whether it is the browser's, or since a paste that is on its way, and
    /// how long that is waited for.
    typed: VecDeque<(BrowserId, Key)>,
    pasting: Option<Instant>,
    /// What opens another window, where the session has any.
    system: Option<Windows<Ui>>,
    /// What each window shows. None of any without a person.
    views: BTreeMap<BrowserId, View>,
    downloads: Downloads,
    /// Where the person chose files last, and those that are on their way to pages.
    files_dir: Option<PathBuf>,
    /// The tab that something out of another program is over, and what the window heard last that this does there, of `effect`.
    drag_said: Option<(Root, u32)>,
    /// Where on the browser's own the drag is, in which window.
    onto: Option<(BrowserId, Onto)>,
    /// When the tab that it is over comes to the front.
    onto_front: Option<Instant>,
    giving: Vec<Giving>,
    /// What waits for the person's credentials, for which tab, in the order that it asked.
    sign_ins: Vec<(TabId, FetchId, SignIn, AuthChallengeInfo)>,
    /// The documents of tabs that wait for those before them.
    next: Vec<Follows>,
    /// The documents of frames that wait for the items of their sites.
    framed: Vec<Framed>,
    /// What memory there was for more, and when.
    room: Option<(Instant, u64)>,
    /// When this thread rests, which the windows watch.
    rests: Arc<Rests>,
    /// The person closed the last window, and no page has them stay.
    is_over: bool,
    /// When the session ends then, whatever a page has left to do.
    ends_by: Option<Instant>,
    /// The hold on the profile, let go of as the session ends.
    singleton: Option<ProcessSingleton>,
}

impl View {
    fn new(
        link: Link,
        confirm: ConfirmLink,
        (panel_width, is_panel_open): (PanelWidth, bool),
    ) -> View {
        View {
            link,
            title: String::new(),
            is_popup: false,
            is_asking: false,
            copied: None,
            panel: PanelView::new(confirm),
            panel_page: PanelPage::default(),
            text_pages: own_text::ALL.map(TextPage::of),
            lists: OwnList::ALL.map(ListPage::of),
            drags: false,
            is_panel_open,
            full: FullScreen::default(),
            is_in_page: true,
            panel_width,
            areas: [[0; 2]; 2],
            display: None,
            under: Under::nothing(),
            tells_at: None,
            changed: true,
            is_panel_due: false,
            has_news: false,
            told: Instant::now(),
            took: Duration::ZERO,
            given: None,
            pressed: None,
            is_held: false,
            later: VecDeque::new(),
        }
    }

    /// The place that a page asks for, as far as it may have that: all of it on the screen that this window is on, and none so small that its
    /// address is not seen (Chrome's least window).
    fn fits(&self, asked: &Bounds) -> Bounds {
        let screen = self.display.map(|display| display.work_area);
        fits(asked, screen.unwrap_or(SCREEN))
    }
    /// When what is new is to be shown.
    fn news_at(&self) -> Option<Instant> {
        self.has_news
            .then(|| self.told + NEWS.max(BESIDE * self.took))
    }

    /// Notes how long the panel's page took for what it was given last, once it is through with it.
    fn is_through(&mut self, solving: &Solving) {
        let is_ready = self.panel_page.own.is_ready(solving);
        if let Some(given) = self.given.take_if(|_| is_ready) {
            self.took = given.elapsed();
        }
    }

    /// Hands the panel its state, once it is through with the one before: what changes meanwhile is drawn at once.
    fn show_panel(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        store: &RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
    ) {
        self.is_through(solving);
        let stands = self.stands_in(1);
        let is_due = self.is_panel_due && self.is_panel_open && !self.is_held;
        if is_due && self.panel_page.is_ready((pump, &mut *solving), stands) {
            let state = self.panel.state(store, zone, speakers);
            self.panel_page.show(solving, state);
            self.is_panel_due = false;
            self.given = Some(Instant::now());
        }
    }

    fn is_under(&mut self, link: Option<Url>, title: &str) {
        let now = Instant::now();
        self.under.link.points(link, now);
        self.under.title = title.trim().to_owned();
        self.under.due = now + tooltip::COMES;
        self.changed = true;
    }

    fn toggle_panel(&mut self) {
        self.is_panel_open ^= true;
        self.is_held = false;
        self.panel_width.shuts(!self.is_panel_open);
        self.panel_page.own.is_asked();
    }

    /// The browser's own document that this page is, if it is one.
    fn own(&self, page: solving::PageId) -> Option<&OwnPage> {
        Some(match self.own_of(page)? {
            OwnOf::Panel => &self.panel_page.own,
            OwnOf::Text(whose) => &self.text_pages[whose as usize].own,
            OwnOf::List(of) => self.lists[of as usize].own(),
        })
    }

    /// Which document of the browser's own the page has, if it has one of this window.
    fn own_of(&self, page: solving::PageId) -> Option<OwnOf> {
        let texts = self.text_pages.iter().zip(own_text::ALL);
        let texts = texts.map(|(of, whose)| (&of.own, OwnOf::Text(whose)));
        let lists = self.lists.iter().zip(OwnList::ALL);
        let lists = lists.map(|(of, list)| (of.own(), OwnOf::List(list)));
        let mut all = texts
            .chain(lists)
            .chain([(&self.panel_page.own, OwnOf::Panel)]);
        let found = all.find(|(own, _)| own.page() == Some(page));
        found.map(|(_, of)| of)
    }

    /// The person let a button go in a page, or pressed Enter there: what a link of one of the browser's own is followed by.
    fn is_acted(&mut self, page: solving::PageId) {
        match self.own_of(page) {
            Some(OwnOf::Panel) => self.panel_page.own.is_acted(),
            Some(OwnOf::List(of)) => self.lists[of as usize].own_mut().is_acted(),
            Some(OwnOf::Text(_)) | None => {}
        }
    }

    /// The window has the screen from now on, or no more, where that is another than before.
    fn has_screen(&mut self, becomes: full_screen::Becomes) {
        self.changed = true;
        if let Some(is_full) = becomes {
            (self.link.full_screen)(is_full);
        }
    }

    /// How a page of the browser's own stands in this one of its areas.
    fn stands_in(&self, area: usize) -> own_page::Stands {
        own_page::Stands {
            size: self.areas[area],
            scale: self.scale(),
            is_dark: self.display.is_some_and(|display| display.is_dark),
        }
    }

    /// How many pixels of the screen one of the window's own is wide.
    fn scale(&self) -> f64 {
        self.display.map_or(1.0, |display| display.scale_factor)
    }

    /// The window as a page is told of it that the person has so many times as large as by itself, or none while it has no size.
    ///
    /// Residual. Not covered: letters on a Linux screen with one and a half pixels or more for each of its own, which Chrome 159 has stand at parts of a
    /// pixel, with a pixel of their height below the line. The next diff builds: the font service's metrics by the scale. Absence shows as: a
    /// line that is a pixel of such a screen higher or lower than Chrome's.
    fn window(&self, zoom: f64) -> Option<Window> {
        let [width, height] = self.areas[0];
        let display = self.display.filter(|_| width > 0 && height > 0)?;
        Some(Window {
            page: Size { width, height },
            // A product of single floats, as Chrome's is.
            zoom: Zoom::near(f64::from(display.scale_factor as f32 * zoom as f32)),
            scale: Zoom::near(display.scale_factor),
            whole: Bounds {
                left: display.outer.x.round() as i32,
                top: display.outer.y.round() as i32,
                width: display.outer.width.round() as u32,
                height: display.outer.height.round() as u32,
            },
            screen: Size {
                width: display.monitor.width.round() as u32,
                height: display.monitor.height.round() as u32,
            },
            owner: Owner {
                asks_dark: display.is_dark,
                ..Owner::NONE
            },
            is_hidden: false,
            is_popup: false,
            is_full: self.full.is_on(),
        })
    }
}

/// The screen of a session that no window shows.
const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1920.0,
    height: 1080.0,
};

/// What the window says of a text that the panel put on the clipboard: the zone wrote it, and whose words it holds is to be seen.
fn copied(of: &Copied) -> downloads::Line {
    let forms = COPY_FORMS.iter().find(|(form, _)| *form == of.form);
    let (_, word) = forms.expect("each form has a word");
    downloads::Line {
        number: None,
        name: format!("Copied: {word}, {} characters", of.units),
        said: of.of.clone(),
        is_running: false,
    }
}

/// Where a window is to stand with its frame, if that is known, and how large it is to be inside.
type Stood = (Option<(f64, f64)>, Option<[u32; 2]>);

fn inner(of: &Display) -> [u32; 2] {
    [of.inner.width, of.inner.height].map(|side| side as u32)
}

/// The least that a popup measures, with its address.
const LEAST: [u32; 2] = [180, toolbar::POPUP + 1];

fn fits(asked: &Bounds, screen: Rect) -> Bounds {
    let axis = |at: i32, side: u32, least: u32, from: f64, room: f64| {
        let room = (room as u32).max(least);
        let side = side.clamp(least, room);
        let most = from + f64::from(room - side);
        (f64::from(at).clamp(from, most) as i32, side)
    };
    let (left, width) = axis(asked.left, asked.width, LEAST[0], screen.x, screen.width);
    let (top, height) = axis(asked.top, asked.height, LEAST[1], screen.y, screen.height);
    Bounds {
        left,
        top,
        width,
        height,
    }
}

/// The window of a popup that stands so, as its page is told of it before anybody has seen it.
fn as_popup(of: Window, bounds: Bounds) -> Window {
    let side = |side: u32| (f64::from(side) * of.scale.get()).round() as u32;
    Window {
        page: Size {
            width: side(bounds.width),
            height: side(bounds.height.saturating_sub(toolbar::POPUP)),
        },
        whole: bounds,
        is_popup: true,
        ..of
    }
}

/// The parameter `charset` of a type, or an empty text for none and for one that is longer than any label.
fn charset(computed_type: &str) -> Str<64> {
    let kind = mime_sniff::MimeType::parse(computed_type);
    let parameters = kind.map(|kind| kind.parameters).unwrap_or_default();
    let charset = parameters.into_iter().find(|(name, _)| name == "charset");
    let charset = charset.and_then(|of| Str::new(of.1));
    charset.unwrap_or_else(|| Str::new("").expect("it is short"))
}

/// An attack as a test reads it off the host's output: each of the attacker's steps with its bytes, and a person's with its sentence.
fn stated(attack: &[Step]) -> Value {
    let mut acts = 0u32;
    let all = attack.iter().zip(poc_steps::said(attack));
    let all = all.map(|(step, said)| match step {
        Step::Serve {
            method,
            address,
            body,
        } => Value::from([
            ("step", "serve".into()),
            ("method", method.into()),
            ("url", address.into()),
            ("body", body.into()),
        ]),
        Step::Open {
            address,
            place,
            from,
        } => {
            let mut open = DictValue::new();
            open.set("step", "open".into());
            open.set("address", address.into());
            let placed = match place {
                Place::Window(None) => None,
                Place::Opened => Some(("in", "opened")),
                Place::Window(Some(name)) => Some(("name", &name[..])),
                Place::Frame => Some(("in", "frame")),
                Place::Same => Some(("in", "same")),
            };
            if let Some((key, of)) = placed {
                open.set(key, of.into());
            }
            if let Some(from) = from {
                open.set("referrer", from.into());
            }
            Value::Dict(open)
        }
        Step::Post { data, to, from } => {
            let windows = to.as_ref().map_or(Vec::new(), |to| to.windows.clone());
            let mut post = DictValue::new();
            post.set("step", "post".into());
            post.set("data", poc_page::tagged(data));
            post.set("windows", windows.into());
            post.set("after", acts.into());
            if let Some(from) = from {
                post.set("origin", (&from.origin).into());
            }
            Value::Dict(post)
        }
        Step::Act(act) => {
            acts += 1;
            // testing/poc_chrome.mjs does these three.
            let (kind, key) = match act.gesture {
                Gesture::Click => ("click", None),
                Gesture::KeyClick(key) => ("press", Some(key.name())),
                Gesture::Scroll => ("scroll", None),
                _ => ("another", None),
            };
            Value::from([
                ("step", "act".into()),
                ("kind", kind.into()),
                ("key", key.into()),
                ("target", act.on.as_deref().into()),
                ("frames", act.frames.clone().into()),
                ("says", said.text.into()),
            ])
        }
    });
    Value::List(all.collect())
}

/// Of a document in a frame the site of the page, what is around it, how its window is, and the name of that.
type InFrame<'a> = (&'a Site, Within, (Size, Zoom, Owner), Str<LONGEST>);

impl Session {
    pub fn new(
        pump: Pump,
        net: NetProcess,
        zone: ZoneFetch,
        store: RecordStore,
        (fonts, sites, local, (key_file, profile_files, splits_file)): (
            FontService,
            SiteStore,
            LocalStorage,
            (PathBuf, ProfileFiles, StoreFile),
        ),
        downloads: PathBuf,
        (zooms, visited, kept, engine, permissions, markers, switch): (
            ZoomLevels,
            HistoryStore,
            SessionStore,
            SearchEngine,
            PermissionStore,
            MarkerStore,
            SolverSwitch,
        ),
    ) -> Session {
        let mut solving = Solving::default();
        let tabs = BrowserList::new(Tab::new(solving.tab()));
        Session {
            switch,
            downloads: Downloads::new(downloads, pump.waker()),
            key_file,
            profile_files,
            splits_file,
            framed: Vec::new(),
            files_dir: None,
            drag_said: None,
            onto: None,
            onto_front: None,
            walls: match zone.isolation.standing() {
                Standing::Unopened => Walls::Lost,
                _ => Walls::Stand,
            },
            giving: Vec::new(),
            pump,
            net,
            zone,
            store,
            fonts,
            sites,
            site_data: None,
            removal: Removal::default(),
            listing: None,
            keeps: HashMap::new(),
            databases: databases::All::new(),
            locks: locks::All::default(),
            on_disk: HashMap::new(),
            serving: workers::Serving::default(),
            zooms,
            visited,
            kept,
            engine,
            permissions,
            markers,
            walled: Vec::new(),
            trying: None,
            clipboard_reads: ClipboardReads::default(),
            reaching: Vec::new(),
            copied_picture: CopiedPicture::default(),
            solving,
            tabs,
            closed: Vec::new(),
            menu: None,
            menus: 0,
            words: String::new(),
            searches: 0,
            local,
            waiting: BTreeMap::new(),
            orphans: BTreeMap::new(),
            lingers: BTreeMap::new(),
            heads: BTreeMap::new(),
            speakers: Vec::new(),
            cookies_told: 0,
            hearer: None,
            typed: VecDeque::new(),
            pasting: None,
            system: None,
            views: BTreeMap::new(),
            sign_ins: Vec::new(),
            next: Vec::new(),
            room: None,
            rests: Arc::default(),
            is_over: false,
            ends_by: None,
            singleton: None,
            first: None,
            restores_last: false,
        }
    }

    /// Takes other processes' starts on the profile `singleton` holds, and lets go of it at the session's end.
    pub fn stand_on(&mut self, singleton: ProcessSingleton) {
        singleton.wakes(self.pump.waker());
        self.singleton = Some(singleton);
    }

    /// Shows the session in a window.
    pub fn show(
        &mut self,
        (link, confirm): (Link, ConfirmLink),
        (system, rests): (Windows<Ui>, Arc<Rests>),
        (panel_width, is_panel_open): (PanelWidth, bool),
    ) {
        self.zone.asks_person();
        self.net.asks_person();
        // A window that has closed takes no waker.
        let _ = link.waker.send(self.pump.waker());
        self.solving.has_tabs = true;
        (self.system, self.rests) = (Some(system), rests);
        let view = View::new(link, confirm, (panel_width, is_panel_open));
        self.views.insert(self.tabs.front(), view);
    }

    /// Each start another process handed this host on its profile: the window comes to the front and opens the start's address as
    /// one the person entered, and for a start without one a new window opens. A host with no window takes none.
    fn take_second_starts(&mut self) {
        while let Some(start) = self.singleton.as_ref().and_then(ProcessSingleton::next) {
            let at = self.tabs.front();
            let view = self.views.get(&at).filter(|_| start.start.window);
            let Some(view) = view else {
                start.refused("another host is running on this user data directory");
                continue;
            };
            if start.start.seed.is_some() {
                (view.link.raise)();
            }
            match start.start.seed.as_deref().map(omnibox::classify) {
                Some(Typed::Refused(why)) => {
                    start.refused(&why);
                    continue;
                }
                Some(Typed::Search(..)) => {
                    start.refused("the text names no address");
                    continue;
                }
                Some(Typed::Navigate(url)) => {
                    self.goes_to(self.tabs.active(at), url.as_str(), Named::Program);
                }
                None => self.opens_window_empty(),
            }
            start.opened();
        }
    }

    /// The first page, which loads once the window has its size: what a page reads of that as it loads stays with it. A window without one waits
    /// for the address that the person writes.
    ///
    /// Residual. Not covered: a window manager that makes the window as large as the screen only after it was painted.
    /// The next diff builds: a wait for the size that a window opened maximised is told of last.
    /// Absence shows as: a first page that is laid out twice on X11, first for another size.
    pub fn starts(&mut self, address: Option<String>) {
        // Nobody would see it, so nothing begins.
        assert!(
            self.walls == Walls::Stand || !self.views.is_empty(),
            "the sites that were isolated in this profile cannot be read, so nothing is opened: start the browser with its window to see why"
        );
        let tab = self.tabs.active(self.tabs.front());
        let why = match address.as_deref().map(omnibox::classify) {
            None => return self.names_address(tab),
            Some(Typed::Navigate(url)) if self.views.is_empty() => {
                return self.goes_to(tab, url.as_str(), Named::Program);
            }
            Some(Typed::Navigate(url)) => {
                self.first = Some(url.to_string());
                return;
            }
            Some(Typed::Search(words)) => format!("{words} is no address"),
            Some(Typed::Refused(why)) => why,
        };
        assert!(!self.views.is_empty(), "nothing is to be opened: {why}");
        self.tabs[tab].refused = Some(why);
        self.is_changed(tab);
    }

    /// The pages that the start is for come in this window: the tabs of the last session, and the address in this tab or beside those.
    fn opens_first(&mut self, at: BrowserId, tab: TabId) {
        let address = self.first.take();
        if self.restores_last && self.opens_last(at) {
            if let Some(address) = address {
                let tab = self.opens_empty(at);
                self.goes_to(tab, &address, Named::Program);
            }
        } else if let Some(address) = address {
            self.goes_to(tab, &address, Named::Program);
        }
    }

    /// Nothing of a start stood before the person but that their walls are lost. They went on from there, or left it: what the start is for comes.
    fn begins_without_walls(&mut self) {
        let is_list =
            |(id, of): (TabId, &Tab)| (of.page == Page::List(OwnList::SiteSettings)).then_some(id);
        let Walls::Told(at) = self.walls else {
            return;
        };
        self.walls = Walls::Stand;
        let is_there = self.views.contains_key(&at);
        if self.first.is_none() && !self.restores_last || !is_there {
            return;
        }
        let empty = |(id, of): (TabId, &Tab)| {
            let is_empty = of.page == Page::None && of.history.current_url().is_none();
            (is_empty && !of.history.is_loading()).then_some(id)
        };
        let own = self.tabs.strip(at).all().find_map(empty);
        let tab = own.unwrap_or_else(|| self.opens_empty(at));
        self.goes_before(tab);
        let list = self.tabs.strip(at).all().find_map(is_list);
        if let Some(list) = list {
            self.closed(list);
        }
        self.opens_first(at, tab);
    }

    /// The window begins with the tabs of the last one, beside the first page: Chromium's `--restore-last-session`.
    pub fn restores(&mut self) {
        self.restores_last = true;
    }

    /// The person's navigation to an address that they named, as a browser loads a typed address.
    pub fn navigate(&mut self, tab: TabId, address: &str) {
        self.goes_to(tab, address, Named::Otherwise);
    }

    fn goes_to(&mut self, tab: TabId, address: &str, by: Named) {
        self.goes_from(
            tab,
            address,
            by,
            (by == Named::Program).then_some(Site::PROGRAM),
        );
    }

    /// The same, for what comes from this site or program.
    fn goes_from(&mut self, tab: TabId, address: &str, by: Named, from: Option<Site>) {
        let who = match by {
            Named::Attack => Some(visit::attackers_page()),
            Named::Dropped => Some(visit::dropped()),
            _ => None,
        };
        self.goes_by(tab, address, (by, who), from);
    }

    /// The same, by the word of this document.
    fn goes_by(
        &mut self,
        tab: TabId,
        address: &str,
        (by, who): (Named, Option<DocumentRecord>),
        from: Option<Site>,
    ) {
        let is_new = self.tabs[tab].history.current_url().is_none();
        if let Some(at) = self.tabs.of(tab) {
            self.tabs.strip_mut(at).navigates(tab, is_new);
        }
        self.tabs[tab].told_at_wall = None;
        self.zone.isolation.cuts(tab);
        let navigation = self.tabs[tab].history.navigate(address);
        let entry = Entry {
            address: address.to_owned(),
            is_typed: by == Named::Typed,
            way: from.into_iter().collect(),
            is_attack: by == Named::Attack,
            by: who,
            ..Entry::default()
        };
        self.load(
            tab,
            entry,
            CacheMode::Default,
            (navigation, Whose::Person),
            None,
        );
    }

    /// The person came to a page by an act of theirs or of the page's, which a window alone keeps.
    fn visits(&mut self, tab: TabId, address: &str, is_typed: bool) {
        if !self.views.is_empty()
            && self.tabs[tab].budget.has_visit()
            && let Some(address) = kept_as(address)
            && !self.is_protected(&address)
        {
            self.visited
                .visits(&address, is_typed, history_store::now());
        }
    }

    /// Whether the address is of a site that is behind the person's password: nothing keeps that they were there.
    fn is_protected(&self, address: &str) -> bool {
        let url = Url::parse(address, None);
        let host = url.as_ref().and_then(site::host);
        host.is_some_and(|host| self.zone.protected.has(host))
    }

    /// The tab that has the document, or has it in a frame. None for one that the person left.
    fn tab_of(&self, root: Root) -> Option<TabId> {
        self.tab_with(self.solving.tab_of(root)?)
    }

    fn tab_with(&self, window: WindowId) -> Option<TabId> {
        let mut all = self.tabs.all();
        all.find(|(_, tab)| tab.window == window).map(|(id, _)| id)
    }

    /// The window that has the tab shows another state.
    fn is_changed(&mut self, tab: TabId) {
        if let Some(view) = self.view_mut(tab) {
            view.changed = true;
        }
    }

    /// Each of them does.
    fn are_changed(&mut self) {
        self.views.values_mut().for_each(|view| view.changed = true);
    }

    /// What the window shows that has the tab.
    fn view(&self, tab: TabId) -> Option<&View> {
        self.views.get(&self.tabs.of(tab)?)
    }

    fn view_mut(&mut self, tab: TabId) -> Option<&mut View> {
        self.views.get_mut(&self.tabs.of(tab)?)
    }

    /// The window that has this page of the browser's own.
    fn owner(&self, page: solving::PageId) -> Option<BrowserId> {
        let own = self.views.iter().find(|(_, view)| view.own(page).is_some());
        own.map(|(at, _)| *at)
    }

    /// Asks for the document of a navigation that began in a tab: by the person, or by its page. One that came of a form's body is asked for by that
    /// again once the person says so.
    fn load(
        &mut self,
        tab: TabId,
        entry: Entry,
        cache_mode: CacheMode,
        (navigation, whose): (NavigationId, Whose),
        form: Option<Form>,
    ) {
        self.is_changed(tab);
        let is_seen = self.tabs.is_active(tab);
        if let Some(view) = self.view_mut(tab).filter(|_| is_seen) {
            view.under = Under::nothing();
        }
        let of = &mut self.tabs[tab];
        of.loads.clone_from(&entry.address);
        of.is_anew = cache_mode == CacheMode::Reload;
        of.editing = None;
        of.refused = None;
        let (kept, is_again) = (entry.form.clone(), form.is_none());
        let load = Load {
            form: form.or_else(|| kept.as_deref().cloned()),
            entry,
            cache_mode,
            navigation,
            whose,
        };
        if kept.is_some() && is_again {
            // The page puts no box in the place of one that the person has before them, and none in the way of what they do.
            let of = &self.tabs[tab];
            let is_kept = whose != Whose::Person && (of.dialog.is_some() || of.leaving.is_some());
            if self.views.is_empty() || is_kept {
                return self.tabs[tab].history.stop();
            }
            self.closes_dialog(tab);
            self.tabs[tab].resends = Some(load);
            let shown = page_dialog::sends_again();
            return self.shows_dialog(tab, PageDialog::of(shown, By::Resend));
        }
        self.leaves_page_for(tab, Why::Loads(Box::new(load)), whose == Whose::Person);
    }

    /// The page of the tab, where there is one, is to be left. Its documents are asked first whether they want the person to be asked.
    fn leaves_page_for(&mut self, tab: TabId, why: Why, is_person: bool) {
        let of = &mut self.tabs[tab];
        let is_closed = |of: &PageLeave| !matches!(of.why, Why::Loads(_));
        if !is_person && of.leaving.as_ref().is_some_and(is_closed) {
            // The person is about to close it.
            return of.history.stop();
        }
        // Who is asked, and does as much again, has said it.
        let before = of.leaving.take();
        let is_said = is_person && before.is_some_and(|of| of.is_asked);
        of.dialog.take_if(|of| of.by == By::Leave);
        if is_person {
            self.closes_dialog(tab);
        }
        let waits = match is_said {
            true => BTreeSet::new(),
            false => self.solving.asks_to_leave(self.tabs[tab].window),
        };
        if waits.is_empty() {
            return self.may_go(tab, why);
        }
        self.tabs[tab].leaving = Some(PageLeave::new(why, waits, Instant::now()));
    }

    /// Nothing keeps the page of the tab.
    fn may_go(&mut self, tab: TabId, why: Why) {
        match why {
            Why::Loads(load) => self.begins(tab, *load),
            Why::TabCloses => self.closed(tab),
            Why::WindowCloses => {
                if let Some(at) = self.tabs.of(tab) {
                    self.window_may_go(at);
                }
            }
        }
    }

    /// The window closes once no page of it has said that the person is to be asked.
    fn window_may_go(&mut self, at: BrowserId) {
        let waits = |(id, of): (TabId, &Tab)| {
            let own = of.leaving.as_ref().filter(|of| of.why.is_window());
            own.map(|of| (id, of.is_asked))
        };
        let waits: Vec<_> = self.tabs.strip(at).all().filter_map(waits).collect();
        if waits.is_empty() {
            return self.window_goes(at);
        }
        if let Some((tab, _)) = waits.into_iter().find(|(_, is_asked)| *is_asked) {
            self.selects(tab);
        }
    }

    /// The person closes the window, with each page that is in it. Whoever does it again is not asked once more.
    fn window_closes(&mut self, at: BrowserId) {
        let is_again = |(_, of): (TabId, &Tab)| {
            let own = of.leaving.as_ref();
            own.is_some_and(|of| of.why.is_window())
        };
        if self.views.is_empty() || self.tabs.strip(at).all().any(is_again) {
            return self.window_goes(at);
        }
        let all: Vec<TabId> = self.tabs.strip(at).ids().collect();
        for tab in all {
            let waits = self.solving.asks_to_leave(self.tabs[tab].window);
            if !waits.is_empty() {
                self.closes_dialog(tab);
                let own = PageLeave::new(Why::WindowCloses, waits, Instant::now());
                self.tabs[tab].leaving = Some(own);
            }
        }
        self.window_may_go(at);
    }

    /// The window goes with its tabs, and with the last one the session.
    fn window_goes(&mut self, at: BrowserId) {
        let Some(mut strip) = self.tabs.closes(at) else {
            self.is_over = true;
            return;
        };
        let front = strip.active();
        let (mut active, mut tabs) = (0, Vec::new());
        let all: Vec<TabId> = strip.ids().collect();
        for (place, tab) in all.into_iter().enumerate() {
            self.drops_next(tab);
            let of = &mut strip[tab];
            let (solved, window) = (of.solved, of.window);
            if tab == front {
                active = tabs.len();
            }
            tabs.extend(of.as_closed(place));
            if let Some(root) = solved {
                self.leaves_page(root, false);
            }
            self.solving.closes(window);
            self.zone.isolation.cuts(tab);
        }
        self.remembers(at, tabs, active);
        self.view_goes(at);
        self.kept.changes(Instant::now());
        let front = self.tabs.active(self.tabs.front());
        self.solving.comes_to_front(self.tabs[front].window);
    }

    /// A document said whether it wants the person to be asked before it goes, or is gone.
    fn may_leave(&mut self, root: solving::Root, asks: bool) {
        // One that is gone is in no tab any more.
        let waits = |of: &Tab| of.leaving.as_ref().is_some_and(|of| of.waits_for(root));
        let found = self
            .tabs
            .all()
            .find(|(_, of)| waits(of))
            .map(|(tab, _)| tab);
        let Some(tab) = found else {
            return;
        };
        let of = self.tabs[tab].leaving.as_mut().expect("just seen");
        match of.said(root, asks && !self.views.is_empty()) {
            page_leave::Then::Waits => {}
            page_leave::Then::Goes => {
                let of = self.tabs[tab].leaving.take().expect("just seen");
                self.may_go(tab, of.why);
            }
            page_leave::Then::Asks => {
                let (shown, is_pages) = (
                    of.why.shown(),
                    matches!(&of.why, Why::Loads(load) if load.whose != Whose::Person),
                );
                self.closes_dialog(tab);
                if !is_pages {
                    self.selects(tab);
                }
                self.shows_dialog(tab, PageDialog::of(shown, By::Leave));
            }
        }
    }

    /// Leaves what did not say in time whether it may be left. When the next one is due.
    fn leaves_due(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let due = |of: &Tab| of.leaving.as_ref().and_then(PageLeave::due);
        let is_due = |(id, of): (TabId, &Tab)| due(of).is_some_and(|due| due <= now).then_some(id);
        let late: Vec<TabId> = self.tabs.all().filter_map(is_due).collect();
        for tab in late {
            if let Some(of) = self.tabs.get_mut(tab).and_then(|of| of.leaving.take()) {
                self.may_go(tab, of.why);
            }
        }
        self.tabs.all().filter_map(|(_, of)| due(of)).min()
    }

    /// The person stays on the page.
    fn stays(&mut self, tab: TabId) {
        let Some(own) = self.tabs[tab].leaving.take() else {
            return;
        };
        match own.why {
            Why::Loads(_) => self.tabs[tab].history.stop(),
            Why::TabCloses => {}
            Why::WindowCloses => {
                let at = self.tabs.of(tab).expect("just seen");
                let all: Vec<TabId> = self.tabs.strip(at).ids().collect();
                for tab in all {
                    let of = &mut self.tabs[tab];
                    if of.leaving.take_if(|of| of.why.is_window()).is_some() {
                        of.dialog.take_if(|of| of.by == By::Leave);
                    }
                }
                let view = self.views.get(&at).expect("the person was asked in it");
                view.link.quit.stays();
            }
        }
        self.is_changed(tab);
    }

    /// Asks for the document of a navigation.
    fn begins(&mut self, tab: TabId, load: Load) {
        let Load {
            entry,
            cache_mode,
            navigation,
            whose,
            form,
        } = load;
        if !self.tabs[tab].history.is_ongoing(navigation) {
            return;
        }
        let travels = self.tabs[tab].travels.take();
        let travels = travels.filter(|(of, _)| *of == navigation).map(|of| of.1);
        let persons = Travels {
            tab,
            is_its: false,
            opener: None,
            is_of_link: false,
        };
        let travels = Travels {
            opener: self.solving.opener_site(self.tabs[tab].window),
            ..travels.unwrap_or(persons)
        };
        let request = visit::request(To {
            address: &entry.address,
            travels: Some(travels),
            cache_mode,
            by: entry.by.as_ref(),
            way: entry.way.clone(),
            is_attack: entry.is_attack,
            whose,
            form,
        });
        let fetch = self.zone.begin(&mut self.net, request, None);
        let then = Then::Seed {
            tab,
            entry,
            navigation,
        };
        self.waiting.insert(fetch, then);
    }

    /// The head of a navigation's response came, or why there is none. One whose type its body tells waits for the first bytes of that.
    fn responds(&mut self, tab: TabId, entry: Entry, navigation: NavigationId, outcome: Outcome) {
        let response = visit::response(&entry.address, outcome);
        match response {
            Ok(response) if response.stream.is_some() && type_is_inside(&response.headers) => {
                let send = response.stream.expect("just seen");
                let head = Head {
                    tab,
                    entry,
                    navigation,
                    response,
                };
                self.heads.insert(send, head);
            }
            Ok(response) => self.loaded(tab, entry, navigation, Ok(response)),
            Err(Missing::Error(why)) => self.loaded(tab, entry, navigation, Err(why)),
            Err(Missing::Walled(of)) => self.is_stopped(tab, navigation, *of),
            Err(Missing::Form(held)) => self.asks_for_form(tab, entry, navigation, held),
        }
    }

    /// The person is asked whether a form goes out in the clear. With no window there is nobody to say so.
    fn asks_for_form(
        &mut self,
        tab: TabId,
        entry: Entry,
        navigation: NavigationId,
        held: Box<Held>,
    ) {
        let own = self.tabs.get_mut(tab);
        let Some(own) = own.filter(|own| own.history.is_ongoing(navigation)) else {
            return;
        };
        if self.views.is_empty() || own.dialog.is_some() || own.leaving.is_some() {
            own.history.stop();
            return self.is_changed(tab);
        }
        let shown = page_dialog::sends_plainly(held.address());
        own.held = Some((held, entry, navigation));
        self.shows_dialog(tab, PageDialog::of(shown, By::Form));
    }

    /// `isolation` stopped a navigation of the tab, whose page stays where it is. A box of the browser's own says so in place of it: where the person
    /// is, or where they come to the tab. A page has it come up again only once they did something in it since.
    fn is_stopped(&mut self, tab: TabId, navigation: NavigationId, of: Stopped) {
        let Some(own) = self.tabs.get_mut(tab) else {
            return;
        };
        if !own.history.is_ongoing(navigation) {
            return;
        }
        let is_pages = own.history.is_from_page();
        own.history.stop();
        let (page, last) = (own.solved.map(|root| root.0), own.told_at_wall);
        let has_box = own.dialog.is_some() || own.leaving.is_some();
        self.is_changed(tab);
        let acted = page.and_then(|page| self.solving.active_since(page));
        let is_again = is_pages && last.is_some_and(|last| acted.is_none_or(|at| at < last));
        if self.views.is_empty() || has_box || is_again {
            return;
        }
        self.tabs[tab].told_at_wall = Some(Instant::now());
        if of.is_locked {
            let site = site::host(&of.to).expect("a server of it was to be asked");
            self.asks_password(tab, Locks::Opens, site.to_owned(), "");
            let own = &mut self.tabs[tab].dialog;
            own.as_mut().expect("it was just shown").stopped = Some(of);
            return;
        }
        let mut dialog = PageDialog::of(page_dialog::stopped(&of), By::Stopped);
        dialog.stopped = Some(of);
        self.shows_dialog(tab, dialog);
    }

    /// The person had a site be isolated: what of its open documents a stranger led to is none that it may have, and others may have a hold on the rest or
    /// show them in a frame. All of these begin anew, where they came by a stranger at their first page. Its workers end, which may have ports of others
    /// and begin again for whoever of the site asks next.
    fn begins_anew(&mut self, site: &Site) {
        for at in self.solving.ends_workers_of(site) {
            self.loses(&at);
        }
        self.acts_of_workers();
        for tab in self.tabs.tabs() {
            let own = &self.tabs[tab];
            let Some(stands) = own.stands.as_ref().filter(|_| own.solved.is_some()) else {
                continue;
            };
            let is_its = Site::of_origin(&stands.origin) == *site;
            let is_shown = || self.solving.sites_in(own.window).contains(site);
            let entry = own.history.entries().map(|(all, at)| &all[at]);
            let Some(entry) = entry.filter(|_| is_its || is_shown()) else {
                continue;
            };
            let to = Url::parse(&entry.address, None);
            let stopped = to.and_then(|to| self.zone.isolation.stops(&entry.came_by(), &to));
            match stopped.filter(|_| !entry.is_attack) {
                Some(of) => self.navigate(tab, &of.first_page()),
                None => self.reloads(tab, CacheMode::NoCache),
            }
        }
    }

    /// Does so once the box is closed in which the person says such things.
    fn walls_go_on(&mut self) {
        let is_open =
            |(_, of): (TabId, &Tab)| of.dialog.as_ref().is_some_and(|of| of.by == By::Site);
        if self.walled.is_empty() || self.tabs.all().any(is_open) {
            return;
        }
        for site in std::mem::take(&mut self.walled) {
            self.begins_anew(&site);
        }
    }

    /// The box about the site of a tab's page, as it is now. `row`: the one that the keys are at.
    fn site_box(&self, tab: TabId, row: usize) -> Option<page_dialog::Shown> {
        let (origin, site) = (self.site_of(tab)?, self.own_site(tab)?);
        let host = Session::site_host(&origin);
        let keeps = self.site_data.as_ref().and_then(|of| of.of_site(&host));
        let about = site_box::About {
            origin: &origin,
            site: &site,
            may: &|what| self.permissions.of(&origin, what, history_store::now()),
            is_isolated: self.zone.isolation.has(&site),
            is_protected: self.zone.protected.has(&host),
            is_solved: !self.switch.has(&host),
            is_solver_on: self.switch.is_on(),
            marker: self.markers.of(&origin),
            keeps: (&host, keeps.as_deref()),
            asks: self.removal.asks(tab, &host),
        };
        Some(about.shown(row))
    }

    /// The name by which the stores have the site of an origin.
    fn site_host(origin: &PermittedOrigin) -> String {
        let url = Url::parse(&origin.to_string(), None).expect("an origin is an address");
        let host = site::host(&url).expect("the person can name its origin");
        host.to_owned()
    }

    /// The person has a look at what holds for the site of the page before them.
    fn shows_site(&mut self, tab: TabId) {
        let of = &self.tabs[tab];
        if of.solved.is_none() || of.dialog.is_some() || of.leaving.is_some() {
            return;
        }
        self.removal.ends();
        let Some(shown) = self.site_box(tab, 0) else {
            return;
        };
        let mut dialog = PageDialog::of(shown, By::Site);
        dialog.origin = self.site_of(tab);
        self.listing = Some(self.sites.lists());
        self.shows_dialog(tab, dialog);
    }

    /// The person presses this row of that box.
    fn turns_site_row(&mut self, tab: TabId, place: usize) {
        let (Some(origin), Some(site)) = (self.site_of(tab), self.own_site(tab)) else {
            return;
        };
        let is_protected = self.zone.protected.has(&Session::site_host(&origin));
        let is_said = |what| self.permits_one(&origin, what) != Permitted::Asks;
        let rows = site_box::rows(is_protected, &is_said);
        let Some(row) = rows.get(place).copied() else {
            return;
        };
        let dialog = self.tabs[tab].dialog.as_mut();
        if let Some(rows) = dialog.and_then(|of| of.shown.rows.as_mut()) {
            rows.at = place;
        }
        self.is_changed(tab);
        if row != SiteRow::Keeps {
            self.removal.ends();
        }
        match row {
            SiteRow::May(what) => {
                let now = history_store::now();
                match self.permissions.of(&origin, what, now) {
                    Permitted::Asks => self.permissions.ended(&origin, what, Ended::Blocked, now),
                    Permitted::Allowed | Permitted::Blocked => {
                        self.permissions.forgets(&origin, what);
                    }
                }
                self.is_permitted_anew(&origin);
            }
            SiteRow::Isolated => {
                let was_on = self.zone.isolation.has(&site);
                self.zone.isolation.isolates(&site, !was_on);
                self.walled.retain(|of| *of != site);
                self.walled.extend((!was_on).then_some(site));
            }
            SiteRow::Solved => {
                let host = Session::site_host(&origin);
                let is_on = self.switch.has(&host);
                self.switch.turns_site(&host, is_on);
                self.is_switched();
            }
            // It is written in its place at the address.
            SiteRow::Marker => {
                self.closes_dialog(tab);
                self.marks(tab);
            }
            SiteRow::Protected | SiteRow::LocksNow => self.turns_lock(tab, row, is_protected),
            SiteRow::Keeps => self.presses_remove(tab, &Session::site_host(&origin)),
        }
    }

    /// The person goes on to this address from what `isolation` stopped. Whatever had a hold on the tab finds it closed from now on, before anything is
    /// asked for, and its page is left.
    fn begins_apart(&mut self, tab: TabId, address: &str) {
        self.unload(tab);
        let of = &mut self.tabs[tab];
        of.window = self.solving.parts(of.window);
        self.navigate(tab, address);
    }

    /// The site of the document that stands in the tab.
    fn own_site(&self, tab: TabId) -> Option<Site> {
        let stands = self.tabs[tab].stands.as_ref()?;
        Some(Site::of_origin(&stands.origin))
    }

    /// The site that the tab came from, where a script of it opened that and has a hold on it still: see `Wall::popups`.
    fn is_popup_of(&self, tab: TabId) -> Option<&Site> {
        let site = self.zone.isolation.came_from(tab)?;
        let opener = self.solving.opener_site(self.tabs[tab].window);
        (opener.as_ref() == Some(site)).then_some(site)
    }

    /// See `Wall::popups`.
    fn popups(&self) -> Vec<(WindowId, Site)> {
        let site = |(id, of): (TabId, &Tab)| Some((of.window, self.is_popup_of(id)?.clone()));
        self.tabs.all().filter_map(site).collect()
    }

    /// A document has this tab go to an address of this site: what `isolation` has to know of that.
    fn travels(&mut self, tab: TabId, by: Root, (to, is_of_link): (&Site, bool)) -> Travels {
        let mut of = Travels {
            tab,
            is_its: false,
            opener: None,
            is_of_link,
        };
        let Some(site) = self.solving.own_site(by.0) else {
            return of;
        };
        let is_there = self.tab_of(by) == Some(tab) && self.own_site(tab).as_ref() == Some(&site);
        let wall = &mut self.zone.isolation;
        match wall.has(&site) {
            true if site == *to => {}
            true if !is_of_link => {
                wall.leads_out(tab, site);
                self.tabs[tab].led_out = None;
            }
            false if is_there => of.is_its = true,
            // One that is led from elsewhere, or out by a link, came from nowhere.
            _ => wall.cuts(tab),
        }
        of
    }

    /// This came of the body of such a one. Whether it is one.
    fn hear_head(&mut self, send: u64, event: &FromStream) -> bool {
        let Some(mut head) = self.heads.remove(&send) else {
            return false;
        };
        let of = &mut head.response;
        match event {
            FromStream::Bytes(bytes) => {
                of.body.extend_from_slice(bytes);
                (self.zone).stream_taken(&mut self.net, send, bytes.len());
            }
            // What came of one that was cut off is there: Chrome shows as much.
            FromStream::Ended(length) => {
                (of.stream, of.length) = (None, length.clone().unwrap_or_default());
            }
        }
        if of.stream.is_some() && of.body.len() < mime_sniff::HEADER {
            self.heads.insert(send, head);
            return true;
        }
        of.computed_type = computed_type(&of.headers, &of.body);
        self.loaded(head.tab, head.entry, head.navigation, Ok(head.response));
        true
    }

    /// HTML §7.4.2.5 Aborting navigation: what was asked for by one that was stopped, that another took the place of, or whose tab is gone,
    /// is given up.
    fn aborts(&mut self) {
        let is_over = |tabs: &BrowserList<Tab>, tab: TabId, navigation| {
            let mut all = tabs.all();
            !all.any(|(id, of)| id == tab && of.history.is_ongoing(navigation))
        };
        let is_left = |then: &Then| match then {
            Then::Seed {
                tab, navigation, ..
            } => is_over(&self.tabs, *tab, *navigation),
            _ => false,
        };
        let left = self.waiting.extract_if(.., |_, then| is_left(then));
        for (fetch, _) in left {
            self.zone.cancel(&mut self.net, fetch);
        }
        let left = |head: &Head| is_over(&self.tabs, head.tab, head.navigation);
        for (send, _) in self.heads.extract_if(.., |_, head| left(head)) {
            self.zone.drop_stream(&mut self.net, send);
        }
    }

    /// Nobody wants what is still to come of a body.
    fn lets_go(&mut self, stream: Option<u64>) {
        if let Some(send) = stream {
            self.zone.drop_stream(&mut self.net, send);
        }
    }

    /// The document of a navigation is there, or why there is none. One that another navigation replaced is no page any more (HTML
    /// §7.4.2.5 Aborting navigation).
    fn loaded(
        &mut self,
        tab: TabId,
        mut entry: Entry,
        navigation: NavigationId,
        response: Result<Response, String>,
    ) {
        let of = self.tabs.get_mut(tab);
        let Some(of) = of.filter(|of| of.history.is_ongoing(navigation)) else {
            return self.lets_go(response.ok().and_then(|response| response.stream));
        };
        let from = of.solved.filter(|_| of.history.is_from_page());
        let from = from.map(|(page, _)| page);
        self.is_changed(tab);
        let response = match response {
            Ok(response) if visit::is_file(&response) => match response.status {
                200..300 => return self.keeps_navigation(tab, response),
                status => {
                    self.lets_go(response.stream);
                    let address = &entry.address;
                    Err(format!(
                        "{address} answered with the status {status} and no page"
                    ))
                }
            },
            response => response,
        };
        if let Ok(of) = &response {
            // What came back is as if the site had led there itself.
            let to = of.url_list.last().and_then(|to| Url::parse(to, None));
            entry.way = match (of.came_back.map(usize::from), &to) {
                (Some(at), Some(to)) if at == of.sent_on.len() => [Site::of_url(to)].into(),
                (Some(at), _) => isolation::way(&[], &of.sent_on[at..]),
                _ => isolation::way(&entry.came_by(), &of.sent_on),
            };
            // The person may have isolated it since it was asked for.
            let stopped = to.and_then(|to| self.zone.isolation.stops(&entry.way, &to));
            if let Some(stopped) = stopped.filter(|_| !entry.is_attack) {
                self.lets_go(of.stream);
                return self.is_stopped(tab, navigation, stopped);
            }
        }
        let stream = response.as_ref().ok().and_then(|of| of.stream);
        let is_posted = response.as_ref().is_ok_and(|of| of.is_posted);
        let opaque = self.zone.opaque();
        let how = self.tabs[tab].history.how();
        let is_new = how == NavigationType::Navigates;
        let is_back = how == NavigationType::Traverses;
        match response.map(|response| visit::document(&entry.address, response, how, opaque)) {
            Ok(None) => {
                self.tabs[tab].history.stop();
                self.lets_go(stream);
            }
            Ok(Some(document)) => {
                let before = self.tabs[tab].solved;
                self.unload(tab);
                self.stands(tab, &document, navigation);
                // A redirect leads to an address that the state was not made for.
                if document.record.url() != entry.address {
                    entry.state = Arc::default();
                    entry.address = document.record.url().to_owned();
                }
                if !is_posted {
                    entry.form = None;
                }
                let state = entry.state.clone();
                if is_new && !entry.is_attack {
                    self.visits(tab, &entry.address, entry.is_typed);
                }
                let of = &mut self.tabs[tab];
                of.history.finalize(entry);
                let places = match is_back {
                    true => of.history.target(0).map(|of| of.1).unwrap_or_default(),
                    false => BTreeMap::new(),
                };
                self.solving.stays_at(of.window, places);
                self.history_is(tab, None);
                let next = Follows {
                    tab,
                    document,
                    state,
                    from,
                    behind: before.map(|(page, _)| page),
                };
                self.comes_next(next);
            }
            Err(why) => {
                self.unload(tab);
                eprintln!(
                    "[host] @ERRORDOCUMENT {}",
                    json_object!("url": &entry.address, "why": &why)
                );
                let of = &mut self.tabs[tab];
                of.history.finalize(entry);
                of.page = Page::Failed(why);
            }
        }
    }

    /// The document begins once the one before it in the tab has heard that it goes, where that is of the same site: what it writes then is there for this
    /// one, as in Chrome, where one renderer has both.
    fn comes_next(&mut self, next: Follows) {
        let site = Site::of_origin(next.document.record.origin());
        let waits = next
            .behind
            .filter(|page| self.solving.is_hiding(Some(*page)));
        let of = waits.and_then(|page| self.solving.hidden(page));
        let is_behind = of.is_some_and(|of| of.site == site);
        // Its items are asked for at once.
        let has_items = self.has_items(&next.document.record, &site);
        match is_behind || !has_items {
            true => self.next.push(next),
            false => self.solve(next.tab, next.document, &next.state, next.from),
        }
    }

    /// Whether what the document's site keeps of local storage is there for it, which is asked for where it is not.
    fn has_items(&mut self, document: &DocumentRecord, top_level_site: &Site) -> bool {
        let key = Session::storage_key(document, top_level_site);
        key.is_none_or(|key| self.local.has(&key))
    }

    /// Begins those that nothing holds any more.
    fn begins_next(&mut self) {
        for next in std::mem::take(&mut self.next) {
            self.comes_next(next);
        }
        for framed in std::mem::take(&mut self.framed) {
            self.frames(framed);
        }
    }

    /// This came of the body of one that waits so. Whether it did.
    fn hear_next(&mut self, send: u64, event: &FromStream) -> bool {
        let tabs = self.next.iter_mut().map(|of| &mut of.document);
        let frames = self.framed.iter_mut().map(|of| &mut of.document);
        let Some(document) = tabs.chain(frames).find(|of| of.stream == Some(send)) else {
            return false;
        };
        match event {
            FromStream::Bytes(bytes) => {
                document.body.extend_from_slice(bytes);
                (self.zone).stream_taken(&mut self.net, send, bytes.len());
            }
            FromStream::Ended(length) => {
                let length = length.clone().unwrap_or_default();
                (document.stream, document.length) = (None, length);
            }
        }
        true
    }

    /// The tab has use for none that waits so any more.
    fn drops_next(&mut self, tab: TabId) {
        let gone: Vec<Follows> = self.next.extract_if(.., |of| of.tab == tab).collect();
        for next in gone {
            self.lets_go(next.document.stream);
        }
    }

    /// The tab shows this document from now on: it may leave the tabs that it could reach, and its window its name.
    fn stands(&mut self, tab: TabId, document: &visit::Document, navigation: NavigationId) {
        let of = &mut self.tabs[tab];
        let (policy, origin) = (document.opener_policy, document.record.origin());
        let stands = Stands {
            policy,
            origin: origin.clone(),
            is_initial: false,
        };
        of.marking.take_if(|of| {
            let new = PermittedOrigin::of(&stands.origin);
            new.as_ref() != Some(&of.origin)
        });
        let was = of.stands.replace(stands);
        let (window, named_by) = (of.window, of.named_by.take());
        // Nobody has a hold on the window of a site that is isolated from them, nor it on theirs, but for a popup that came from there.
        let (site, wall) = (Site::of_origin(origin), &self.zone.isolation);
        let of_site = |of: &Stands| Site::of_origin(&of.origin);
        let came_from = self.is_popup_of(tab);
        let is_stranger = |of: &Stands| {
            let other = of_site(of);
            !wall.holds(&other, &site) && came_from != Some(&other)
        };
        let has_strangers = |(id, of): (TabId, &Tab)| {
            self.solving.is_beside(window, of.window)
                && of.stands.as_ref().is_some_and(is_stranger)
                && self.is_popup_of(id) != Some(&site)
        };
        let is_apart = came_from != Some(&site) && was.as_ref().is_some_and(is_stranger)
            || self.tabs.all().any(has_strangers);
        let is_kept = !is_apart
            && match &was {
                Some(was) => was.is_initial || was.origin == *origin,
                None => named_by.is_none_or(|by| wall.holds(&by, &site)),
            };
        let to = (policy, origin);
        let parts = |was| opener_policy::parts(&was, &document.sent_on, to, is_apart);
        let has_parted = was.is_some_and(parts);
        let of = &mut self.tabs[tab];
        if has_parted {
            of.window = self.solving.parts(window);
        }
        self.solving.name(of.window, is_kept);
        let is_home = self.zone.isolation.came_from(tab) == Some(&site);
        if is_home && self.is_popup_of(tab).is_none() {
            self.zone.isolation.cuts(tab);
        }
        let of = &mut self.tabs[tab];
        match self.zone.isolation.came_from(tab) {
            Some(_) => _ = of.led_out.get_or_insert(navigation),
            None => of.led_out = None,
        }
    }

    /// A navigation led to a file, and the page that stands there stays. A page that nobody did anything with has the person keep one.
    fn keeps_navigation(&mut self, tab: TabId, response: Response) {
        let at = self.tabs.of(tab);
        let count = at.map_or(0, |at| self.tabs.strip(at).ids().count());
        let of = &mut self.tabs[tab];
        let (page, is_pages) = (of.solved, of.history.is_from_page());
        of.history.stop();
        let is_empty = of.history.current_url().is_none();
        match page.filter(|_| is_pages) {
            Some((page, _)) if !self.may_keep(page, &response.url_list[0]) => {
                self.lets_go(response.stream);
            }
            _ => self.keeps(response, "", self.sites_of(page.map(|(page, _)| page))),
        }
        // A window that a page opened for it shows nothing else.
        if is_pages && is_empty && count > 1 {
            self.closed(tab);
        }
    }

    /// A link says that what it leads to is to be kept: HTML §4.6.6, "download the hyperlink". It speaks as the document, and as Chrome 159 for no
    /// person.
    fn keeps_link(
        &mut self,
        page: solving::PageId,
        to: &Target,
        suggested: &str,
        document: DocumentRecord,
    ) {
        let address = to.address.to_string();
        if !document.sandbox.may_download() || !self.may_keep(page, &address) {
            return;
        }
        if let Some((kind, body)) = data_url::read(&address) {
            let url = Url::parse(&address, None).expect("a renderer said it");
            let name = download_name::of(
                &Asked {
                    url: &url,
                    disposition: None,
                    suggested,
                    kind: essence(&kind),
                },
                cfg!(windows),
            );
            self.are_changed();
            let of = (&name[..], self.sites_of(Some(page)));
            return (self.downloads).begins(of, Some(body.len() as u64), body, From::Nobody);
        }
        let url = Url::parse(&address, None);
        let url = url.filter(|url| matches!(url.scheme(), "http" | "https"));
        let Some(url_origin) = url.map(|url| origin_of_url(&url)) else {
            return;
        };
        let policy = ReferrerPolicy::named(&to.policy).unwrap_or(document.referrer_policy);
        let origin = document.origin().clone();
        let by = DocumentRecord {
            referrer_policy: policy,
            ..document
        };
        let is_own = url_origin == origin;
        let request = visit::file(&address, &by, is_own);
        let fetch = self.zone.begin(&mut self.net, request, None);
        let then = Then::File {
            address,
            suggested: suggested.to_owned(),
            origin,
            sites: self.sites_of(Some(page)),
        };
        self.waiting.insert(fetch, then);
    }

    /// This came of such a link. What it calls the file counts where that is of its own origin.
    fn keeps_answer(
        &mut self,
        (address, sites): (&str, Vec<String>),
        (suggested, origin): (&str, &Origin),
        outcome: Outcome,
    ) {
        self.are_changed();
        let why = match visit::response(address, outcome) {
            Ok(response) if (200..300).contains(&response.status) && response.status != 204 => {
                let url = response.url_list.last().expect("a response has an address");
                let is_own = origin_of_url(&Url::parse(url, None).expect("the zone asked for it"))
                    == *origin;
                return self.keeps(response, if is_own { suggested } else { "" }, sites);
            }
            Ok(response) => {
                self.lets_go(response.stream);
                format!("the server answered with the status {}", response.status)
            }
            Err(Missing::Error(why)) => why,
            Err(Missing::Form(_)) => unreachable!("a link sends no form"),
            Err(Missing::Walled(_)) => {
                "another site asked for it, and you isolated this one".to_owned()
            }
        };
        self.downloads.fails((address, sites), &why);
    }

    /// The hosts of the sites of a page: its own, and that of the page around it.
    fn sites_of(&self, page: Option<solving::PageId>) -> Vec<String> {
        let page = page.map(|page| (page, solving::DOCUMENT));
        let own = page.and_then(|(page, _)| self.solving.own_site(page));
        let around = page.and_then(|root| self.solving.site(root));
        let all = own.into_iter().chain(around);
        all.filter_map(|of| of.host().map(str::to_owned)).collect()
    }

    /// `sites`: those of the page that it is kept from.
    fn keeps(&mut self, response: Response, suggested: &str, mut sites: Vec<String>) {
        let url = response.url_list.last().expect("a response has an address");
        let url = Url::parse(url, None).expect("the zone asked for it");
        let disposition = get(&response.headers, "Content-Disposition");
        let asked = Asked {
            url: &url,
            disposition: disposition.as_deref(),
            suggested,
            kind: essence(&response.computed_type),
        };
        let name = download_name::of(&asked, cfg!(windows));
        // What is counted is behind the content codings.
        let whole = get(&response.headers, "Content-Length");
        let whole = whole.filter(|_| get(&response.headers, "Content-Encoding").is_none());
        let whole = whole.and_then(|of| String::from_utf8(of).ok()?.trim().parse().ok());
        eprintln!(
            "[host] @DOWNLOAD {}",
            json_object!("url": url.as_str(), "name": &name)
        );
        let from = response.stream.map_or(From::Nobody, From::Stream);
        sites.extend(site::host(&url).map(str::to_owned));
        (self.downloads).begins((&name, sites), whole, response.body, from);
        self.are_changed();
    }

    /// Whether the page may have the person keep a file now: once for each time that they did something in it, and once before (Chromium's
    /// DownloadRequestLimiter, which asks them about the next).
    ///
    /// Residual. Not covered: the question whether the page may have more kept. The next diff builds: a box as those of `page_dialog` and the
    /// answer kept by the origin. Absence shows as: a page that offers several files at once, of which the first alone comes.
    fn may_keep(&mut self, page: solving::PageId, address: &str) -> bool {
        let may = !self.views.is_empty() && self.solving.may_keep(page);
        if !may {
            let why = "a file that the person did not ask for";
            eprintln!(
                "[host] @STAYS {}",
                json_object!("address": address, "why": why)
            );
        }
        may
    }

    /// Takes on what the downloads and the pages say of files.
    fn downloads_go_on(&mut self) {
        for (page, response) in self.solving.kept() {
            match self.may_keep(page, &response.url_list[0]) {
                true => self.keeps(response, "", self.sites_of(Some(page))),
                false => self.lets_go(response.stream),
            }
        }
        for (root, piece) in self.solving.saved() {
            let is_new = piece.from == 0;
            if is_new && !self.may_keep(root.0, &piece.address) {
                continue;
            }
            self.are_changed();
            let sites = self.sites_of(Some(root.0));
            self.downloads.saves((root, sites), &piece);
        }
        let protected = &self.zone.protected;
        let Some(wrote) = self.downloads.goes_on(|of| protected.is_locked(of)) else {
            return;
        };
        self.are_changed();
        for (send, wrote) in wrote {
            match wrote {
                Some(bytes) => (self.zone).stream_taken(&mut self.net, send, bytes),
                None => self.zone.drop_stream(&mut self.net, send),
            }
        }
    }

    /// The page that the person had in a tab is another's place now, or the tab is gone. What of it had not left does not leave any more, and
    /// it is solved on.
    fn unload(&mut self, tab: TabId) {
        self.drops_next(tab);
        // Its renderer may have the documents of another tab too.
        self.closes_dialog(tab);
        let of = &mut self.tabs[tab];
        let is_its = of.history.is_from_page();
        of.title.clear();
        of.is_open = false;
        of.page = Page::None;
        of.icon.leaves();
        (of.dialog, of.leaving) = (None, None);
        // Its words were those of the document that goes.
        of.find = None;
        if let Some(root) = of.solved.take() {
            self.leaves_page(root, is_its);
        }
    }

    fn leaves_page(&mut self, root: Root, is_its: bool) {
        for view in self.views.values() {
            (view.link.lets_go)(root);
        }
        if !self.solving.leave(root, is_its) {
            return;
        }
        self.gives_up_of(root.0, false);
    }

    /// HTML §7.5.11 Aborting a document load, which the end of a page's documents comes to: what is on its way has nobody who waits for it.
    /// `may_leave`: what it asked for as it went still does, as Chrome 159 mostly has sent it by then, and is given up behind that.
    fn gives_up_of(&mut self, page: solving::PageId, may_leave: bool) {
        let is_its = |then: &Then| matches!(then, Then::Solving(owed) if owed.is_visits(page) && !owed.is_keepalive());
        let waiting = self.waiting.iter().filter(|(_, then)| is_its(then));
        let mut fetches: BTreeSet<FetchId> = waiting.map(|(fetch, _)| *fetch).collect();
        if !may_leave {
            self.zone.withdraw(&mut self.net, &mut fetches);
        }
        // A WebSocket whose handshake left ends with the others of its page.
        fetches.retain(
            |fetch| matches!(&self.waiting[fetch], Then::Solving(owed) if !owed.is_socket()),
        );
        match may_leave {
            true => {
                let until = Instant::now() + page_leave::HELD;
                self.orphans
                    .extend(fetches.into_iter().map(|fetch| (fetch, until)));
            }
            false => fetches.into_iter().for_each(|fetch| self.gives_up(fetch)),
        }
    }

    /// Gives up what documents asked for that are over: each once the network process has written it, which wakes the pump, or once its time is
    /// over: a server that takes no connection would keep it for ever, and it may wait for a service worker or its moment. When the next one's is.
    fn gives_up_written(&mut self, now: Instant) -> Option<Instant> {
        let mut orphans = std::mem::take(&mut self.orphans);
        orphans.retain(|fetch, _| self.waiting.contains_key(fetch));
        for (fetch, until) in orphans {
            if until > now && self.zone.is_unwritten(|send| self.net.written(send), fetch) {
                self.orphans.insert(fetch, until);
            } else {
                self.gives_up(fetch);
            }
        }
        self.orphans.values().min().copied()
    }

    /// The solver is off for this run.
    pub fn disable_solver(&mut self) {
        self.switch.is_off_for_now();
        self.is_switched();
    }

    /// The solver of each page does no more work than this, in this run.
    pub fn limits_solver(&mut self, most: u64) {
        self.solving.most = Some(most);
    }

    /// The person turns the solver on or off for the browser.
    fn turns_solver(&mut self, is_on: bool) {
        self.switch.turns(is_on);
        self.is_switched();
    }

    /// The switch stands otherwise: what it is off for is solved no further, from this moment on.
    fn is_switched(&mut self) {
        let sites = self.solving.solved_sites();
        let off: Vec<Site> = sites
            .filter(|site| !self.is_solved(site))
            .cloned()
            .collect();
        self.ends_solvers(|site| off.contains(site));
        self.are_changed();
    }

    /// Whether a page is solved that a tab of this site has from now on, or a service worker of it.
    fn is_solved(&self, site: &Site) -> bool {
        self.switch.off(site).is_none()
    }

    /// The pages below a top-level site that `is_off` says are solved no more, those in frames and those of workers too: their solvers end, with what these
    /// asked for. The records stay, and the visits are as they were.
    fn ends_solvers(&mut self, is_off: impl Fn(&Site) -> bool) {
        let gone = self.solving.ends_solvers(is_off);
        let is_solvers =
            |owed: &solving::Owed| owed.visits().is_none() && gone.contains(&owed.page());
        let is_its = |then: &Then| match then {
            Then::Solving(owed) => is_solvers(owed),
            Then::Import(owed, _) => is_solvers(owed),
            _ => false,
        };
        let waiting = self.waiting.iter().filter(|(_, then)| is_its(then));
        let fetches: Vec<FetchId> = waiting.map(|(fetch, _)| *fetch).collect();
        fetches.into_iter().for_each(|fetch| self.gives_up(fetch));
    }

    /// `--disable-popup-blocking`.
    pub fn disable_popup_blocking(&mut self) {
        self.solving.has_tabs = true;
        self.solving.opens_freely = true;
    }

    /// Gives the page that the person has in a tab from now on to a renderer, where it is one that runs code. `from`: the page whose own act
    /// led to it, or that is loaded again.
    fn solve(
        &mut self,
        tab: TabId,
        document: visit::Document,
        state: &[u8],
        from: Option<solving::PageId>,
    ) {
        // MIME Sniffing §4 its essence, before its parameters.
        let essence = document.computed_type.split(';').next().unwrap_or_default();
        let kind = Str::new(essence).filter(|_| Comes::of(essence).is_some());
        let kind = kind.expect("one of another type is a file");
        let url = document.record.url().to_owned();
        let is_served = document.served.is_some();
        // An address that no message holds is one that no server takes.
        if let Some(opens) = self.opens(tab, &document, (kind, state), None) {
            let top_level_site = Site::of_origin(document.record.origin());
            let is_solved = self.is_solved(&top_level_site);
            let page = solving::Page {
                top_level_site,
                document: document.record,
                opens,
                from,
                body: document.body,
                stream: document.stream,
                length: document.length,
                is_anew: self.tabs[tab].is_anew,
                is_for_own_site: document.is_for_own_site,
                is_unstored: document.is_unstored,
                opener_policy: document.opener_policy,
                reached: document.reached,
                is_solved,
            };
            let area = self.view(tab).map_or([0; 2], |view| view.areas[0]);
            let room = platform::commit_room().saturating_sub(RESERVE);
            let window = self.tabs[tab].window;
            let first = page_view::first(area);
            match self.solving.open(&self.pump, window, page, first, room) {
                Ok(root) => {
                    if let Some(fetch) = document.fetch {
                        self.serving.brings(fetch, is_served.then_some(root));
                    }
                    let of = &mut self.tabs[tab];
                    (of.solved, of.is_open) = (Some(root), true);
                }
                Err(why) => crate::refused(&why),
            }
        }
        let is_solved = self.tabs[tab].solved.is_some();
        if !is_solved {
            self.lets_go(document.stream);
        }
        eprintln!(
            "[host] @SOLVING {}",
            json_object!("url": url, "solved": is_solved)
        );
    }

    /// A document for a frame begins in a renderer of its own, or its container shows nothing.
    fn frames(&mut self, framed: Framed) {
        // One waits for the items of its site, and behind one that waits for the same frame.
        let window = |of: &Framed| (of.around.page, of.around.window);
        let is_behind = self.framed.iter().any(|of| window(of) == window(&framed));
        let has_items = self.has_items(&framed.document.record, &framed.top_level_site);
        if is_behind || !has_items {
            return self.framed.push(framed);
        }
        // It finds the entry that came with it.
        self.histories_go_on();
        let essence = framed.document.computed_type.split(';').next();
        let kind = Str::new(essence.unwrap_or_default());
        let (page, request) = (framed.around.page, framed.around.request);
        let (fetch, is_served) = (framed.document.fetch, framed.document.served.is_some());
        let (url, stream) = (
            framed.document.record.url().to_owned(),
            framed.document.stream,
        );
        let opens = kind.and_then(|kind| {
            let tab = self.tab_with(self.solving.tab_at(page, framed.around.window)?)?;
            let origin = framed.document.record.origin();
            let within = Within {
                opens_alone: self.opens_alone(tab, origin),
                ..Within::try_from(&framed).ok()?
            };
            let of = (
                &framed.top_level_site,
                within,
                framed.sized.clone(),
                Str::new(&framed.around.name[..])?,
            );
            let state = framed.state.clone();
            self.opens(tab, &framed.document, (kind, &state), Some(of))
        });
        let room = platform::commit_room().saturating_sub(RESERVE);
        let is_there = opens.and_then(|opens| self.solving.frame(&self.pump, framed, opens, room));
        if let Some(fetch) = fetch {
            self.serving.brings(fetch, is_there.filter(|_| is_served));
        }
        let is_there = is_there.is_some();
        if !is_there {
            self.solving.frame_loads(page, request);
            self.lets_go(stream);
        }
        eprintln!(
            "[host] @FRAME {}",
            json_object!("url": url, "shown": is_there)
        );
    }

    /// The key of an origin's storage: Storage Standard §5 "storage key", in which a document within one of another site has the page's too. An
    /// origin that is no one else's has none.
    fn storage_key(document: &DocumentRecord, top_level_site: &Site) -> Option<String> {
        Session::key_of(document.origin(), document.is_cross_site, top_level_site)
    }

    fn key_of(origin: &Origin, is_cross_site: bool, top_level_site: &Site) -> Option<String> {
        address_of(origin)?;
        let origin = serialized_origin(origin);
        Some(match is_cross_site {
            true => format!("{origin}^{}", top_level_site.key()),
            false => origin,
        })
    }

    /// The document made a SharedWorker, whose worker may be there.
    fn connects(&mut self, by: Root, to: Connects, document: DocumentRecord) {
        let site = self.solving.site(by);
        let key = site.and_then(|site| Session::storage_key(&document, &site));
        let Some(begins) = self.solving.connects(by, to, (document, key)) else {
            return;
        };
        let opens = Session::opens_worker(&begins);
        let room = platform::commit_room().saturating_sub(RESERVE);
        self.solving.begins_worker(&self.pump, begins, opens, room);
    }

    /// What the document finds that a worker's renderer opens with: it is where that is that made the worker.
    ///
    /// Residual. Not covered: `crossOriginIsolated` of a SharedWorker. The next diff builds: the worker's own agent cluster by the policy of its
    /// response. Absence shows as: a worker with `Cross-Origin-Embedder-Policy` that has no SharedArrayBuffer.
    fn opens_worker(begins: &solving::Begins) -> Option<Opens> {
        let mut window = Window::COMMON;
        window.is_hidden = true;
        Some(Opens {
            kind: Str::new("text/html")?,
            browser: browser()?,
            window,
            time: solving::now(),
            policies: begins.of.policies.clone(),
            within: begins.within(),
            stands: Some(begins.of.clone()),
            seed: solving::random(),
            secret: std::array::from_fn(|_| solving::random()),
            ..Opens::at(begins.document.url())?
        })
    }

    /// What the page finds as it opens, from the zone's own stores. `of`: for a document in a frame.
    fn opens(
        &mut self,
        tab: TabId,
        document: &visit::Document,
        (kind, state): (Str<256>, &[u8]),
        of: Option<InFrame<'_>>,
    ) -> Option<Opens> {
        let own = Site::of_origin(document.record.origin());
        let origin = Session::storage_key(&document.record, of.as_ref().map_or(&own, |of| of.0));
        let nothing = || List::new(Vec::new()).expect("nothing is no more than there may be");
        let local = origin.as_ref().map(|origin| self.local.items(origin));
        let session = origin.map(|origin| self.tabs[tab].session.items(&origin));
        let (local, session) = (
            local.unwrap_or_else(nothing),
            session.unwrap_or_else(nothing),
        );
        let site = of.as_ref().map_or(&own, |of| of.0);
        let cookies = self.zone.document_cookies((&document.record, site));
        let (before, behind) = self.tabs[tab].history.around();
        let count = |entries| u32::try_from(entries).expect("entries that are in memory");
        let zoom = self.zooms.factor(document.record.url());
        let window = self.view(tab).and_then(|view| view.window(zoom));
        let told = self.tabs[tab].told.clone();
        let mut window = window.or(told).unwrap_or(Window::COMMON);
        // What a frame asks for the person allows the page.
        let top = match &of {
            Some(_) => self.site_of(tab),
            None => PermittedOrigin::of(document.record.origin()),
        };
        let (within, name) = match of {
            Some((_, within, size, name)) => (Some((within, size)), name),
            None => (None, self.window_name(tab)),
        };
        window.is_hidden = !self.tabs.is_active(tab);
        window.is_popup = self.tabs[tab].is_popup;
        match &within {
            Some((_, (size, zoom, owner))) => {
                (window.page, window.zoom, window.owner) = (size.clone(), *zoom, *owner);
            }
            None => self.tabs[tab].told = Some(window.clone()),
        }
        let policies = document.policies.iter().map(|(is_enforced, header)| {
            Some(Policy {
                is_enforced: *is_enforced,
                header: Str::new(&header[..])?,
            })
        });
        Some(Opens {
            kind,
            referrer: Str::new(&document.referrer[..])?,
            cookies: List::new(cookies.into_iter().map(Str::new).collect::<Option<_>>()?)?,
            local,
            session,
            state: Bytes::new(state)?,
            before: count(before),
            behind: count(behind),
            browser: browser()?,
            window,
            time: solving::now(),
            lead: u32::try_from(document.began.elapsed().as_micros() / 100).unwrap_or(u32::MAX),
            how: document.how.clone(),
            timing: document.timing.clone(),
            refresh: Str::new(&document.refresh[..])?,
            status: document.status.into(),
            policies: List::new(policies.collect::<Option<_>>()?)?,
            permissions: Str::new(&document.permissions[..])?,
            permits: self.permits(top.as_ref()),
            endpoints: Str::new(&document.endpoints[..])?,
            charset: charset(&document.computed_type),
            apart: document.opener_policy != opener_policy::Policy::UnsafeNone,
            isolated: document.is_isolated,
            popups: self.solving.opens_freely,
            name,
            within: within.map(|(within, _)| within),
            served: document.served.as_deref().cloned(),
            seed: solving::random(),
            secret: std::array::from_fn(|_| solving::random()),
            ..Opens::at(document.record.url())?
        })
    }

    fn window_name(&mut self, tab: TabId) -> Str<LONGEST> {
        Str::cut(&self.solving.name(self.tabs[tab].window, true))
    }

    /// Does what the visits did whose moment has come. When the next one's does.
    fn take_acts(&mut self) -> Option<Instant> {
        loop {
            self.histories_go_on();
            match self.solving.next_act(Instant::now()) {
                Ok(act) => self.did(act),
                Err(next) => {
                    self.tells_cookies();
                    return next;
                }
            }
        }
    }

    /// Hands the window the pictures that are due. When the next one is.
    fn take_pictures(&mut self) -> Option<Instant> {
        for root in self.solving.lost() {
            self.may_leave(root, false);
            self.downloads.page_goes(root);
            self.clipboard_reads.is_gone(root);
            let is_its = |of: &PageDialog| match of.by {
                By::Permission(of, _) => of.is_some_and(|of| of.root == root),
                by => by.asker().is_some_and(|of| of.root == root),
            };
            // What asked is gone, and nobody waits for the answer.
            for tab in self.tabs.tabs() {
                let dialog = &mut self.tabs[tab].dialog;
                if dialog.take_if(|of| is_its(of)).is_some() {
                    self.is_changed(tab);
                }
            }
            for view in self.views.values() {
                (view.link.lets_go)(root);
            }
        }
        for (root, number, frame) in self.solving.is_drawn() {
            for view in self.views.values() {
                (view.link.is_drawn)(root, number, frame);
            }
        }
        loop {
            match self.solving.next_picture(Instant::now()) {
                Ok(picture) => match self.shows(&picture) {
                    Some(view) if view.panel_page.own.page() == Some(picture.of.0) => {
                        (view.link.show_panel)(Some(picture));
                    }
                    Some(view) => match view.own_of(picture.of.0) {
                        Some(OwnOf::Text(whose)) => (view.link.show_texts)(whose, Some(picture)),
                        _ => (view.link.show_page)(picture),
                    },
                    // Nobody looks, and the next one may be drawn.
                    None => {
                        let sees = page_view::Sees::nothing(&picture);
                        self.solving.sees(&sees);
                    }
                },
                Err(next) => return next,
            }
        }
    }

    /// Where the page of a picture is seen.
    fn shows(&self, picture: &page_view::Picture) -> Option<&View> {
        match self.owner(picture.of.0) {
            Some(at) => self.views.get(&at),
            None => self.view(self.tab_of(picture.top)?),
        }
    }

    /// The page that the person has before them did something: its own act, which a browser does what it has to with.
    fn did(&mut self, act: solving::Act) {
        let solving::Act {
            page,
            of,
            did,
            document,
        } = act;
        self.sees_hearer();
        if let Some(at) = self.owner(page) {
            return self.own_did(at, page, did);
        }
        if matches!(
            did,
            Did::Posts { .. } | Did::Ports { .. } | Did::Stored { .. }
        ) {
            self.tells_cookies();
        }
        let did = match did {
            Did::Posts { post } => return self.posts(page, post),
            Did::Ports { does } => return self.solving.port_does(page, &does),
            Did::Worker { does } => return self.solving.worker_does(page, does),
            Did::Service { says } => return self.service_says(page, says),
            Did::WorkerEnds => return self.solving.worker_ends((page, of)),
            Did::Loaded => {
                self.serving.is_loaded((page, of));
                Did::Loaded
            }
            // Of the document that one speaks as nobody sees anything.
            _ if self.solving.is_workers(page) => return,
            Did::Connects { to } => return self.connects((page, of), to, document),
            Did::Focuses { window, is_left } => {
                let wall = Wall {
                    popups: self.popups(),
                    isolation: &self.zone.isolation,
                };
                let tab = self.solving.focuses((page, of), (window, is_left), &wall);
                if let Some(tab) = tab.and_then(|tab| self.tab_with(tab)) {
                    let front = self.tabs.front();
                    self.selects(tab);
                    if self.tabs.of(tab) != Some(front)
                        && self.asking().is_none()
                        && let Some(view) = self.view(tab)
                    {
                        (view.link.raise)();
                    }
                }
                return;
            }
            Did::Tabs { window, is_on } => return self.solving.tabs(page, window, is_on),
            Did::Stops => {
                let mut zone = solving::Zone {
                    net: &mut self.net,
                    fetch: &mut self.zone,
                };
                self.solving.is_stopped((page, of), &mut zone);
                let is_tabs = self.solving.around(page, of).is_none();
                if let Some(tab) = self.tab_of((page, of)).filter(|_| is_tabs) {
                    let own = &mut self.tabs[tab];
                    own.is_open = false;
                    if own.history.is_from_page() {
                        own.history.stop();
                    }
                    self.is_changed(tab);
                }
                return;
            }
            Did::LeavesWheel { act } => {
                let by = self.solving.leaves_wheel((page, of), act);
                let tab = self.tab_of((page, of));
                let before = tab.filter(|tab| self.tabs.is_active(*tab));
                match (by, before) {
                    (Some(by), Some(tab)) if by < 0.0 => self.zooms(tab, Zooms::In),
                    (Some(by), Some(tab)) if by > 0.0 => self.zooms(tab, Zooms::Out),
                    _ => {}
                }
                return;
            }
            Did::HadKey { act } => return self.solving.had_key(page, act),
            Did::HadPing { number } => return self.solving.had_ping(page, number),
            Did::FrameSettled { number } => {
                for at in self.tabs.ids() {
                    if let Some(view) = self.views.get_mut(&at) {
                        view.full.has_settled(page, number);
                    }
                    self.tells_full(at);
                }
                return;
            }
            Did::LeavesKey { act } => {
                // It had the keys all the time since, so it stands in the window that the person used last.
                let at = self.tabs.front();
                match self.solving.leaves_key(page, act) {
                    Some((Command::Paste, of)) => self.asks_clipboard(at, of),
                    Some((command, _)) => self.does(at, command),
                    None => says_no_paste("the key that the page left is none that waits"),
                }
                return;
            }
            Did::Closes { window } => {
                let wall = Wall {
                    popups: self.popups(),
                    isolation: &self.zone.isolation,
                };
                if let Some(window) = self.solving.closes_tab((page, of), window, &wall) {
                    self.is_closed(window);
                }
                return;
            }
            Did::Places { bounds } => return self.places((page, of), &bounds),
            Did::Fills { is_on, number } => {
                return self.fills((page, of), (is_on, number), &document);
            }
            Did::Drags { data, area, at } => return self.drags((page, of), data, area, at),
            Did::DragIs { act, effect } => {
                self.solving.drag_is((page, of), act, effect);
                return self.shows_drag();
            }
            Did::DropOpens { act } => return self.opens_fallen((page, of), act),
            Did::Turns { by } => return self.solving.turns(page, of, by),
            Did::Passes {
                act,
                window,
                at,
                enters,
                leaves,
            } => {
                let passed = solving::Passed {
                    act,
                    window,
                    at,
                    enters,
                    leaves,
                };
                return self.solving.passes((page, of), passed);
            }
            Did::Captures { is_held } => return self.solving.captures((page, of), is_held),
            Did::Cursor { name } => return self.points((page, of), &name),
            Did::Copies { clip } => return self.copies((page, of), clip),
            Did::Under { link, title } => return self.is_under((page, of), &link, &title),
            Did::CopiesRows { rows } => return self.copies_rows((page, of), &rows),
            Did::Menu { asked } => return self.opens_menu((page, of), asked),
            Did::Found {
                number,
                count,
                active,
            } => return self.found((page, of), number, [active, count]),
            Did::Picks { picker } => return self.picks((page, of), &picker),
            Did::PickerGone { picker } => {
                if self.solving.picker_gone(page, picker) {
                    self.picks_nothing();
                }
                return;
            }
            Did::Asks {
                number,
                kind,
                said,
                first,
            } => {
                let shown = (&kind, said.to_string(), &first[..]);
                return self.asks((page, of), number, shown, &document);
            }
            Did::Chooses {
                number,
                accept,
                is_several,
            } => {
                let asked = (Accept::of(&accept), is_several);
                return self.asks_files(((page, of), number), asked, &document);
            }
            Did::ReadsClipboard { number } => {
                return self.asks_to_read((page, of), number, &document);
            }
            Did::Saves { .. } => unreachable!("it was kept as it came"),
            Did::MayLeave { asks } => return self.may_leave((page, of), asks),
            Did::Leaves { to } => return self.leaves((page, of), to, document, false),
            did => did,
        };
        if let Some(of) = self.solving.hidden(page) {
            let (tab, site) = (of.tab, of.site.clone());
            return self.hidden_did(page, (tab, &site), did, &document);
        }
        if let Did::Entry {
            address,
            state,
            how,
        } = &did
            && let Some((window, frame)) = self.solving.frame_of((page, of))
            && !frame.is_empty()
        {
            if let Some(tab) = self.tab_with(window) {
                let (address, state, how) = (address.to_string(), state.to_vec(), within(how));
                let history = &mut self.tabs[tab].history;
                history.frame_stands(&frame, address, state, how);
                self.history_is(tab, Some((page, how)));
            }
            return;
        }
        if let Some(around) = self.solving.around(page, of) {
            let (container, request) = (around.page, around.request);
            return self.frame_did((page, of), (container, request), did, &document);
        }
        let Some(tab) = self.tab_of((page, of)) else {
            return;
        };
        match did {
            Did::Title { title } => {
                let of = &mut self.tabs[tab];
                of.title = title.chars().take(LONGEST_TITLE).collect();
                of.history.is_titled(&of.title);
                let address = of.history.current_url().and_then(kept_as);
                if let Some(address) = address
                    && of.budget.has_title(Instant::now())
                {
                    self.visited.is_titled(&address, &of.title);
                }
                self.is_changed(tab);
            }
            Did::ContentLoaded => {}
            Did::Icon { address } => {
                let due = self.tabs[tab].icon.is(address.to_string());
                self.ask_icon(tab, due, &document);
            }
            Did::Loaded => {
                eprintln!("[host] @LOADED {}", json_object!("url": document.url()));
                self.tabs[tab].is_open = false;
                self.tabs[tab].budget.is_loaded(Instant::now());
                self.is_changed(tab);
                let due = self.tabs[tab].icon.loaded();
                self.ask_icon(tab, due, &document);
            }
            Did::Cookie { cookie } => {
                let site = Site::of_origin(document.origin());
                self.sets_cookie(page, (&document, &site), &cookie);
            }
            Did::Stored { area, key, value } => {
                // No other site is around it.
                let site = Site::of_origin(document.origin());
                let origin = Session::storage_key(&document, &site);
                self.stored(
                    (Some(tab), page),
                    (area, key, value),
                    origin,
                    document.url(),
                );
            }
            Did::Entry {
                address,
                state,
                how,
            } => {
                let how = within(&how);
                let address = address.to_string();
                let history = &mut self.tabs[tab].history;
                let is_there = history.stands(address.clone(), state.to_vec(), how);
                if is_there && how == Goes::Pushed && !self.tabs[tab].history.is_attack() {
                    self.visits(tab, &address, false);
                }
                self.history_is(tab, Some((page, how)));
            }
            Did::Reloads => {
                self.solving.asks_to_go(page);
                if let Some((navigation, entry)) = self.tabs[tab].history.reload(false) {
                    let entry = Entry {
                        way: entry.came_by(),
                        by: Some(document),
                        ..entry
                    };
                    let by = (navigation, Whose::Page { is_active: false });
                    self.load(tab, entry, CacheMode::NoCache, by, None);
                }
            }
            Did::Windows { .. }
            | Did::Posts { .. }
            | Did::Ports { .. }
            | Did::Connects { .. }
            | Did::Worker { .. }
            | Did::Leaves { .. }
            | Did::Focuses { .. }
            | Did::Tabs { .. }
            | Did::Passes { .. }
            | Did::Cursor { .. }
            | Did::Under { .. }
            | Did::Copies { .. }
            | Did::CopiesRows { .. }
            | Did::Menu { .. }
            | Did::Found { .. }
            | Did::Picks { .. }
            | Did::PickerGone { .. }
            | Did::Asks { .. }
            | Did::Chooses { .. }
            | Did::ReadsClipboard { .. }
            | Did::Captures { .. }
            | Did::Closes { .. }
            | Did::MayLeave { .. }
            | Did::Saves { .. }
            | Did::Places { .. }
            | Did::Fills { .. }
            | Did::Drags { .. }
            | Did::DragIs { .. }
            | Did::DropOpens { .. }
            | Did::LeavesKey { .. }
            | Did::HadKey { .. }
            | Did::HadPing { .. }
            | Did::FrameSettled { .. }
            | Did::LeavesWheel { .. }
            | Did::Stops
            | Did::FrameStands { .. }
            | Did::Service { .. }
            | Did::WorkerEnds
            | Did::Turns { .. } => unreachable!("they were taken before"),
            Did::Goes { delta } => self.traverses(tab, delta.0, Some((page, solving::DOCUMENT))),
        }
    }

    /// A page has a script wait for the person's answer.
    fn asks(
        &mut self,
        root: solving::Root,
        number: u32,
        shown: (&Dialog, String, &str),
        document: &DocumentRecord,
    ) {
        let (page, kind) = (root.0, shown.0.clone());
        let tab = self.tab_of(root).filter(|_| !self.views.is_empty());
        let Some(tab) = tab else {
            // Nobody has it before them.
            return self.solving.answers(page, number, None);
        };
        let own = &self.tabs[tab];
        let is_behind = own.dialog.as_ref().is_some_and(|of| of.by == By::Stopped);
        if own.leaving.is_some() || is_behind {
            // The page is about to go, or not seen.
            return self.solving.answers(page, number, None);
        }
        self.closes_dialog(tab);
        let is_front = self.tabs.is_active(tab);
        if !is_front && kind != Dialog::Alert {
            return self.solving.answers(page, number, None);
        }
        let top = self.tabs[tab].stands.as_ref().map(|of| of.origin.clone());
        let title =
            page_dialog::title(document.origin(), &top.unwrap_or(document.origin().clone()));
        let mut dialog = PageDialog::new(Asker { root, number }, title, shown);
        if !is_front {
            // It is there once the person comes to the tab, and the page does not wait for that.
            self.solving.answers(page, number, None);
            dialog.is_answered = true;
        }
        self.shows_dialog(tab, dialog);
    }

    /// A control of a page asks for files of the person's, who chooses them in a window of the zone's own where they see that page and just did
    /// something in it.
    fn asks_files(
        &mut self,
        (root, number): (solving::Root, u32),
        asked: (Accept, bool),
        document: &DocumentRecord,
    ) {
        let tab = self.tab_of(root).filter(|_| !self.views.is_empty());
        let tab = tab.filter(|tab| {
            let is_free = self.tabs[*tab].leaving.is_none() && self.tabs[*tab].dialog.is_none();
            self.tabs.is_active(*tab) && is_free && self.solving.may_choose(root.0)
        });
        let Some(tab) = tab else {
            return self.solving.chosen(root, number, true);
        };
        let top = self.tabs[tab].stands.as_ref().map(|of| of.origin.clone());
        let title =
            page_dialog::for_files(document.origin(), &top.unwrap_or(document.origin().clone()));
        let dir = self.files_dir.get_or_insert_with(file_chooser::begins);
        let chooser = FileChooser::new((root, number), title, asked, dir, self.pump.waker());
        let shown = chooser.shown();
        self.tabs[tab].chooser = Some(chooser);
        self.shows_dialog(
            tab,
            PageDialog::of(shown, By::Files(Asker { root, number })),
        );
    }

    /// Something was done in the window of files of the tab before the person.
    fn chooses(&mut self, tab: TabId, does: impl FnOnce(&mut FileChooser) -> file_chooser::Does) {
        let of = &mut self.tabs[tab];
        let Some(chooser) = &mut of.chooser else {
            return;
        };
        let done = does(chooser);
        if done == file_chooser::Does::Nothing {
            return;
        }
        let shown = chooser.shown();
        if let Some(dialog) = &mut of.dialog {
            dialog.shown = shown;
        }
        if let file_chooser::Does::Chose(files) = done {
            let chooser = of.chooser.take().expect("it is there");
            of.dialog = None;
            self.files_dir = Some(chooser.dir().to_owned());
            let by = (chooser.root, For::Asked(chooser.number));
            let giving = file_chooser::gives(by, files, self.pump.waker());
            self.giving.push(giving);
        }
        self.is_changed(tab);
    }

    /// Takes on what was read of directories and of the files that pages are given.
    fn files_go_on(&mut self) {
        for tab in self.tabs.tabs() {
            let chooser = self.tabs[tab].chooser.as_mut();
            if chooser.is_some_and(FileChooser::hears) {
                self.chooses(tab, |_| file_chooser::Does::Changed);
            }
        }
        let mut giving = std::mem::take(&mut self.giving);
        giving.retain_mut(|of| {
            loop {
                match of.pieces.try_recv() {
                    // The page may be gone.
                    Ok(piece) => {
                        if !self.solving.gives(of.root, piece) {
                            return false;
                        }
                    }
                    Err(TryRecvError::Empty) => return true,
                    Err(TryRecvError::Disconnected) => {
                        match of.of.take().expect("it ends once") {
                            For::Asked(number) => self.solving.chosen(of.root, number, false),
                            For::Falls(given) => self.solving.falls_on(*given),
                        }
                        return false;
                    }
                }
            }
        });
        // The files of one come behind those of another.
        let given = (self.solving).falls(|page| giving.iter().all(|of| of.root.0 != page));
        if let Some(mut given) = given {
            let files = std::mem::take(&mut given.files);
            let by = (given.root, For::Falls(Box::new(given)));
            giving.push(file_chooser::gives(by, files, self.pump.waker()));
        }
        self.giving.append(&mut giving);
    }

    /// What of the page is open in the window is closed by it.
    fn shows_dialog(&mut self, tab: TabId, dialog: PageDialog) {
        if self.tabs.is_active(tab) {
            self.solving.leaves_picker();
            self.picks_nothing();
        }
        self.tabs[tab].dialog = Some(dialog);
        self.is_changed(tab);
    }

    /// No window shows the picker of a field.
    fn picks_nothing(&self) {
        for view in self.views.values() {
            (view.link.pick)(None);
        }
    }

    /// The dialog that a tab has stands there no more, and what waits for it hears that nobody said OK.
    fn closes_dialog(&mut self, tab: TabId) {
        let own = &mut self.tabs[tab];
        let Some(dialog) = own.dialog.take() else {
            return;
        };
        if dialog.by == By::Resend {
            let load = own.resends.take().expect("the box asks for it");
            if own.history.is_ongoing(load.navigation) {
                own.history.stop();
            }
        }
        if dialog.by == By::Form {
            let (_, _, navigation) = own.held.take().expect("the box asks for it");
            if own.history.is_ongoing(navigation) {
                own.history.stop();
            }
        }
        if let By::Files(of) = dialog.by {
            own.chooser = None;
            self.solving.chosen(of.root, of.number, true);
        }
        if let By::Permission(of, what) = dialog.by {
            let origin = dialog.origin.expect("the question is about it");
            self.permission_ended(tab, (of, what), &origin, Ended::Ignored);
            return;
        }
        let asker = dialog.by.asker().filter(|_| !dialog.is_answered);
        if let Some(of) = asker {
            self.solving.answers(of.root.0, of.number, None);
        }
    }

    /// The person answers the dialog before them.
    fn answers_dialog(&mut self, tab: TabId, is_ok: bool) {
        if self.tabs[tab].chooser.is_some() && is_ok {
            return self.chooses(tab, FileChooser::takes);
        }
        let Some(dialog) = self.tabs[tab].dialog.take() else {
            return;
        };
        self.is_changed(tab);
        let fields = dialog.shown.fields.into_iter();
        let mut written = fields.map(|field| field.edit.text);
        match dialog.by {
            By::Page(of) if !dialog.is_answered => {
                let written = written.next().unwrap_or_default();
                let answer = is_ok.then_some(&written[..]);
                self.solving.answers(of.root.0, of.number, answer);
            }
            By::Page(_) => {}
            By::Permission(of, what) => {
                let how = if is_ok {
                    Ended::Allowed
                } else {
                    Ended::Blocked
                };
                let origin = dialog.origin.expect("the question is about it");
                self.permission_ended(tab, (of, what), &origin, how);
            }
            By::Files(of) => {
                self.tabs[tab].chooser = None;
                self.solving.chosen(of.root, of.number, true);
            }
            By::SignIn(of) => {
                let [name, word] = [(); 2].map(|()| written.next().expect("it has two fields"));
                let given = is_ok.then(|| AuthCredentials::new(&name, &word));
                self.signs_in(of, given.as_ref());
            }
            By::Site => {}
            By::Lock(what) => {
                let of = (dialog.site.expect("the box is about one"), dialog.stopped);
                self.answers_lock(tab, (what, is_ok), of, written.collect());
            }
            By::Stopped => {
                let of = dialog.stopped.expect("the box is about it");
                self.begins_apart(tab, &of.first_page());
            }
            By::Resend => {
                let load = self.tabs[tab].resends.take();
                let load = load.expect("the box asks for it");
                match is_ok {
                    true => self.leaves_page_for(tab, Why::Loads(Box::new(load)), true),
                    false => self.tabs[tab].history.stop(),
                }
            }
            By::Form => {
                let held = self.tabs[tab].held.take();
                let (held, entry, navigation) = held.expect("the box asks for it");
                if !is_ok {
                    return self.tabs[tab].history.stop();
                }
                let fetch = self.zone.sends(&mut self.net, *held);
                let then = Then::Seed {
                    tab,
                    entry,
                    navigation,
                };
                self.waiting.insert(fetch, then);
            }
            By::Leave if is_ok => {
                let of = self.tabs[tab].leaving.take();
                self.may_go(tab, of.expect("the box asks for it").why);
            }
            By::Leave => self.stays(tab),
            By::Silent(page) if is_ok => self.solving.waits_for(page, Instant::now()),
            By::Silent(page) => self.solving.gives_up(page),
        }
    }

    /// The person answers neither yes nor no to the question before them.
    fn dismisses(&mut self, tab: TabId) {
        let own = &mut self.tabs[tab].dialog;
        if own.as_ref().is_some_and(|of| of.by == By::Form) {
            self.is_changed(tab);
            return self.closes_dialog(tab);
        }
        let dialog = own.take_if(|of| matches!(of.by, By::Permission(..) | By::Stopped));
        let Some(dialog) = dialog else {
            return;
        };
        self.is_changed(tab);
        if let By::Permission(of, what) = dialog.by {
            let origin = dialog.origin.expect("the question is about it");
            self.permission_ended(tab, (of, what), &origin, Ended::Dismissed);
        }
    }

    /// Whose the permissions in a tab are: the origin of its page, or none of one that is no one else's.
    fn site_of(&self, tab: TabId) -> Option<PermittedOrigin> {
        let stands = self.tabs[tab].stands.as_ref()?;
        PermittedOrigin::of(&stands.origin)
    }

    fn permits(&self, site: Option<&PermittedOrigin>) -> Permits {
        let of = |what| match site {
            Some(site) => self.permits_one(site, what),
            None => Permitted::Blocked,
        };
        Permits {
            clipboard_read: of(Permission::ClipboardRead),
            local_network: of(Permission::LocalNetwork),
            loopback_network: of(Permission::LoopbackNetwork),
        }
    }

    fn permits_one(&self, site: &PermittedOrigin, what: Permission) -> Permitted {
        self.permissions.of(site, what, history_store::now())
    }

    /// What the person says of a site has another answer now: its pages hear of it.
    fn is_permitted_anew(&mut self, site: &PermittedOrigin) {
        let tabs = self.tabs.tabs().into_iter();
        let its = tabs.filter(|tab| self.site_of(*tab).as_ref() == Some(site));
        let its: Vec<_> = its.map(|tab| self.tabs[tab].window).collect();
        let now = self.permits(Some(site));
        self.solving.permits(&its, now);
    }

    /// The question about a site ended, for which this document waits, or none where it is of what the page asked servers for.
    fn permission_ended(
        &mut self,
        tab: TabId,
        (of, what): (Option<Asker>, Permission),
        site: &PermittedOrigin,
        how: Ended,
    ) {
        self.permissions
            .ended(site, what, how, history_store::now());
        self.is_permitted_anew(site);
        let Some(of) = of else {
            // Those that wait go by what the person said, once it is this turn's work.
            if matches!(how, Ended::Dismissed | Ended::Ignored) {
                self.reaches_nothing(tab, what);
            }
            return;
        };
        // The document has the keys again, by which it may read.
        self.sees_hearer();
        match how {
            Ended::Allowed => self.reads_clipboard(of.root, of.number),
            _ => self.solving.has_clipboard(of.root, of.number, None),
        }
    }

    /// A document wants to read the clipboard. By what the zone knows of it: whether it is the one that has the person's keys, in a secure context, whose
    /// policies and those around it allow it, in a page whose origin the person can say something about.
    fn asks_to_read(&mut self, root: Root, number: u32, document: &DocumentRecord) {
        let tab = self.tab_of(root).filter(|_| !self.views.is_empty());
        let tab = tab.filter(|tab| {
            let has_keys = self
                .hearer
                .is_some_and(|of| self.solving.is_hearer(of, root));
            self.tabs.is_active(*tab) && has_keys
        });
        let is_able = document.is_secure
            && PermittedOrigin::of(document.origin()).is_some()
            && document.permissions.has("clipboard-read");
        let site = tab.and_then(|tab| Some((tab, self.site_of(tab)?)));
        let Some((tab, site)) = site.filter(|_| is_able) else {
            return self.solving.has_clipboard(root, number, None);
        };
        match self.permits(Some(&site)).clipboard_read {
            Permitted::Allowed => self.reads_clipboard(root, number),
            Permitted::Asks
                if self.tabs[tab].dialog.is_none() && self.tabs[tab].leaving.is_none() =>
            {
                let what = Permission::ClipboardRead;
                let shown = page_dialog::asks_for(what, &site);
                let by = By::Permission(Some(Asker { root, number }), what);
                let mut dialog = PageDialog::of(shown, by);
                dialog.origin = Some(site);
                self.shows_dialog(tab, dialog);
            }
            Permitted::Asks | Permitted::Blocked => {
                self.solving.has_clipboard(root, number, None);
            }
        }
    }

    fn reads_clipboard(&mut self, root: Root, number: u32) {
        if !self.clipboard_reads.wants(root, number) {
            // One that an honest renderer does not ask for, as it has all that wait there answered by one.
            self.solving.has_clipboard(root, number, None);
        }
    }

    /// Has the clipboard read for the documents whose turn it is. When that is the next one's.
    fn clipboard_goes_on(&mut self) -> Option<Instant> {
        for root in self.clipboard_reads.begin(Instant::now()) {
            let Some(view) = self.views.values().next() else {
                self.has_clipboard(root, None);
                continue;
            };
            let (later, waker) = (view.link.later.clone(), self.pump.waker());
            clipboard::read(Selection::Clipboard, Stamp::default(), move |contents| {
                // A session that has ended takes nothing.
                if later.send(PersonAct::Clipboard(root, contents)).is_ok() {
                    waker.wake();
                }
            });
        }
        self.clipboard_reads.next()
    }

    /// What a document reads is there. The person may have gone on, or taken back what they said.
    fn has_clipboard(&mut self, root: Root, contents: Option<Contents>) {
        let contents = contents.filter(|_| {
            let tab = self.tab_of(root).filter(|tab| self.tabs.is_active(*tab));
            let site = tab.and_then(|tab| self.site_of(tab));
            site.is_some_and(|site| self.permits(Some(&site)).clipboard_read == Permitted::Allowed)
        });
        let clip = contents.map(clip_of);
        let bytes = clip.as_ref().map_or(0, |clip| {
            clip.text.as_ref().map_or(0, |text| text.len())
                + clip.html.as_ref().map_or(0, |html| html.len())
                + clip.picture.as_ref().map_or(0, |file| file.len())
                + clip.custom.as_ref().map_or(0, |of| of.len())
        });
        if let Some(number) = self.clipboard_reads.is_there(root, bytes, Instant::now()) {
            self.solving.has_clipboard(root, number, clip.as_ref());
        }
    }

    /// Asks the person about a page before them that does not answer, until it does. When the next one may have to be asked about.
    fn asks_about_silent(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let ids = self.tabs.ids().into_iter();
        let seen = ids.map(|at| self.tabs[self.tabs.active(at)].window);
        let (silent, next) = self.solving.silent(&seen.collect(), now);
        for tab in self.tabs.tabs() {
            let is_over = |of: &PageDialog| match of.by {
                By::Silent(page) => !silent.iter().any(|of| of.page == page),
                _ => false,
            };
            if self.tabs[tab].dialog.as_ref().is_some_and(is_over) {
                self.tabs[tab].dialog = None;
                self.is_changed(tab);
            }
        }
        for of in silent {
            let page = of.page;
            let tab = self.tab_with(of.tab).expect("it is before the person");
            let own = &self.tabs[tab];
            match &own.dialog {
                Some(dialog) if dialog.by == By::Silent(page) => {}
                None if own.leaving.is_none() => {
                    let own = &self.tabs[tab];
                    let whose = of.frame.as_deref().map(|host| (host, &own.title[..]));
                    let shown = page_dialog::waits(whose);
                    self.shows_dialog(tab, PageDialog::of(shown, By::Silent(page)));
                }
                // The page stands behind another question, or is left.
                _ => self.solving.waits_for(page, now),
            }
        }
        next
    }

    /// The tab that a fetch is for, whose person may be asked about it: one of the document that they go to, or of the visit that they have.
    fn tab_of_fetch(&self, fetch: FetchId) -> Option<TabId> {
        match self.waiting.get(&fetch)? {
            Then::Seed {
                tab, navigation, ..
            } => {
                let (_, of) = self.tabs.all().find(|(id, _)| id == tab)?;
                of.history.is_ongoing(*navigation).then_some(*tab)
            }
            Then::Solving(owed) => owed.visits().and_then(|root| self.tab_of(root)),
            Then::File { .. } => Some(self.tabs.active(self.tabs.front())),
            Then::PersonSend(..)
            | Then::Icon(..)
            | Then::WorkerScript(_)
            | Then::Import(..)
            | Then::Ahead(..)
            | Then::Race(..) => None,
        }
    }

    /// Servers and proxies ask for credentials: HTML and Fetch have the person asked in the tab that it is for, one after the other. What
    /// nobody waits for any more is told that there are none.
    fn asks_credentials(&mut self) {
        let asked = self.zone.take_challenges().into_iter();
        let mut asked: Vec<_> = asked
            .map(|(of, info)| (of, SignIn::Server(of), info))
            .collect();
        for (job, send, info) in self.net.take_prompts() {
            if let Some(fetch) = self.zone.fetch_of(send) {
                asked.push((fetch, SignIn::Proxy(job), info));
            }
        }
        for (fetch, of, info) in asked {
            match self.tab_of_fetch(fetch) {
                Some(tab) => self.sign_ins.push((tab, fetch, of, info)),
                None => self.credentials(of, None),
            }
        }
        let mut lost = Vec::new();
        for place in (0..self.sign_ins.len()).rev() {
            let (tab, fetch, of, _) = self.sign_ins[place];
            if self.tab_of_fetch(fetch) != Some(tab) {
                self.sign_ins.remove(place);
                lost.push((tab, of));
            }
        }
        for (tab, of) in lost {
            self.credentials(of, None);
            self.closes_sign_in(tab, of);
        }
        let waits: Vec<_> = self
            .sign_ins
            .iter()
            .map(|(tab, _, of, info)| (*tab, *of, info.clone()))
            .collect();
        for (tab, of, info) in waits {
            let own = &self.tabs[tab];
            if own.dialog.is_none() && own.leaving.is_none() {
                let shown = page_dialog::sign_in(&info);
                self.shows_dialog(tab, PageDialog::of(shown, By::SignIn(of)));
            }
        }
    }

    fn closes_sign_in(&mut self, tab: TabId, of: SignIn) {
        if let Some(own) = self.tabs.get_mut(tab) {
            own.dialog.take_if(|own| own.by == By::SignIn(of));
        }
        self.is_changed(tab);
    }

    /// The person answered one. So they did all that ask for the same.
    fn signs_in(&mut self, of: SignIn, given: Option<&AuthCredentials>) {
        let own = self.sign_ins.iter().find(|(_, _, own, _)| *own == of);
        let info = own.expect("the box is of one that waits").3.clone();
        let same = |own: &mut (TabId, FetchId, SignIn, AuthChallengeInfo)| {
            own.3.matches_except_path(&info)
        };
        let same: Vec<_> = self.sign_ins.extract_if(.., same).collect();
        for (tab, _, of, _) in same {
            self.credentials(of, given);
            self.closes_sign_in(tab, of);
        }
    }

    fn credentials(&mut self, of: SignIn, given: Option<&AuthCredentials>) {
        match of {
            SignIn::Server(fetch) if self.zone.is_challenged(fetch) => {
                self.zone.signs_in(&mut self.net, fetch, given);
            }
            SignIn::Proxy(job) if self.net.is_prompted(job) => self.net.answer_prompt(job, given),
            // It was given up meanwhile.
            SignIn::Server(_) | SignIn::Proxy(_) => {}
        }
    }

    /// A key of the person's while a dialog stands before them.
    fn dialog_key(&mut self, tab: TabId, key: &Key) {
        let Some(dialog) = &mut self.tabs[tab].dialog else {
            unreachable!("asked while there is one");
        };
        let is_meant = !key.repeat && dialog.is_meant(Instant::now());
        if let By::Files(_) = dialog.by {
            return match &key.key[..] {
                "Escape" => self.answers_dialog(tab, false),
                "Enter" if is_meant => self.answers_dialog(tab, true),
                "Enter" => {}
                _ => self.chooses(tab, |of| of.key(key)),
            };
        }
        if let (By::Site, Some(rows)) = (dialog.by, &mut dialog.shown.rows) {
            let (at, last) = (rows.at, rows.all.len() - 1);
            match &key.key[..] {
                "ArrowUp" => rows.at = at.saturating_sub(1),
                "ArrowDown" => rows.at = (at + 1).min(last),
                " " if is_meant => return self.turns_site_row(tab, at),
                " " => return,
                _ => {}
            }
            if rows.at != at {
                self.removal.ends();
                return self.is_changed(tab);
            }
        }
        let is_waited_for = matches!(dialog.by, By::Silent(_));
        let shown = &mut dialog.shown;
        if shown.is_question {
            // Enter is for the button that Tab went to, and for none before that.
            match (&key.key[..], shown.on) {
                ("Escape", _) => self.dismisses(tab),
                ("Tab", _) => {
                    shown.turns(key.modifiers.shift);
                    self.is_changed(tab);
                }
                ("Enter" | " ", Some(page_dialog::Part::Button(is_ok))) if is_meant => {
                    self.answers_dialog(tab, is_ok);
                }
                ("Enter" | " ", Some(page_dialog::Part::Cross)) if is_meant => self.dismisses(tab),
                _ => {}
            }
            return;
        }
        let count = shown.fields.len();
        match (&key.key[..], shown.fields.get_mut(shown.at)) {
            ("Escape", _) => self.answers_dialog(tab, is_waited_for),
            ("Enter", _) | (" ", None) if is_meant => {
                self.answers_dialog(tab, true);
            }
            ("Tab", Some(_)) => shown.at = (shown.at + 1) % count,
            // Nobody else reads it, the clipboard included.
            ("c" | "x", Some(field))
                if field.is_secret && (key.modifiers.control || key.modifiers.meta) => {}
            (_, Some(field)) => {
                field.edit.key(key);
            }
            _ => {}
        }
    }

    /// A document that the person left did this as it heard so.
    fn hidden_did(
        &mut self,
        page: solving::PageId,
        (tab, site): (Option<WindowId>, &Site),
        did: Did,
        document: &DocumentRecord,
    ) {
        match did {
            Did::Cookie { cookie } => self.sets_cookie(page, (document, site), &cookie),
            Did::Stored { area, key, value } => {
                let origin = Session::storage_key(document, site);
                let tab = tab.and_then(|tab| self.tab_with(tab));
                self.stored((tab, page), (area, key, value), origin, document.url());
            }
            did => unreachable!("{did:?} is not taken of such a page"),
        }
    }

    /// A document of a tab wrote an item, or of one that is gone: see `StorageAreas::stored`. Those of its origin that other renderers have hear of it, where they have the
    /// area too, which those of one tab have in one renderer.
    fn stored(
        &mut self,
        (tab, page): (Option<TabId>, solving::PageId),
        (area, key, value): Wrote,
        origin: Option<String>,
        by: &str,
    ) {
        let Some(origin) = origin else {
            return;
        };
        let item = (key.as_deref(), value.as_deref());
        match (&area, tab) {
            (Area::Local, _) => self.local.stored(&origin, item),
            (Area::Session, Some(tab)) => {
                self.tabs[tab].session.stored(&origin, item);
            }
            (Area::Session, None) => return,
        }
        if area == Area::Local {
            let by = Str::cut(by);
            let stores = Stores::Stored {
                area,
                key,
                value,
                by,
            };
            self.solving.stored(Some(page), &stores, |document, site| {
                Session::storage_key(document, site).as_ref() == Some(&origin)
            });
        }
    }

    /// Hands on what the documents ask of what this has.
    fn asks_own(&mut self) {
        for asks in self.solving.keeps() {
            let solving::Keeps {
                owed,
                document,
                site,
                what,
            } = asks;
            let key = Session::storage_key(&document, &site);
            let does = match what {
                solving::Asks::Caches(does) => does,
                solving::Asks::Workers(does) => {
                    self.asks_workers(owed, (key, document), does);
                    continue;
                }
                solving::Asks::Weighs => {
                    self.asks_weight(owed, key);
                    continue;
                }
                solving::Asks::Locks(does) => {
                    self.asks_lock(owed, key, does);
                    continue;
                }
                solving::Asks::Databases(does) => {
                    self.asks_database(owed, key, does);
                    continue;
                }
                solving::Asks::Script(address) => {
                    self.asks_script(owed, &address);
                    continue;
                }
            };
            let (key, does) = match (key, does) {
                (Some(key), Ok(does)) => (key, does),
                (Some(_), Err(done)) => {
                    self.solving.caches_did(owed, Kept::Done(done));
                    continue;
                }
                (None, _) => {
                    self.solving.caches_did(owed, Kept::Done(Done::Apart));
                    continue;
                }
            };
            let is_visits = owed.is_of_visit();
            let asks = Asks {
                key: key.clone(),
                does,
                is_visits,
            };
            self.keeps.insert(self.sites.asks(asks), (owed, key));
        }
    }

    /// Takes what came of it. The documents of the same key that other renderers have hear of a change before who made it goes on.
    fn caches_go_on(&mut self) {
        for answer in self.sites.answers().collect::<Vec<_>>() {
            let (number, kept) = match answer {
                Answer::Kept(number, kept) => (number, kept),
                Answer::Workers(key, bytes) => {
                    self.workers_are_known(key, bytes.as_deref());
                    continue;
                }
                answer @ (Answer::Databases(number, _)
                | Answer::Database(number, _)
                | Answer::Committed(number, _)
                | Answer::Weighs(number, _)) => {
                    self.disk_said(number, answer);
                    continue;
                }
                Answer::Reply(number, reply) => {
                    self.has_entry(number, reply);
                    continue;
                }
            };
            let (owed, key) = (self.keeps.remove(&number)).expect("it was asked for once");
            if let Kept::Done(Done::Changed { change }) = &kept {
                let change = change.clone();
                let stores = Stores::Caches { change };
                self.solving
                    .stored(Some(owed.page()), &stores, |document, site| {
                        Session::storage_key(document, site).as_ref() == Some(&key)
                    });
            }
            self.solving.caches_did(owed, kept);
        }
    }

    fn sets_cookie(&mut self, page: solving::PageId, of: (&DocumentRecord, &Site), cookie: &str) {
        self.zone.document_sets_cookie(of, cookie);
        self.solving.writes(page);
    }

    /// Tells the documents what the zone's cookies are now, where they are others: once behind all that were set, and before anything else
    /// of who set them comes to another document.
    fn tells_cookies(&mut self) {
        let taken = self.zone.cookies_taken();
        if std::mem::replace(&mut self.cookies_told, taken) != taken {
            let zone = &mut self.zone;
            self.solving.tells_cookies(|of| zone.document_cookies(of));
        }
    }

    /// A document asks for the picker of a field, which the window has a place for where the person sees that page.
    fn picks(&mut self, of: solving::Root, asked: &Picks) {
        // No other thing of the page's opens over a dialog.
        let seen = self.tab_of(of).filter(|tab| self.tabs.is_active(*tab));
        let seen = seen.filter(|tab| self.tabs[*tab].dialog.is_none());
        let offer = self.solving.picks(of, asked);
        match (seen.and_then(|tab| self.view(tab)), offer) {
            (Some(view), Some(offer)) => (view.link.pick)(Some(offer)),
            (_, offer) => {
                self.picks_nothing();
                if let Some(offer) = offer {
                    self.solving.picked(Picked::Left(offer.of.0, offer.number));
                }
            }
        }
    }

    /// The pointer looks so over a page, or over what is in its frames.
    fn points(&self, root: Root, name: &str) {
        let cursor = solving::cursor(name).expect("no other was heard");
        let seen = self.tab_of(root).filter(|tab| self.tabs.is_active(*tab));
        if let Some(view) = seen.and_then(|tab| self.view(tab)) {
            (view.link.point)(pointer::Area::Page, cursor);
        }
    }

    /// The person drags this out of a document.
    fn drags(&mut self, of: Root, data: Dragged, area: Option<Bounds>, at: At) {
        let corner = self.solving.drags(of, data);
        self.shows_drag();
        let drag = self.solving.dragged();
        let Some((tab, carried)) = drag.map(|drag| (drag.tab(), drag.carried())) else {
            return;
        };
        let picture = area.zip(corner).map(|(area, [left, top])| {
            let own = Bounds {
                left: area.left.saturating_add(left as i32),
                top: area.top.saturating_add(top as i32),
                ..area
            };
            (own, [at.0, at.1])
        });
        if let Some(view) = self.tab_of(tab).and_then(|tab| self.view_mut(tab)) {
            let seen = picture;
            (view.link.drags)(Some(ui::Dragged { carried, seen }));
            view.drags = true;
        }
    }

    /// The window shows nothing under the pointer any more once the drag is over.
    fn drags_none(&mut self) {
        if self.solving.dragged().is_some() {
            return;
        }
        for view in self.views.values_mut().filter(|view| view.drags) {
            (view.link.drags)(None);
            view.drags = false;
        }
    }

    /// A link that the person dropped on this document opens in a tab beside it.
    fn opens_fallen(&mut self, root: Root, act: u32) {
        let Some(fell) = self.solving.opens_fallen(root, act) else {
            return;
        };
        let own = self.tab_of(root);
        let at = own.and_then(|own| self.tabs.of(own));
        let Some(((url, opener), at)) = fell.address().zip(own).zip(at) else {
            return;
        };
        let window = self.solving.named_tab("");
        let opened = Opened::ByTab {
            opener,
            is_front: true,
        };
        let tab = self.adds(at, Tab::new(window), opened);
        let from = fell.from.unwrap_or(Site::PROGRAM);
        self.goes_from(tab, url.as_str(), Named::Dropped, Some(from));
    }

    /// The tab that something was over for so long comes to the front, for its page. When it is to.
    fn onto_goes_on(&mut self) -> Option<Instant> {
        let is_due = |at: &mut Instant| *at <= Instant::now();
        if self.onto_front.take_if(is_due).is_some()
            && let Some((at, Onto::Tab(tab))) = self.onto
            && self.solving.dragged().is_some()
            && self.tabs.of(tab) == Some(at)
        {
            self.goes_before(tab);
            if let Some(root) = self.front(at) {
                self.solving.drag_follows(root);
            }
        }
        self.onto_front
    }

    /// What is dragged falls on what the browser has beside the pages, if that takes it. Whether something was there.
    fn falls_onto(&mut self, at: BrowserId) -> bool {
        let Some((_, onto)) = self.onto.take_if(|of| of.0 == at) else {
            return false;
        };
        let taken = self.solving.dragged().and_then(solving::Drag::for_browser);
        let Some(solving::ForBrowser { taken, source, .. }) = taken else {
            self.solving.drag_ends();
            return true;
        };
        let own = source.and_then(|root| Some(self.solving.record_at(root)?.0.clone()));
        self.solving.is_taken();
        let tab = match onto {
            // They have it there and may enter it, as in Chrome 159.
            Onto::Address => {
                let text = match taken {
                    Taken::Link(url) => url.as_str().to_owned(),
                    Taken::Text(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
                };
                let tab = self.tabs.active(at);
                self.tabs[tab].editing = Some(Omnibox::of(TextEdit::of_all(&text)));
                return true;
            }
            Onto::Tab(tab) if self.tabs.of(tab) == Some(at) => {
                self.goes_before(tab);
                tab
            }
            Onto::Tab(_) => return true,
            Onto::Strip(place) => {
                let tab = self.opens_empty(at);
                self.tabs.strip_mut(at).moves(tab, place);
                tab
            }
        };
        self.is_changed(tab);
        match taken {
            Taken::Link(url) => {
                self.tabs[tab].editing = None;
                let from = own.as_ref().map(|of| Site::of_origin(of.origin()));
                // Chrome 159 says for a link of a page that this asks, by its origin alone.
                let own = own.map(|of| DocumentRecord {
                    referrer_policy: ReferrerPolicy::NoReferrer,
                    ..of
                });
                let by = (Named::Dropped, own);
                self.goes_by(tab, url.as_str(), by, Some(from.unwrap_or(Site::PROGRAM)));
            }
            // As it is where they paste it there and press Enter.
            Taken::Text(text) => {
                let mut own = Omnibox::of(TextEdit::of(text.trim()));
                let does = own.enters(self.engine.own());
                self.address_does(tab, does);
            }
        }
        true
    }

    /// The window hears what would become of that which is dragged over it.
    fn says_drag(&mut self) {
        let now = self.solving.dragged();
        let now = now.map(|drag| (drag.tab(), self.drag_does(drag)));
        if now == self.drag_said {
            return;
        }
        self.drag_said = now;
        let Some((tab, does)) = now else {
            return;
        };
        if let Some(view) = self.tab_of(tab).and_then(|tab| self.view(tab)) {
            (view.link.drag_does)(does);
        }
    }

    /// What the drag does where it is: where no page is, a copy, as in Chrome.
    fn drag_does(&self, drag: &solving::Drag) -> u32 {
        match self.onto {
            Some(_) if !drag.is_outside() => drag.for_browser().map_or(0, |of| of.does),
            _ => drag.effect(),
        }
    }

    /// The pointer says what the drag does where it is.
    fn shows_drag(&self) {
        // The other program shows its own.
        let Some(drag) = self.solving.dragged().filter(|drag| drag.is_own()) else {
            return;
        };
        let cursor = match self.drag_does(drag) {
            effect::COPY => CursorIcon::Copy,
            effect::LINK => CursorIcon::Alias,
            effect::MOVE => CursorIcon::Move,
            _ => CursorIcon::NoDrop,
        };
        if let Some(view) = self.tab_of(drag.tab()).and_then(|tab| self.view(tab)) {
            (view.link.point)(pointer::Area::Page, Cursor::Named(cursor));
        }
    }

    /// The page says what is under the pointer, which the window shows where the person sees that page.
    fn is_under(&mut self, root: Root, link: &str, title: &str) {
        let seen = self.tab_of(root).filter(|tab| self.tabs.is_active(*tab));
        if let Some(view) = seen.and_then(|tab| self.view_mut(tab)) {
            view.is_under(seen_as(link), title);
        }
    }

    /// The document that a frame shows did something. Its title and its icon are nothing of the page's.
    fn frame_did(
        &mut self,
        (page, of): (solving::PageId, Document),
        (container, request): (solving::PageId, Request),
        did: Did,
        document: &DocumentRecord,
    ) {
        match did {
            Did::Loaded => {
                eprintln!(
                    "[host] @FRAMELOADED {}",
                    json_object!("url": document.url())
                );
                self.solving.frame_loads(container, request);
            }
            Did::Cookie { cookie } => {
                let site = self.solving.site((page, of)).expect("it is there");
                self.sets_cookie(page, (document, &site), &cookie);
            }
            Did::Stored { area, key, value } => {
                let site = self.solving.site((page, of)).expect("it is there");
                let origin = Session::storage_key(document, &site);
                if let Some(tab) = self.tab_of((page, of)) {
                    self.stored(
                        (Some(tab), page),
                        (area, key, value),
                        origin,
                        document.url(),
                    );
                }
            }
            Did::Reloads => {
                let to = Target {
                    method: Str::new("GET").expect("it is short"),
                    address: Str::new(document.url()).expect("a renderer said it"),
                    headers: List::new(Vec::new()).expect("none"),
                    body: None,
                    replaces: true,
                    window: Str::new("").expect("it is short"),
                    stands: Disposition::Front,
                    popup: None,
                    policy: Str::new("").expect("it is short"),
                    download: None,
                    other: None,
                    is_of_link: false,
                    is_of_form: false,
                };
                self.leaves((page, of), to, document.clone(), true);
            }
            Did::Goes { delta } => {
                if let Some(tab) = self.tab_of((page, of)) {
                    self.traverses(tab, delta.0, Some((page, of)));
                }
            }
            _ => {}
        }
    }

    /// The tab goes so many entries on, or back, as the person has it or a document of its page, `by`: HTML §7.4.3 "traverse the history by a delta".
    fn traverses(&mut self, tab: TabId, delta: i32, by: Option<Root>) {
        let Some(traversal) = self.tabs[tab].history.step(delta) else {
            return;
        };
        if by.is_some_and(|by| !self.solving.may_traverse(by, &traversal)) {
            return;
        }
        let is_person = by.is_none();
        let to = self.tabs[tab].history.address_at(delta);
        let to = to.and_then(|to| Url::parse(to, None));
        let site = by.and_then(|(page, _)| self.solving.own_site(page));
        let is_there = site.is_some() && self.own_site(tab) == site;
        let led_out = self.tabs[tab].led_out;
        let is_since = |of| self.tabs[tab].history.is_since(delta, of);
        let is_past = !led_out.is_some_and(is_since);
        let wall = &mut self.zone.isolation;
        if let (Traversal::Loads, Some(site), Some(to)) = (&traversal, site, to)
            && wall.stops(&[site], &to).is_some()
            && !(is_there && wall.came_from(tab) == Some(&Site::of_url(&to)))
        {
            return;
        }
        if is_past && matches!(traversal, Traversal::Loads) {
            wall.cuts(tab);
        }
        let history = &mut self.tabs[tab].history;
        match traversal {
            Traversal::Loads => {
                if let Some((navigation, entry)) = history.traverse_by_delta(delta, is_person) {
                    let whose = match is_person {
                        true => Whose::Person,
                        false => Whose::Page { is_active: true },
                    };
                    let by = (navigation, whose);
                    self.load(tab, entry, CacheMode::ForceCache, by, None);
                }
            }
            Traversal::Within(moves) => {
                let to = history.target(delta).expect("it was found");
                let window = self.tabs[tab].window;
                let told = self.solving.traverses(window, &moves, &to);
                self.tabs[tab].history.goes(delta, told, is_person);
                self.history_is(tab, None);
            }
        }
    }

    /// The person did something in pages of tabs, and frames of these have other documents.
    fn histories_go_on(&mut self) {
        for window in self.solving.acted() {
            if let Some(tab) = self.tab_with(window) {
                self.tabs[tab].history.is_acted_in();
            }
        }
        for of in self.solving.went() {
            let Some(tab) = self.tab_with(of.tab) else {
                continue;
            };
            let history = &mut self.tabs[tab].history;
            match of.to {
                solving::Shows::New { place, replaces } => {
                    history.frame_goes(&of.frame, *place, replaces);
                    self.solving.forgets(of.tab, &of.frame);
                }
                solving::Shows::Back {
                    place,
                    address,
                    way,
                } => {
                    history.frame_is_back(&of.frame, &place, (&address, way));
                }
            }
            self.history_is(tab, None);
        }
    }

    /// The history of the tab is another, which its documents are told, but for the page that did it, as far as it counts by itself.
    ///
    /// Residual. Not covered: a script at the beginning of the document of a frame that is in the renderer of its container, which may run before
    /// that hears of the entry that came with it. The next diff builds: the count with the answer to the request. Absence shows as:
    /// `history.length` there that is one less than in Chrome.
    fn history_is(&mut self, tab: TabId, by: Option<(solving::PageId, Goes)>) {
        let of = &self.tabs[tab];
        let (before, behind) = of.history.around();
        let count = |entries| u32::try_from(entries).expect("no more than there may be");
        let now = solving::Steps {
            at: count(before),
            count: count(before + 1 + behind),
            is_joint: of.history.is_joint(),
        };
        self.solving.tells_steps(of.window, now, by);
        self.is_changed(tab);
    }

    /// A document goes somewhere, or has another window go there.
    fn leaves(
        &mut self,
        (page, of): (solving::PageId, Document),
        to: Target,
        document: DocumentRecord,
        is_reload: bool,
    ) {
        if let Some(suggested) = &to.download {
            return self.keeps_link(page, &to, suggested, document);
        }
        // A new window is none of the page's.
        let is_new = !to.window.is_empty();
        let leads = match is_new {
            true => return self.opens_tab((page, of), &to, document),
            false => {
                let wall = Wall {
                    popups: self.popups(),
                    isolation: &self.zone.isolation,
                };
                self.solving
                    .leads(page, (of, to, &document), is_reload, &wall)
            }
        };
        match leads {
            solving::Leads::Tab(window, to) => {
                if let Some(tab) = self.tab_with(window) {
                    if let Some((page, _)) = self.tabs[tab].solved {
                        self.solving.asks_to_go(page);
                    }
                    self.page_navigates(tab, &to, ((page, of), document));
                }
            }
            solving::Leads::Nowhere => eprintln!(
                "[host] @STAYS {}",
                json_object!("url": document.url(), "why": "a window that it may not have go")
            ),
            solving::Leads::Done => {}
        }
    }

    /// A document of the browser's own did something. The title's has nothing that the person can act on.
    fn own_did(&mut self, at: BrowserId, page: solving::PageId, did: Did) {
        let view = self.views.get_mut(&at).expect("it is in a window");
        let of = view.own_of(page).expect("it is one of the window's");
        let (own, area) = match of {
            OwnOf::Panel => (&mut view.panel_page.own, pointer::Area::Panel),
            OwnOf::List(of) => (view.lists[of as usize].own_mut(), pointer::Area::Page),
            OwnOf::Text(_) => return,
        };
        match (own.did(did), of) {
            (None, _) => {}
            (Some(Own::Points(cursor)), _) => (view.link.point)(area, cursor),
            (Some(Own::Says(title)), _) => view.is_under(None, &title),
            (Some(Own::Asks(words)), OwnOf::Panel) => self.panel_asks(at, &words),
            (Some(Own::Asks(words)), OwnOf::List(of)) => self.list_asks(at, of, &words),
            (Some(Own::Asks(_)), OwnOf::Text(_)) => unreachable!("it was left above"),
        }
    }

    /// The person followed a link of the panel.
    fn panel_asks(&mut self, at: BrowserId, words: &str) {
        let view = self.views.get_mut(&at).expect("the panel is in a window");
        let Some((intent, seen)) = view.panel_page.asked(words) else {
            let why = "no state that is kept offered it";
            return view.panel_page.own.refuses(words, why);
        };
        view.copied = None;
        let now = (view.panel).state(&self.store, &mut self.zone, &self.speakers);
        if let Err(why) = view.panel.act(intent, &seen, &now) {
            view.panel_page.own.refuses(&format!("{intent:?}"), &why);
        }
        view.changed = true;
        if let Some(what) = view.panel.take_switched() {
            self.switches(self.tabs.active(at), what);
        }
        self.keeps_splits();
    }

    /// The person did this with the solver, before anything of it is shown.
    fn switches(&mut self, tab: TabId, what: Switch) {
        match what {
            Switch::Everywhere(is_on) => self.turns_solver(is_on),
            Switch::Here => {
                let site = self.own_site(tab);
                if let Some(host) = site.as_ref().and_then(Site::host) {
                    self.switch.turns_site(host, true);
                    self.is_switched();
                }
            }
            Switch::Reload => self.reloads(tab, CacheMode::NoCache),
        }
    }

    /// What the person split of the endpoints that the panel shows is kept.
    fn keeps_splits(&mut self) {
        if let Some(splits) = self.store.takes_splits() {
            self.splits_file.is(splits.text());
        }
    }

    /// The person followed a link of the list.
    fn list_asks(&mut self, at: BrowserId, list: OwnList, words: &str) {
        let tab = self.tabs.active(at);
        let view = self.views.get_mut(&at).expect("the list is in a window");
        let Some(asked) = view.lists[list as usize].asked(words) else {
            return;
        };
        match (asked, list) {
            (own_list::Asked::Goes(address), _) => return self.navigate(tab, &address),
            (own_list::Asked::To(list), _) => return self.opens_list(at, list),
            (own_list::Asked::Turns, _) => _ = self.removal.ends(),
            (own_list::Asked::GoesOn, _) => return self.begins_without_walls(),
            (own_list::Asked::Solves(is_on), _) => self.turns_solver(is_on),
            (own_list::Asked::Removes(address), OwnList::History) => self.visited.forgets(&address),
            (own_list::Asked::RemovesAll, OwnList::History) => {
                let keys = os_crypt::keys_anew(&self.key_file);
                self.visited.clears(&keys);
                // The person was at each of these hosts: Chromium's ClearNetworkingHistorySince.
                self.zone.strict.clears(&keys);
                self.kept.forgets_last(&keys);
            }
            (own_list::Asked::Removes(site), OwnList::SiteData) => self.presses_remove(tab, &site),
            (own_list::Asked::RemovesAll, OwnList::SiteData) => self.removes_site(None),
            (own_list::Asked::Removes(name), OwnList::SiteSettings) => self.unsets(&name),
            (own_list::Asked::RemovesAll, OwnList::SiteSettings) => self.unsets_all(),
        }
        self.is_changed(tab);
    }

    /// What the person set for sites.
    fn site_settings(&self) -> SiteSettings {
        let mut all = SiteSettings::default();
        all.waits = self.walls != Walls::Stand;
        for site in self.zone.isolation.all() {
            all.is_isolated(site);
            if Site::kept(site)
                .host()
                .is_some_and(|host| self.zone.protected.has(host))
            {
                all.has(site, "behind your password".to_owned());
            }
        }
        all.is_unsolved = !self.switch.is_on();
        for host in self.switch.sites() {
            all.is_unsolved_at(host);
        }
        for (origin, marker) in self.markers.all() {
            let words = format!("marked \u{201c}{}\u{201d}", marker.text);
            all.has(&origin.to_string(), words);
        }
        for (origin, what, is_allowed) in self.permissions.all() {
            let word = if is_allowed { "allowed" } else { "blocked" };
            all.has(&origin.to_string(), format!("{what} {word}"));
        }
        for (origin, count) in self.store.splits().all() {
            let more = if count == 1 { "" } else { "s" };
            all.has(origin, format!("{count} address part{more} split"));
        }
        for (host, hundredths) in self.zooms.all() {
            all.has(host, format!("zoom {hundredths}%"));
        }
        match self.zone.isolation.standing() {
            Standing::Unopened => all.lacks_walls = true,
            standing => all.stands("isolated sites", standing),
        }
        for (what, standing) in [
            ("markers", self.markers.standing()),
            (site_settings_page::SITES_WITHOUT, self.switch.standing()),
            ("permissions", self.permissions.standing()),
            ("split address parts", self.splits_file.standing()),
            ("zoom", self.zooms.standing()),
        ] {
            all.stands(what, standing);
        }
        all
    }

    /// The person set nothing any more for the origin, the site or the host of this name.
    fn unsets(&mut self, name: &str) {
        let site = Url::parse(name, None).map(|url| Site::of_url(&url));
        // One that is behind the password stays isolated: that goes by the box about it, which asks for the password.
        let is_free = |site: &Site| {
            !site
                .host()
                .is_some_and(|host| self.zone.protected.has(host))
        };
        let site = site.filter(|site| site.key() == name && self.zone.isolation.has(site));
        if let Some(site) = site.filter(is_free) {
            self.zone.isolation.isolates(&site, false);
        }
        if let Some(origin) = PermittedOrigin::read(name) {
            self.markers.marks(origin.clone(), None);
            for (what, _) in permission_store::NAMES {
                self.permissions.forgets(&origin, what);
            }
            self.is_permitted_anew(&origin);
        }
        self.store.forgets_splits(Some(name));
        self.keeps_splits();
        self.zooms.forgets(name);
        if self.switch.has(name) {
            self.switch.turns_site(name, true);
        }
        self.are_changed();
    }

    /// The same of all, with what did not open.
    fn unsets_all(&mut self) {
        let keys = os_crypt::keys_anew(&self.key_file);
        let permitted: Vec<_> = self.permissions.all().map(|(of, ..)| of.clone()).collect();
        self.zone.isolation.clears(&keys);
        for host in self.zone.protected.all() {
            for site in locking::sites(host) {
                self.zone.isolation.isolates(&site, true);
            }
        }
        self.markers.clears(&keys);
        self.permissions.clears(&keys);
        for origin in permitted {
            self.is_permitted_anew(&origin);
        }
        self.store.forgets_splits(None);
        self.keeps_splits();
        self.splits_file.clears(&keys);
        self.zooms.clears(&keys);
        self.switch.clears(&keys);
        self.are_changed();
    }

    /// The person presses "Remove" in the row of this site.
    fn presses_remove(&mut self, tab: TabId, host: &str) {
        if self.removal.is_pressed(tab, host, Instant::now()) {
            self.removes_site(Some(host));
        }
    }

    /// What this site keeps goes, or what all do, as the stores have it at this moment, and the pages of it that are open find nothing any more.
    fn removes_site(&mut self, site: Option<&str>) {
        let of_site = site.map(str::to_owned);
        let is_its = move |key: &str| site_data_page::is_of(key, of_site.as_deref());
        self.loses_stores(&is_its);
        // With what it keeps the password goes, which is the one way for who forgot it.
        let protected = self.zone.protected.all().map(str::to_owned);
        for host in protected.collect::<Vec<_>>() {
            if site.is_none_or(|site| site == host) {
                self.removes_protection(&host);
            }
        }
        match site.map(|site| (site, SiteName::new(site))) {
            None => self.removes_all(),
            Some((host, site)) => {
                // No cookie is of a name that is too long.
                if let Some(site) = site {
                    self.zone.cookies.removes(site);
                }
                self.zone.strict.forgets(host);
                self.local.removes(is_its.clone());
                self.sites.removes(is_its.clone());
            }
        }
        self.databases_end(&is_its);
        self.site_data = None;
        self.listing = Some(self.sites.lists());
    }

    /// The pages of the storage keys of which this is true find nothing any more in what they have of the stores, and their service workers end. Behind it the
    /// disk loses what it has, and then the databases end: whoever waits for its turn is to find nothing there.
    fn loses_stores(&mut self, is_its: &dyn Fn(&str) -> bool) {
        for tab in self.tabs.all().map(|(id, _)| id).collect::<Vec<_>>() {
            self.tabs[tab].session.removes(is_its);
        }
        let gone = |area| Stores::Stored {
            area,
            key: None,
            value: None,
            by: Str::cut(""),
        };
        let change = caches::Change::Ends;
        for stores in [
            gone(Area::Local),
            gone(Area::Session),
            Stores::Caches { change },
        ] {
            self.solving.stored(None, &stores, |document, site| {
                Session::storage_key(document, site).is_some_and(|key| is_its(&key))
            });
        }
        self.serving.clears(is_its);
        // The pages hear of it before a reply that has them look.
        self.acts_of_workers();
    }

    /// Clear Site Data §4.2.4 "Clear DOM-accessible storage for origin".
    fn clears_storage(&mut self) {
        for own in self.zone.take_cleared() {
            let is_its = move |key: &str| key == own;
            self.loses_stores(&is_its);
            self.local.removes(is_its.clone());
            self.sites.removes(is_its.clone());
            self.databases_end(&is_its);
        }
    }

    /// The files of all the stores go, those that did not open too. A key that is lost for good has nothing left to open then, and another takes its
    /// place.
    fn removes_all(&mut self) {
        let is_gone = self.zone.cookies.removes_all().is_ok();
        let keys = os_crypt::keys_anew(&self.key_file);
        if is_gone {
            let key = os_crypt::key_of(&keys, cookie_process::STORE);
            self.zone.cookies.begins(key);
        }
        self.local
            .begins_anew(os_crypt::key_of(&keys, local_storage::STORE));
        self.sites
            .begins_anew(os_crypt::key_of(&keys, site_store::STORE).ok());
        self.zone.strict.clears(&keys);
    }

    /// The files said what the sites keep: with the other two stores it is what the person sees.
    fn hears_listed(&mut self) {
        if self.listing.is_none() || !self.local.is_known() {
            return;
        }
        let listed = self.listing.as_ref().and_then(|of| of.try_recv().ok());
        let Some(Lists {
            all: mut stored,
            has_unopened,
        }) = listed
        else {
            return;
        };
        self.listing = None;
        let local = self.local.sites();
        stored.extend(local.map(|(key, bytes, used)| (key.to_owned(), bytes, used)));
        let cookies = self.zone.cookies.lists();
        let how = Keeping {
            kept: self.zone.cookies.kept(),
            has_unopened: has_unopened
                || self.local.has_unopened()
                || self.zone.cookies.has_unopened()
                || self.zone.strict.standing() == Standing::Unopened,
            troubles: self.zone.cookies.troubles().to_vec(),
        };
        let mut data = SiteData::of(cookies, stored, how);
        for site in self.zone.protected.all() {
            data.is_protected(site, self.zone.protected.is_shut(site));
        }
        self.site_data = Some(data);
        let is_shown = |(id, tab): (TabId, &Tab)| {
            let is_box = tab.dialog.as_ref().is_some_and(|of| of.by == By::Site);
            (is_box || tab.page == Page::List(OwnList::SiteData)).then_some(id)
        };
        for tab in self.tabs.all().filter_map(is_shown).collect::<Vec<_>>() {
            self.is_changed(tab);
        }
    }

    /// The list stands in the tab that has it, or in a new one.
    fn opens_list(&mut self, at: BrowserId, list: OwnList) {
        if list == OwnList::SiteData {
            self.listing = Some(self.sites.lists());
        }
        let page = Page::List(list);
        let has_it = |(id, tab): (TabId, &Tab)| (tab.page == page).then_some(id);
        let there = self.tabs.all().find_map(has_it);
        let tab = match there {
            Some(tab) => {
                self.goes_before(tab);
                tab
            }
            None => {
                let tab = self.opens_empty(at);
                let of = &mut self.tabs[tab];
                (of.editing, of.page) = (None, page);
                list.title().clone_into(&mut of.title);
                tab
            }
        };
        if let Some(view) = self.view_mut(tab) {
            view.lists[list as usize].own_mut().is_asked();
            view.is_in_page = true;
        }
        self.is_changed(tab);
    }

    /// The document that stands before the person in this window: that of the tab, or one of the browser's own.
    fn front(&self, at: BrowserId) -> Option<Root> {
        let tab = &self.tabs[self.tabs.active(at)];
        let view = self.views.get(&at)?;
        let own = match tab.page {
            Page::List(of) => view.lists[of as usize].page(),
            _ => None,
        };
        tab.solved.or(own.map(|page| (page, solving::DOCUMENT)))
    }

    fn ask_icon(&mut self, tab: TabId, due: Option<String>, document: &DocumentRecord) {
        let Some(address) = due else {
            return;
        };
        let request = tab_icon::request(&address, document);
        let site = Some(Site::of_origin(document.origin()));
        let fetch = self.zone.begin(&mut self.net, request, site);
        let of = self.tabs[tab].solved;
        self.waiting.insert(fetch, Then::Icon(tab, address, of));
    }

    /// The page asks for another document in its place (HTML §7.4.2.2 Beginning navigation).
    ///
    /// Residual. Not covered: a download, a new window, and an address that is no server's (`about:blank`, `blob:`, one of another
    /// program). Without an act of the person in the page Chrome opens no window and loads no `data:` address on top; the next diff
    /// has the person's acts, and then what they open. Absence shows as `@STAYS` with the address.
    fn page_navigates(&mut self, tab: TabId, to: &Target, (by, document): (Root, DocumentRecord)) {
        let url = Url::parse(&to.address, None);
        let address = url.as_ref().map_or(to.address.to_string(), Url::to_string);
        let why = match url {
            Some(url) if matches!(url.scheme(), "http" | "https") => None,
            _ => Some("no server's address"),
        };
        if let Some(why) = why {
            eprintln!(
                "[host] @STAYS {}",
                json_object!("url": document.url(), "address": address, "why": why)
            );
            return;
        }
        let history = &mut self.tabs[tab].history;
        let Some(navigation) = history.page_navigates(&address, to.replaces) else {
            return;
        };
        let site = Site::of_url(&Url::parse(&address, None).expect("it was just written"));
        let travels = self.travels(tab, by, (&site, to.is_of_link));
        self.tabs[tab].travels = Some((navigation, travels));
        let policy = ReferrerPolicy::named(&to.policy).unwrap_or(document.referrer_policy);
        let headers = to.headers.iter();
        let form = Form {
            method: to.method.to_string(),
            headers: headers
                .map(|of| (of.name.to_string(), of.value.to_string()))
                .collect(),
            body: to.body.as_ref().map(|body| body.to_vec()),
            is_one: to.is_of_form,
        };
        let entry = Entry {
            address,
            by: Some(DocumentRecord {
                referrer_policy: policy,
                ..document
            }),
            form: to.body.is_some().then(|| Arc::new(form.clone())),
            ..Entry::default()
        };
        self.load(
            tab,
            entry,
            CacheMode::Default,
            (navigation, Whose::Page { is_active: false }),
            Some(form),
        );
    }

    /// A document of this page opens a window, which is a tab of its own: HTML §7.3.1.7 "choose a navigable", where that is a new one. Without
    /// an act of the person in the page there is none, and one act opens one (Chrome's pop-up blocker).
    ///
    /// It is one that knows nothing of who opened it: `is_opened` has the others.
    fn opens_tab(&mut self, root: Root, to: &Target, document: DocumentRecord) {
        let opener = self.tab_of(root);
        let opener = opener.filter(|_| self.solving.opens_window(root));
        let Some(opener) = opener else {
            let why = "a new window without an act of the person";
            return eprintln!(
                "[host] @STAYS {}",
                json_object!("url": document.url(), "address": to.address.to_string(), "why": why)
            );
        };
        let opened = Opened::ByTab {
            opener,
            is_front: to.stands != Disposition::Behind,
        };
        let name = Some(&to.window[..]).filter(|name| !name.eq_ignore_ascii_case("_blank"));
        let window = self.solving.named_tab(name.unwrap_or_default());
        let tab = Tab {
            is_popup: to.popup.is_some(),
            named_by: name.map(|_| Site::of_origin(document.origin())),
            ..Tab::new(window)
        };
        let tab = match &to.popup {
            Some(bounds) => {
                let bounds = self.fits(opener, bounds);
                let window = self.view(opener).and_then(|view| view.window(1.0));
                let window = as_popup(window.unwrap_or(Window::COMMON), bounds);
                let told = Some(window);
                self.opens_popup(opener, Tab { told, ..tab }, &bounds)
            }
            None if to.stands == Disposition::Window && !self.views.is_empty() => {
                self.opens_beside(tab)
            }
            None => {
                let at = self.tabs.of(opener).expect("just seen");
                self.adds(at, tab, opened)
            }
        };
        self.page_navigates(tab, to, (root, document));
        if self.tabs[tab].solved.is_none() && !self.tabs[tab].history.is_loading() {
            // An address that no server has: nothing stands in it.
            self.is_changed(tab);
        }
    }

    /// Opens a window of the system's for a popup of this tab's page, with that one in it, or has it stand beside the others where the session has no
    /// window.
    fn opens_popup(&mut self, opener: TabId, tab: Tab, bounds: &Bounds) -> TabId {
        if self.views.is_empty() {
            let at = self.tabs.of(opener).expect("it opened it");
            let was = self.tabs.active(at);
            let is_front = true;
            let tab = self.tabs.adds(at, tab, Opened::ByTab { opener, is_front });
            self.comes_to_front(at, was);
            return tab;
        }
        let id = tab.window;
        let place = (f64::from(bounds.left), f64::from(bounds.top));
        let size = [bounds.width, bounds.height];
        let tab = self.opens_window(tab, (Some(place), Some(size)), true);
        self.solving.comes_to_front(id);
        // It opened in front of that one.
        if let Some(asking) = self.asking() {
            (self.views[&asking].link.raise)();
        }
        tab
    }

    /// The window in which the browser itself asks the person something. Until that is answered no page has a window of its own come in front of
    /// it or move, since it could cover who asks, or what for.
    fn asking(&self) -> Option<BrowserId> {
        self.views.keys().copied().find(|at| self.host_asks(*at))
    }

    fn host_asks(&self, at: BrowserId) -> bool {
        let dialog = self.tabs[self.tabs.active(at)].dialog.as_ref();
        self.views[&at].panel.asks()
            || dialog.is_some_and(|of| !matches!(of.by, By::Page(_) | By::Stopped))
    }

    /// Opens a window with this tab in it. `place`: where, and how large it is inside.
    fn opens_window(&mut self, tab: Tab, place: Stood, is_popup: bool) -> TabId {
        let from = self.tabs.front();
        let (id, tab) = self.tabs.opens(tab);
        self.shows_window(id, from, place, is_popup);
        tab
    }

    /// Has the system open the window that this one of the list is, as the one that it comes from has it.
    fn shows_window(&mut self, id: BrowserId, from: BrowserId, (at, size): Stood, is_popup: bool) {
        let from = &self.views[&from];
        let panel_width = from.panel_width.clone();
        let is_panel_open = !is_popup && from.is_panel_open;
        let mut ends = None;
        let title = "APIClient".to_owned();
        let system = self.system.as_ref().expect("a window is there");
        system.open(Spec { title, at, size }, |waker| {
            let opens = (panel_width.read(), is_panel_open, is_popup);
            let (ui, link, confirm) = ui::ends(waker, self.rests.clone(), opens);
            ends = Some((link, confirm));
            ui
        });
        let (link, confirm) = ends.expect("it was made");
        // A loop that has ended takes no waker.
        let _ = link.waker.send(self.pump.waker());
        let mut view = View::new(link, confirm, (panel_width, is_panel_open));
        view.is_popup = is_popup;
        self.views.insert(id, view);
    }

    /// A window of the person's own beside the one that they used last, as large as that: Chromium's `WindowSizer`.
    fn opens_beside(&mut self, tab: Tab) -> TabId {
        /// `WindowSizer::kWindowTilePixels`.
        const BESIDE: f64 = 10.0;
        let last = self.with_tabs(self.tabs.front());
        let display = last.and_then(|last| self.views.get(&last)?.display);
        let place = display
            // One that has all of it is as if maximised.
            .filter(|of| of.outer != of.work_area)
            .map_or((None, None), |of| {
                let at = (of.outer.x + BESIDE, of.outer.y + BESIDE);
                (Some(at), Some(inner(&of)))
            });
        self.opens_window(tab, place, false)
    }

    /// The person let a tab go beside the strip of its window, there on the screen: over that of another, which has it from now on, or elsewhere,
    /// where a window opens for it. Its page goes along as it stands.
    fn takes_tab(&mut self, tab: TabId, (x, y): (f64, f64)) {
        /// How far in the window the pointer has hold of it.
        const HELD: (f64, f64) = (60.0, 18.0);
        let Some(from) = self.tabs.of(tab) else {
            return;
        };
        let is_over = |at: BrowserId| {
            let view = self.views.get(&at).filter(|view| !view.is_popup)?;
            let Display {
                inner: own, frame, ..
            } = view.display?;
            let is_on = (0.0..own.width).contains(&(x - own.x))
                && (0.0..f64::from(toolbar::STRIP_HEIGHT)).contains(&(y - own.y));
            let count = self.tabs.strip(at).ids().count() + 1;
            let width = (own.width as u32).saturating_sub(toolbar::buttons(frame, 1.0));
            is_on.then(|| (at, toolbar::tab_at(width, 1.0, x - own.x, count)))
        };
        let all = self.tabs.ids().into_iter().rev();
        let to = all.filter(|at| *at != from).find_map(is_over);
        let Some(display) = self.views.get(&from).and_then(|view| view.display) else {
            return;
        };
        let bar = display.inner.y - display.outer.y;
        let at = (x - HELD.0, y - HELD.1 - bar);
        let Some((_, now)) = self.tabs.moves(tab, to) else {
            // The only one takes its window along.
            let Rect { width, height, .. } = display.outer;
            return (self.views[&from].link.stands)(Bounds {
                left: at.0 as i32,
                top: at.1 as i32,
                width: width as u32,
                height: height as u32,
            });
        };
        if to.is_none() {
            self.shows_window(now, from, (Some(at), Some(inner(&display))), false);
        }
        self.solving.leaves_picker();
        self.picks_nothing();
        if let Some(root) = self.tabs[tab].solved {
            (self.views[&from].link.hands)(root, self.views[&now].link.takes.clone());
        }
        match self.tabs.ids().contains(&from) {
            true => {
                let next = self.tabs.active(from);
                self.is_changed(next);
                self.loads_restored(next);
                let view = self.views.get_mut(&from).expect("it is there");
                view.is_in_page = true;
                view.panel.leave_field();
            }
            false => self.view_goes(from),
        }
        self.tabs.uses(now);
        self.solving.comes_to_front(self.tabs[tab].window);
        self.is_changed(tab);
        let view = self.views.get_mut(&now).expect("it is there");
        view.is_in_page = true;
        (view.link.raise)();
    }

    /// The system's window of one that is no more closes.
    fn view_goes(&mut self, at: BrowserId) {
        if let Some(mut view) = self.views.remove(&at) {
            view.link.quit.close();
            view.panel_page.own.leaves(&mut self.solving);
            for of in &mut view.text_pages {
                of.own.leaves(&mut self.solving);
            }
            for of in &mut view.lists {
                of.leaves(&mut self.solving);
            }
        }
    }

    /// The window that takes another tab of this one's: itself, or for a popup the last one with tabs, where there is any.
    fn with_tabs(&self, at: BrowserId) -> Option<BrowserId> {
        let mut all = self.tabs.ids().into_iter().rev();
        let has = |at: &BrowserId| self.views.get(at).is_none_or(|view| !view.is_popup);
        Some(at).filter(has).or_else(|| all.find(has))
    }

    /// Puts another tab into the window of `by`, or into the last one with tabs, or into a new one.
    fn adds(&mut self, by: BrowserId, tab: Tab, opened: Opened) -> TabId {
        let Some(at) = self.with_tabs(by) else {
            return self.opens_window(tab, (None, None), false);
        };
        let was = self.tabs.active(at);
        let tab = self.tabs.adds(at, tab, opened);
        self.comes_to_front(at, was);
        if at != by
            && self.tabs.is_active(tab)
            && let Some(view) = self.views.get(&at)
        {
            (view.link.raise)();
        }
        tab
    }

    /// See `opener_policy::opens_alone`. So does what is in a tab of which nothing is known.
    fn opens_alone(&self, tab: TabId, origin: &Origin) -> bool {
        let page = self.tabs[tab].stands.as_ref();
        page.is_none_or(|page| opener_policy::opens_alone(page, origin))
    }

    /// A document opened a window that a script of it has, which is a tab where it may be one.
    fn is_opened(&mut self, opened: solving::Opened) {
        let Some(opener) = self.tab_of(opened.by) else {
            return;
        };
        let zoom = self.zooms.factor("about:blank");
        let window = self.view(opener).and_then(|view| view.window(zoom));
        let window = window.unwrap_or(Window::COMMON);
        let popup = opened.popup.as_ref().map(|of| self.fits(opener, of));
        let window = match &popup {
            Some(bounds) => as_popup(window, *bounds),
            None => Window {
                is_popup: false,
                ..window
            },
        };
        let area = [window.page.width, window.page.height];
        let origin = opened.document.origin().clone();
        // Its renderer was told that it has no hold on such a window.
        let may = !self.opens_alone(opener, &origin);
        let first = page_view::first(area);
        let opens = self.solving.opens_tab(opened, may, window.clone(), first);
        let Some((id, root)) = opens else {
            return;
        };
        let by = &self.tabs[opener];
        // §7.3.2.1: that of the page around the opener, where it is of the same origin.
        let policy = by.stands.as_ref().filter(|of| of.origin == origin);
        let stands = Stands {
            policy: policy.map_or(opener_policy::Policy::UnsafeNone, |of| of.policy),
            origin,
            is_initial: true,
        };
        let tab = Tab {
            is_popup: window.is_popup,
            solved: Some(root),
            stands: Some(stands),
            session: by.session.clone(),
            told: Some(window),
            ..Tab::new(id)
        };
        match &popup {
            Some(bounds) => self.opens_popup(opener, tab, bounds),
            None => {
                let at = self.tabs.of(opener).expect("just seen");
                let is_front = true;
                self.adds(at, tab, Opened::ByTab { opener, is_front })
            }
        };
    }

    fn fits(&self, by: TabId, asked: &Bounds) -> Bounds {
        match self.view(by) {
            Some(view) => view.fits(asked),
            None => fits(asked, SCREEN),
        }
    }

    /// The page of a popup has its window stand so. One of a tab is told that nothing came of it.
    fn places(&mut self, root: Root, asked: &Bounds) {
        let Some(tab) = self.tab_of(root) else {
            return;
        };
        let asked = self.fits(tab, asked);
        let of = &self.tabs[tab];
        let is_popup = of.is_popup && of.solved == Some(root);
        let told = of.told.clone();
        match self.view(tab).filter(|view| view.is_popup) {
            Some(view) if is_popup && self.asking().is_none() => {
                let is_new = told.is_none_or(|told| told.whole != asked);
                (view.link.stands)(asked);
                if is_new {
                    // The window says how it stands then.
                    return;
                }
            }
            None if is_popup && self.views.is_empty() => {
                let window = as_popup(told.unwrap_or(Window::COMMON), asked);
                self.tabs[tab].told = Some(window.clone());
                return self.solving.window(root, window);
            }
            _ => {}
        }
        self.tabs[tab].told = None;
        self.resize();
    }

    /// A document closes the window of a tab, which it may where a page opened that, or where there is nothing to go back to: HTML §7.2.2.1
    /// "script-closable".
    fn is_closed(&mut self, window: WindowId) {
        let Some(tab) = self.tab_with(window) else {
            return;
        };
        let around = self.tabs[tab].history.around();
        // The person who is asked about it already is not hurried by a page that says it again.
        let is_asked = self.tabs[tab].leaving.is_some();
        if !is_asked && (self.solving.is_opened(window) || around == (0, 0)) {
            self.closes(tab, false);
        }
    }

    /// The person is at a tab of the last session, which loads now.
    fn loads_restored(&mut self, tab: TabId) {
        if std::mem::take(&mut self.tabs[tab].is_restored)
            && let Some((navigation, entry)) = self.tabs[tab].history.again()
        {
            self.load(
                tab,
                entry,
                CacheMode::Default,
                (navigation, Whose::Person),
                None,
            );
        }
    }

    /// Another tab may stand before the person than was.
    fn comes_to_front(&mut self, at: BrowserId, was: TabId) {
        let tab = self.tabs.active(at);
        if tab != was {
            self.solving.comes_to_front(self.tabs[tab].window);
        }
        self.is_changed(tab);
        if let Some(view) = self.views.get_mut(&at).filter(|_| tab != was) {
            view.under = Under::nothing();
        }
        self.loads_restored(tab);
        if tab != was
            && let Some(of) = &mut self.tabs.get_mut(was).and_then(|of| of.dialog.as_mut())
        {
            // An alert stays for when the person comes back, and its page goes on. So does whether the page is left. The others are over.
            match of.by {
                By::Leave
                | By::Resend
                | By::Form
                | By::SignIn(_)
                | By::Files(_)
                | By::Silent(_)
                | By::Lock(_)
                | By::Stopped => {}
                By::Site => self.closes_dialog(was),
                // It stands there when the person comes back.
                By::Permission(..) => {}
                By::Page(_) if of.shown.cancel.is_some() => self.closes_dialog(was),
                By::Page(_) if std::mem::replace(&mut of.is_answered, true) => {}
                By::Page(by) => self.solving.answers(by.root.0, by.number, None),
            }
        }
        let Some(view) = self.views.get_mut(&at).filter(|_| tab != was) else {
            return;
        };
        view.is_in_page = true;
        view.panel.leave_field();
    }

    fn selects(&mut self, tab: TabId) {
        let Some(at) = self.tabs.of(tab) else {
            return;
        };
        let was = self.tabs.active(at);
        self.tabs.strip_mut(at).select(tab);
        self.comes_to_front(at, was);
    }

    /// The person comes to a tab that another window may have.
    fn goes_before(&mut self, tab: TabId) {
        self.selects(tab);
        if self.tabs.of(tab) != Some(self.tabs.front())
            && let Some(view) = self.view(tab)
        {
            (view.link.raise)();
        }
    }

    /// The windows of the last session are there again, of whose tabs each loads once the person is at it: the first in this one, the others
    /// each in one of its own. Whether there were any.
    fn opens_last(&mut self, at: BrowserId) -> bool {
        let last = self.kept.take_last();
        if last.is_empty() {
            return false;
        }
        let mut into = self.with_tabs(at);
        for window in last {
            let tabs = window.tabs.into_iter().map(|kept| {
                let entries = kept.entries.into_iter().map(Entry::restored);
                let history = NavigationController::restored(entries.collect(), kept.current);
                Tab::again(self.solving.tab(), history)
            });
            let tabs = tabs.collect();
            let was = into.take().map(|at| (at, self.tabs.active(at)));
            self.opens_again(tabs, (window.active, was.map(|(at, _)| at)), false);
            // A window that began with them has no other.
            if let Some((_, was)) = was {
                let of = &self.tabs[was];
                if of.history.current_url().is_none() && !of.history.is_loading() {
                    self.closed(was);
                }
            }
        }
        true
    }

    /// Tabs that were there are so again, behind those of a window or in one of their own, and one of them before the person.
    fn opens_again(
        &mut self,
        tabs: Vec<Tab>,
        (active, into): (usize, Option<BrowserId>),
        is_popup: bool,
    ) -> BrowserId {
        let mut tabs = tabs.into_iter().map(|tab| Tab { is_popup, ..tab });
        let (from, was) = (self.tabs.front(), into.map(|at| self.tabs.active(at)));
        let mut all = Vec::new();
        let at = match into {
            Some(at) => at,
            None => {
                let first = tabs.next().expect("a window has a tab");
                let (at, tab) = self.tabs.opens(first);
                all.push(tab);
                at
            }
        };
        all.extend(tabs.map(|tab| self.tabs.adds(at, tab, Opened::ByPerson)));
        let tab = all[active];
        self.tabs.strip_mut(at).select(tab);
        if into.is_none() {
            self.shows_window(at, from, (None, None), is_popup);
        }
        // In a window of its own none was before the person.
        self.comes_to_front(at, was.unwrap_or(tab));
        self.solving.comes_to_front(self.tabs[tab].window);
        at
    }

    /// The windows as the next session finds them, the one in front last. None while there are popups alone, which are of their page.
    fn as_kept(&self) -> Option<Vec<session_store::Window>> {
        self.with_tabs(self.tabs.front())?;
        let mut all = self.tabs.ids();
        all.retain(|at| self.views.get(at).is_none_or(|view| !view.is_popup));
        let all = all.into_iter().map(|at| self.window_as_kept(at));
        Some(all.filter(|window| !window.tabs.is_empty()).collect())
    }

    fn window_as_kept(&self, at: BrowserId) -> session_store::Window {
        let mut window = session_store::Window::default();
        for (id, tab) in self.tabs.strip(at).all() {
            let Some((entries, current)) = tab.history.entries() else {
                continue;
            };
            // An attack that was shown does not run once more by itself.
            let is_kept = |of: &&Entry| !of.is_attack;
            let current = entries[..=current].iter().filter(is_kept).count();
            let Some(current) = current.checked_sub(1) else {
                continue;
            };
            if id == self.tabs.active(at) {
                window.active = window.tabs.len();
            }
            let protected: Vec<&str> = self.zone.protected.all().collect();
            let entry = |entry: &Entry| match &protected[..] {
                [] => entry.as_kept(),
                all => {
                    let own = |own: Entry, host: &&str| own.without_site(host);
                    all.iter().fold(entry.clone(), own).as_kept()
                }
            };
            let entries = entries.iter().filter(is_kept).map(entry);
            window.tabs.push(session_store::Tab::of(entries, current));
        }
        window
    }

    /// Keeps the windows for the next session where that is due. When it is next.
    fn keeps_windows(&mut self) -> Option<Instant> {
        if self.kept.due().is_some_and(|due| due <= Instant::now()) {
            self.kept.writes(self.as_kept());
        }
        self.kept.due()
    }

    /// The person opens a tab, and names what stands in it.
    fn opens_empty(&mut self, at: BrowserId) -> TabId {
        let tab = Tab::new(self.solving.tab());
        let tab = self.adds(at, tab, Opened::ByPerson);
        self.names_address(tab);
        tab
    }

    /// The same in a window of its own.
    fn opens_window_empty(&mut self) {
        let tab = Tab::new(self.solving.tab());
        let tab = self.opens_beside(tab);
        self.names_address(tab);
    }

    /// The person is to name what stands in a new tab.
    fn names_address(&mut self, tab: TabId) {
        self.tabs[tab].editing = Some(Omnibox::of(TextEdit::default()));
        self.is_changed(tab);
    }

    /// The person or a page closes a tab, and with the last one the window.
    fn closes(&mut self, tab: TabId, is_person: bool) {
        let Some(at) = self.tabs.of(tab) else {
            return;
        };
        match self.tabs.strip(at).ids().count() {
            // The last one goes with the window.
            1 => self.window_closes(at),
            _ => self.leaves_page_for(tab, Why::TabCloses, is_person),
        }
    }

    fn closed(&mut self, tab: TabId) {
        let Some(at) = self.tabs.of(tab) else {
            return;
        };
        let was = self.tabs.active(at);
        let strip = self.tabs.strip_mut(at);
        let place = strip.place(tab);
        let Some(mut of) = strip.close(tab) else {
            // The others closed meanwhile.
            return self.window_closes(at);
        };
        self.drops_next(tab);
        if let Some(root) = of.solved {
            self.leaves_page(root, false);
        }
        self.solving.closes(of.window);
        self.zone.isolation.cuts(tab);
        let tab = place.and_then(|place| of.as_closed(place));
        self.remembers(at, tab.into_iter().collect(), 0);
        self.comes_to_front(at, was);
    }

    /// Keeps what closed for the person to have again.
    fn remembers(&mut self, at: BrowserId, tabs: Vec<ClosedTab>, active: usize) {
        if tabs.is_empty() {
            return;
        }
        if self.closed.len() == CLOSED {
            self.closed.remove(0);
        }
        self.closed.push(Closed {
            at,
            is_popup: self.views.get(&at).is_some_and(|view| view.is_popup),
            active: active.min(tabs.len() - 1),
            tabs,
        });
    }

    /// What one of a page's renderers said.
    fn hear_renderer(&mut self, who: solving::Who, event: PeerEvent) {
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        let document = self.solving.document(who).clone();
        let site = self.solving.top_level_site(who).clone();
        let mut heard = self.solving.hear(who, event, &mut zone);
        loop {
            let rest = std::mem::take(&mut heard.rest);
            self.has_heard(who, (&document, &site), heard);
            if rest.is_empty() {
                break;
            }
            let mut zone = solving::Zone {
                net: &mut self.net,
                fetch: &mut self.zone,
            };
            heard = self.solving.goes_on(who, rest, &mut zone);
        }
    }

    /// Ends the fetch of a request whose page wants no answer to it any more.
    fn gives_up(&mut self, fetch: FetchId) {
        self.zone.cancel(&mut self.net, fetch);
        if let Some(Then::Solving(owed)) = self.waiting.remove(&fetch) {
            self.solving.cancelled(owed);
        }
    }

    /// Does what the renderer's words come to, of a page whose document came in a tab of this site.
    fn has_heard(
        &mut self,
        who: solving::Who,
        (document, site): (&DocumentRecord, &Site),
        heard: solving::Heard,
    ) {
        for (fetch, owed) in heard.owed {
            self.waiting.insert(fetch, Then::Solving(owed));
        }
        for request in heard.cancels {
            let is_it =
                |then: &Then| matches!(then, Then::Solving(owed) if owed.is_of(who, request));
            // One that had its answer without a fetch, as a frame has that another renderer shows, crossed that answer: nothing is out for it.
            let found = self.waiting.iter().find(|(_, then)| is_it(then));
            if let Some(fetch) = found.map(|(fetch, _)| *fetch) {
                self.gives_up(fetch);
            }
        }
        for asked in heard.fonts {
            self.fonts.ask(who, asked);
        }
        for framed in heard.framed {
            self.frames(framed);
        }
        for opened in heard.opened {
            self.is_opened(opened);
        }
        if let Some(gone) = heard.gone {
            self.says_gone(who, document, &gone);
        }
        let own = self.owner(who.page()).map(|at| &self.views[&at]);
        let own = own.and_then(|view| view.own(who.page()));
        if let Some(own) = own {
            for said in heard.said {
                // What such a page comes to that is not built is a defect of this browser and nothing of the person's page.
                eprintln!(
                    "[host] @OWNSAID {}",
                    json_object!("page": own.name(), "what": format!("{said:?}"))
                );
            }
            return;
        }
        for said in heard.said {
            self.keep((document.clone(), site.clone()), said);
        }
        for of in heard.proposes {
            self.proposes(who.page(), of);
        }
        if let Some(units) = heard.done {
            eprintln!(
                "[host] @SOLVED {}",
                json_object!("url": document.url(), "units": units)
            );
        }
    }

    /// A renderer ended before its time: that of the page, whose place says so then, that of its solver, of which the panel does, or one of
    /// the browser's own.
    fn says_gone(&mut self, who: solving::Who, document: &DocumentRecord, gone: &solving::Gone) {
        let own = self.owner(who.page());
        let what = match own {
            Some(_) => "OWN",
            None if self.solving.is_workers(who.page()) => "WORKER",
            None if gone.is_framed => "FRAME",
            None if gone.is_visits => "PAGE",
            None => "SOLVER",
        };
        eprintln!(
            "[host] @{what}GONE {}",
            json_object!("url": document.url(), "why": &gone.why)
        );
        for view in self.views.values_mut() {
            view.changed = true;
            if view.panel_page.own.page() == Some(who.page()) {
                view.panel_page.ended();
                view.is_held = false;
                (view.link.show_panel)(None);
            }
            for of in &mut view.lists {
                if of.page() == Some(who.page()) {
                    of.ended();
                }
            }
            for (whose, of) in own_text::ALL.into_iter().zip(&mut view.text_pages) {
                if of.is_its(who.page()) && !of.ended() {
                    (view.link.show_texts)(whose, None);
                }
            }
        }
    }

    /// Takes what the solver says of a document, which came in a tab of this site.
    fn keep(&mut self, (document, site): (DocumentRecord, Site), said: solving::Said) {
        match said {
            solving::Said::Found(row, units) => {
                eprintln!(
                    "[host] @FOUND {}",
                    json_object!("url": document.url(), "identity": row.identity.to_string(), "sink": &row.sink, "source": row.sources.join(" and "),
                                 "poc": &row.poc, "attack": stated(&row.attack), "notAsked": !row.not_asked.is_empty(),
                                 "isApart": row.is_apart, "isSilent": row.is_silent, "units": units)
                );
                self.store.found(*row);
            }
            solving::Said::Record(row) => {
                eprintln!(
                    "[host] @RECORD {}",
                    json_object!("url": document.url(), "identity": row.identity.to_string(), "kind": format!("{:?}", row.kind),
                                       "method": row.method.spelled(), "address": spelled(&row.address), "resolved": row.resolved.as_ref(),
                                       "provenance": format!("{:?}", row.provenance), "heardOf": row.heard_of.clone(), "asks": asks(&row), "stands": stands(&row),
                                       "endpoints": groups::endpoints(&row).iter().map(ToString::to_string).collect::<Vec<_>>())
                );
                let speaker = Speaker {
                    top_level_site: site,
                    record: document,
                    place: "the page".to_owned(),
                };
                let speaker = numbered(&mut self.speakers, speaker);
                self.store.solved(*row, speaker);
            }
            solving::Said::Unled(record, by_person) => {
                eprintln!(
                    "[host] @UNLED {}",
                    json_object!("url": document.url(), "identity": record.to_string(), "byPerson": by_person)
                );
                (self.store).unled(&serialized_origin(document.origin()), record, by_person);
            }
            solving::Said::Attacked(record, run) => {
                eprintln!(
                    "[host] @REACHED {}",
                    json_object!("url": document.url(), "identity": record.to_string(), "attack": stated(&run.steps))
                );
                (self.store).attacked(&serialized_origin(document.origin()), record, *run);
            }
            solving::Said::Gap(construct, on) => {
                let partition = serialized_origin(document.origin());
                let (what, of) = (construct.message.clone(), construct.of.clone());
                let on_visit = matches!(on, On::Visit | On::VisitToo);
                let is_again = on == On::VisitToo;
                if self.store.lacks(&partition, construct, on_visit, is_again) {
                    eprintln!(
                        "[host] @GAP {}",
                        json_object!("url": document.url(), "what": what, "of": of, "on": format!("{on:?}"))
                    );
                }
            }
            solving::Said::Composed(number, came) => {
                for view in self.views.values_mut() {
                    view.changed |= view.panel.composed(number, &came);
                }
            }
            solving::Said::Threw(what, on) => eprintln!(
                "[host] @THREW {}",
                json_object!("url": document.url(), "what": what, "on": format!("{on:?}"))
            ),
        }
    }

    /// The page whose solver is that of the one that the person has before them.
    fn shown_solver(&self) -> Option<solving::PageId> {
        let shown = self.tabs[self.tabs.active(self.tabs.front())].solved;
        shown.map(|(page, _)| self.solving.solves(page))
    }

    /// How much memory the machine has left, as it was a moment ago at the most.
    fn free_room(&mut self) -> u64 {
        let now = Instant::now();
        let read = self.room.filter(|(at, _)| now < *at + READING);
        let read = read.unwrap_or_else(|| (now, platform::commit_room()));
        self.room.insert(read).1
    }

    /// Gives the solvers of the pages their next work, as many at once as there are processors beside the one that the person's
    /// page has: the page that they have before them first, and then the one that had least.
    fn give_work(&mut self) {
        let shown = self.shown_solver();
        self.solving.end_done(shown);
        let room = self.free_room();
        self.solving
            .begin_late(&self.pump, room.saturating_sub(RESERVE));
        let is_short = room < RESERVE || self.solving.is_short(room - RESERVE);
        if is_short && self.solving.end_one(shown) {
            // The room comes back as the process ends.
            self.room = None;
            return;
        }
        (self.solving).end_full(shown, room.saturating_sub(RESERVE));
        (self.solving).give_back(shown, room.saturating_sub(RESERVE));
        while self.solving.has_slot() {
            let next = (self.solving).ready(Instant::now(), shown, room.saturating_sub(RESERVE));
            let Some((page, _)) = next.min_by_key(|(page, had)| (Some(*page) != shown, *had))
            else {
                return;
            };
            self.solving
                .solve(page, shown, room.saturating_sub(RESERVE));
        }
    }

    /// Hands each fetch that ended to who began it.
    fn settle(&mut self) {
        for (fetch, socket) in self.zone.take_sockets() {
            let Some(Then::Solving(owed)) = self.waiting.remove(&fetch) else {
                panic!("a page alone opens a WebSocket");
            };
            let mut zone = solving::Zone {
                net: &mut self.net,
                fetch: &mut self.zone,
            };
            self.solving.opens(owed, socket, &mut zone);
        }
        while self.zone.has_finished() {
            // What a reply sets or takes away is there or gone before a script has the reply.
            self.tells_cookies();
            self.clears_storage();
            let Some((fetch, outcome)) = self.zone.next_finished() else {
                return;
            };
            let then = self.waiting.remove(&fetch);
            let mut outcome = outcome;
            if let Outcome::Response(response) = &mut outcome {
                response.served = self.serving.serves(fetch).map(Box::new);
                response.fetch = Some(fetch);
            }
            match then.expect("every fetch the session began waits in its table") {
                Then::Solving(owed) => {
                    let mut zone = solving::Zone {
                        net: &mut self.net,
                        fetch: &mut self.zone,
                    };
                    let brought = self.solving.answered(owed, outcome, &mut zone);
                    if brought.is_some() {
                        self.serving.brings(fetch, brought);
                    }
                }
                Then::WorkerScript(asks) => self.has_script(&asks, outcome),
                Then::Import(owed, at) => self.has_import(*owed, &at, outcome),
                Then::Ahead(at, number) => self.has_ahead(at, number, outcome),
                Then::Race(of) => self.has_race(of, outcome),
                Then::Seed {
                    tab,
                    entry,
                    navigation,
                } => self.responds(tab, entry, navigation, outcome),
                Then::File {
                    address,
                    suggested,
                    origin,
                    sites,
                } => self.keeps_answer((&address, sites), (&suggested, &origin), outcome),
                Then::Icon(tab, address, of) => {
                    if let (Outcome::Response(icon), Some(of)) = (&outcome, of)
                        && visit::is_unstored(&icon.headers)
                    {
                        self.solving.had_unstored(of);
                    }
                    if let Some(tab) = self.tabs.get_mut(tab) {
                        tab.icon.came(address, &outcome);
                    }
                }
                Then::PersonSend(at, n) => {
                    // The window may have closed.
                    if let Some(view) = self.views.get_mut(&at) {
                        view.panel.replied(n, outcome);
                        view.changed = true;
                    }
                }
            }
        }
    }

    /// The person has the tab be silent, or heard again.
    fn silences(&mut self, tab: TabId) {
        if let Some(of) = self.tabs.get_mut(tab) {
            let is_silent = of.sound != Sound::Silent;
            of.sound = if is_silent {
                Sound::Silent
            } else {
                Sound::None
            };
            self.solving.has_silent(of.window, is_silent);
            self.is_changed(tab);
        }
    }

    /// Has the strip show which tabs are heard.
    fn listens(&mut self) {
        for tab in self.tabs.tabs() {
            let of = &self.tabs[tab];
            let sound = match self.solving.is_heard(of.window) {
                _ if of.sound == Sound::Silent => continue,
                true => Sound::Loud,
                false => Sound::None,
            };
            if sound != of.sound {
                self.tabs[tab].sound = sound;
                self.is_changed(tab);
            }
        }
    }

    /// Goes on until the person closes the browser, or with no window until no page has anything left to do.
    pub fn run(&mut self) {
        while !platform::session_ending() {
            if platform::takes_close_requests() {
                for at in self.tabs.ids() {
                    self.window_closes(at);
                }
            }
            self.listens();
            let next_kept = [
                self.keeps_windows(),
                self.zone.cookies.settles(),
                self.local.settles(),
                self.zone.strict.settles(Instant::now()),
            ];
            let next_kept = next_kept.into_iter().flatten().min();
            if self.walls == Walls::Stand {
                self.take_second_starts();
            } else if let Walls::Told(_) = self.walls {
                let list = Page::List(OwnList::SiteSettings);
                let is_there = self.tabs.all().any(|(_, of)| of.page == list);
                if !is_there {
                    self.begins_without_walls();
                }
            }
            self.walls_go_on();
            let next_lock = self.locks_go_on(Instant::now());
            // Before the requests, which leave with the cookies that were set before them.
            let next_act = self.take_acts();
            self.solving.says_place(self.shown_solver(), Instant::now());
            self.zone.start_due(&mut self.net, Instant::now());
            self.downloads_go_on();
            self.files_go_on();
            self.asks_credentials();
            self.reaches_go_on();
            let next_silent = self.asks_about_silent();
            let next_news = self.solving.tells_windows();
            let next_picture = self.take_pictures();
            for page in self.solving.ends_hidden(Instant::now()) {
                self.gives_up_of(page, true);
            }
            let next_orphan = self.gives_up_written(Instant::now());
            let next_worker = self.solving.sweeps_workers(Instant::now());
            self.begins_next();
            self.solving.run_visits(Instant::now());
            let next_serving = self.workers_go_on();
            self.settle();
            let answers: Vec<_> = self.fonts.answers().collect();
            for (who, answer) in answers {
                if let Some(gone) = self.solving.give_font(who, answer) {
                    let document = self.solving.document(who).clone();
                    self.says_gone(who, &document, &gone);
                }
            }
            self.databases_leave();
            self.locks_leave();
            self.caches_go_on();
            self.hears_listed();
            let mut zone = solving::Zone {
                net: &mut self.net,
                fetch: &mut self.zone,
            };
            for (fetch, owed) in self.solving.replay(&mut zone) {
                self.waiting.insert(fetch, Then::Solving(owed));
            }
            self.asks_own();
            self.fold();
            self.take_person();
            self.solving.gives_pointer();
            let next_drag = self.solving.drag_goes_on();
            let next_front = self.onto_goes_on();
            self.drags_none();
            self.says_drag();
            let next_key = self.gives_keys();
            let next_read = self.clipboard_goes_on();
            self.aborts();
            for view in self.views.values_mut() {
                let own = (&self.pump, &mut self.solving);
                view.show_panel(own, &self.store, &mut self.zone, &self.speakers);
                for of in &mut view.text_pages {
                    of.goes_on((&self.pump, &mut self.solving));
                }
                for of in &mut view.lists {
                    of.goes_on(&mut self.solving);
                }
            }
            self.give_work();
            // Both behind the acts of the pages and of the person, by which one may be left and the last window closed.
            let next_leave = self.leaves_due();
            if self.is_over && self.pages_are_gone() {
                break;
            }
            // What each of these left to another is due at once.
            let (next_send, next_run) = (self.zone.next_due(), self.solving.next_run());
            let due = [
                next_act,
                next_news,
                next_picture,
                next_send,
                next_run,
                next_drag,
                next_front,
                next_leave,
                next_orphan,
                next_lock,
                next_kept,
                next_key,
                next_silent,
                next_read,
                next_worker,
                next_serving,
                self.ends_by,
                self.views.values().filter_map(View::news_at).min(),
                self.views.values().filter_map(|view| view.tells_at).min(),
                self.views.values().filter_map(|view| view.full.due()).min(),
            ];
            let due = due.into_iter().flatten().min();
            let waits = !self.waiting.is_empty()
                || !self.heads.is_empty()
                || !self.next.is_empty()
                || next_leave.is_some();
            if self.views.is_empty() && !waits && !self.solving.is_busy() {
                break;
            }
            // With no process left a window still takes the person's acts.
            let wait = || match self.pump.next_any(due) {
                Some(next) => next,
                None => self.pump.next_wake(),
            };
            let next = self.rests.resting(wait);
            match next {
                Next::Stop | Next::Due => {}
                // The person did something, a font is there, or the zone made a connection that the network process waits on.
                Next::Woken => self.net.connected(),
                Next::Peer(peer, event) => self.hear(peer, event),
            }
        }
        if !self.views.is_empty() {
            self.kept.writes(self.as_kept());
        }
        self.end();
    }

    fn hear(&mut self, peer: u64, event: PeerEvent) {
        if Some(peer) == self.net.peer_id() {
            for (send, answer) in self.net.take(event) {
                self.zone.on_answer(&mut self.net, send, answer);
            }
            // Those that left are the pages' before anything comes of them.
            self.settle();
            for (socket, event) in self.net.take_socket_events() {
                self.zone.on_socket(socket, &event);
                self.solving.hear_socket(socket, event);
            }
            for (send, event) in self.net.take_stream_events() {
                self.hear_stream(send, event);
            }
        } else if let Some(who) = self.solving.who(peer) {
            self.hear_renderer(who, event);
            if self.solving.has_films() {
                let room = self.free_room().saturating_sub(RESERVE);
                self.solving.run_films(&self.pump, room);
            }
        } else {
            self.solving.hears_films(peer, event);
        }
    }

    /// This came of the body of a reply, of a server's or of a service worker's.
    fn hear_stream(&mut self, send: u64, event: FromStream) {
        self.zone.on_stream(&mut self.net, send, &event);
        if self.zone.holds(&mut self.net, send, &event) {
            return;
        }
        if self.downloads.hears(send, &event) {
            return self.are_changed();
        }
        if self.hear_head(send, &event) || self.hear_next(send, &event) {
            return;
        }
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        self.solving.hear_stream(send, event, &mut zone);
    }

    /// The window closes, and its pages are left: HTML §7.5.9 Unloading documents. Whether they have heard it, and what they sent by that is answered,
    /// or their time is over: twice what a page has that is left while the browser stays, the second half for the requests.
    fn pages_are_gone(&mut self) -> bool {
        let now = Instant::now();
        if let Some(by) = self.ends_by {
            let is_sent = !self.solving.is_hiding(None) && self.waiting.is_empty();
            return is_sent || by <= now;
        }
        self.ends_by = Some(now + 2 * page_leave::HELD);
        for view in self.views.values() {
            view.link.quit.close();
        }
        for tab in self.tabs.tabs() {
            if let Some(root) = self.tabs[tab].solved.take() {
                self.leaves_page(root, false);
            }
        }
        for gone in self.zone.end_fetches(&mut self.net, true) {
            self.waiting.remove(&gone);
        }
        false
    }

    /// The session's end: the window closes, no request leaves any more, and another host may stand on the profile.
    fn end(&mut self) {
        for view in self.views.values() {
            view.link.quit.close();
        }
        if let Some(singleton) = &mut self.singleton {
            singleton.finishing();
        }
        self.zone.end_fetches(&mut self.net, false);
        self.fold();
        self.waiting.clear();
        self.solving.end_all();
        self.downloads.end();
        self.zone.cookies.ends();
        self.local.ends();
        self.zone.strict.ends();
        self.profile_files.ends();
        self.release_profile();
    }

    /// The profile let go of once nothing of this session changes it any more: the person's pages unloaded.
    fn release_profile(&mut self) {
        self.singleton = None;
        eprintln!("[host] @PROFILERELEASED {{}}");
    }

    /// Brings what the zone recorded since the last fold to the store.
    fn fold(&mut self) {
        fold_passive(&mut self.store, &mut self.zone, &mut self.speakers);
        for message in self.zone.cookies.news() {
            let of = String::new();
            (self.store).lacks(BROWSER, Construct { message, of }, true, false);
        }
    }

    /// Where the work on the page before the person stands.
    fn solver(&self, at: BrowserId) -> Solver {
        let of = &self.tabs[self.tabs.active(at)];
        if !self.switch.is_on() {
            return Solver::Off;
        }
        let site = self.own_site(self.tabs.active(at));
        if site.is_some_and(|site| self.switch.off(&site).is_some()) {
            return Solver::OffHere;
        }
        match of.solved.map(|(page, _)| self.solving.standing(page)) {
            None if of.history.is_loading() => Solver::Running,
            None => Solver::None,
            Some(solving::Standing::Off) => Solver::Unsolved,
            Some(solving::Standing::Done) => Solver::Done,
            Some(solving::Standing::Works) => Solver::Running,
            Some(solving::Standing::Gone) => Solver::Stopped,
            Some(solving::Standing::Paused) => Solver::Paused,
            // The one before the person goes on with what it has.
            Some(solving::Standing::Stands) if at == self.tabs.front() => Solver::Running,
            Some(solving::Standing::Stands) => Solver::Stands,
            Some(solving::Standing::Full(memory)) => Solver::Full(memory),
        }
    }

    /// Takes what the person did since the last turn, one act after what follows from the one before it.
    fn take_person(&mut self) {
        for at in self.tabs.ids() {
            self.panel_acts(at);
            while let Some(view) = self.views.get(&at)
                && let Ok(act) = view.link.acts.try_recv()
            {
                self.act(at, act);
                self.follow(at);
            }
            self.follow(at);
        }
    }

    /// Does what follows from the last act of the person, and from what is new of the solver and in the store, and shows it.
    fn follow(&mut self, at: BrowserId) {
        if !self.views.contains_key(&at) {
            return;
        }
        let solver = self.solver(at);
        let solved = self.tabs[self.tabs.active(at)].solved;
        let done = solved.map(|(page, _)| (self.solving.number(page), solver == Solver::Done));
        let spent = solved.map(|(page, _)| self.solving.fetched(page));
        let spent = spent.filter(|of| of.is_spent);
        let view = self.views.get_mut(&at).expect("just seen");
        let tab = self.tabs.active(at);
        let page = self.tabs[tab].history.current_url();
        view.has_news |= view.panel.turn(
            &mut self.store,
            &mut self.zone,
            &self.speakers,
            page,
            (solver, spent, done),
        );
        if let Some(copied) = view.panel.take_copied() {
            (view.copied, view.changed) = (Some(copied), true);
        }
        view.changed |= view.news_at().is_some_and(|at| at <= Instant::now());
        view.changed |= view.tells_at.is_some_and(|at| at <= Instant::now());
        view.changed |= view.full.is_said_enough(Instant::now());
        while let Some(asks) = view.panel.take_asks() {
            view.changed = true;
            match asks {
                send_form::Asks::Composes(of, set, renewed) => {
                    let zone = &mut self.zone;
                    let cookies = |document: &DocumentRecord| {
                        let site = Site::of_origin(document.origin());
                        zone.document_cookies((document, &site))
                    };
                    let number = self.solving.composes(&of, &set, &renewed, cookies);
                    view.panel.composes(number);
                }
                send_form::Asks::Stops(of, number) => self.solving.stops_composing(&of, number),
            }
        }
        for (n, leaving) in view.panel.take_sends() {
            let fetch = match leaving {
                Leaving::First(mut request, site) => {
                    request.not_before = Instant::now();
                    self.zone.begin(&mut self.net, *request, Some(site))
                }
                Leaving::Next(paused) => self.zone.resume(&mut self.net, *paused),
            };
            self.waiting.insert(fetch, Then::PersonSend(at, n));
        }
        // An opened proof is a load, since its payload runs as its page's own code does.
        if let Some(address) = view.panel.take_opened() {
            self.goes_to(tab, &address, Named::Attack);
        }
        self.settle();
        self.resize();
        self.show_state(at);
    }

    /// Tells the page before the person of the window's size where it is another, and each whether it is that one.
    fn resize(&mut self) {
        for at in self.tabs.ids() {
            self.resize_in(at);
        }
    }

    fn resize_in(&mut self, at: BrowserId) {
        self.keeps_screen(at);
        let active = self.tabs.active(at);
        let address = self.tabs[active].history.current_url();
        let zoom = self.zooms.factor(address.unwrap_or_default());
        let window = self.views.get(&at).and_then(|view| view.window(zoom));
        for tab in self.tabs.strip(at).ids().collect::<Vec<_>>() {
            let of = &mut self.tabs[tab];
            let was = of.told.clone();
            let new = match tab == active {
                true => window.clone().map(|now| Window {
                    is_popup: of.is_popup,
                    ..now
                }),
                // It keeps its size until it comes again.
                false => was.clone().map(|was| Window {
                    is_hidden: true,
                    owner: window.as_ref().map_or(was.owner, |now| now.owner),
                    ..was
                }),
            };
            let new = new.filter(|new| was.as_ref() != Some(new));
            if let Some((root, new)) = of.solved.zip(new) {
                of.told = Some(new.clone());
                self.solving.window(root, new);
            }
        }
        self.tells_full(at);
    }

    /// What the documents of the window are to hear of its size now, behind that.
    fn tells_full(&mut self, at: BrowserId) {
        let Some(view) = self.views.get_mut(&at) else {
            return;
        };
        while let Some(then) = view.full.then() {
            match then {
                full_screen::Then::Has(root, number) => {
                    let outer = |of: &(Root, _)| self.solving.container(of.0);
                    let all = std::iter::successors(self.solving.container(root), outer);
                    for (root, window) in all.collect::<Vec<_>>().into_iter().rev() {
                        view.full.owes(root, Tells::Frame(window, true));
                    }
                    view.full.owes(root, Tells::Own(true, number));
                }
                full_screen::Then::Left(tab, by) if self.tabs.of(tab).is_some() => {
                    for root in self.solving.documents_of(self.tabs[tab].window) {
                        let number = by.filter(|by| by.0 == root).map_or(0, |by| by.1);
                        view.full.owes(root, Tells::Own(false, number));
                    }
                }
                full_screen::Then::Left(..) => {}
            }
        }
        let solving = &mut self.solving;
        while let Some(tell) = view
            .full
            .next(|of| solving.container(of), |of| solving.is_seen(of))
        {
            solving.fills(tell);
        }
    }

    /// An element of a document asks for the screen, or the document gives it back. It gets it for an act of the person's just now in the page that
    /// they have before them, where the policy of the document has it, as FullscreenController of Chrome 159.
    fn fills(&mut self, root: Root, (is_on, number): (bool, u32), document: &DocumentRecord) {
        let root = self.solving.outermost(root);
        let act = self.may_copy(root).ok().filter(|_| is_on);
        let act = act.filter(|_| document.permissions.has("fullscreen"));
        let tab = self.tab_of(root);
        let tab = tab.filter(|tab| self.tabs[*tab].dialog.is_none() || !is_on);
        let at = tab.and_then(|tab| self.tabs.of(tab));
        let mut view = at.and_then(|at| self.views.get_mut(&at));
        let takes = |act: &Instant| {
            let view = view.as_mut();
            view.is_some_and(|view| view.full.takes_act(*act))
        };
        let act = act.filter(takes);
        match (tab.filter(|_| act.is_some()), view) {
            (Some(tab), Some(view)) => {
                let becomes =
                    (view.full).enters((tab, root, number), document.origin(), Instant::now());
                view.has_screen(becomes);
            }
            (_, Some(view)) if !is_on => match self.solving.container(root) {
                // The one around it has it no more by that, or an element of its own again.
                Some((around, window)) => {
                    view.full.owes(around, Tells::Frame(window, false));
                    view.full.owes(root, Tells::Own(false, number));
                }
                // Another tab's cannot take it.
                None if view.full.page().is_some_and(|(of, _)| Some(of) == tab) => {
                    let becomes = view.full.leaves(Some((root, number)));
                    view.has_screen(becomes);
                }
                None => view.full.owes(root, Tells::Own(false, number)),
            },
            _ => self.solving.fills(Tell {
                root,
                tells: Tells::Own(false, number),
                frames: Vec::new(),
            }),
        }
        if let Some(at) = at {
            self.tells_full(at);
        }
    }

    /// The page before the person in this window has the screen no more.
    fn leaves_screen(&mut self, at: BrowserId) {
        if let Some(view) = self.views.get_mut(&at) {
            let becomes = view.full.leaves(None);
            view.has_screen(becomes);
        }
    }

    /// A page has it as long as it is before the person, the document that asked for it is there and nothing is asked over it.
    fn keeps_screen(&mut self, at: BrowserId) {
        let Some((tab, root)) = self.views.get(&at).and_then(|view| view.full.page()) else {
            return;
        };
        let is_there = self.tabs.active(at) == tab && self.tab_of(root) == Some(tab);
        if !is_there || self.tabs[tab].dialog.is_some() {
            self.leaves_screen(at);
        }
    }

    fn act(&mut self, at: BrowserId, act: PersonAct) {
        self.sees_hearer();
        let is_press = match &act {
            PersonAct::Key(key) => key.pressed,
            PersonAct::Page(_, pointer) => matches!(pointer.act, OfPointer::Press { .. }),
            PersonAct::On(_) | PersonAct::Menu(..) | PersonAct::Picker(_) => true,
            _ => false,
        };
        let tab = self.tabs.active(at);
        if is_press {
            self.tabs[tab].budget.acts();
        }
        let is_elsewhere = match &act {
            PersonAct::On(Act::MarkerColour(_)) | PersonAct::Key(_) => false,
            PersonAct::Points(field, points) => {
                *field != Field::Marker && matches!(points, Points::Press { .. })
            }
            _ => is_press,
        };
        if is_elsewhere {
            self.keeps_marking(tab);
        }
        let is_let_go = matches!(&act, PersonAct::Page(_, of) if matches!(of.act, OfPointer::Release { button: 0, .. }));
        let drag = self.solving.dragged();
        let is_dragged = drag.is_some_and(|drag| drag.is_own() && !drag.is_outside());
        if is_let_go && is_dragged && self.falls_onto(at) {
            return;
        }
        // The row that asks hears of a press on itself, and the list of all of one beside it.
        let of_all = self.views.get(&at).expect("the person acts in a window");
        let of_all = of_all.lists[OwnList::SiteData as usize].page();
        let may_be_its = match &act {
            PersonAct::On(act) => matches!(act, Act::DialogRow(_)),
            PersonAct::Page(root, _) => of_all == Some(root.0),
            PersonAct::Key(_) => true,
            _ => false,
        };
        if is_press && !may_be_its && self.removal.ends() {
            self.are_changed();
        }
        let view = self
            .views
            .get_mut(&at)
            .expect("the person acts in a window");
        // What they do to the page is seen in its next picture.
        view.changed |= !matches!(
            act,
            PersonAct::Comes
                | PersonAct::Page(..)
                | PersonAct::Sees(_)
                | PersonAct::Draws(..)
                | PersonAct::Follows(_)
                | PersonAct::Picker(_)
        );
        let is_rest = match &act {
            PersonAct::Page(_, pointer) => matches!(pointer.act, OfPointer::Move),
            PersonAct::Key(_) | PersonAct::On(_) | PersonAct::Points(..) => false,
            _ => true,
        };
        // The words are gone as the person does something, until the pointer goes to another place.
        if !is_rest && !view.under.title.is_empty() {
            view.under.title.clear();
            view.changed = true;
        }
        match act {
            PersonAct::PanelWidth(width) => view.panel_width.write(width),
            // Residual. Not covered: that the page of another window has the focus no more, where that one is of no group with this one or is
            // another program's, and that a window that is minimized or covered is not seen. The next diff builds: both as `Input::Focuses` and
            // `Window::is_hidden` of the page that the system's events are about. Absence shows as: `hasFocus()` true in two windows.
            PersonAct::Comes => {
                self.tabs.uses(at);
                self.solving.comes_to_front(self.tabs[tab].window);
                // What the sites did meanwhile is in the list.
                if self.tabs[tab].page == Page::List(OwnList::SiteData) && self.listing.is_none() {
                    self.listing = Some(self.sites.lists());
                }
            }
            PersonAct::Closes => self.window_closes(at),
            PersonAct::Away => self.locks_all(),
            PersonAct::Display(display) => view.display = Some(display),
            PersonAct::Areas(sizes) => view.areas = sizes,
            PersonAct::Follows(asked) => view.full.follows(asked),
            PersonAct::Texts(asked) => view.text_pages[asked.whose as usize].asks(asked),
            PersonAct::Painted => match self.walls {
                Walls::Stand => self.opens_first(at, tab),
                Walls::Lost => {
                    self.opens_list(at, OwnList::SiteSettings);
                    self.walls = Walls::Told(at);
                }
                Walls::Told(_) => {}
            },
            PersonAct::Sees(sees) => self.solving.sees(&sees),
            PersonAct::Draws(root, number) => self.solving.draws(root, number),
            PersonAct::Picker(act) => self.solving.picked(act),
            PersonAct::Page(root, pointer) => {
                let is_panel = view.panel_page.own.page() == Some(root.0);
                if matches!(pointer.act, OfPointer::Press { .. }) {
                    self.tabs[tab].editing = None;
                    if let Some(find) = &mut self.tabs[tab].find {
                        find.has_keys = false;
                    }
                    view.is_in_page = !is_panel;
                    if view.is_in_page {
                        view.panel.leave_field();
                    }
                    view.changed = true;
                }
                let is_press = matches!(pointer.act, OfPointer::Press { .. });
                if is_panel && (is_press || !view.later.is_empty()) {
                    view.later.push_back(InPanel::Pointer(root, pointer));
                    self.panel_acts(at);
                } else {
                    self.has_pointer(at, root, pointer);
                }
            }
            PersonAct::Menu(number, does) => {
                let menu = self.menu.take_if(|(own, ..)| *own == number);
                if let Some(((_, root, asked), does)) = menu.zip(does) {
                    self.menu_does(root, asked, does);
                }
            }
            PersonAct::Pastes(to, contents) => {
                self.pasting = None;
                match (to, &contents.text) {
                    (Some(to), _) if self.hearer == Some(to) => {
                        if contents != Contents::default() {
                            self.solving.pastes(to, &clip_of(contents));
                        } else {
                            says_no_paste(
                                "the clipboard has another text than at the key, or none",
                            );
                        }
                    }
                    (None, Some(text)) if !self.page_has_keys(at) => {
                        self.pastes_in_field(at, text);
                    }
                    _ => says_no_paste("something else has the keys by now"),
                }
            }
            PersonAct::Permits([origin, name, state]) => {
                let site = self.permissions.is_told(&origin, &name, &state);
                self.is_permitted_anew(&site.expect("a permission of a site"));
            }
            PersonAct::Clipboard(root, contents) => self.has_clipboard(root, Some(contents)),
            PersonAct::Carries(of) => {
                let is_free = self.tabs[tab].dialog.is_none() && self.tabs[tab].leaving.is_none();
                if let Some(root) = self.front(at).filter(|_| is_free || of.is_none()) {
                    self.solving.carries(root, of.map(|of| *of));
                }
            }
            PersonAct::Outside(does) => {
                self.solving.drag_is_outside(does);
                self.shows_drag();
            }
            PersonAct::Falls => {
                if !self.falls_onto(at) {
                    self.solving.lets_fall();
                }
            }
            PersonAct::Onto(onto) => {
                self.onto = onto.map(|onto| (at, onto));
                let is_tab = matches!(onto, Some(Onto::Tab(_)));
                self.onto_front = is_tab.then(|| Instant::now() + FRONT);
                self.shows_drag();
            }
            // The drag has the keys, as it has the pointer, and Escape gives it up.
            PersonAct::Key(key) if self.solving.dragged().is_some_and(solving::Drag::is_own) => {
                if key.pressed && Command::of(&key) == Some(Command::Stop) {
                    self.solving.drag_ends();
                }
            }
            PersonAct::Key(key) => {
                // No page has a say in what is the browser's own before all, and none keeps the screen from the person.
                if view.full.page().is_some() && Command::of(&key) == Some(Command::Stop) {
                    if key.pressed {
                        self.leaves_screen(at);
                    }
                } else if self.is_reserved(at, &key) {
                    self.key(at, &key);
                } else {
                    self.typed.push_back((at, key));
                    self.gives_keys();
                }
            }
            PersonAct::MovesTab(tab, to) => self.tabs.strip_mut(at).moves(tab, to),
            PersonAct::TakesTab(tab, to) => self.takes_tab(tab, to),
            PersonAct::On(Act::Tab(tab)) => self.selects(tab),
            PersonAct::On(Act::CloseTab(tab)) => self.closes(tab, true),
            PersonAct::On(Act::Silences(tab)) => self.silences(tab),
            PersonAct::On(Act::NewTab) => _ = self.opens_empty(at),
            PersonAct::On(Act::Answers(is_ok)) => {
                let dialog = self.tabs[tab].dialog.as_ref();
                if dialog.is_some_and(|of| of.is_meant(Instant::now())) {
                    self.answers_dialog(tab, is_ok);
                }
            }
            PersonAct::On(Act::Site) => self.shows_site(tab),
            PersonAct::On(Act::Beside) => {}
            PersonAct::On(Act::DialogCloses) => {
                let dialog = self.tabs[tab].dialog.as_ref();
                if dialog.is_some_and(|of| of.is_meant(Instant::now())) {
                    self.dismisses(tab);
                }
            }
            PersonAct::Points(field, points) => self.hears_field(at, field, points),
            PersonAct::On(Act::Find(part)) => match part {
                find_bar::Part::Field => unreachable!("as the address is"),
                find_bar::Part::Goes(is_on) => self.finds_next(tab, is_on),
                find_bar::Part::Closes => self.closes_find(tab),
            },
            PersonAct::On(Act::DialogRow(row)) => {
                let now = Instant::now();
                let dialog = self.tabs[tab].dialog.as_ref();
                match dialog.filter(|of| of.is_meant(now)).map(|of| of.by) {
                    Some(By::Site) => self.turns_site_row(tab, row),
                    Some(_) => self.chooses(tab, |of| of.presses(row, now)),
                    None => {}
                }
            }
            PersonAct::On(Act::Suggestion(row)) => {
                let engine = self.engine.own();
                if let Some(own) = &mut self.tabs[tab].editing {
                    let does = own.picks(row, engine);
                    self.address_does(tab, does);
                }
            }
            PersonAct::On(Act::DialogOther) => self.chooses(tab, FileChooser::other),
            PersonAct::On(Act::DialogTurn(by)) => self.chooses(tab, |of| of.turns(by)),
            PersonAct::On(Act::EndsLine(None)) => {
                view.copied = None;
                view.changed = true;
            }
            PersonAct::On(Act::EndsLine(Some(number))) => {
                let stream = self.downloads.ends(number);
                self.are_changed();
                self.lets_go(stream);
            }
            PersonAct::On(Act::Marker) => self.marks(tab),
            PersonAct::On(Act::MarkerColour(colour)) => {
                if let Some(marking) = &mut self.tabs[tab].marking {
                    marking.has(colour);
                    self.is_changed(tab);
                }
            }
            PersonAct::On(Act::Address | Act::MarkerField | Act::DialogField(_)) => {
                unreachable!("the pointer is in a line there, which `PersonAct::Points` says");
            }
            PersonAct::On(act) => {
                view.is_in_page = false;
                view.panel.leave_field();
                self.toolbar(tab, act);
            }
        }
    }

    /// Sees what has the keys of the person, before anything that may change it: a key that a page was given is no more to be answered once
    /// something else had them, be it for a moment.
    fn sees_hearer(&mut self) {
        let at = self.tabs.front();
        let tab = &self.tabs[self.tabs.active(at)];
        let now = tab.solved.filter(|_| self.page_has_keys(at));
        let now = now.map(|root| self.solving.hearer(root));
        if std::mem::replace(&mut self.hearer, now) != now {
            self.solving.forgets_keys();
        }
    }

    /// Whether the document of the tab before the person has the keys.
    fn page_has_keys(&self, at: BrowserId) -> bool {
        let tab = &self.tabs[self.tabs.active(at)];
        let is_in_page = |view: &View| view.is_in_page || !view.is_panel_open;
        let is_finding = tab.find.as_ref().is_some_and(|find| find.has_keys);
        let is_written = tab.editing.is_some() || tab.marking.is_some();
        let is_own = is_written || tab.dialog.is_some() || is_finding;
        !is_own && self.views.get(&at).is_some_and(is_in_page)
    }

    /// The exact origin of the page whose address the person sees: that of the zone's record of its document, and before a new one is there no
    /// other than that. None of one that is no one else's.
    fn marked(&self, tab: TabId) -> Option<PermittedOrigin> {
        let of = &self.tabs[tab];
        let stands = of.stands.as_ref().filter(|_| of.solved.is_some())?;
        let is_ongoing = of.history.shows_ongoing(false);
        let is_its = |address: Url| origin_of_url(&address) == stands.origin;
        let is_there = !is_ongoing || of.address().is_some_and(is_its);
        PermittedOrigin::of(&stands.origin).filter(|_| is_there)
    }

    /// The person writes the marker of the page's origin, in its place.
    fn marks(&mut self, tab: TabId) {
        let view = self.tabs.of(tab).and_then(|at| self.views.get_mut(&at));
        let Some(view) = view.filter(|view| !view.full.is_on()) else {
            return;
        };
        view.is_in_page = false;
        view.panel.leave_field();
        let Some(origin) = self.marked(tab) else {
            return;
        };
        let of = &mut self.tabs[tab];
        of.editing = None;
        if let Some(find) = &mut of.find {
            find.has_keys = false;
        }
        of.marking = Some(Marking::of(&self.markers, origin));
        self.is_changed(tab);
    }

    /// They have written it, and do something else.
    fn keeps_marking(&mut self, tab: TabId) {
        if let Some(marking) = self.tabs[tab].marking.take() {
            marking.ends(&mut self.markers);
            // Another window may have a page of that origin.
            self.are_changed();
        }
    }

    fn marking_key(&mut self, tab: TabId, key: &Key) {
        let Some(marking) = &mut self.tabs[tab].marking else {
            unreachable!("asked while there is one");
        };
        match &key.key[..] {
            "Escape" => self.tabs[tab].marking = None,
            "Enter" => self.keeps_marking(tab),
            _ => _ = marking.field.key(key),
        }
        let is_done = self.tabs[tab].marking.is_none();
        if let Some(view) = self.view_mut(tab) {
            view.is_in_page |= is_done;
        }
        self.is_changed(tab);
    }

    /// The bar opens with the words that were looked for last, or has the keys again.
    fn opens_find(&mut self, tab: TabId) {
        if self.tabs[tab].solved.is_none() {
            return;
        }
        self.keeps_marking(tab);
        self.tabs[tab].editing = None;
        match &mut self.tabs[tab].find {
            Some(find) => {
                find.has_keys = true;
                find.field = TextEdit::of_all(&find.field.text);
            }
            None => self.tabs[tab].find = Some(Find::new(&self.words)),
        }
        self.is_changed(tab);
    }

    fn find_has_keys(&mut self, tab: TabId, has: bool) {
        self.tabs[tab].editing = None;
        if let Some(find) = &mut self.tabs[tab].find {
            find.has_keys = has;
        }
        self.is_changed(tab);
    }

    /// They are done with the bar: the place that they are at is selected, and the page has the keys.
    fn closes_find(&mut self, tab: TabId) {
        if let Some(find) = self.tabs[tab].find.take() {
            for (root, is_there) in find.ends() {
                self.solving.ends_find(root, is_there);
            }
        }
        if let Some(view) = self.view_mut(tab) {
            view.is_in_page = true;
            view.panel.leave_field();
        }
        self.is_changed(tab);
    }

    fn find_key(&mut self, tab: TabId, key: &Key) {
        let Some(find) = &mut self.tabs[tab].find else {
            unreachable!("asked while there is one");
        };
        match &key.key[..] {
            "Escape" => self.closes_find(tab),
            "Enter" => self.finds_next(tab, !key.modifiers.shift),
            _ => {
                let was = find.field.text.clone();
                find.field.key(key);
                if find.field.text != was {
                    self.searches_page(tab);
                }
            }
        }
    }

    /// Looks for the words of the bar in all documents of its tab.
    fn searches_page(&mut self, tab: TabId) {
        let of = &mut self.tabs[tab];
        let Some(find) = &mut of.find else {
            return;
        };
        self.words.clone_from(&find.field.text);
        if self.words.is_empty() {
            for (root, _) in find.ends() {
                self.solving.ends_find(root, false);
            }
            return find.rests();
        }
        self.searches += 1;
        let roots = self.solving.finds(of.window, self.searches, &self.words);
        let next = find.searches(self.searches, roots);
        self.goes_to_found(tab, next);
    }

    /// To the next place, or to the one before. The first act on a bar that opened with words looks for them.
    fn finds_next(&mut self, tab: TabId, is_on: bool) {
        let Some(find) = &mut self.tabs[tab].find else {
            return;
        };
        if find.is_at_rest() {
            return self.searches_page(tab);
        }
        let next = find.goes(is_on);
        self.goes_to_found(tab, next);
    }

    /// Has a renderer go on. One that is gone has no place more.
    fn goes_to_found(&mut self, tab: TabId, mut next: Option<ToNext>) {
        while let Some(asked) = next.take() {
            if !self.solving.finds_next(asked) {
                let find = self.tabs[tab].find.as_mut();
                next = find.and_then(|find| find.found(asked.root, asked.number, [0, 0]));
            }
        }
    }

    /// A renderer says what it has of a search.
    fn found(&mut self, root: Root, number: u32, said: [u32; 2]) {
        let Some(tab) = self.tab_of(root) else {
            return;
        };
        if let Some(find) = &mut self.tabs[tab].find {
            let next = find.found(root, number, said);
            self.goes_to_found(tab, next);
            self.is_changed(tab);
        }
    }

    /// A document says that the person asked for the menu there. It opens where they have that document before them and asked for it just now,
    /// by the zone's own record of what they did.
    fn opens_menu(&mut self, root: solving::Root, asked: Menu) {
        let shown = self.tab_of(root).filter(|tab| self.tabs.is_active(*tab));
        let Some(tab) = shown.filter(|tab| self.tabs[*tab].dialog.is_none()) else {
            return;
        };
        let since = self.solving.takes_menu(root.0, asked.is_by_key);
        let own = self.solving.outer(root).zip(since);
        let of = &self.tabs[tab];
        let Some((top, (outer, since))) = of.solved.zip(own) else {
            return;
        };
        let (before, behind) = of.history.around();
        let at = asked.is_by_key.then_some((outer, (asked.at.0, asked.at.1)));
        let rows = context_menu::rows(&asked, [before > 0, behind > 0]);
        self.menus += 1;
        self.menu = Some((self.menus, outer, asked));
        let offer = context_menu::Offer {
            number: self.menus,
            top,
            at,
            is_late: since > context_menu::LATE,
            rows,
        };
        if let Some(view) = self.view(tab) {
            (view.link.open_menu)(offer);
        }
    }

    fn menu_does(&mut self, root: solving::Root, asked: Menu, does: Does) {
        let copies = |address: Option<Str<_>>| {
            let address = address.expect("the row is there with it");
            if let Err(why) = clipboard::write(Selection::Clipboard, Contents::of_text(&*address)) {
                eprintln!("[host] @COPYREFUSED {}", json_object!("why": why));
            }
        };
        match does {
            Does::Browser(command) => {
                let at = self.tab_of(root).and_then(|tab| self.tabs.of(tab));
                if let Some(at) = at {
                    self.does(at, command);
                }
            }
            Does::CopiesLink => copies(asked.link),
            Does::CopiesImageAddress => copies(asked.image),
            Does::Asks(choice) => self.solving.chooses(root, choice),
        }
    }

    /// A field of the window's own is one line.
    fn pastes_in_field(&mut self, at: BrowserId, text: &str) {
        let text = text
            .trim_end_matches(['\r', '\n'])
            .replace(['\r', '\n'], " ");
        if !text.is_empty() {
            let key = Key {
                pressed: true,
                text,
                ..Key::default()
            };
            self.key(at, &key);
        }
    }

    /// Has what is on the clipboard come as `PersonAct::Pastes`, for a paste of the person's into what has the keys, if that is there still which
    /// they had before them as they asked.
    fn asks_clipboard(&mut self, at: BrowserId, of: Stamp) {
        let to = self.hearer.filter(|_| at == self.tabs.front());
        self.pasting = Some(Instant::now() + solving::ACTIVE);
        let view = &self.views[&at];
        let (later, waker) = (view.link.later.clone(), self.pump.waker());
        clipboard::read(Selection::Clipboard, of, move |contents| {
            // A session that has ended takes nothing.
            if later.send(PersonAct::Pastes(to, contents)).is_ok() {
                waker.wake();
            }
        });
    }

    /// When the person did in the page what it may put something on the clipboard for, if they have it before them.
    ///
    /// Residual. Not covered: a script's write whose parts come later than that holds, which Chrome judges as `write()` is called. The next
    /// diff builds: a `Did` that says so then, whose leave the parts have. Absence shows as: a button that copies what it has to fetch
    /// first, and copies nothing where that takes long.
    fn may_copy(&self, root: Root) -> Result<Instant, String> {
        let tab = self.tab_of(root).filter(|_| !self.views.is_empty());
        let is_shown = tab.is_some_and(|tab| self.tabs.is_active(tab));
        let act = self.solving.active_since(root.0).filter(|_| is_shown);
        act.ok_or_else(|| "no act of the person's is behind it".to_owned())
    }

    fn copies_rows(&mut self, root: Root, rows: &Rows) {
        let taken = self.may_copy(root).and_then(|act| {
            let taken = self.copied_picture.takes(root, act, rows);
            taken.map_err(str::to_owned)
        });
        if let Err(why) = taken {
            eprintln!("[host] @COPYREFUSED {}", json_object!("why": why));
        }
    }

    /// The page that the person has before them puts this on the clipboard, for what they did in it just now.
    fn copies(&mut self, root: Root, clip: Clipped) {
        let picture = self.copied_picture.taken(root);
        let refused = match self.may_copy(root) {
            Ok(_) => {
                let markup = |html: Str<MARKUP>| Markup {
                    text: html.to_string(),
                    part: None,
                };
                let contents = Contents {
                    text: clip.text.map(|text| text.to_string()),
                    html: clip.html.map(markup),
                    picture: picture.filter(|_| clip.has_picture),
                    // Other programs read the bytes, so they are what they say.
                    custom: (clip.custom)
                        .filter(|of| custom_data::read(of).is_some())
                        .map(|of| of.to_vec()),
                };
                match contents == Contents::default() {
                    true => Some("nothing of it came whole".to_owned()),
                    false => clipboard::write(Selection::Clipboard, contents).err(),
                }
            }
            Err(why) => Some(why),
        };
        if let Some(why) = refused {
            eprintln!("[host] @COPYREFUSED {}", json_object!("why": why));
        }
    }

    fn is_reserved(&self, at: BrowserId, key: &Key) -> bool {
        let is_full = self.views.get(&at).is_some_and(|view| view.full.is_on());
        Command::of(key).is_some_and(|of| self.page_has_keys(at) && of.is_reserved(is_full))
    }

    /// The person's keys go on in their order, each to what has the keys once the one before it did what it does: Ctrl and 2, and at once Ctrl and
    /// 1, are two changes of the tab. When a key that waits goes on at the latest.
    fn gives_keys(&mut self) -> Option<Instant> {
        while !self.typed.is_empty() {
            let now = Instant::now();
            let paste = self.pasting.filter(|until| *until > now);
            if let Some(until) = paste.or_else(|| self.solving.next_key(now)) {
                return Some(until);
            }
            let (at, key) = self.typed.pop_front().expect("just seen");
            if self.views.contains_key(&at) {
                self.sees_hearer();
                self.key(at, &key);
            }
        }
        None
    }

    fn key(&mut self, at: BrowserId, key: &Key) {
        let tab = self.tabs.active(at);
        let view = self
            .views
            .get_mut(&at)
            .expect("the person acts in a window");
        let is_full = view.full.is_on();
        let command = Command::of(key);
        let is_in_page = self.page_has_keys(at);
        // What else has the keys has its own use for Escape, and a line for those of its caret.
        let own = command.filter(|of| match is_in_page {
            true => of.is_reserved(is_full),
            false => *of != Command::Stop && !text_edit::is_of_line(key),
        });
        let is_done = |of: &Command| key.pressed && (!key.repeat || of.repeats());
        if own.is_some() {
            if let Some(command) = own.filter(is_done) {
                self.does(at, command);
            }
            return;
        }
        if self.tabs[tab].marking.is_some() {
            if key.pressed {
                self.marking_key(tab, key);
            }
        } else if self.tabs[tab].editing.is_some() {
            if key.pressed {
                self.edit(tab, key);
            }
        } else if self.tabs[tab].dialog.is_some() {
            if key.pressed {
                self.dialog_key(tab, key);
            }
        } else if self.tabs[tab]
            .find
            .as_ref()
            .is_some_and(|find| find.has_keys)
        {
            if key.pressed {
                self.find_key(tab, key);
            }
        } else if let (true, Some(what)) = (is_in_page, &key.composes) {
            if let Some(root) = self.front(at) {
                self.solving.has_method_do(root, composed(what));
            }
        } else if is_in_page {
            let or = command.filter(is_done);
            let front = self.front(at);
            if let Some(root) = front.filter(|_| is_enter(key)) {
                let view = self.views.get_mut(&at).expect("just seen");
                view.is_acted(root.0);
            }
            let left = match (front, keyed(key)) {
                (Some(root), Some(key)) => self.solving.key(root, key, or),
                _ => or,
            };
            if let Some(command) = left {
                self.does(at, command);
            }
        } else {
            let view = self.views.get_mut(&at).expect("just seen");
            view.later.push_back(InPanel::Key(key.clone()));
            self.panel_acts(at);
        }
    }

    /// The page has this of the pointer.
    fn has_pointer(&mut self, at: BrowserId, root: Root, pointer: Pointer) {
        let is_pressed = matches!(pointer.act, OfPointer::Press { .. });
        let is_button = is_pressed || matches!(pointer.act, OfPointer::Release { .. });
        let is_released = matches!(pointer.act, OfPointer::Release { button: 0, .. });
        // On Windows a window that has no button held any more is told once more where the pointer is, behind ReleaseCapture, and Chrome 159's pages
        // hear of that as of a move.
        let is_told_again =
            cfg!(windows) && is_button && pointer.buttons == 0 && self.solving.dragged().is_none();
        let again = is_told_again.then(|| Pointer {
            act: OfPointer::Move,
            moved: At(0.0, 0.0),
            ..pointer.clone()
        });
        self.solving.person(root, Input::Pointer { pointer });
        if let Some(pointer) = again {
            self.solving.person(root, Input::Pointer { pointer });
        }
        let view = self
            .views
            .get_mut(&at)
            .expect("the person acts in a window");
        if is_button {
            let is_panel = view.panel_page.own.page() == Some(root.0);
            view.is_held = is_panel && is_pressed;
            if is_panel {
                view.pressed = Some(self.solving.inputs(root.0));
            }
        }
        if is_released {
            view.is_acted(root.0);
        }
    }

    /// The panel has what waits, in its order: each once its page has said what the last press before it is for, and one of the pointer once what
    /// that led to is before the person, but for what the pointer does until the button is up.
    fn panel_acts(&mut self, at: BrowserId) {
        if let Some(view) = self.views.get_mut(&at) {
            view.is_through(&self.solving);
        }
        while let Some(view) = self.views.get_mut(&at)
            && let Some(first) = view.later.front()
        {
            let page = view.panel_page.own.page();
            let is_press = matches!(
                first,
                InPanel::Pointer(
                    _,
                    Pointer {
                        act: OfPointer::Press { .. },
                        ..
                    }
                )
            );
            // It is pressed on what the person sees: what the page was given would take the place of that until the button is up.
            if is_press && page.is_some() && view.is_panel_open && view.given.is_some() {
                return;
            }
            if let (Some(inputs), Some(page), true) = (view.pressed, page, view.is_panel_open) {
                let is_drawn = !view.changed && !view.is_panel_due && view.given.is_none();
                if !self.solving.is_through(page, inputs)
                    || matches!(first, InPanel::Pointer(..)) && !is_drawn && !view.is_held
                {
                    return;
                }
            }
            view.pressed = None;
            match view.later.pop_front().expect("just seen") {
                InPanel::Key(key) => {
                    view.changed = true;
                    // One that the panel has no use for scrolls its document.
                    if !(key.pressed && view.panel.key(&key))
                        && let (Some(page), Some(given)) = (page, keyed(&key))
                    {
                        if is_enter(&key) {
                            view.is_acted(page);
                        }
                        self.solving.key((page, solving::DOCUMENT), given, None);
                    }
                }
                InPanel::Pointer(root, pointer) => self.has_pointer(at, root, pointer),
            }
        }
    }

    /// Does what a key of the browser's own is for, or a place in a menu.
    pub fn does(&mut self, at: BrowserId, command: Command) {
        let tab = self.tabs.active(at);
        let to = match command {
            Command::NewTab => {
                self.opens_empty(at);
                return;
            }
            Command::NewWindow => return self.opens_window_empty(),
            Command::CloseTab => return self.closes(tab, true),
            Command::CloseWindow => return self.window_closes(at),
            Command::RestoreTab => return self.restores_tab(at),
            Command::Beside(by) => Some(self.tabs.strip(at).beside(by)),
            Command::At(place) => self.tabs.strip(at).at(place),
            Command::MovesTab(by) => {
                let place = self.tabs.strip(at).place(tab);
                let place = place.and_then(|place| place.checked_add_signed(by));
                if let Some(place) = place {
                    self.tabs.strip_mut(at).moves(tab, place);
                    self.is_changed(tab);
                }
                return;
            }
            Command::Find => return self.opens_find(tab),
            Command::Marker => return self.marks(tab),
            Command::Site => return self.shows_site(tab),
            Command::FindNext(is_on) => {
                if self.tabs[tab].find.is_none() {
                    self.opens_find(tab);
                }
                return self.finds_next(tab, is_on);
            }
            // To the page, or to the field of the window's own that has the keys.
            Command::Paste => {
                self.sees_hearer();
                return self.asks_clipboard(at, clipboard::stamp(Selection::Clipboard));
            }
            Command::Back => return self.toolbar(tab, Act::Back),
            Command::Forward => return self.toolbar(tab, Act::Forward),
            Command::Reload => return self.toolbar(tab, Act::Reload),
            Command::ReloadAnew => return self.reloads(tab, CacheMode::Reload),
            Command::Stop => return self.toolbar(tab, Act::Stop),
            Command::Location | Command::Search => {
                let view = &self.views[&at];
                // The bar is not there in full screen, and that of a popup takes nothing.
                if !view.full.is_on() && !view.is_popup {
                    let own = self.edits_address(at);
                    own.edit.selects_all();
                    if command == Command::Search {
                        self.tabs[tab].editing = Some(self.with_known(tab, Omnibox::of_search));
                    }
                }
                return;
            }
            Command::FullScreen => {
                let view = self
                    .views
                    .get_mut(&at)
                    .expect("the person acts in a window");
                let becomes = view.full.is_pressed(Instant::now());
                return view.has_screen(becomes);
            }
            Command::List(list) => return self.opens_list(at, list),
            Command::Zoom(zooms) => return self.zooms(tab, zooms),
            Command::Panel => {
                let view = self
                    .views
                    .get_mut(&at)
                    .expect("the person acts in a window");
                return view.toggle_panel();
            }
        };
        if let Some(tab) = to {
            self.selects(tab);
        }
    }

    /// Gives the site before the person another zoom. `resize` tells the page.
    fn zooms(&mut self, tab: TabId, zooms: Zooms) {
        let address = self.tabs[tab].history.current_url();
        if self.zooms.does(zooms, address.unwrap_or_default()) {
            self.are_changed();
        }
    }

    fn reloads(&mut self, tab: TabId, cache_mode: CacheMode) {
        if let Some((navigation, entry)) = self.tabs[tab].history.reload(true) {
            self.load(tab, entry, cache_mode, (navigation, Whose::Person), None);
        }
    }

    /// The tab that was closed last is there again, where it was, with its history: TabRestoreService. Behind all of them comes the window of the
    /// last session.
    fn restores_tab(&mut self, at: BrowserId) {
        let Some(closed) = self.closed.pop() else {
            _ = self.opens_last(at);
            return;
        };
        let into = self.tabs.ids().into_iter().find(|at| *at == closed.at);
        let places: Vec<usize> = closed.tabs.iter().map(|of| of.place).collect();
        let tabs = closed.tabs.into_iter().map(|of| Tab {
            session: of.session,
            ..Tab::again(self.solving.tab(), of.history)
        });
        let tabs = tabs.collect();
        let at = self.opens_again(tabs, (closed.active, into), closed.is_popup);
        match into {
            Some(_) => {
                let tab = self.tabs.active(at);
                self.tabs.strip_mut(at).moves(tab, places[0]);
                self.goes_before(tab);
            }
            // Others that closed in that window before it have it again.
            None => {
                let there = self.closed.iter_mut().filter(|of| of.at == closed.at);
                there.for_each(|of| of.at = at);
            }
        }
    }

    fn toolbar(&mut self, tab: TabId, act: Act) {
        let of = &mut self.tabs[tab];
        match act {
            Act::Back | Act::Forward => {
                let by = if matches!(act, Act::Back) { -1 } else { 1 };
                if let Some(delta) = of.history.beyond(by) {
                    self.traverses(tab, delta, None);
                }
            }
            Act::Reload => self.reloads(tab, CacheMode::NoCache),
            Act::Stop => {
                let is_open = std::mem::take(&mut of.is_open);
                of.history.stop();
                (of.leaving, of.resends, of.held) = (None, None, None);
                of.dialog
                    .take_if(|of| matches!(of.by, By::Leave | By::Resend | By::Form));
                let window = of.window;
                if is_open {
                    self.solving.stops(window);
                }
            }
            Act::TogglePanel => {
                let view = self.view_mut(tab).expect("the person acts in a window");
                view.toggle_panel();
            }
            Act::Zoom(zooms) => self.zooms(tab, zooms),
            Act::Tab(_)
            | Act::CloseTab(_)
            | Act::Silences(_)
            | Act::NewTab
            | Act::Suggestion(_)
            | Act::Answers(_)
            | Act::Address
            | Act::DialogField(_)
            | Act::Find(_)
            | Act::DialogRow(_)
            | Act::DialogOther
            | Act::DialogCloses
            | Act::Beside
            | Act::Site
            | Act::Marker
            | Act::MarkerField
            | Act::MarkerColour(_)
            | Act::DialogTurn(_)
            | Act::EndsLine(_) => {
                unreachable!("they were taken before");
            }
        }
    }

    /// The person writes in the address from now on, if they do not yet.
    fn edits_address(&mut self, at: BrowserId) -> &mut Omnibox {
        let view = self.views.get_mut(&at);
        let view = view.expect("the person acts in a window");
        // Once the bar has the keys no more, the page has them.
        view.is_in_page = true;
        view.panel.leave_field();
        let tab = self.tabs.active(at);
        self.keeps_marking(tab);
        let of = &mut self.tabs[tab];
        of.refused = None;
        let address = of.address_text();
        of.editing
            .get_or_insert_with(|| Omnibox::of(TextEdit::of(&address)))
    }

    /// What the pointer does in a line of the browser's own.
    fn hears_field(&mut self, at: BrowserId, field: Field, points: Points) {
        let tab = self.tabs.active(at);
        let is_press = matches!(points, Points::Press { .. });
        match field {
            Field::Address => {
                let is_new = self.tabs[tab].editing.is_none();
                if is_new && !is_press {
                    return;
                }
                let of = self.edits_address(at);
                of.edit.points(points);
                if is_press {
                    of.closes();
                }
                let has_selected = of.edit.has_selected();
                let of = &mut self.tabs[tab];
                if is_press {
                    of.is_entered = is_new;
                } else if points == Points::Release
                    && std::mem::take(&mut of.is_entered)
                    && !has_selected
                {
                    self.edits_address(at).edit.selects_all();
                }
            }
            Field::Marker => {
                if let Some(marking) = &mut self.tabs[tab].marking {
                    marking.field.points(points);
                }
            }
            Field::Find => {
                if is_press {
                    self.find_has_keys(tab, true);
                }
                if let Some(find) = &mut self.tabs[tab].find {
                    find.field.points(points);
                }
            }
            Field::Dialog(place) => {
                if self.tabs[tab].chooser.is_some() {
                    self.chooses(tab, |of| of.points(points));
                } else if let Some(dialog) = &mut self.tabs[tab].dialog
                    && let Some(field) = dialog.shown.fields.get_mut(place)
                {
                    field.edit.points(points);
                    dialog.shown.at = place;
                }
            }
        }
        self.is_changed(tab);
    }

    /// A key of the person's while they edit the address.
    fn edit(&mut self, tab: TabId, key: &Key) {
        let of = &mut self.tabs[tab];
        let address = of.address_text();
        let Some(own) = &mut of.editing else {
            unreachable!("asked while the address is edited");
        };
        match key.key.as_str() {
            // OmniboxEditModel::OnEscapeKeyPressed: the list goes, then the address is there again, and one that is stays, whose key is the
            // browser's.
            "Escape" if own.gives_back() => {}
            "Escape" => {
                let address = TextEdit::of_all(&address);
                let was = std::mem::replace(own, Omnibox::of(address));
                let edit = &own.edit;
                if was.edit.text == edit.text && was.edit.selected() == edit.selected() {
                    self.toolbar(tab, Act::Stop);
                }
            }
            "Enter" => {
                let does = own.enters(self.engine.own());
                self.address_does(tab, does);
            }
            "Delete" if key.modifiers.shift && own.has_kept() => own.forgets(&mut self.visited),
            _ => {
                let mut own = of.editing.take().expect("just seen");
                self.with_known(tab, |known| own.key(key, known));
                self.tabs[tab].editing = Some(own);
            }
        }
    }

    /// What the address bar of this tab proposes from, given to who proposes.
    fn with_known<T>(&self, of: TabId, does: impl FnOnce(&Known<'_>) -> T) -> T {
        let others = self.tabs.all().filter(|(id, _)| *id != of);
        let address = |tab: &Tab| tab.history.current_url().map(str::to_owned);
        let tabs = others.filter_map(|(id, tab)| Some((id, address(tab)?)));
        does(&Known {
            history: &self.visited,
            engine: self.engine.own(),
            tabs: &tabs.collect::<Vec<_>>(),
        })
    }

    /// What the person chose in the address bar of this tab.
    fn address_does(&mut self, tab: TabId, does: OfBar) {
        match does {
            OfBar::Goes { address, is_typed } => {
                let by = match is_typed {
                    true => Named::Typed,
                    false => Named::Otherwise,
                };
                self.goes_to(tab, &address, by);
            }
            OfBar::Tab(to) => {
                self.tabs[tab].editing = None;
                self.goes_before(to);
            }
            OfBar::Chooses(engine, address) => {
                self.engine.chooses(engine);
                match address {
                    Some(address) => self.goes_to(tab, &address, Named::Otherwise),
                    None => {
                        self.tabs[tab].editing = Some(self.with_known(tab, Omnibox::of_search));
                    }
                }
            }
            OfBar::Stays => {}
            OfBar::Refused(why) => {
                let of = &mut self.tabs[tab];
                (of.refused, of.editing) = (Some(why), None);
            }
        }
        self.is_changed(tab);
    }

    /// Hands the window what it is to show, where that is not what it shows.
    fn show_state(&mut self, at: BrowserId) {
        let asks = self.host_asks(at);
        let active = self.tabs.active(at);
        let has_site = self.tabs[active].solved.is_some() && self.site_of(active).is_some();
        let own_site = self.own_site(active);
        let is_isolated = own_site.is_some_and(|site| self.zone.isolation.has(&site));
        let marking = self.tabs[active].marking.as_ref();
        let marker = self.marked(active);
        let marker = marker.map(|of| marker::Shown::of(&self.markers, &of, marking));
        let colour = |id: TabId| Some(self.markers.of(&self.marked(id)?)?.colour);
        let ids = self.tabs.strip(at).ids();
        let colours: BTreeMap<TabId, _> = ids.filter_map(|id| Some((id, colour(id)?))).collect();
        let is_settings = self.tabs[active].page == Page::List(OwnList::SiteSettings);
        let settings = is_settings.then(|| self.site_settings());
        let own = self.tabs[active].dialog.as_ref();
        let own = own.filter(|of| of.by == By::Site);
        let row = own.and_then(|of| Some(of.shown.rows.as_ref()?.at));
        let of_site = row.and_then(|row| self.site_box(active, row));
        if let (Some(shown), Some(of)) = (of_site, &mut self.tabs[active].dialog) {
            of.shown = shown;
        }
        let Some(view) = self.views.get_mut(&at).filter(|view| view.changed) else {
            return;
        };
        if asks && !view.is_asking {
            // A popup of a page may stand in front of it.
            (view.link.raise)();
        }
        view.is_asking = asks;
        (view.changed, view.is_panel_due) = (false, true);
        self.kept.changes(Instant::now());
        (view.has_news, view.told) = (false, Instant::now());
        self.removal.is_shown(active, Instant::now());
        let dialog = self.tabs[active].dialog.as_mut().map(|of| {
            of.is_shown(Instant::now());
            of.shown.clone()
        });
        let of = &self.tabs[active];
        let page = match (&of.page, of.solved) {
            (Page::None, Some(root)) if self.solving.is_live(root.0) => Page::Runs,
            (Page::None, Some(_)) => Page::Crashed,
            (Page::List(list), _) => {
                let list = *list;
                let page = &mut view.lists[list as usize];
                let (turned, now) = (page.turned, history_store::now());
                let new = match list {
                    OwnList::History => {
                        let kept = [self.visited.standing(), self.kept.standing()];
                        Some(history_page::body(&self.visited, kept, turned, now))
                    }
                    OwnList::SiteData => {
                        let data = self.site_data.as_ref();
                        let asks = |site: &str| self.removal.asks(active, site);
                        data.map(|data| site_data_page::body(data, turned, asks, now))
                    }
                    OwnList::SiteSettings => {
                        let settings = settings.as_ref().expect("the list is before the person");
                        Some(site_settings_page::body(settings, turned))
                    }
                };
                let stands = view.stands_in(0);
                let page = &mut view.lists[list as usize];
                page.show((&self.pump, &mut self.solving), stands, new);
                Page::Runs
            }
            (page, _) => page.clone(),
        };
        for (own, list) in view.lists.iter_mut().zip(OwnList::ALL) {
            if of.page != Page::List(list) {
                own.leaves(&mut self.solving);
            }
        }
        let now = Instant::now();
        let link = view.under.link.passes(now).cloned();
        view.tells_at = view.under.due();
        let tip = Some(view.under.title.clone());
        let is_due = (view.under.due..view.under.due + tooltip::STAYS).contains(&now);
        let tip = tip.filter(|tip| !tip.is_empty() && is_due);
        let own = view.lists.iter().find_map(ListPage::page);
        let own = own.map(|page| (page, solving::DOCUMENT));
        let front = of.solved.or(own);
        let [findings, requests, ..] = view.panel.counts().map(|(held, _)| held);
        let solver = view.panel.solver();
        let is_panel_gone = view.panel_page.own.is_gone();
        let is_live = |root: Root| self.solving.is_live(root.0);
        let tabs = self.tabs.strip(at).all();
        let one = |(id, tab): (TabId, &Tab)| TabShown {
            marker: colours.get(&id).copied(),
            ..shown(id, tab, is_live)
        };
        let tabs: Vec<TabShown> = tabs.map(one).collect();
        let address = of.history.current_url().unwrap_or_default();
        let title = Some(of.title.trim()).filter(|title| !title.is_empty());
        let title = named(title.unwrap_or(&of.address_text()));
        if view.title != title {
            (view.link.names)(&title);
            view.title = title;
        }
        let zoom = self.zooms.of(address);
        (view.link.show)(Arc::new(Shown {
            tabs,
            active,
            front,
            editing: of.editing.as_ref().map(|of| of.edit.clone()),
            search: of.editing.as_ref().filter(|of| of.searches).map(|_| {
                let own = self.engine.own();
                own.map_or(String::new(), |own| own.name.clone())
            }),
            link,
            tip,
            suggestions: of.editing.as_ref().and_then(Omnibox::shown),
            can_back: of.history.around().0 > 0,
            can_forward: of.history.around().1 > 0,
            page,
            refused: of.refused.clone(),
            is_panel_open: view.is_panel_open,
            is_full: view.full.is_on(),
            asked: view.full.asked(),
            full: view.full.words(Instant::now()),
            is_popup: view.is_popup,
            is_panel_gone,
            is_panel_written: view.panel.is_written() && !view.is_in_page,
            has_site,
            is_isolated,
            marker,
            zoom,
            dialog,
            downloads: view
                .copied
                .iter()
                .map(copied)
                .chain(self.downloads.lines())
                .collect(),
            find: of.find.as_ref().map(Find::shown),
            findings,
            requests,
            solver,
        }));
    }
}

/// How a document came to an entry of its own.
fn within(how: &How) -> Goes {
    match how {
        How::Pushed => Goes::Pushed,
        How::Replaced => Goes::Replaced,
        How::Went { delta } => Goes::Went(delta.0),
    }
}

/// An address as the history has it, and as the person sees it: without a name and a password, which kFormatUrlOmitUsernamePassword leaves out
/// since a host may be spelled in them.
fn kept_as(address: &str) -> Option<String> {
    seen_as(address).map(|url| url.to_string())
}

fn seen_as(address: &str) -> Option<Url> {
    let mut url = Url::parse(address, None)?;
    url.set_username("");
    url.set_password("");
    Some(url)
}

/// The system's clipboard for a renderer. The markup is any program's, and only the renderer that gets it reads it.
fn clip_of(contents: Contents) -> Clip {
    let html = contents.html.unwrap_or_default();
    Clip {
        text: contents.text.and_then(Str::new),
        html: Some(html.text)
            .filter(|of| !of.is_empty())
            .and_then(Str::new),
        part: html.part,
        picture: contents.picture.and_then(|of| Bytes::new(of.file)),
        custom: contents.custom.and_then(Bytes::new),
    }
}

/// What the system calls a window with this page, of whose title a line is enough.
fn named(title: &str) -> String {
    const MOST: usize = 200;
    let line = title.chars().filter(|c| !c.is_control()).take(MOST);
    let line: String = line.collect();
    match line.is_empty() {
        true => "APIClient".to_owned(),
        false => format!("{line} - APIClient"),
    }
}

/// What of a tab stands in the strip.
fn shown(id: TabId, tab: &Tab, is_live: impl Fn(Root) -> bool) -> TabShown {
    let is_open = tab.is_open && tab.solved.is_some_and(is_live);
    TabShown {
        id,
        address: tab.address(),
        is_insecure: tab.is_insecure(),
        title: tab.title.trim().to_owned(),
        is_loading: tab.history.is_loading() || is_open,
        marker: None,
        sound: tab.sound,
    }
}

/// Says that a paste, or another key that a page left to the browser, comes to nothing.
fn says_no_paste(why: &str) {
    eprintln!("[host] @NOPASTE {}", json_object!("why": why));
}

/// Whether it is a press by which a link is followed.
fn is_enter(key: &Key) -> bool {
    key.pressed && !key.repeat && key.key == "Enter"
}

/// The key as the page is told it, or none for one whose names are longer than there are any.
/// What an input method does, of whose text a page gets as much as a message has.
fn composed(what: &Composes) -> Input {
    let text = Str::cut;
    match what {
        Composes::Text {
            text: said,
            selected,
            now,
        } => Input::Composes {
            text: text(said),
            selected: *selected,
            now: *now,
        },
        Composes::Writes(said) => Input::Writes { text: text(said) },
        Composes::Ends => Input::EndsComposing,
    }
}

fn keyed(key: &Key) -> Option<OfKey> {
    let Modifiers {
        alt,
        control,
        meta,
        shift,
        ..
    } = key.modifiers;
    Some(OfKey {
        // `Solving::key` gives it.
        act: 0,
        is_down: key.pressed,
        key: Str::new(&key.key[..])?,
        code: Str::new(&key.code[..])?,
        number: key.key_code,
        location: key.location,
        repeats: key.repeat,
        text: Str::new(&key.text[..])?,
        keys: Keys {
            alt,
            control,
            meta,
            shift,
        },
    })
}

/// What a page can ask of this browser, which is what its requests say too.
fn browser() -> Option<Browser> {
    let languages = chrome_request::LANGUAGES.into_iter().map(Str::new);
    let identity = followed_chromium::this_os();
    Some(Browser {
        user_agent: Str::new(&identity.user_agent[..])?,
        platform: Str::new(&identity.platform[..])?,
        languages: List::new(languages.collect::<Option<_>>()?)?,
        time_zone: Str::new(platform::time_zone())?,
        hints: hints(&identity.hints)?,
    })
}

fn hints(of: &followed_chromium::Hints) -> Option<Hints> {
    let brands = of.brands.iter().map(|[name, version, full_version]| {
        Some(Brand {
            name: Str::new(&name[..])?,
            version: Str::new(&version[..])?,
            full_version: Str::new(&full_version[..])?,
        })
    });
    Some(Hints {
        brands: List::new(brands.collect::<Option<_>>()?)?,
        full_version: Str::new(&of.full_version[..])?,
        platform: Str::new(&of.platform[..])?,
        platform_version: Str::new(&of.platform_version[..])?,
        architecture: Str::new(&of.architecture[..])?,
        bitness: Str::new(&of.bitness[..])?,
        model: Str::new(&of.model[..])?,
        form_factors: Str::new(of.form_factors.join(" "))?,
        mobile: of.mobile,
        wow64: of.wow64,
    })
}

/// The exchanges the zone recorded since the last fold: whose each was, and the visit's added to `store`'s observed rows beside the
/// solver's rows, each request of a shape its endpoint had not seen as one `[host] @OBSERVED <json>` line.
fn fold_passive(store: &mut RecordStore, zone: &mut ZoneFetch, speakers: &mut Vec<Speaker>) {
    for s in zone.take_passive() {
        store.is_sent(&s.exchange, s.by, s.at);
        if s.by != Sender::Page {
            continue;
        }
        let speaker = s.sender.as_ref().and_then(sender);
        let document = speaker.map(|d| numbered(speakers, d));
        for key in store.observed(s.exchange, document) {
            let Some(Row::Observed(row)) = store.feed().get(&RowKey::Observed(key)) else {
                unreachable!("an endpoint the page just sent a request to has a row")
            };
            let r = row
                .requests
                .last()
                .expect("a new shape is the last request");
            let status = match &r.outcome {
                ObservedOutcome::Answered { status, .. } => Some(*status),
                ObservedOutcome::NetworkError(_) | ObservedOutcome::Unsent(_) => None,
            };
            eprintln!(
                "[host] @OBSERVED {}",
                json_object!("kind": r.kind.token(),
                    "method": &row.key.method, "origin": &row.key.origin,
                    "template": row.key.template.iter().map(Part::to_string).collect::<Vec<_>>(),
                    "request": row.requests.len(), "status": status, "redirected": r.redirected,
                    "params": r.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                    "body": r.body.is_some(), "endpoint": row.key.to_string(),
                    "operation": row.key.operation.as_ref().map(|o| o.value.clone()))
            );
        }
    }
}

/// The number of `s` among `speakers`, added where none of them reads and speaks the same.
fn numbered(speakers: &mut Vec<Speaker>, s: Speaker) -> usize {
    let at = speakers.iter().position(|k| k.same(&s));
    at.unwrap_or_else(|| {
        speakers.push(s);
        speakers.len() - 1
    })
}

/// The document `sender` that made an exchange, as one a send can speak as: the zone's record of it when it asked. None where the
/// request loads a top-level document.
fn sender(sender: &SentBy) -> Option<Speaker> {
    Some(Speaker {
        record: sender.record.clone(),
        top_level_site: sender.top_level_site.clone()?,
        place: "the page".to_owned(),
    })
}
