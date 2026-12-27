//! The host's one session: the person's visits, each a page in a renderer of its own (solving/), the requests of those pages and of
//! the person, and the records of both. Everything of it happens on one thread, in the order that the pump reports it, and
//! nothing of it waits in place: a page, a server and the person are each taken when they have something.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::visit::{
    Act as OfPointer, Area, Brand, Browser, Delta, Did, Hints, How, Input, Key as OfKey, Keys,
    LONGEST, Opens, Owner, Picks, Policy, Size, Target, Window, Within,
};
use apiclient_messages::{Bytes, Document, List, On, Request, Str};
use apiclient_net::NetProcess;
use apiclient_net::stream::FromStream;
use apiclient_net_stack::base::values::{DictValue, Value};
use apiclient_net_stack::json_object;
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_view::attack::{Gesture, Place, Step};
use apiclient_view::endpoint::{Outcome as ObservedOutcome, Part};
use apiclient_view::surface::{RefusedRow, RefusedWitness, Row, RowKey};
use apiclient_view::unknown::spelled;
use apiclient_window::{Display, Key, Modifiers, Rect};
use apiclient_zone::chrome_request::{self, CacheMode};
use apiclient_zone::egress_url::origin_serialization;
use apiclient_zone::followed_chromium;
use apiclient_zone::groups;
use apiclient_zone::omnibox::{self, Typed};
use apiclient_zone::record_store::RecordStore;
use apiclient_zone::request_referrer::ReferrerPolicy;
use mime_sniff::Comes;
use url::Url;

use crate::fetch::{
    DocumentRecord, FetchId, Outcome, Response, SentBy, ZoneFetch, computed_type,
    serialized_origin, site_of_origin, type_is_inside,
};
use crate::font_service::FontService;
use crate::lettering;
use crate::navigation_controller::{Entry, NavigationController, NavigationId, Within as Goes};
use crate::own_page::OwnPage;
use crate::page_view;
use crate::panel::{ConfirmLink, Leaving, PanelView};
use crate::panel_page::PanelPage;
use crate::panel_state::Solver;
use crate::panel_width::PanelWidth;
use crate::person_send::Speaker;
use crate::picker::Picked;
use crate::poc_page;
use crate::poc_steps;
use crate::pointer;
use crate::process_singleton::ProcessSingleton;
use crate::screen::{Act, Page, Shown};
use crate::solving::{self, Framed, Solving};
use crate::tab_icon::{self, TabIcon};
use crate::text_edit::TextEdit;
use crate::title_page::TitlePage;
use crate::toolbar;
use crate::ui::{Link, PersonAct};
use crate::visit::{self, Form, To};
use crate::web_storage::WebStorage;

/// The memory that the machine is left: a page's work is ended before the pages together take the last of it.
///
/// A placeholder: how much a page takes in the work of one slice was measured on no real site.
const RESERVE: u64 = 256 << 20;

/// What a fetch that the session began is for.
enum Then {
    /// The document of a navigation to this entry.
    Seed {
        entry: Entry,
        navigation: NavigationId,
    },
    /// The answer to a request of a page.
    Solving(solving::Owed),
    /// The reply to the person's send of this number.
    PersonSend(u64),
    /// The icon at this address.
    Icon(String),
}

/// What the window shows, and what the person does in it.
struct View {
    link: Link,
    panel: PanelView,
    panel_page: PanelPage,
    title_page: TitlePage,
    /// The address as the person edits it.
    editing: Option<TextEdit>,
    /// What stands in the page's area, but for a page that runs.
    page: Page,
    /// Why what the person asked for last was not done.
    refused: Option<String>,
    is_panel_open: bool,
    /// The person clicked in the page last, and it has the keys.
    is_in_page: bool,
    panel_width: PanelWidth,
    /// The sizes of the page's area, of the panel's and of the title's, in the window's pixels.
    areas: [[u32; 2]; 3],
    display: Option<Display>,
    /// The window as the page was told of it last.
    told: Window,
    /// The address that loads.
    loads: String,
    /// `document.title` of the page.
    title: String,
    /// Whether another state than the one shown last is to be shown.
    changed: bool,
}

/// A navigation whose response's type its body tells, and what of that is there.
struct Head {
    entry: Entry,
    navigation: NavigationId,
    response: Response,
}

pub struct Session {
    pump: Pump,
    net: NetProcess,
    zone: ZoneFetch,
    store: RecordStore,
    fonts: FontService,
    solving: Solving,
    /// The page that the person has before them.
    solved: Option<solving::PageId>,
    icon: TabIcon,
    history: NavigationController,
    storage: WebStorage,
    waiting: BTreeMap<FetchId, Then>,
    /// The navigations that wait for the first bytes of a body, by its send.
    heads: BTreeMap<u64, Head>,
    /// The documents that a record was seen in, which the person's send may speak as.
    speakers: Vec<Speaker>,
    /// The zone's revision of the refused requests that the store has.
    refused_seen: u64,
    view: Option<View>,
    /// The hold on the profile, let go of as the session ends.
    singleton: Option<ProcessSingleton>,
}

impl View {
    fn toggle_panel(&mut self) {
        self.is_panel_open ^= true;
        self.panel_page.own.is_asked();
    }

    /// The browser's own document that this page is, if it is one.
    fn own(&self, page: solving::PageId) -> Option<&OwnPage> {
        let all = [&self.panel_page.own, &self.title_page.own];
        all.into_iter().find(|own| own.page() == Some(page))
    }

    /// The window as a page is told of it, or none while it has no size.
    ///
    /// Residual. Not covered: more than one pixel of the screen to a CSS pixel. The next diff builds: the scale beside the sizes, and
    /// tiles of that many pixels. Absence shows as: a page whose letters are small on a screen of many pixels.
    fn window(&self) -> Option<Window> {
        let [width, height] = self.areas[0];
        let display = self.display.filter(|_| width > 0 && height > 0)?;
        let size = |of: Rect| Size {
            width: of.width.round() as u32,
            height: of.height.round() as u32,
        };
        Some(Window {
            page: Size { width, height },
            whole: size(display.outer),
            screen: size(display.monitor),
            owner: Owner::NONE,
        })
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

impl Session {
    pub fn new(
        pump: Pump,
        net: NetProcess,
        zone: ZoneFetch,
        store: RecordStore,
        fonts: FontService,
    ) -> Session {
        Session {
            pump,
            net,
            zone,
            store,
            fonts,
            solving: Solving::default(),
            solved: None,
            icon: TabIcon::default(),
            history: NavigationController::default(),
            storage: WebStorage::default(),
            waiting: BTreeMap::new(),
            heads: BTreeMap::new(),
            speakers: Vec::new(),
            refused_seen: 0,
            view: None,
            singleton: None,
        }
    }

    /// Takes other processes' starts on the profile `singleton` holds, and lets go of it at the session's end.
    pub fn stand_on(&mut self, singleton: ProcessSingleton) {
        singleton.wakes(self.pump.waker());
        self.singleton = Some(singleton);
    }

    /// Shows the session in a window.
    pub fn show(&mut self, link: Link, confirm: ConfirmLink, panel_width: PanelWidth) {
        // A window that has closed takes no waker.
        let _ = link.waker.send(self.pump.waker());
        self.view = Some(View {
            link,
            panel: PanelView::new(confirm),
            panel_page: PanelPage::default(),
            title_page: TitlePage::default(),
            editing: None,
            page: Page::None,
            refused: None,
            is_panel_open: true,
            is_in_page: false,
            panel_width,
            areas: [[0; 2]; 3],
            display: None,
            told: Window::COMMON,
            loads: String::new(),
            title: String::new(),
            changed: true,
        });
    }

    /// Each start another process handed this host on its profile: the window comes to the front and opens the start's address as
    /// one the person entered. A host with no window takes none.
    fn take_second_starts(&mut self) {
        while let Some(start) = self.singleton.as_ref().and_then(ProcessSingleton::next) {
            let Some(view) = self.view.as_ref().filter(|_| start.start.window) else {
                start.refused("another host is running on this user data directory");
                continue;
            };
            (view.link.raise)();
            match start.start.seed.as_deref().map(omnibox::classify) {
                Some(Typed::Refused(why)) => {
                    start.refused(&why);
                    continue;
                }
                Some(Typed::Navigate(url)) => self.navigate(url.as_str()),
                None => {}
            }
            start.opened();
        }
    }

    /// The person's navigation to an address that they named, as a browser loads a typed address.
    pub fn navigate(&mut self, address: &str) {
        let navigation = self.history.navigate(address);
        let entry = Entry {
            address: address.to_owned(),
            ..Entry::default()
        };
        self.load(entry, CacheMode::Default, navigation, true, None);
    }

    /// Asks for the document of a navigation that began.
    ///
    /// Residual. Not covered: a document that came of a form's body, which Chrome asks the person about and then sends again. The
    /// next diff keeps the form in the entry and asks. Absence shows as a reload that says why it does nothing.
    fn load(
        &mut self,
        entry: Entry,
        cache_mode: CacheMode,
        navigation: NavigationId,
        is_person: bool,
        form: Option<Form>,
    ) {
        let is_again = entry.is_posted && form.is_none();
        if let Some(view) = &mut self.view {
            view.loads.clone_from(&entry.address);
            view.editing = None;
            view.refused = is_again
                .then(|| "this page came of a form, which is not sent again by itself".to_owned());
            view.changed = true;
        }
        if is_again {
            return self.history.stop();
        }
        let request = visit::request(To {
            address: &entry.address,
            cache_mode,
            by: entry.by.as_ref(),
            is_person,
            form,
        });
        let fetch = self.zone.begin(&mut self.net, request, None);
        self.waiting.insert(fetch, Then::Seed { entry, navigation });
    }

    /// The head of a navigation's response came, or why there is none. One whose type its body tells waits for the first bytes of that.
    fn responds(&mut self, entry: Entry, navigation: NavigationId, outcome: Outcome) {
        let response = visit::response(&entry.address, outcome);
        match response {
            Ok(response) if response.stream.is_some() && type_is_inside(&response.headers) => {
                let send = response.stream.expect("just seen");
                let head = Head {
                    entry,
                    navigation,
                    response,
                };
                self.heads.insert(send, head);
            }
            response => self.loaded(entry, navigation, response),
        }
    }

    /// This came of the body of such a one. Whether it is one.
    fn hear_head(&mut self, send: u64, event: &FromStream) -> bool {
        let Some(mut head) = self.heads.remove(&send) else {
            return false;
        };
        let is_over = match event {
            FromStream::Bytes(bytes) => {
                head.response.body.extend_from_slice(bytes);
                self.net.stream_taken(send, bytes.len());
                false
            }
            // What came of one that was cut off is there: Chrome shows as much.
            FromStream::Ended(_) => true,
        };
        if is_over {
            head.response.stream = None;
        }
        let of = &mut head.response;
        if !is_over && of.body.len() < mime_sniff::HEADER {
            self.heads.insert(send, head);
            return true;
        }
        of.computed_type = computed_type(&of.headers, &of.body);
        self.loaded(head.entry, head.navigation, Ok(head.response));
        true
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
        mut entry: Entry,
        navigation: NavigationId,
        response: Result<Response, String>,
    ) {
        if !self.history.is_ongoing(navigation) {
            return self.lets_go(response.ok().and_then(|response| response.stream));
        }
        if let Some(view) = &mut self.view {
            view.changed = true;
        }
        let stream = response.as_ref().ok().and_then(|of| of.stream);
        match response.map(|response| visit::document(&entry.address, response)) {
            Ok(None) => {
                self.history.stop();
                self.lets_go(stream);
            }
            Ok(Some(document)) => {
                let from = self.solved.filter(|_| self.history.is_from_page());
                self.unload();
                // A redirect leads to an address that the state was not made for.
                if document.record.url != entry.address {
                    entry.state.clear();
                    entry.address.clone_from(&document.record.url);
                }
                let state = entry.state.clone();
                self.history.finalize(entry);
                self.solve(document, &state, from);
            }
            Err(why) => {
                self.unload();
                eprintln!(
                    "[host] @ERRORDOCUMENT {}",
                    json_object!("url": &entry.address, "why": &why)
                );
                self.history.finalize(entry);
                if let Some(view) = &mut self.view {
                    view.page = Page::Failed(why);
                }
            }
        }
    }

    /// The page that the person had before them is another's place now. What of it had not left does not leave any more, and it is
    /// solved on.
    fn unload(&mut self) {
        let is_its = self.history.is_from_page();
        if let Some(view) = &mut self.view {
            view.title.clear();
            view.page = Page::None;
            (view.link.show_page)(None);
        }
        let Some(page) = self.solved.take() else {
            return;
        };
        self.solving.leave(page, is_its);
        self.icon.leaves();
        let is_its = |then: &Then| matches!(then, Then::Solving(owed) if owed.is_visits(page));
        let waiting = self.waiting.iter().filter(|(_, then)| is_its(then));
        let fetches = waiting.map(|(fetch, _)| *fetch).collect();
        self.zone.withdraw(&mut self.net, &fetches);
    }

    /// Every page from now on has its visit and nobody who solves it.
    pub fn disable_solver(&mut self) {
        self.solving.is_disabled = true;
    }

    /// Gives the page that the person has before them from now on to a renderer, where it is one that runs code. `from`: the page whose own act
    /// led to it, or that is loaded again.
    fn solve(&mut self, document: visit::Document, state: &[u8], from: Option<solving::PageId>) {
        // MIME Sniffing §4 its essence, before its parameters.
        let essence = document.computed_type.split(';').next().unwrap_or_default();
        let kind = Str::new(essence).filter(|_| Comes::of(essence).is_some());
        let Some(kind) = kind else {
            if let Some(view) = &mut self.view {
                view.page = Page::Other(essence.to_owned());
            }
            return self.lets_go(document.stream);
        };
        let url = document.record.url.clone();
        // An address that no message holds is one that no server takes.
        if let Some(opens) = self.opens(&document, (kind, state), None) {
            let page = solving::Page {
                top_level_site: site_of_origin(&document.record.origin),
                document: document.record,
                opens,
                from,
                body: document.body,
                stream: document.stream,
            };
            let area = self.view.as_ref().map_or([0; 2], |view| view.areas[0]);
            let room = platform::commit_room().saturating_sub(RESERVE);
            match self
                .solving
                .open(&self.pump, page, page_view::first(area), room)
            {
                Ok(page) => self.solved = Some(page),
                Err(why) => crate::refused(&why),
            }
        }
        if self.solved.is_none() {
            self.lets_go(document.stream);
        }
        eprintln!(
            "[host] @SOLVING {}",
            json_object!("url": url, "solved": self.solved.is_some())
        );
    }

    /// A document for a frame begins in a renderer of its own, or its container shows nothing.
    fn frames(&mut self, framed: Framed) {
        let essence = framed.document.computed_type.split(';').next();
        let kind = Str::new(essence.unwrap_or_default());
        let (page, request) = (framed.around.page, framed.around.request);
        let (url, stream) = (framed.document.record.url.clone(), framed.document.stream);
        let opens = kind.and_then(|kind| {
            let within = Within::try_from(&framed).ok()?;
            let of = (
                &framed.top_level_site[..],
                within,
                framed.sized.clone(),
                Str::new(&framed.around.name[..])?,
            );
            self.opens(&framed.document, (kind, &[]), Some(of))
        });
        let room = platform::commit_room().saturating_sub(RESERVE);
        let is_there =
            opens.is_some_and(|opens| self.solving.frame(&self.pump, framed, opens, room));
        if !is_there {
            self.solving.frame_loads(page, request);
            self.lets_go(stream);
        }
        eprintln!(
            "[host] @FRAME {}",
            json_object!("url": url, "shown": is_there)
        );
    }

    /// The key of an origin's storage: Storage Standard §5 "storage key", in which a document within one of another site has the page's too.
    fn storage_key(document: &DocumentRecord, top_level_site: &str) -> String {
        let origin = serialized_origin(&document.origin);
        match document.is_cross_site {
            true => format!("{origin}^{top_level_site}"),
            false => origin,
        }
    }

    /// What the page finds as it opens, from the zone's own stores. `of`: for a document in a frame the site of the page, what is around it, and
    /// its size.
    fn opens(
        &mut self,
        document: &visit::Document,
        (kind, state): (Str<256>, &[u8]),
        of: Option<(&str, Within, (Size, Owner), Str<LONGEST>)>,
    ) -> Option<Opens> {
        let own = site_of_origin(&document.record.origin);
        let origin = Session::storage_key(&document.record, of.as_ref().map_or(&own, |of| of.0));
        let cookies = self.zone.document_cookies(&document.record);
        let (before, behind) = self.history.around();
        let count = |entries| u32::try_from(entries).expect("entries that are in memory");
        let window = self.view.as_ref().and_then(View::window);
        let mut window = window.unwrap_or(Window::COMMON);
        let (within, name) = match of {
            Some((_, within, size, name)) => (Some((within, size)), name),
            None => (None, Str::new("").expect("it is short")),
        };
        match (&within, &mut self.view) {
            (Some((_, (size, owner))), _) => {
                (window.page, window.owner) = (size.clone(), *owner);
            }
            (None, Some(view)) => view.told = window.clone(),
            (None, None) => {}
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
            local: self.storage.items(&Area::Local, &origin),
            session: self.storage.items(&Area::Session, &origin),
            state: Bytes::new(state)?,
            before: count(before),
            behind: count(behind),
            browser: browser()?,
            window,
            time: solving::now(),
            refresh: Str::new(&document.refresh[..])?,
            status: document.status.into(),
            policies: List::new(policies.collect::<Option<_>>()?)?,
            charset: charset(&document.computed_type),
            apart: document.is_apart,
            name,
            within: within.map(|(within, _)| within),
            seed: solving::random(),
            secret: std::array::from_fn(|_| solving::random()),
            ..Opens::at(&document.record.url)?
        })
    }

    /// Does what the visits did whose moment has come. When the next one's does.
    fn take_acts(&mut self) -> Option<Instant> {
        loop {
            match self.solving.next_act(Instant::now()) {
                Ok(act) => self.did(act),
                Err(next) => return next,
            }
        }
    }

    /// Hands the window the pictures that are due. When the next one is.
    fn take_pictures(&mut self) -> Option<Instant> {
        for root in self.solving.lost() {
            if let Some(view) = &self.view {
                (view.link.lets_go)(root);
            }
        }
        loop {
            match self.solving.next_picture(Instant::now()) {
                Ok(picture) => match &self.view {
                    Some(view) if view.panel_page.own.page() == Some(picture.of.0) => {
                        (view.link.show_panel)(Some(picture));
                    }
                    Some(view) if view.title_page.own.page() == Some(picture.of.0) => {
                        (view.link.show_title)(Some(picture));
                    }
                    Some(view) => (view.link.show_page)(Some(picture)),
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

    /// The page that the person has before them did something: its own act, which a browser does what it has to with.
    fn did(&mut self, act: solving::Act) {
        let solving::Act {
            page,
            of,
            did,
            document,
        } = act;
        if let Some(view) = &self.view
            && view.own(page).is_some()
        {
            // The title's has nothing that the person can act on.
            if view.panel_page.own.page() == Some(page) {
                self.panel_did(did);
            }
            return;
        }
        let did = match did {
            Did::Posts { post } => return self.solving.posts(page, post),
            Did::Ports { does } => return self.solving.port_does(page, &does),
            Did::Focuses { window, is_left } => return self.solving.focuses(page, window, is_left),
            Did::Tabs { window, is_on } => return self.solving.tabs(page, window, is_on),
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
            Did::Cursor { name } => return self.points(page, &name),
            Did::Picks { picker } => return self.picks((page, of), &picker),
            Did::PickerGone { picker } => {
                if self.solving.picker_gone(page, picker)
                    && let Some(view) = &self.view
                {
                    (view.link.pick)(None);
                }
                return;
            }
            Did::Leaves { to } => return self.leaves((page, of), to, document, false),
            did => did,
        };
        if let Some(around) = self.solving.around(page, of) {
            let (container, request) = (around.page, around.request);
            return self.frame_did((page, of), (container, request), did, &document);
        }
        let origin = serialized_origin(&document.origin);
        match did {
            Did::Title { title } => {
                if let Some(view) = &mut self.view {
                    view.title = title.to_string();
                    view.changed = true;
                }
            }
            Did::ContentLoaded => {}
            Did::Icon { address } => {
                let due = self.icon.is(address.to_string());
                self.ask_icon(due, &document);
            }
            Did::Loaded => {
                eprintln!("[host] @LOADED {}", json_object!("url": &document.url));
                let due = self.icon.loaded();
                self.ask_icon(due, &document);
            }
            Did::Cookie { cookie } => self.zone.document_sets_cookie(&document, &cookie),
            Did::Stored { area, key, value } => {
                let (key, value) = (key.as_deref(), value.as_deref());
                self.storage.stored(&area, &origin, key, value);
            }
            Did::Entry {
                address,
                state,
                how,
            } => {
                let how = match how {
                    How::Pushed => Goes::Pushed,
                    How::Replaced => Goes::Replaced,
                    How::Went { delta } => Goes::Went(delta.0),
                };
                self.history
                    .stands(address.to_string(), state.to_vec(), how);
                if let Some(view) = &mut self.view {
                    view.changed = true;
                }
            }
            Did::Reloads => {
                self.solving.asks_to_go(page);
                if let Some((navigation, entry)) = self.history.reload(false) {
                    let entry = Entry {
                        by: Some(document),
                        ..entry
                    };
                    self.load(entry, CacheMode::NoCache, navigation, false, None);
                }
            }
            Did::Windows { .. }
            | Did::Posts { .. }
            | Did::Ports { .. }
            | Did::Leaves { .. }
            | Did::Focuses { .. }
            | Did::Tabs { .. }
            | Did::Passes { .. }
            | Did::Cursor { .. }
            | Did::Picks { .. }
            | Did::PickerGone { .. }
            | Did::Turns { .. } => unreachable!("they were taken before"),
            Did::Goes { delta } => {
                if let Some((navigation, entry)) = self.history.traverse_by_delta(delta.0, false) {
                    self.load(entry, CacheMode::Default, navigation, true, None);
                }
            }
        }
    }

    /// A document asks for the picker of a field, which the window has a place for where the person sees that page.
    fn picks(&mut self, of: solving::Root, asked: &Picks) {
        let is_seen = self.solved == Some(self.solving.top_of(of.0));
        let offer = self.solving.picks(of, asked);
        match (&self.view, offer) {
            (Some(view), Some(offer)) if is_seen => (view.link.pick)(Some(offer)),
            (view, offer) => {
                if let Some(view) = view {
                    (view.link.pick)(None);
                }
                if let Some(offer) = offer {
                    self.solving.picked(Picked::Left(offer.of.0, offer.number));
                }
            }
        }
    }

    /// The pointer looks so over a page, or over what is in its frames.
    fn points(&self, page: solving::PageId, name: &str) {
        let cursor = solving::cursor(name).expect("no other was heard");
        let is_seen = self.solved == Some(self.solving.top_of(page));
        if let Some(view) = self.view.as_ref().filter(|_| is_seen) {
            (view.link.point)(pointer::Area::Page, cursor);
        }
    }

    /// The document that a frame shows did something. Its title and its icon are nothing of the page's.
    ///
    /// Residual. Not covered: its entries are none of the page's session history, `history.back()` in it does nothing, and one that a form brought is
    /// loaded again without what the form sent. The next diff builds: the one history of all the documents of a page. Absence shows as: a person
    /// who goes back and leaves the page, where Chrome has the frame go back.
    fn frame_did(
        &mut self,
        (page, of): (solving::PageId, Document),
        (container, request): (solving::PageId, Request),
        did: Did,
        document: &DocumentRecord,
    ) {
        match did {
            Did::Loaded => {
                eprintln!("[host] @FRAMELOADED {}", json_object!("url": &document.url));
                self.solving.frame_loads(container, request);
            }
            Did::Cookie { cookie } => self.zone.document_sets_cookie(document, &cookie),
            Did::Stored { area, key, value } => {
                let top = self.solving.top_of(page);
                let site = self.solving.site(top);
                let origin = Session::storage_key(document, &site);
                let (key, value) = (key.as_deref(), value.as_deref());
                self.storage.stored(&area, &origin, key, value);
            }
            Did::Reloads => {
                let to = Target {
                    method: Str::new("GET").expect("it is short"),
                    address: Str::new(&document.url[..]).expect("a renderer said it"),
                    headers: List::new(Vec::new()).expect("none"),
                    body: None,
                    replaces: true,
                    window: Str::new("").expect("it is short"),
                    policy: Str::new("").expect("it is short"),
                    is_download: false,
                    other: None,
                };
                self.leaves((page, of), to, document.clone(), true);
            }
            _ => {}
        }
    }

    /// A document goes somewhere, or has another window go there.
    fn leaves(
        &mut self,
        (page, of): (solving::PageId, Document),
        to: Target,
        document: DocumentRecord,
        is_reload: bool,
    ) {
        // A new window is none of the page's, and no more is a file.
        let is_new = !to.window.is_empty() || to.is_download;
        let leads = match is_new {
            true => solving::Leads::Page(page, to),
            false => self.solving.leads(page, (of, to, &document), is_reload),
        };
        match leads {
            solving::Leads::Page(top, to) => {
                self.solving.asks_to_go(top);
                self.page_navigates(&to, document);
            }
            solving::Leads::Nowhere => eprintln!(
                "[host] @STAYS {}",
                json_object!("url": &document.url, "why": "a window that it may not have go")
            ),
            solving::Leads::Done => {}
        }
    }

    /// The panel's document did something. A link in it that the person followed is what they ask of the panel, and nothing else that a page
    /// may do is anything to do here.
    fn panel_did(&mut self, did: Did) {
        let view = self.view.as_mut().expect("the panel is in a window");
        match did {
            Did::Entry { address, .. } => {
                let Some((intent, seen)) = view.panel_page.asked(&address) else {
                    return;
                };
                if let Err(why) = view.panel.act(intent, &seen) {
                    eprintln!(
                        "[host] @PANELREFUSED {}",
                        json_object!("intent": format!("{intent:?}"), "why": why)
                    );
                }
                view.changed = true;
            }
            Did::Cursor { name } => {
                let cursor = solving::cursor(&name).expect("no other was heard");
                (view.link.point)(pointer::Area::Panel, cursor);
            }
            _ => {}
        }
    }

    fn ask_icon(&mut self, due: Option<String>, document: &DocumentRecord) {
        let Some(address) = due else {
            return;
        };
        let request = tab_icon::request(&address, document);
        let site = Some(site_of_origin(&document.origin));
        let fetch = self.zone.begin(&mut self.net, request, site);
        self.waiting.insert(fetch, Then::Icon(address));
    }

    /// The page asks for another document in its place (HTML §7.4.2.2 Beginning navigation).
    ///
    /// Residual. Not covered: a download, a new window, and an address that is no server's (`about:blank`, `blob:`, one of another
    /// program). Without an act of the person in the page Chrome opens no window and loads no `data:` address on top; the next diff
    /// has the person's acts, and then what they open. Absence shows as `@STAYS` with the address.
    fn page_navigates(&mut self, to: &Target, document: DocumentRecord) {
        let address = to.address.to_string();
        let url = Url::parse(&address, None);
        let why = match url {
            _ if !to.window.is_empty() => Some("a new window without an act of the person"),
            _ if to.is_download => Some("a download"),
            Some(url) if matches!(url.scheme(), "http" | "https") => None,
            _ => Some("no server's address"),
        };
        if let Some(why) = why {
            eprintln!(
                "[host] @STAYS {}",
                json_object!("url": &document.url, "address": address, "why": why)
            );
            return;
        }
        let Some(navigation) = self.history.page_navigates(&address, to.replaces) else {
            return;
        };
        let policy = ReferrerPolicy::named(&to.policy).unwrap_or(document.referrer_policy);
        let headers = to.headers.iter();
        let form = Form {
            method: to.method.to_string(),
            headers: headers
                .map(|of| (of.name.to_string(), of.value.to_string()))
                .collect(),
            body: to.body.as_ref().map(|body| body.to_vec()),
        };
        let entry = Entry {
            address,
            state: Vec::new(),
            by: Some(DocumentRecord {
                referrer_policy: policy,
                ..document
            }),
            is_posted: to.body.is_some(),
            document: None,
        };
        self.load(entry, CacheMode::Default, navigation, false, Some(form));
    }

    /// What one of a page's renderers said.
    fn hear_renderer(&mut self, who: solving::Who, event: PeerEvent) {
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        let document = self.solving.document(who).clone();
        let heard = self.solving.hear(who, event, &mut zone);
        for (fetch, owed) in heard.owed {
            self.waiting.insert(fetch, Then::Solving(owed));
        }
        for request in heard.cancels {
            let is_it = |_: &FetchId, then: &mut Then| matches!(then, Then::Solving(owed) if owed.is_of(who, request));
            // One that had its answer without a fetch, as a frame has that another renderer shows, crossed that answer: nothing is out for it.
            let found = self.waiting.extract_if(.., is_it).next();
            if let Some((fetch, Then::Solving(owed))) = found {
                self.zone.cancel(&mut self.net, fetch);
                self.solving.cancelled(owed);
            }
        }
        for asked in heard.fonts {
            self.fonts.ask(who, asked);
        }
        for framed in heard.framed {
            self.frames(framed);
        }
        if let Some(gone) = heard.gone {
            self.says_gone(who, &document, &gone);
        }
        let own = self.view.as_ref().and_then(|view| view.own(who.page()));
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
            self.keep(document.clone(), said);
        }
        if let Some(units) = heard.done {
            eprintln!(
                "[host] @SOLVED {}",
                json_object!("url": &document.url, "units": units)
            );
        }
    }

    /// A renderer ended before its time: that of the page, whose place says so then, that of its solver, of which the panel does, or one of
    /// the browser's own.
    fn says_gone(&mut self, who: solving::Who, document: &DocumentRecord, gone: &solving::Gone) {
        let own = self.view.as_ref().and_then(|view| view.own(who.page()));
        let what = match own {
            Some(_) => "OWN",
            None if self.solving.top_of(who.page()) != who.page() => "FRAME",
            None if gone.is_visits => "PAGE",
            None => "SOLVER",
        };
        eprintln!(
            "[host] @{what}GONE {}",
            json_object!("url": &document.url, "why": &gone.why)
        );
        if let Some(view) = &mut self.view {
            view.changed = true;
            if view.panel_page.own.page() == Some(who.page()) {
                view.panel_page.ended();
                (view.link.show_panel)(None);
            }
            if view.title_page.own.page() == Some(who.page()) {
                view.title_page.ended();
                (view.link.show_title)(None);
            }
        }
    }

    fn keep(&mut self, document: DocumentRecord, said: solving::Said) {
        match said {
            solving::Said::Found(row) => {
                eprintln!(
                    "[host] @FOUND {}",
                    json_object!("url": &document.url, "identity": row.identity.to_string(), "sink": &row.sink, "source": row.sources.join(" and "),
                                 "poc": &row.poc, "attack": stated(&row.attack), "notAsked": !row.not_asked.is_empty(),
                                 "policies": row.policies.join(", "))
                );
                self.store.found(*row);
            }
            solving::Said::Record(row) => {
                eprintln!(
                    "[host] @RECORD {}",
                    json_object!("url": &document.url, "identity": row.identity.to_string(), "kind": format!("{:?}", row.kind),
                                       "method": row.method.spelled(), "address": spelled(&row.address), "resolved": row.resolved.as_ref(),
                                       "provenance": format!("{:?}", row.provenance),
                                       "endpoints": groups::endpoints(&row).iter().map(ToString::to_string).collect::<Vec<_>>())
                );
                let speaker = Speaker {
                    top_level_site: site_of_origin(&document.origin),
                    record: document,
                    place: "the page".to_owned(),
                };
                let speaker = numbered(&mut self.speakers, speaker);
                self.store.solved(*row, speaker);
            }
            solving::Said::Gap(construct, on) => {
                let partition = serialized_origin(&document.origin);
                let what = construct.message.clone();
                let on_visit = matches!(on, On::Visit | On::VisitToo);
                let is_again = on == On::VisitToo;
                if self.store.lacks(&partition, construct, on_visit, is_again) {
                    eprintln!(
                        "[host] @GAP {}",
                        json_object!("url": &document.url, "what": what, "on": format!("{on:?}"))
                    );
                }
            }
            solving::Said::Threw(what, on) => eprintln!(
                "[host] @THREW {}",
                json_object!("url": &document.url, "what": what, "on": format!("{on:?}"))
            ),
        }
    }

    /// Gives the solvers of the pages their next work, as many at once as there are processors beside the one that the person's
    /// page has: the page that they have before them first, and then the one that had least.
    fn give_work(&mut self) {
        let shown = self.solved.map(|page| self.solving.solves(page));
        self.solving.end_done(shown);
        let room = platform::commit_room();
        self.solving
            .begin_late(&self.pump, room.saturating_sub(RESERVE));
        let is_short = room < RESERVE || self.solving.is_short(room - RESERVE);
        if is_short && self.solving.end_one(shown) {
            // The room comes back as the process ends.
            return;
        }
        let most = std::thread::available_parallelism().map_or(1, |n| n.get().max(2) - 1);
        while self.solving.running() < most {
            let next = self.solving.ready(Instant::now());
            let Some((page, _)) = next.min_by_key(|(page, had)| (Some(*page) != shown, *had))
            else {
                return;
            };
            self.solving.solve(page, room.saturating_sub(RESERVE));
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
        loop {
            let finished = self.zone.take_finished();
            if finished.is_empty() {
                return;
            }
            for (fetch, outcome) in finished {
                let then = self.waiting.remove(&fetch);
                match then.expect("every fetch the session began waits in its table") {
                    Then::Solving(owed) => {
                        let mut zone = solving::Zone {
                            net: &mut self.net,
                            fetch: &mut self.zone,
                        };
                        self.solving.answered(owed, outcome, &mut zone);
                    }
                    Then::Seed { entry, navigation } => self.responds(entry, navigation, outcome),
                    Then::Icon(address) => self.icon.came(address, &outcome),
                    Then::PersonSend(n) => {
                        let view = self.view.as_mut();
                        let view = view.expect("the person sends from a window");
                        view.panel.replied(n, outcome);
                        view.changed = true;
                    }
                }
            }
        }
    }

    /// Goes on until the person closes the browser, or with no window until no page has anything left to do.
    pub fn run(&mut self) {
        while !platform::stop_requested() {
            self.take_second_starts();
            // Before the requests, which leave with the cookies that were set before them.
            let next_act = self.take_acts();
            self.zone.start_due(&mut self.net, Instant::now());
            let next_news = self.solving.tells_windows();
            let next_picture = self.take_pictures();
            self.solving.run_visits(Instant::now());
            self.settle();
            let answers: Vec<_> = self.fonts.answers().collect();
            for (who, answer) in answers {
                if let Some(gone) = self.solving.give_font(who, answer) {
                    let document = self.solving.document(who).clone();
                    self.says_gone(who, &document, &gone);
                }
            }
            let mut zone = solving::Zone {
                net: &mut self.net,
                fetch: &mut self.zone,
            };
            for (fetch, owed) in self.solving.replay(&mut zone) {
                self.waiting.insert(fetch, Then::Solving(owed));
            }
            self.fold();
            self.take_person();
            if let Some(view) = &mut self.view {
                view.panel_page.goes_on(&mut self.solving);
                view.title_page.goes_on(&mut self.solving);
            }
            self.give_work();
            // What each of these left to another is due at once.
            let (next_send, next_run) = (self.zone.next_due(), self.solving.next_run());
            let due = [next_act, next_news, next_picture, next_send, next_run];
            let due = due.into_iter().flatten().min();
            let waits = !self.waiting.is_empty() || !self.heads.is_empty();
            if self.view.is_none() && !waits && !self.solving.is_busy() {
                break;
            }
            // With no process left a window still takes the person's acts.
            let wait = || match self.pump.next_any(due) {
                Some(next) => next,
                None => self.pump.next_wake(),
            };
            let next = match &self.view {
                Some(view) => view.link.quit.resting(wait),
                None => wait(),
            };
            match next {
                Next::Stop | Next::Due => {}
                // The person did something, a font is there, or the zone made a connection that the network process waits on.
                Next::Woken => self.net.connected(),
                Next::Peer(peer, event) => self.hear(peer, event),
            }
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
                self.zone.on_stream(&mut self.net, send, &event);
                if self.hear_head(send, &event) {
                    continue;
                }
                let mut zone = solving::Zone {
                    net: &mut self.net,
                    fetch: &mut self.zone,
                };
                self.solving.hear_stream(send, event, &mut zone);
            }
        } else {
            let who = self.solving.who(peer);
            let who = who.expect("a peer is the network process or a page's renderer");
            self.hear_renderer(who, event);
        }
    }

    /// The session's end: the window closes, no request leaves any more, and another host may stand on the profile.
    ///
    /// Residual. Not covered: HTML §7.4.2.4 Preventing navigation, by which a page may keep itself open, and §7.5.9 Unloading
    /// documents, with the events and `keepalive` requests of its end: the renderer has no message for them. The next diff has it
    /// unload the page of the visit. Absence shows as a page's `pagehide` beacon that Chrome sends and this does not.
    fn end(&mut self) {
        if let Some(view) = &self.view {
            view.link.quit.close();
        }
        if let Some(singleton) = &mut self.singleton {
            singleton.finishing();
        }
        self.zone.end_fetches(&mut self.net, false);
        self.fold();
        self.waiting.clear();
        self.solving.end_all();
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
        fold_refused(&mut self.store, &self.zone, &mut self.refused_seen);
    }

    /// Where the work on the page before the person stands.
    fn solver(&self) -> Solver {
        match self.solved.map(|page| self.solving.standing(page)) {
            None if self.history.is_loading() => Solver::Running,
            None | Some(solving::Standing::Done) => Solver::Done,
            Some(solving::Standing::Works) => Solver::Running,
            Some(solving::Standing::Gone) => Solver::Stopped,
            Some(solving::Standing::Paused) => Solver::Paused,
            Some(solving::Standing::Full) => Solver::Full,
        }
    }

    /// Takes what the person did since the last turn, one act after what follows from the one before it.
    fn take_person(&mut self) {
        while let Some(act) = self.view.as_ref().and_then(|v| v.link.acts.try_recv().ok()) {
            self.act(act);
            self.follow();
        }
        self.follow();
    }

    /// Does what follows from the last act of the person, and from what is new of the solver and in the store, and shows it.
    fn follow(&mut self) {
        let solver = self.solver();
        let Some(view) = &mut self.view else {
            return;
        };
        let page = self.history.current_url();
        view.changed |= view.panel.turn(
            &mut self.store,
            &mut self.zone,
            &self.speakers,
            page,
            solver,
        );
        for (n, leaving) in view.panel.take_sends() {
            let fetch = match leaving {
                Leaving::First(mut request, site) => {
                    request.not_before = Instant::now();
                    self.zone.begin(&mut self.net, *request, Some(site))
                }
                Leaving::Next(paused) => self.zone.resume(&mut self.net, *paused),
            };
            self.waiting.insert(fetch, Then::PersonSend(n));
        }
        // An opened proof is a load, since its payload runs as its page's own code does.
        if let Some(address) = view.panel.take_opened(self.store.feed()) {
            self.navigate(&address);
        }
        self.settle();
        self.resize();
        self.show_state();
    }

    /// Tells the page of the window's size where it is another.
    fn resize(&mut self) {
        let window = self.view.as_mut().and_then(|view| {
            let window = view.window().filter(|window| *window != view.told)?;
            view.told = window.clone();
            Some(window)
        });
        if let (Some(page), Some(window)) = (self.solved, window) {
            self.solving.person(page, Input::Window { window });
        }
    }

    fn act(&mut self, act: PersonAct) {
        let view = self.view.as_mut().expect("the person acts in a window");
        // What they do to the page is seen in its next picture.
        view.changed |= !matches!(
            act,
            PersonAct::Page(..) | PersonAct::Sees(_) | PersonAct::Picker(_)
        );
        match act {
            PersonAct::PanelWidth(width) => view.panel_width.write(width),
            PersonAct::Display(display) => view.display = Some(display),
            PersonAct::Areas(sizes) => view.areas = sizes,
            PersonAct::Sees(sees) => self.solving.sees(&sees),
            PersonAct::Picker(act) => self.solving.picked(act),
            PersonAct::Page(page, pointer) => {
                if matches!(pointer.act, OfPointer::Press { .. }) {
                    view.editing = None;
                    view.is_in_page = view.panel_page.own.page() != Some(page);
                    if view.is_in_page {
                        view.panel.leave_field();
                    }
                    view.changed = true;
                }
                self.solving.person(page, Input::Pointer { pointer });
            }
            // Chromium binds F12 to the developer tools' toggle before the page or the omnibox gets the key
            // (chrome/browser/ui/accelerator_table.cc's kDevToolsAcceleratorMap, 159.0.8154.112); the panel stands where
            // they dock.
            PersonAct::Key(key) if key.key == "F12" => {
                if key.pressed {
                    view.toggle_panel();
                }
            }
            PersonAct::Key(key) if view.editing.is_some() => {
                if key.pressed {
                    self.edit(&key);
                }
            }
            PersonAct::Key(key) if view.is_in_page || !view.is_panel_open => {
                if let (Some(page), Some(key)) = (self.solved, keyed(&key)) {
                    self.solving.person(page, Input::Key { key });
                }
            }
            PersonAct::Key(key) => {
                // One that the panel has no use for scrolls its document.
                if !(key.pressed && view.panel.key(&key))
                    && let (Some(page), Some(key)) = (view.panel_page.own.page(), keyed(&key))
                {
                    self.solving.person(page, Input::Key { key });
                }
            }
            PersonAct::On(act) => {
                view.is_in_page = false;
                view.panel.leave_field();
                self.toolbar(act);
            }
        }
    }

    fn toolbar(&mut self, act: Act) {
        let view = self.view.as_mut().expect("the person acts in a window");
        let traverse = |session: &mut Session, by| {
            let page = session.solved.filter(|_| session.history.is_within(by));
            let goes = Input::Goes { delta: Delta(by) };
            if page.is_some_and(|page| session.solving.person(page, goes)) {
                return;
            }
            if let Some((navigation, entry)) = session.history.traverse_by_delta(by, true) {
                session.load(entry, CacheMode::Default, navigation, true, None);
            }
        };
        match act {
            Act::Back => traverse(self, -1),
            Act::Forward => traverse(self, 1),
            Act::Reload => {
                if let Some((navigation, entry)) = self.history.reload(true) {
                    self.load(entry, CacheMode::NoCache, navigation, true, None);
                }
            }
            Act::Stop => self.history.stop(),
            Act::Address if view.editing.is_none() => {
                let address = self.history.current_url().unwrap_or_default();
                view.editing = Some(TextEdit::of_all(address));
                view.refused = None;
            }
            Act::Address => {}
            Act::TogglePanel => view.toggle_panel(),
        }
    }

    /// A key of the person's while they edit the address.
    fn edit(&mut self, key: &Key) {
        let view = self.view.as_mut().expect("the person acts in a window");
        let Some(edit) = &mut view.editing else {
            unreachable!("asked while the address is edited");
        };
        match key.key.as_str() {
            "Escape" => view.editing = None,
            "Enter" => match omnibox::classify(&edit.text) {
                Typed::Navigate(url) => self.navigate(url.as_str()),
                Typed::Refused(why) => {
                    view.refused = Some(why);
                    view.editing = None;
                }
            },
            _ => {
                edit.key(key);
            }
        }
    }

    /// Hands the window what it is to show, where that is not what it shows.
    fn show_state(&mut self) {
        let Some(view) = self.view.as_mut().filter(|view| view.changed) else {
            return;
        };
        view.changed = false;
        let loading = self.history.is_loading();
        let address = match loading {
            true => &view.loads,
            false => self.history.current_url().unwrap_or_default(),
        };
        let page = match (&view.page, self.solved) {
            (Page::None, Some(page)) if self.solving.is_live(page) => Page::Runs,
            (Page::None, Some(_)) => Page::Crashed,
            (page, _) => page.clone(),
        };
        let panel = view
            .panel
            .state(self.store.feed(), &self.zone, &self.speakers);
        let [findings, requests, ..] = panel.counts.map(|(held, _)| held);
        let is_early = panel.solver.is_early();
        let is_panel_gone = view.panel_page.own.is_gone();
        if view.is_panel_open {
            let own = (&self.pump, &mut self.solving);
            view.panel_page.show(own, panel, view.areas[1]);
        }
        let title = view.title.trim();
        let is_title_apart = !lettering::draws(title) && {
            let letters = toolbar::letters(view.display.map_or(1.0, |of| of.scale_factor));
            let own = (&self.pump, &mut self.solving);
            let of = (self.solved, title);
            view.title_page.show(own, of, letters, view.areas[2])
        };
        let is_idle = !is_title_apart && !loading;
        if is_idle && view.title_page.is_idle(&mut self.solving, self.solved) {
            (view.link.show_title)(None);
        }
        (view.link.show)(Arc::new(Shown {
            address: address.to_owned(),
            title: view.title.clone(),
            is_title_apart,
            editing: view.editing.clone(),
            loading,
            can_back: self.history.around().0 > 0,
            can_forward: self.history.around().1 > 0,
            page,
            refused: view.refused.clone(),
            is_panel_open: view.is_panel_open,
            is_panel_gone,
            findings,
            requests,
            is_early,
        }));
    }
}

/// The key as the page is told it, or none for one whose names are longer than there are any.
fn keyed(key: &Key) -> Option<OfKey> {
    let Modifiers {
        alt,
        control,
        meta,
        shift,
        ..
    } = key.modifiers;
    Some(OfKey {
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

/// The requests the zone's egress decision refused that changed after revision `*seen`, recorded or restated in
/// `store` as refused rows, each keyed by the zone's order of its first refusal.
fn fold_refused(store: &mut RecordStore, zone: &ZoneFetch, seen: &mut u64) {
    for (seq, s) in zone.refused_since(*seen) {
        let url =
            Url::parse(&s.url, None).expect("the zone's egress decision parsed the URL it refused");
        store.refused(RefusedRow {
            seq,
            method: s.method.clone(),
            url: s.url.clone(),
            origin: origin_serialization(&url),
            signal: s.signal.to_owned(),
            value: s.value.to_owned(),
            sightings: s.sightings,
            witnesses: s
                .witnesses
                .iter()
                .map(|w| RefusedWitness {
                    fetch: w.fetch.number(),
                    leg: w.leg.to_owned(),
                    redirect: w.redirect,
                    destination: w.destination.name().to_owned(),
                    requester: w
                        .requester
                        .as_ref()
                        .map(|d| (d.url.clone(), serialized_origin(&d.origin))),
                    signals: w.signals(),
                })
                .collect(),
        });
    }
    *seen = zone.refused_revision();
}

/// The person's world's exchanges the zone recorded since the last fold, added to `store`'s observed rows beside the
/// solver's rows, each request of a shape its endpoint had not seen as one `[host] @OBSERVED <json>` line.
fn fold_passive(store: &mut RecordStore, zone: &mut ZoneFetch, speakers: &mut Vec<Speaker>) {
    for s in zone.take_passive() {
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
                ObservedOutcome::NetworkError(_) | ObservedOutcome::Declined(_) => None,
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
