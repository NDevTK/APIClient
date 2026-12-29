//! The session history of the person's top-level traversable, kept by the zone (Chromium's NavigationController): HTML §7.4.1.1
//! Session history entries, the current session history step, and the navigable's ongoing navigation (§7.4.2.1 Supporting
//! concepts). An entry has a place for the page and for each frame of it, so an entry is a used step (§7.4.1.4) of them all, as Chromium's
//! NavigationEntry with its FrameNavigationEntries.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::sync::Arc;

use apiclient_messages::visit::NavigationType;
use apiclient_net::MAX_URL_CHARS;

use url::Url;

use crate::fetch::DocumentRecord;
use crate::isolation::Way;
use crate::session_store;
use crate::site::{self, Site};
use crate::visit::Form;

/// How many entries there are at the most: blink::kMaxSessionHistoryEntries.
pub const MOST: usize = 50;

/// How many bytes the states of all of them and the places of their frames have. Chrome 159 has no such bound; what a page says of itself is
/// kept in the zone here, so the oldest have none where there would be more: who goes back to one of these finds `history.state` null, as a
/// restored session does, and the frame as it stands.
const STATES: usize = 64 * 1024 * 1024;

/// A navigation of the traversable (§7.4.2.1's navigation ID), which the zone mints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavigationId(u64);

/// How a navigation's document becomes the traversable's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Application {
    Push,
    Replace,
    /// §7.4.3 Reloading and traversing: the entry stays.
    Reload,
    /// The entry of that index becomes the current one.
    Traverse(usize),
}

/// Which frame of a page it is, as Chromium's FrameTreeNode::unique_name: the same for a document that is loaded again. That of a frame within
/// another begins with that one's and a `/`.
pub type Key = Arc<str>;

/// By which entries are told apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// Entries in which the page, or a frame, has one of the same number have the same place of it: what it does to its own shows in each of these.
    place: u64,
    /// That of its document. It stays where that is loaded again, as Chromium's document_sequence_number.
    document: u64,
}

impl From<Numbers> for [u64; 2] {
    fn from(of: Numbers) -> [u64; 2] {
        [of.place, of.document]
    }
}

impl From<[u64; 2]> for Numbers {
    fn from([place, document]: [u64; 2]) -> Numbers {
        Numbers { place, document }
    }
}

/// Where a frame stands: §7.4.1.1 "session history entry" of a navigable that is no traversable.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub numbers: Numbers,
    pub address: String,
    pub state: Arc<[u8]>,
    pub by: Option<DocumentRecord>,
    /// See `Entry::way`.
    pub way: Way,
    pub form: Option<Arc<Form>>,
    /// The markup of an `about:srcdoc`.
    pub text: Arc<[u8]>,
    /// The renderer of the frame's container makes the document, and asks for nothing.
    pub is_made: bool,
}

/// The way of what a document asked for, or came again of a way that is kept.
fn came_by(way: &Way, by: Option<&DocumentRecord>) -> Way {
    match by {
        Some(by) if way.is_empty() => [Site::of_origin(by.origin())].into(),
        _ => way.clone(),
    }
}

impl Place {
    pub fn came_by(&self) -> Way {
        came_by(&self.way, self.by.as_ref())
    }

    fn size(&self) -> usize {
        let body = self.form.as_ref().and_then(|of| of.body.as_ref());
        let of = self.address.len() + self.state.len() + self.text.len();
        of + body.map_or(0, Vec::len)
    }
}

/// §7.4.1.1 "session history entry", with what of its "document state" asks for the document again.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub numbers: Numbers,
    pub address: String,
    /// What the document called itself last.
    pub title: String,
    /// The person typed the address.
    pub is_typed: bool,
    /// It is there to show an attack, which nothing keeps beyond the session.
    pub is_attack: bool,
    /// The "classic history API state" as the page's renderer serialized it, empty for null.
    pub state: Arc<[u8]>,
    /// The document that asked for this one, as it was then: its "initiator origin" and "request referrer". None for one that the
    /// person named.
    pub by: Option<DocumentRecord>,
    /// The way by which it came to this address, where `by` alone does not say that.
    pub way: Way,
    /// The form whose body the document came of, which a reload sends again.
    pub form: Option<Arc<Form>>,
    pub frames: BTreeMap<Key, Arc<Place>>,
    /// Back and Forward pass it over: its document made the entry behind it without an act of the person.
    pub is_skipped: bool,
}

impl Entry {
    pub fn came_by(&self) -> Way {
        came_by(&self.way, self.by.as_ref())
    }

    /// Without what a page or a frame of the site of this host was: its own address becomes that of the first page.
    pub fn without_site(&self, host: &str) -> Entry {
        let mut own = self.clone();
        own.frames.retain(|_, of| !site::is_at(&of.address, host));
        if let Some(url) =
            Url::parse(&own.address, None).filter(|_| site::is_at(&own.address, host))
        {
            own.address = format!("{}/", url.origin());
            (own.title, own.state, own.form) = Default::default();
        }
        own
    }

    /// As the next session finds it.
    pub fn as_kept(&self) -> session_store::Entry {
        let frames = self.frames.iter().map(|(key, of)| session_store::Frame {
            key: key.to_string(),
            address: of.address.clone(),
            state: of.state.to_vec(),
            numbers: of.numbers.into(),
            way: came_by(&of.way, of.by.as_ref())
                .iter()
                .map(Site::key)
                .collect(),
        });
        session_store::Entry {
            address: self.address.clone(),
            title: self.title.clone(),
            state: self.state.to_vec(),
            numbers: self.numbers.into(),
            way: self.came_by().iter().map(Site::key).collect(),
            frames: frames.collect(),
        }
    }

    pub fn restored(kept: session_store::Entry) -> Entry {
        let frames = kept.frames.into_iter().map(|of| {
            let place = Place {
                numbers: of.numbers.into(),
                is_made: of.address.starts_with("about:"),
                address: of.address,
                state: of.state.into(),
                way: of.way.iter().map(|of| Site::kept(of)).collect(),
                ..Place::default()
            };
            (Key::from(of.key), Arc::new(place))
        });
        Entry {
            numbers: kept.numbers.into(),
            address: kept.address,
            title: kept.title,
            state: kept.state.into(),
            way: kept.way.iter().map(|of| Site::kept(of)).collect(),
            frames: frames.collect(),
            ..Entry::default()
        }
    }
}

/// How a document came to another entry of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Within {
    Pushed,
    Replaced,
    /// By so many of its own. None where it stayed.
    Went(i32),
}

/// What a traversal has the page or a frame of it do.
#[derive(Debug)]
pub struct Move {
    /// Empty for the page.
    pub key: Key,
    /// By how many of its own entries the document goes, or none where another one is loaded.
    pub by: Option<i32>,
    pub to: Arc<Place>,
}

/// §7.4.6.1 Updating the traversable: what is to be done for a traversal.
#[derive(Debug)]
pub enum Traversal {
    /// The page's document is another, by `traverse_by_delta`.
    Loads,
    /// The page stays, and these go, a frame before those that are in it.
    Within(Vec<Move>),
}

#[derive(Clone, Copy)]
struct Ongoing {
    id: NavigationId,
    application: Application,
    is_person: bool,
}

/// A traversal within documents: the page is at its entry once the first of them went there, as NavigationControllerImpl's pending entry has it.
struct Going {
    at: usize,
    /// Of the documents that have yet to go, as `Move::key`.
    keys: BTreeSet<Key>,
    is_done: bool,
}

#[derive(Default)]
pub struct NavigationController {
    /// Oldest first, and the current one's index: None before the first document.
    entries: Vec<Entry>,
    current: Option<usize>,
    /// §7.4.2.1's ongoing navigation. A later one replaces it.
    ongoing: Option<Ongoing>,
    /// The traversals that documents which stay were told of and did not all do yet, in the order in which they do them.
    going: VecDeque<Going>,
    minted: u64,
    /// The person did something in the page's document, in one of its origin that led to it, or in a frame, and what of that counts for the entries
    /// that it makes: not what came before they went back in it. Chromium's HasStickyUserActivationForHistoryIntervention.
    has_acted: bool,
    counts: bool,
    /// No less than what `STATES` bounds.
    holds: usize,
}

impl NavigationController {
    /// The person's navigation to `url` begins: §7.4.2.2 Beginning navigation replaces the entry where the address is its own.
    pub fn navigate(&mut self, url: &str) -> NavigationId {
        self.begin(self.to(url, false), true)
    }

    /// The page's own navigation to `url` begins. None while the person's is under way, which a page does not end without an act of
    /// theirs in it (Chromium's Navigator::ShouldIgnoreIncomingRendererRequest; measured in Chrome 159.0.8154.112).
    pub fn page_navigates(&mut self, url: &str, replaces: bool) -> Option<NavigationId> {
        (!self.is_the_persons()).then(|| self.begin(self.to(url, replaces), false))
    }

    /// Whether the navigation that is under way is the page's own act, or loads it again.
    pub fn is_from_page(&self) -> bool {
        let is_one = |of: Ongoing| !of.is_person || of.application == Application::Reload;
        self.ongoing.is_some_and(is_one)
    }

    /// Whether the address that the ongoing navigation leads to may stand for the tab before its document is there, as NavigationControllerImpl's
    /// GetVisibleEntry has it: that of a new one which the person began, or one of a tab that has no document whatever (`is_bare`), for else the
    /// page that is there would be seen under an address of its own choice.
    pub fn shows_ongoing(&self, is_bare: bool) -> bool {
        let is_new =
            |of: &Ongoing| matches!(of.application, Application::Push | Application::Replace);
        self.ongoing
            .is_some_and(|of| is_new(&of) && (of.is_person || is_bare))
    }

    fn is_the_persons(&self) -> bool {
        self.ongoing.is_some_and(|of| of.is_person)
    }

    fn to(&self, url: &str, replaces: bool) -> Application {
        let is_here = self.current_url().is_none_or(|current| current == url);
        match replaces || is_here {
            true => Application::Replace,
            false => Application::Push,
        }
    }

    /// The reload of the current entry begins; None before the first document, and for a page while the person's navigation is under
    /// way.
    pub fn reload(&mut self, is_person: bool) -> Option<(NavigationId, Entry)> {
        let entry = self.entries[self.current?].clone();
        if !is_person && self.is_the_persons() {
            return None;
        }
        Some((self.begin(Application::Reload, is_person), entry))
    }

    /// The current entry of a tab that was closed begins to load as a traversal does.
    pub fn again(&mut self) -> Option<(NavigationId, Entry)> {
        let current = self.current?;
        let entry = self.entries[current].clone();
        Some((self.begin(Application::Traverse(current), true), entry))
    }

    /// That of the entry which a traversal by `delta` leads to, where there is one.
    pub fn address_at(&self, delta: i32) -> Option<&str> {
        Some(&self.entries[self.at(delta)?].address)
    }

    /// Whether the entry that a traversal by `delta` leads to has a document that came by this navigation or behind it.
    pub fn is_since(&self, delta: i32, of: NavigationId) -> bool {
        let to = self.at(delta);
        to.is_some_and(|to| self.entries[to].numbers.document > of.0)
    }

    /// The traversal by `delta` entries begins, with the entry it leads to; None where there is no such entry, and for a page while
    /// the person's navigation is under way.
    pub fn traverse_by_delta(
        &mut self,
        delta: i32,
        is_person: bool,
    ) -> Option<(NavigationId, Entry)> {
        let target = self.at(delta)?;
        if !is_person && self.is_the_persons() {
            return None;
        }
        let entry = self.entries[target].clone();
        Some((self.begin(Application::Traverse(target), is_person), entry))
    }

    /// What going by `delta` entries has the page and its frames do, or none where there is no such entry. A navigation that is under way is
    /// replaced by one of its own kind.
    pub fn step(&self, delta: i32) -> Option<Traversal> {
        let (target, current) = (self.at(delta)?, self.last()?);
        let (from, to) = (&self.entries[current], &self.entries[target]);
        if self.ongoing.is_some() || from.numbers.document != to.numbers.document {
            return Some(Traversal::Loads);
        }
        let by = |id: &dyn Fn(&Entry) -> Option<u64>| {
            let between = &self.entries[current.min(target)..=current.max(target)];
            let steps = between.windows(2).filter(|of| id(&of[0]) != id(&of[1]));
            let steps = i32::try_from(steps.count()).expect("no more than there are entries");
            if target < current { -steps } else { steps }
        };
        let mut all = Vec::new();
        if from.numbers.place != to.numbers.place {
            all.push(Move {
                key: Key::default(),
                by: Some(by(&|of| Some(of.numbers.place))),
                to: Arc::new(Place {
                    address: to.address.clone(),
                    state: to.state.clone(),
                    ..Place::default()
                }),
            });
        }
        let mut loads: Vec<Key> = Vec::new();
        for (key, place) in &to.frames {
            let was = from
                .frames
                .get(key)
                .filter(|was| was.numbers.place != place.numbers.place);
            let Some(was) = was.filter(|_| !loads.iter().any(|of| is_in(key, of))) else {
                continue;
            };
            let stays = was.numbers.document == place.numbers.document;
            if !stays {
                loads.push(key.clone());
            }
            let of = |of: &Entry| Some(of.frames.get(key)?.numbers.place);
            all.push(Move {
                key: key.clone(),
                by: stays.then(|| by(&of)),
                to: place.clone(),
            });
        }
        Some(Traversal::Within(all))
    }

    /// The entry so many from the one that the page is going to: which of all it is, and where the frames stand in it.
    pub fn target(&self, delta: i32) -> Option<(u32, BTreeMap<Key, Arc<Place>>)> {
        let at = self.at(delta)?;
        Some((at as u32, self.entries[at].frames.clone()))
    }

    /// The documents that stay go by so many entries, as `step` has it: these were told. Where none of them is there to do it, it is done at once.
    pub fn goes(&mut self, delta: i32, told: BTreeSet<Key>, is_person: bool) {
        self.counts &= !is_person;
        let Some(at) = self.at(delta) else {
            return;
        };
        if told.is_empty() && self.going.is_empty() {
            self.current = Some(at);
            return;
        }
        self.going.push_back(Going {
            at,
            keys: told,
            is_done: false,
        });
    }

    /// This document did the first of the traversals that it was told of, or with `stays` did not. Whether there was one.
    fn arrives(&mut self, key: &str, stays: bool) -> bool {
        let found = self.going.iter().position(|of| of.keys.contains(key));
        let Some(found) = found else {
            return false;
        };
        // What it was told before it did, so nobody has to do more of that.
        self.going.drain(..found);
        let of = &mut self.going[0];
        of.keys.remove(key);
        if !stays && !of.is_done {
            (self.current, of.is_done) = (Some(of.at), true);
        }
        if of.keys.is_empty() {
            self.going.pop_front();
        }
        // Those behind it that nobody is there to do.
        while let Some(of) = self.going.pop_front_if(|of| of.keys.is_empty()) {
            self.current = Some(of.at);
        }
        true
    }

    /// The entry that the page is at once all that was told is done.
    fn last(&self) -> Option<usize> {
        self.going.back().map(|of| of.at).or(self.current)
    }

    /// The index of the entry so many from that one.
    fn at(&self, delta: i32) -> Option<usize> {
        let target = self.last()?.checked_add_signed(delta as isize)?;
        (target < self.entries.len()).then_some(target)
    }

    /// Where Back, by -1, or Forward leads: past what a page put in the way, as GetIndexWithSkipping has it. None where there is nothing else.
    ///
    /// Residual. Not covered: an entry that an advertisement's script made (Chromium's BackToAdIntervention). The next diff builds: which scripts
    /// are such. Absence shows as: Back that shows an advertisement first.
    pub fn beyond(&self, by: i32) -> Option<i32> {
        let all = std::iter::successors(Some(by), |delta| Some(delta + by));
        let mut all = all.map_while(|delta| Some((delta, self.at(delta)?)));
        let found = all.find(|(_, at)| !self.entries[*at].is_skipped);
        found.map(|(delta, _)| delta)
    }

    /// The person did something in the page: NotifyUserActivation.
    pub fn is_acted_in(&mut self) {
        (self.has_acted, self.counts) = (true, true);
        if let Some(current) = self.current {
            self.skips(current, false);
        }
    }

    /// Whether the entries of a document are passed over from now on: SetSkippableForSameDocumentEntries.
    fn skips(&mut self, at: usize, is_so: bool) {
        let document = self.entries[at].numbers.document;
        let all = self.entries.iter_mut();
        for of in all.filter(|of| of.numbers.document == document) {
            of.is_skipped = is_so;
        }
    }

    /// The page leaves this entry for a new one by itself: SetShouldSkipOnBackForwardUIIfNeeded.
    fn is_left_by_page(&mut self, current: usize) {
        if !(self.has_acted && self.counts) {
            self.skips(current, true);
        }
    }

    fn news(&mut self) -> Numbers {
        Numbers {
            place: self.mints(),
            document: self.mints(),
        }
    }

    fn mints(&mut self) -> u64 {
        self.minted += 1;
        self.minted
    }

    /// A copy of the current entry is behind it from now on, in place of those that were there, and the current one. Its index.
    fn pushes(&mut self, current: usize) -> usize {
        self.entries.truncate(current + 1);
        self.is_left_by_page(current);
        self.entries.push(Entry {
            is_skipped: false,
            ..self.entries[current].clone()
        });
        self.current = Some(current + 1);
        self.going.clear();
        // What was under way led to an entry that is gone.
        self.ongoing = self.ongoing.filter(|of| match of.application {
            Application::Traverse(target) => target <= current,
            _ => true,
        });
        current + 1
    }

    /// A frame has another document from now on, in the place of the one that it had, or behind it. A place that it was led back to keeps its
    /// number, and so does that of a document which stands in for another.
    pub fn frame_goes(&mut self, key: &Key, to: Place, replaces: bool) {
        debug_assert!(!key.is_empty(), "the page's own document has an entry");
        let Some(current) = self.current else {
            return;
        };
        let numbers = self.news();
        let of = Place { numbers, ..to };
        let size = of.size();
        let was = self.entries[current].frames.get(key);
        // §7.4.2.2 Beginning navigation: one that goes where it is.
        let is_here = |was: &Arc<Place>| was.address == of.address && of.form.is_none();
        let replaces = replaces || was.is_some_and(is_here);
        let was = was.map(|was| was.numbers.place);
        match was.filter(|_| replaces) {
            Some(id) => {
                for entry in &mut self.entries {
                    if entry
                        .frames
                        .get(key)
                        .is_some_and(|of| of.numbers.place == id)
                    {
                        let is_inner = |of: &Key| of != key && is_in(of, key);
                        entry.frames.retain(|of, _| !is_inner(of));
                    }
                }
                let numbers = Numbers {
                    place: id,
                    ..numbers
                };
                self.is_placed(key, id, &Arc::new(Place { numbers, ..of }));
            }
            None => {
                let at = if replaces {
                    current
                } else {
                    self.pushes(current)
                };
                let frames = &mut self.entries[at].frames;
                frames.retain(|other, _| !is_in(other, key));
                frames.insert(key.clone(), Arc::new(of));
            }
        }
        self.prunes(size);
    }

    /// The document of this place of a frame is there again, at an address that is another where its server sent it elsewhere, by this way.
    pub fn frame_is_back(&mut self, key: &Key, was: &Arc<Place>, (address, way): (&str, Way)) {
        self.arrives(key, false);
        if *address != *was.address {
            let state = Arc::default();
            let address = address.to_owned();
            let of = Place {
                address,
                state,
                way,
                ..Place::clone(was)
            };
            self.is_placed(key, was.numbers.place, &Arc::new(of));
        }
    }

    /// Whichever entry has the frame at the place of this number has it at this one.
    fn is_placed(&mut self, key: &Key, id: u64, place: &Arc<Place>) {
        for entry in &mut self.entries {
            if let Some(of) = entry
                .frames
                .get_mut(key)
                .filter(|of| of.numbers.place == id)
            {
                *of = place.clone();
            }
        }
    }

    /// The same for a document that a frame shows as `stands` has it for the page's.
    pub fn frame_stands(&mut self, key: &Key, address: String, state: Vec<u8>, how: Within) {
        if address.len() > MAX_URL_CHARS {
            return;
        }
        if let Within::Went(delta) = how {
            self.arrives(key, delta == 0);
        }
        let current = self.current;
        let was = current.and_then(|at| Some((at, self.entries[at].frames.get(key)?.clone())));
        let Some((current, was)) = was.filter(|_| how != Within::Went(0)) else {
            return;
        };
        let place = Place {
            address,
            state: state.into(),
            ..Place::clone(&was)
        };
        let size = place.size();
        if how == Within::Pushed {
            let at = self.pushes(current);
            let numbers = Numbers {
                place: self.mints(),
                ..place.numbers
            };
            let place = Arc::new(Place { numbers, ..place });
            self.entries[at].frames.insert(key.clone(), place);
        } else {
            self.is_placed(key, was.numbers.place, &Arc::new(place));
        }
        self.prunes(size);
    }

    fn begin(&mut self, application: Application, is_person: bool) -> NavigationId {
        let id = NavigationId(self.mints());
        self.going.clear();
        self.ongoing = Some(Ongoing {
            id,
            application,
            is_person,
        });
        id
    }

    /// Whether `id` is the ongoing navigation, which none replaced or stopped.
    pub fn is_ongoing(&self, id: NavigationId) -> bool {
        self.ongoing.is_some_and(|of| of.id == id)
    }

    /// How the ongoing navigation leads to its document.
    pub fn how(&self) -> NavigationType {
        match self.ongoing.map(|of| of.application) {
            Some(Application::Reload) => NavigationType::Reloads,
            Some(Application::Traverse(_)) => NavigationType::Traverses,
            Some(Application::Push | Application::Replace) | None => NavigationType::Navigates,
        }
    }

    /// The document of the ongoing navigation becomes the traversable's, at this entry. One that is loaded again has the places of its frames
    /// still, and the other entries of the document that it was before are its own.
    pub fn finalize(&mut self, entry: Entry) {
        let of = self.ongoing.take();
        let of = of.expect("a document commits for the ongoing navigation");
        let origin = |of: &Entry| Url::parse(&of.address, None).map(|url| url.origin().to_string());
        let was = self.current.map(|at| origin(&self.entries[at]));
        let is_new = matches!(of.application, Application::Push | Application::Replace);
        let has_acted = self.has_acted && is_new && !of.is_person && was == Some(origin(&entry));
        if let (Application::Push, false, Some(current)) =
            (of.application, of.is_person, self.current)
        {
            self.is_left_by_page(current);
        }
        (self.has_acted, self.counts) = (has_acted, true);
        let size = entry.state.len();
        let new = Entry {
            numbers: self.news(),
            frames: BTreeMap::new(),
            is_skipped: false,
            ..entry
        };
        let at = match (of.application, self.current) {
            (Application::Push, Some(current)) => {
                self.entries.truncate(current + 1);
                current + 1
            }
            (Application::Push | Application::Replace, None) => 0,
            (Application::Replace, Some(current)) => {
                self.entries[current] = new.clone();
                current
            }
            (Application::Reload, Some(at)) | (Application::Traverse(at), _) => {
                let place = self.entries[at].numbers.place;
                let its = |of: &&mut Entry| of.numbers.place == place;
                for of in self.entries.iter_mut().filter(its) {
                    let (title, frames) = (of.title.clone(), std::mem::take(&mut of.frames));
                    *of = Entry {
                        numbers: of.numbers,
                        is_skipped: of.is_skipped,
                        title,
                        frames,
                        ..new.clone()
                    };
                }
                at
            }
            (Application::Reload, None) => unreachable!("only a document is reloaded"),
        };
        if at == self.entries.len() {
            self.entries.push(new);
        }
        self.current = Some(at);
        self.prunes(size);
    }

    /// Lets go of what is more than the zone keeps: the oldest that is passed over, or else the oldest, as PruneOldestSkippableEntryIfFull.
    /// `added`: how many bytes came.
    fn prunes(&mut self, added: usize) {
        while self.entries.len() > MOST {
            let last = self.entries.len() - 1;
            let found = self.entries[..last].iter().position(|of| of.is_skipped);
            let gone = found.unwrap_or(0);
            self.entries.remove(gone);
            let moved = |at: usize| (at != gone).then(|| at - usize::from(at > gone));
            // The current one is the last where one was added.
            self.current = self.current.and_then(moved);
            self.going.retain_mut(|of| {
                let at = moved(of.at);
                of.at = at.unwrap_or_default();
                at.is_some()
            });
            self.ongoing = self.ongoing.and_then(|of| match of.application {
                Application::Traverse(target) => Some(Ongoing {
                    application: Application::Traverse(moved(target)?),
                    ..of
                }),
                _ => Some(of),
            });
        }
        self.holds = self.holds.saturating_add(added);
        if self.holds <= STATES {
            return;
        }
        // Half of it, so that what came to it since is more than this look costs.
        let (mut size, mut seen) = (0, HashSet::new());
        let mut has_room = |id: u64, of: usize| {
            size += if seen.insert(id) { of } else { 0 };
            size <= STATES / 2
        };
        for entry in self.entries.iter_mut().rev() {
            if !has_room(entry.numbers.place, entry.state.len()) {
                entry.state = Arc::default();
            }
            let frames = &mut entry.frames;
            frames.retain(|_, place| has_room(place.numbers.place, place.size()));
        }
        self.holds = STATES / 2;
    }

    /// The document stands at another entry of its own: §7.4.4 Non-fragment synchronous "navigations", and what a fragment or
    /// a traversal within it leads to. Whether there is such an entry. None has an address that is longer than `MAX_URL_CHARS`, with which
    /// nobody is asked for it.
    pub fn stands(&mut self, address: String, state: Vec<u8>, how: Within) -> bool {
        if address.len() > MAX_URL_CHARS {
            return false;
        }
        // The first empty document of a tab that a page opened is at none, and what comes next takes its place.
        let Some(current) = self.current else {
            return false;
        };
        let at = match how {
            Within::Pushed => {
                let at = self.pushes(current);
                self.entries[at].numbers.place = self.mints();
                Some(at)
            }
            Within::Replaced => Some(current),
            Within::Went(0) => {
                self.arrives("", true);
                return true;
            }
            Within::Went(_) if self.arrives("", false) => self.current,
            Within::Went(delta) => self.at(delta),
        };
        let Some(at) = at else {
            return false;
        };
        let size = state.len();
        let (place, state) = (self.entries[at].numbers.place, Arc::from(state));
        let its = |of: &&mut Entry| of.numbers.place == place;
        for of in self.entries.iter_mut().filter(its) {
            (of.address, of.state) = (address.clone(), Arc::clone(&state));
        }
        self.current = Some(at);
        self.prunes(size);
        true
    }

    /// The person stopped the ongoing navigation, or it came to no document.
    pub fn stop(&mut self) {
        self.ongoing = None;
    }

    pub fn is_loading(&self) -> bool {
        self.ongoing.is_some()
    }

    pub fn current_url(&self) -> Option<&str> {
        self.current
            .map(|current| self.entries[current].address.as_str())
    }

    /// The document at the current entry calls itself so.
    pub fn is_titled(&mut self, title: &str) {
        if let Some(current) = self.current {
            title.clone_into(&mut self.entries[current].title);
        }
    }

    /// See `Entry::without_site`.
    pub fn forgets(&mut self, host: &str) {
        for entry in &mut self.entries {
            *entry = entry.without_site(host);
        }
    }

    pub fn is_attack(&self) -> bool {
        self.current.is_some_and(|at| self.entries[at].is_attack)
    }

    /// All of them, and which is the current one, if there is any.
    pub fn entries(&self) -> Option<(&[Entry], usize)> {
        self.current.map(|current| (&self.entries[..], current))
    }

    /// The history of a tab of another session, whose document is not there.
    pub fn restored(entries: Vec<Entry>, current: usize) -> NavigationController {
        assert!(current < entries.len(), "one of them is the current one");
        let numbers = entries.iter().flat_map(|entry| {
            let frames = entry.frames.values().map(|of| of.numbers);
            let all = frames.chain([entry.numbers]);
            all.map(|of| of.place.max(of.document))
        });
        let sizes = entries.iter().map(|entry| {
            let frames = entry.frames.values().map(|of| of.size());
            entry.state.len() + frames.sum::<usize>()
        });
        NavigationController {
            minted: numbers.max().unwrap_or(0),
            holds: sizes.sum(),
            entries,
            current: Some(current),
            ..NavigationController::default()
        }
    }

    /// Whether some entries are of frames alone, which the page's document does not know of.
    pub fn is_joint(&self) -> bool {
        let mut two = self.entries.windows(2);
        two.any(|of| of[0].numbers.place == of[1].numbers.place)
    }

    /// How many entries are before the current one and behind it.
    pub fn around(&self) -> (usize, usize) {
        let before = self.current.unwrap_or(0);
        (before, self.entries.len().saturating_sub(before + 1))
    }
}

/// Whether a frame is this one or stands in it.
pub fn is_in(key: &str, of: &str) -> bool {
    let rest = key.strip_prefix(of);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(address: &str) -> Entry {
        Entry {
            address: address.to_owned(),
            ..Entry::default()
        }
    }

    fn go(history: &mut NavigationController, url: &str) {
        history.navigate(url);
        history.finalize(entry(url));
    }

    fn addresses(history: &NavigationController) -> Vec<&str> {
        let entries = history.entries.iter();
        entries.map(|entry| &entry.address[..]).collect()
    }

    #[test]
    fn a_document_at_no_entry_stands_at_none() {
        let mut history = NavigationController::default();
        assert!(!history.stands("a:1".to_owned(), Vec::new(), Within::Replaced));
        assert_eq!(history.current_url(), None);
    }

    #[test]
    fn a_navigation_drops_what_lay_ahead() {
        let mut history = NavigationController::default();
        assert!(history.reload(true).is_none());
        for url in ["a:1", "a:2", "a:3", "a:3"] {
            go(&mut history, url);
        }
        assert_eq!(addresses(&history), ["a:1", "a:2", "a:3"]);
        let (_, back) = history.traverse_by_delta(-2, true).expect("two back");
        history.finalize(back);
        assert_eq!(history.around(), (0, 2));
        assert!(history.traverse_by_delta(-1, true).is_none());
        go(&mut history, "a:4");
        assert_eq!(addresses(&history), ["a:1", "a:4"]);
        assert_eq!(history.around(), (1, 0));
    }

    /// A reload that a server leads elsewhere changes its entry, and a stopped or replaced navigation none.
    #[test]
    fn only_the_ongoing_navigation_commits() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        let first = history.navigate("a:2");
        let (second, _) = history.reload(true).expect("a document");
        assert!(!history.is_ongoing(first) && history.is_ongoing(second));
        history.finalize(entry("a:9"));
        assert_eq!(history.current_url(), Some("a:9"));
        let third = history.navigate("a:2");
        history.stop();
        assert!(!history.is_ongoing(third) && !history.is_loading());
    }

    /// Whatever the page asks for while the person goes elsewhere is not done, and the last that it asks for otherwise is.
    #[test]
    fn a_page_does_not_end_the_persons_navigation() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        go(&mut history, "a:2");
        let persons = history.navigate("a:3");
        assert_eq!(history.page_navigates("a:4", false), None);
        assert!(history.reload(false).is_none());
        assert!(history.traverse_by_delta(-1, false).is_none());
        assert!(history.is_ongoing(persons));
        history.stop();
        let first = history.page_navigates("a:4", false).expect("none is ahead");
        let second = history.page_navigates("a:5", true).expect("its own");
        assert!(!history.is_ongoing(first) && history.is_ongoing(second));
        history.finalize(entry("a:5"));
        assert_eq!(addresses(&history), ["a:1", "a:5"]);
    }

    #[test]
    fn a_document_has_entries_of_its_own() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        go(&mut history, "a:2");
        let (_, back) = history.traverse_by_delta(-1, true).expect("one back");
        history.finalize(back);
        let ahead = history.traverse_by_delta(1, true).expect("one ahead").0;
        assert!(history.stands("a:1#x".to_owned(), vec![1], Within::Pushed));
        assert!(!history.is_ongoing(ahead));
        assert!(history.stands("a:1#y".to_owned(), vec![2], Within::Replaced));
        assert_eq!(addresses(&history), ["a:1", "a:1#y"]);
        assert!(!history.stands("a:1".to_owned(), Vec::new(), Within::Went(1)));
        assert!(history.stands("a:1".to_owned(), Vec::new(), Within::Went(-1)));
        assert_eq!(history.around(), (0, 1));
        let (_, ahead) = history.traverse_by_delta(1, true).expect("one ahead");
        assert_eq!((&ahead.address[..], &ahead.state[..]), ("a:1#y", &[2][..]));
    }

    /// The page and its frames in `history`, where they stand by the entries.
    fn places(history: &NavigationController) -> Vec<String> {
        let entries = history.entries.iter().map(|entry| {
            let frames = entry
                .frames
                .iter()
                .map(|(key, of)| format!(" {key}:{}", of.address));
            entry.address.clone() + &frames.collect::<String>()
        });
        entries.collect()
    }

    /// What a traversal has done, each by the frame and by its own delta or, where that is loaded, its address.
    fn goes(history: &mut NavigationController, delta: i32) -> Vec<String> {
        let Some(Traversal::Within(moves)) = history.step(delta) else {
            return vec!["loads".to_owned()];
        };
        history.goes(delta, BTreeSet::new(), true);
        let of = moves.iter().map(|of| match of.by {
            Some(by) => format!("{} {by}", of.key),
            None => format!("{} {}", of.key, of.to.address),
        });
        of.collect()
    }

    fn frame(history: &mut NavigationController, key: &str, address: &str, replaces: bool) {
        let place = Place {
            address: address.to_owned(),
            ..Place::default()
        };
        history.frame_goes(&key.into(), place, replaces);
    }

    /// As Chrome 159 does it: testing/window_history_native.mjs.
    #[test]
    fn a_frame_goes_back_before_the_page_does() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        frame(&mut history, "x", "f:1", true);
        frame(&mut history, "y", "g:1", true);
        assert!(!history.is_joint());
        frame(&mut history, "x", "f:2", false);
        // One that goes where it is replaces that.
        frame(&mut history, "x", "f:2", false);
        assert!(history.stands("a:1#t".to_owned(), vec![7], Within::Pushed));
        history.frame_stands(&"y".into(), "g:1#p".to_owned(), vec![1], Within::Pushed);
        assert!(history.is_joint());
        assert_eq!(
            places(&history),
            [
                "a:1 x:f:1 y:g:1",
                "a:1 x:f:2 y:g:1",
                "a:1#t x:f:2 y:g:1",
                "a:1#t x:f:2 y:g:1#p"
            ]
        );
        assert_eq!(goes(&mut history, -1), ["y -1"]);
        assert_eq!(goes(&mut history, -2), [" -1", "x f:1"]);
        assert_eq!(goes(&mut history, 3), [" 1", "x f:2", "y 1"]);
        assert!(history.step(1).is_none());
        // What a frame's document does to its entry shows in all that have it.
        history.frame_stands(&"y".into(), "g:1#q".to_owned(), vec![], Within::Replaced);
        assert_eq!(goes(&mut history, -3), [" -1", "x f:1", "y -1"]);
        frame(&mut history, "y", "g:2", false);
        assert_eq!(places(&history), ["a:1 x:f:1 y:g:1", "a:1 x:f:1 y:g:2"]);
    }

    #[test]
    fn a_page_that_is_loaded_again_has_its_frames() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        frame(&mut history, "x", "f:1", true);
        frame(&mut history, "x/0", "i:1", true);
        frame(&mut history, "x/0", "i:2", false);
        frame(&mut history, "x", "f:2", false);
        go(&mut history, "a:2");
        let all = ["a:1 x:f:1 x/0:i:1", "a:1 x:f:1 x/0:i:2", "a:1 x:f:2", "a:2"];
        assert_eq!(places(&history), all);
        let (_, back) = history.traverse_by_delta(-1, true).expect("one back");
        history.finalize(back);
        assert_eq!(places(&history), all);
        assert_eq!(goes(&mut history, -1), ["x f:1"]);
        assert_eq!(goes(&mut history, -1), ["x/0 i:1"]);
        // Loaded again as a whole, a frame is where its page has it first, in this entry and in each that has the same place of it.
        history.reload(true).expect("a document");
        let entry = history.entries[0].clone();
        history.finalize(entry);
        frame(&mut history, "x", "f:0", true);
        assert_eq!(places(&history)[..2], ["a:1 x:f:0", "a:1 x:f:0"]);
        assert_eq!(goes(&mut history, 1), [""; 0]);
        assert_eq!(goes(&mut history, 2), ["loads"]);
        let kept = history.entries.iter().map(Entry::as_kept);
        let again = kept.map(Entry::restored).collect();
        let again = NavigationController::restored(again, 1);
        assert_eq!(places(&again), places(&history));
        assert!(matches!(again.step(1), Some(Traversal::Within(of)) if of.len() == 1));
    }

    #[test]
    fn a_page_has_the_zone_keep_no_more_than_there_is_room_for() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        frame(&mut history, "x", "f:1", true);
        let state = || vec![1; STATES / 10];
        for _ in 0..40 {
            history.frame_stands(&"x".into(), "f:1".to_owned(), state(), Within::Pushed);
            assert!(history.stands("a:1".to_owned(), state(), Within::Replaced));
            let mut all = BTreeMap::new();
            for entry in &history.entries {
                all.insert(entry.numbers.place, entry.state.len());
                let frames = entry.frames.values();
                all.extend(frames.map(|of| (of.numbers.place, of.size())));
            }
            assert!(all.values().sum::<usize>() <= STATES);
        }
        assert_eq!(goes(&mut history, -1), ["x -1"], "the last ones are there");
    }

    /// Measured with the Back button of Chrome 159: a page that made entries before the person did anything in it does not hold them.
    #[test]
    fn back_passes_over_what_the_person_did_not_ask_for() {
        let push = |history: &mut NavigationController, address: &str| {
            assert!(history.stands(address.to_owned(), Vec::new(), Within::Pushed));
        };
        let leads = |history: &mut NavigationController, address: &str| {
            history.page_navigates(address, false).expect("its own");
            history.finalize(entry(address));
        };
        let new = || {
            let mut history = NavigationController::default();
            go(&mut history, "http://a.test/a");
            history.is_acted_in();
            go(&mut history, "http://b.test/b");
            history
        };
        let mut history = new();
        push(&mut history, "http://b.test/b#1");
        push(&mut history, "http://b.test/b#2");
        assert_eq!(history.beyond(-1), Some(-3));
        // Whatever they do in it, all of it is theirs.
        history.is_acted_in();
        assert_eq!(history.beyond(-1), Some(-1));
        push(&mut history, "http://b.test/b#3");
        assert_eq!(history.beyond(-1), Some(-1));
        // But for what it does once they went back.
        history.goes(-1, BTreeSet::new(), true);
        push(&mut history, "http://b.test/b#4");
        assert_eq!(history.beyond(-1), Some(-4));

        let mut history = new();
        leads(&mut history, "http://b.test/c");
        assert_eq!(history.beyond(-1), Some(-2));
        history.goes(-2, BTreeSet::new(), true);
        assert_eq!(history.beyond(1), Some(2));

        let mut history = new();
        history.is_acted_in();
        leads(&mut history, "http://b.test/c");
        leads(&mut history, "http://b.test/d");
        assert_eq!(history.beyond(-1), Some(-1));
        leads(&mut history, "http://other.test/c");
        leads(&mut history, "http://other.test/d");
        assert_eq!(history.beyond(-1), Some(-2));

        let mut history = new();
        frame(&mut history, "x", "f:1", true);
        frame(&mut history, "x", "f:2", false);
        assert_eq!(history.beyond(-1), Some(-2));
        let mut history = NavigationController::default();
        go(&mut history, "http://a.test/a");
        push(&mut history, "http://a.test/a#1");
        assert_eq!(history.beyond(-1), None);
    }

    /// Two that are asked for at once are two, and one that the page does not do is none.
    #[test]
    fn a_step_is_done_once_the_document_did_it() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        for at in ["a:1#x", "a:1#y"] {
            assert!(history.stands(at.to_owned(), Vec::new(), Within::Pushed));
        }
        for _ in 0..2 {
            assert!(matches!(history.step(-1), Some(Traversal::Within(of)) if of[0].by.is_some()));
            history.goes(-1, [Key::default()].into(), true);
            assert_eq!(history.current_url(), Some("a:1#y"));
        }
        for (address, around) in [("a:1#x", (1, 1)), ("a:1", (0, 2))] {
            assert!(history.stands(address.to_owned(), Vec::new(), Within::Went(-1)));
            assert_eq!(history.around(), around);
        }
        history.goes(1, [Key::default()].into(), true);
        assert!(history.stands("a:1".to_owned(), Vec::new(), Within::Went(0)));
        assert_eq!(history.around(), (0, 2));
    }

    #[test]
    fn a_page_has_only_so_many_entries() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        go(&mut history, "a:2");
        history.is_acted_in();
        for i in 0..100 {
            let state = vec![0; if i < 90 { 0 } else { 10 << 20 }];
            assert!(history.stands(format!("a:2#{i}"), state, Within::Pushed));
        }
        assert_eq!(history.around(), (49, 0));
        assert_eq!(history.current_url(), Some("a:2#99"));
        let (all, _) = history.entries().expect("it has some");
        let states = all.iter().filter(|of| !of.state.is_empty());
        assert!((3..=6).contains(&states.count()));
        assert_eq!(all[49].state.len(), 10 << 20);
        assert!(!history.stands("a".repeat(MAX_URL_CHARS + 1), Vec::new(), Within::Pushed));
        // One that goes where an entry is let go of goes nowhere, and any other goes on to the same.
        let (ahead, to) = history.traverse_by_delta(-49, true).expect("the first");
        assert!(history.stands("a:2#100".to_owned(), Vec::new(), Within::Pushed));
        assert!(!history.is_ongoing(ahead) && to.address == "a:2#50");
        let (ahead, to) = history.traverse_by_delta(-49, true).expect("the first");
        history.stop();
        assert_eq!(
            (history.is_ongoing(ahead), &to.address[..]),
            (false, "a:2#51")
        );
    }
}
