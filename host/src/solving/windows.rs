//! HTML §7.3.1 "Navigables": the windows of the pages of all tabs, of which the zone alone has all. The renderer of a container says of its window
//! that it is there, and each other renderer of the page is told what became of it, by a number that is its own for that window. So it is for the
//! windows of tabs that one opened the other of: §7.3.2.3 "browsing context groups".
//!
//! §9.3 "Cross-document messaging" between two renderers goes by these too: who sends and who hears are windows here, and the origins are those of
//! the zone's records.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use apiclient_messages::ports::Port;
use apiclient_messages::visit::LONGEST;
use apiclient_messages::windows::{
    Change, Entered, From, Name, Navigable, Post, Posted, Proposed, To,
};
use apiclient_messages::{Bytes, Str};
use csp::sandbox::Flags;

use super::PageId;
use super::exchange::{Exchange, Stamp};
use super::ports::{Comes, End, Numbers, Ports, Waits};
use crate::navigation_controller::{Key, MOST as HISTORY, Place, Within, is_in};

/// A window, by a number that no other has, and that is greater than those of the window around it and of its opener.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Id(u64);

struct Window {
    around: Option<Id>,
    /// Those in the document that it shows, in their order.
    inner: Vec<Id>,
    name: Name,
    /// The page whose renderer has that document, or none while a tab has none that runs.
    shown: Option<PageId>,
    /// The number of the group that it is in.
    group: u64,
    /// §7.3.2.2 "opener browsing context" of a tab's own.
    opener: Option<Id>,
    /// Which frame of its page it is, or empty for a tab's own.
    key: Key,
    /// Where it stands in the entry that its page was loaded again for, until its first document is asked for.
    place: Option<Arc<Place>>,
    /// Which focus of all it had last, or 0: Blink's `last_focus_time`.
    looked: u64,
}

/// What a renderer was told of a window: its name, the origin of the document that it shows, and its opener.
#[derive(Default)]
struct Told {
    name: Option<Name>,
    origin: Option<Str<1024>>,
    opener: Option<Id>,
}

/// What a renderer is to be told.
///
/// The page of a renderer has a root for each window that shows a document of its own and whose container is in another one, or that has none.
struct Channel {
    /// The origin of its documents, as a page sees it.
    origin: Str<1024>,
    told: BTreeMap<Id, Told>,
    /// The windows that it knows by numbers, its own ones among them.
    numbers: BTreeMap<Id, Navigable>,
    windows: BTreeMap<Navigable, Id>,
    /// How many numbers it was given.
    last: u32,
    /// Those of others that may be otherwise than it knows. However often one changes before the renderer hears of it, it is here once.
    news: BTreeSet<Id>,
    /// Messages for its documents, each with who sent it and how many bytes that one said.
    posts: VecDeque<Delivery>,
    /// How many of these each window posted.
    speaks: BTreeMap<Id, usize>,
    /// How many messages the page posted from a window of its own to another, by the two.
    posted: BTreeMap<[Id; 2], u32>,
    /// The window that has the focus, until the renderer is told of it, as `Goes::Focus` has it.
    focus: Option<(Id, bool)>,
    /// The windows that are closed for it because they are in another group now: what they show is of nobody's origin for it before that.
    apart: BTreeSet<Id>,
}

/// A message that a page posted, whose ports have no owner.
pub struct Letter {
    /// See `Post::weight`.
    weight: u32,
    by: PageId,
    stamp: Stamp,
    value: Bytes<LONGEST>,
    ports: Vec<End>,
}

/// One that goes to a renderer once that reads what it was sent before. What goes to several is done with once the last has it.
struct Delivery {
    to: Whither,
    letter: Arc<Letter>,
}

enum Whither {
    /// From one window to another, and see `Posted::place`.
    Window([Id; 2], u32),
    /// As the zone found it: `Solving::brings_letter`.
    Is(From),
}

impl Channel {
    /// One of what a window posted waits no more.
    fn spoke(&mut self, to: &Whither) {
        let Whither::Window([id, _], _) = to else {
            return;
        };
        let count = self.speaks.get_mut(id).expect("it posted one");
        *count -= 1;
        if *count == 0 {
            self.speaks.remove(id);
        }
    }
}

/// What goes to the renderer of a page now.
pub enum Goes {
    Window(Change),
    Message(Posted),
    PortCloses(Port),
    /// This window has the focus, and whether what had it is to have it no more.
    Focus(Navigable, bool),
}

/// How many windows a tab may have: beyond that no renderer of ours says one.
const MOST: usize = 1001;

#[derive(Default)]
pub struct Windows {
    all: BTreeMap<Id, Window>,
    channels: BTreeMap<PageId, Channel>,
    /// How many windows of each group show a document of each page.
    pages: BTreeMap<u64, BTreeMap<PageId, usize>>,
    last: u64,
    /// HTML §6.6.2: the window that has the focus among those in an outermost one, which has it itself where nothing is said.
    focused: BTreeMap<Id, Id>,
    looks: u64,
    /// The roots of pages whose windows are gone, each by its number there.
    gone: Vec<(PageId, Navigable)>,
    pub ports: Ports,
    /// How much of what each page posted to windows waits for their renderers.
    waits: Waits,
    exchange: Exchange,
    /// Of each tab whose page or whose frame was led back to an entry: the places there of the frames that are to come into it.
    kept: BTreeMap<Id, BTreeMap<Key, Arc<Place>>>,
    /// What each page knows of the history of a tab, and how many entries it made.
    steps: BTreeMap<(PageId, Id), (Steps, u32)>,
}

/// How many entries the history of a tab has and which is the current one, and whether some are of frames alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steps {
    pub at: u32,
    pub count: u32,
    pub is_joint: bool,
}

impl Windows {
    /// The window of a tab that no page opened, which shows nothing yet.
    pub fn tab(&mut self) -> Id {
        let group = self.last + 1;
        self.adds(None, Str::cut(""), (None, group))
    }

    /// The window of a tab that is in a group of its own from now on, where it was in one with others, which take it for closed.
    pub fn parts(&mut self, tab: Id) -> Id {
        if self.is_alone(tab) {
            return tab;
        }
        for channel in self.channels.values_mut() {
            if channel.numbers.contains_key(&tab) {
                channel.apart.insert(tab);
            }
        }
        self.closes(tab);
        self.tab()
    }

    fn adds(
        &mut self,
        around: Option<Id>,
        name: Name,
        (shown, group): (Option<PageId>, u64),
    ) -> Id {
        self.last += 1;
        let id = Id(self.last);
        let window = Window {
            around,
            inner: Vec::new(),
            name,
            shown: None,
            group,
            opener: None,
            key: Key::default(),
            place: None,
            looked: 0,
        };
        self.all.insert(id, window);
        self.is_shown(id, shown);
        id
    }

    /// The window shows a document of this page from now on, or of none.
    fn is_shown(&mut self, id: Id, page: Option<PageId>) {
        let of = self.all.get_mut(&id).expect("a window that is there");
        let was = std::mem::replace(&mut of.shown, page);
        let pages = self.pages.entry(of.group).or_default();
        if let Some(page) = page {
            *pages.entry(page).or_default() += 1;
        }
        if let Some(was) = was {
            let count = pages.get_mut(&was).expect("it is counted");
            *count -= 1;
            if *count == 0 {
                pages.remove(&was);
            }
        }
        if pages.is_empty() {
            self.pages.remove(&of.group);
        }
    }

    /// Whether no other tab is in the group of this one's.
    pub fn is_alone(&self, tab: Id) -> bool {
        self.group(tab).all(|id| self.outermost(id) == tab)
    }

    /// The windows of all tabs in the group of this window.
    fn group(&self, id: Id) -> impl Iterator<Item = Id> {
        let group = self.all[&id].group;
        let all = self.all.iter();
        all.filter(move |(_, of)| of.group == group)
            .map(|(id, _)| *id)
    }

    /// The pages that have the documents of these.
    pub fn pages(&self, tab: Id) -> BTreeSet<PageId> {
        let pages = self.pages.get(&self.all[&tab].group);
        pages
            .into_iter()
            .flat_map(|of| of.keys().copied())
            .collect()
    }

    /// The name of the window of a tab, which goes with a document of another origin where no other tab is in its group: HTML §7.4.6.1 "apply the
    /// history step".
    pub fn name(&mut self, tab: Id, is_kept: bool) -> Name {
        if !is_kept && self.is_alone(tab) {
            self.all.get_mut(&tab).expect("a tab has one").name = Str::cut("");
        }
        self.all[&tab].name.clone()
    }

    pub fn names(&mut self, tab: Id, name: &str) {
        self.all.get_mut(&tab).expect("a tab has one").name = Str::cut(name);
    }

    /// The document of a tab's window is the first of this page from now on. What that is to be told of the others is among its news.
    pub fn opens(&mut self, page: PageId, tab: Id, origin: Str<1024>) {
        self.empties(tab);
        self.shows(page, tab, origin);
        self.tells(page, tab);
        let all: Vec<Id> = self.group(tab).collect();
        let channel = self.channels.get_mut(&page).expect("it was just made");
        channel.news.extend(all);
        let focus = self.focused.get(&tab).copied().unwrap_or(tab);
        channel.focus = Some((focus, false)).filter(|(focus, _)| *focus != tab);
    }

    /// The renderer of this page has the document of the window from now on, and knows it by the number of its own.
    fn shows(&mut self, page: PageId, id: Id, origin: Str<1024>) {
        let told = Told {
            name: Some(self.all[&id].name.clone()),
            ..Told::default()
        };
        let channel = Channel {
            origin,
            told: BTreeMap::from([(id, told)]),
            numbers: BTreeMap::from([(id, Navigable::OWN)]),
            windows: BTreeMap::from([(Navigable::OWN, id)]),
            last: 0,
            news: BTreeSet::new(),
            posts: VecDeque::new(),
            speaks: BTreeMap::new(),
            posted: BTreeMap::new(),
            focus: None,
            apart: BTreeSet::new(),
        };
        self.channels.insert(page, channel);
        self.is_shown(id, Some(page));
    }

    fn of(&self, page: PageId, window: Navigable) -> Option<Id> {
        self.channels.get(&page)?.windows.get(&window).copied()
    }

    /// The window with those around it, the innermost first.
    fn way(&self, id: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(Some(id), |id| self.all[id].around)
    }

    fn outermost(&self, id: Id) -> Id {
        self.way(id).last().expect("it begins with one")
    }

    /// The window of the tab that this one of a page is in.
    pub fn tab_of(&self, page: PageId, window: Navigable) -> Option<Id> {
        let id = self.of(page, window);
        let id = id.filter(|id| self.all.contains_key(id));
        id.map(|id| self.outermost(id))
    }

    /// Whether two tabs are in one group.
    pub fn is_beside(&self, one: Id, other: Id) -> bool {
        one != other && self.all[&one].group == self.all[&other].group
    }

    /// The pages whose documents this window shows and those around it, where it is in another tab than the one that the page speaks from.
    pub fn across(&self, page: PageId, (from, to): (Navigable, Navigable)) -> Vec<PageId> {
        let own = self.at(page, from);
        let own = own.filter(|id| self.all[id].shown == Some(page));
        let own = own.map(|id| self.outermost(id));
        let to = self.at(page, to);
        let to = to.filter(|id| Some(self.outermost(*id)) != own);
        let way = to.into_iter().flat_map(|id| self.way(id));
        way.filter_map(|id| self.all[&id].shown).collect()
    }

    /// The pages that have a document in this tab.
    pub fn pages_in(&self, tab: Id) -> BTreeSet<PageId> {
        let all = self.below(tab).into_iter();
        all.filter_map(|id| self.all[&id].shown).collect()
    }

    /// Whether the window is not closed.
    pub fn is_there(&self, id: Id) -> bool {
        self.all.contains_key(&id)
    }

    /// The page that has the document of a tab, and the number of its window there.
    pub fn shown(&self, tab: Id) -> Option<(PageId, Navigable)> {
        let page = self.all.get(&tab)?.shown?;
        Some((page, *self.channels.get(&page)?.numbers.get(&tab)?))
    }

    /// The root of this page that the container of the window is in.
    pub fn root_around(&self, page: PageId, window: Navigable) -> Option<Navigable> {
        let id = self
            .of(page, window)
            .filter(|id| self.all.contains_key(id))?;
        let around = self.way(id).skip(1);
        let its = around.take_while(|id| self.all[id].shown == Some(page));
        self.channels[&page].numbers.get(&its.last()?).copied()
    }

    /// The pages whose documents are around the window, once for each of these, the innermost first.
    pub fn around(&self, page: PageId, window: Navigable) -> Vec<PageId> {
        let id = self.of(page, window).filter(|id| self.all.contains_key(id));
        let way = id.into_iter().flat_map(|id| self.way(id).skip(1));
        way.filter_map(|id| self.all[&id].shown).collect()
    }

    /// The windows of a tab whose documents are the first of theirs in a renderer: the page of each and its number there, each before those that
    /// are in it.
    pub fn roots(&self, tab: Id) -> Vec<(PageId, Navigable)> {
        let (mut all, mut next) = (Vec::new(), vec![(tab, None)]);
        while let Some((id, around)) = next.pop() {
            let of = &self.all[&id];
            let number = |page| Some((page, *self.channels.get(&page)?.numbers.get(&id)?));
            all.extend(of.shown.filter(|_| of.shown != around).and_then(number));
            next.extend(of.inner.iter().rev().map(|id| (*id, of.shown)));
        }
        all
    }

    /// The window with all that is in it, the outer ones first.
    fn below(&self, id: Id) -> Vec<Id> {
        let mut all = vec![id];
        let mut at = 0;
        while let Some(id) = all.get(at) {
            all.extend(&self.all[id].inner);
            at += 1;
        }
        all
    }

    /// The window that this page knows by the number, where it is that of a frame in a document which the page shows: the one kind whose document its
    /// renderer has a say in. Its own, those around it and those of tabs are none.
    pub fn frame(&self, container: PageId, window: Navigable) -> Option<Id> {
        let id = self
            .at(container, window)
            .filter(|_| window.is_given_here())?;
        let around = self.all[&id].around?;
        (self.all[&around].shown == Some(container)).then_some(id)
    }

    /// The document of this window, whose container is in a document of `container`, is to be another one.
    pub fn empties_at(&mut self, container: PageId, window: Navigable) {
        if let Some(id) = self.of(container, window) {
            self.empties(id);
        }
    }

    /// The document of this window is one of a page that is there from now on. What that is told of the windows before it is told of the document has
    /// this one.
    pub fn joins(&mut self, page: PageId, id: Id) {
        self.empties(id);
        self.is_shown(id, Some(page));
        self.tells(page, id);
        // It hears of the next that is elsewhere, whatever it was told before.
        if let Some(told) = self
            .channels
            .get_mut(&page)
            .and_then(|of| of.told.get_mut(&id))
        {
            told.origin = None;
        }
    }

    /// The window that a page has under this number.
    pub fn at(&self, page: PageId, window: Navigable) -> Option<Id> {
        let id = self.of(page, window);
        id.filter(|id| self.all.contains_key(id))
    }

    /// The number that a page has a window by.
    pub fn number_of(&self, page: PageId, id: Id) -> Option<Navigable> {
        self.channels.get(&page)?.numbers.get(&id).copied()
    }

    /// How one page knows a window that another has under this number.
    pub fn number(&self, page: PageId, (by, window): (PageId, Navigable)) -> Option<Navigable> {
        let id = self.of(by, window)?;
        self.channels.get(&page)?.numbers.get(&id).copied()
    }

    /// The document of this window, whose container is in a document of `container`, is that of another page from now on. The numbers that the
    /// page knows the windows around its own by, the innermost first. Their names are among its news.
    pub fn begins(
        &mut self,
        page: PageId,
        (container, window): (PageId, Navigable),
        origin: Str<1024>,
    ) -> Vec<Navigable> {
        let id = self.of(container, window).expect("it was asked for");
        self.empties(id);
        self.shows(page, id, origin);
        self.tells(page, id);
        let top = self.outermost(id);
        let around = std::iter::successors(self.all[&id].around, |id| self.all[id].around);
        let around: Vec<Id> = around.collect();
        let all: Vec<Id> = self.group(id).collect();
        let channel = self.channels.get_mut(&page).expect("it was just made");
        let numbers = around.iter().map(|id| channel.number(*id)).collect();
        channel.news.extend(all.into_iter().filter(|of| *of != id));
        let focus = self.focused.get(&top).copied().unwrap_or(top);
        channel.focus = Some((focus, false)).filter(|(focus, _)| *focus != id);
        numbers
    }

    /// The page does not show this window any more: the renderer of its container has the document again, or nobody has.
    pub fn is_near(&mut self, (page, window): (PageId, Navigable), container: Option<PageId>) {
        let id = self.of(page, window);
        // Another document may have taken its place before it went.
        let is_its = |id: &Id| self.all.get(id).is_some_and(|of| of.shown == Some(page));
        if let Some(id) = id.filter(is_its) {
            self.empties(id);
            self.is_shown(id, container);
            self.tells(container.unwrap_or(page), id);
        }
    }

    /// A tab is gone, with its windows.
    pub fn closes(&mut self, tab: Id) {
        self.leaves(tab);
        self.focused.remove(&tab);
    }

    /// The next root of a page whose window is gone.
    pub fn next_gone(&mut self) -> Option<(PageId, Navigable)> {
        self.gone.pop()
    }

    /// The renderer of the page is told nothing any more. Who posted to it learns that this went on, and what the page posted waits yet.
    pub fn forgets(&mut self, page: PageId) {
        let posts = self.channels.remove(&page).map(|of| of.posts);
        for Delivery { letter, .. } in posts.unwrap_or_default() {
            self.lets_go(letter);
        }
        self.ports.closes(page);
        self.waits.leaves(page);
        self.exchange.forgets(page);
        if self.waits.are_too_much() {
            self.drops_gone();
        }
    }

    /// The document that the window showed is gone, with the windows in it.
    fn empties(&mut self, id: Id) {
        // Another page that was around it may have taken it along.
        let inner = self
            .all
            .get_mut(&id)
            .map(|of| std::mem::take(&mut of.inner));
        for id in inner.unwrap_or_default() {
            self.leaves(id);
        }
    }

    fn leaves(&mut self, id: Id) {
        for id in self.below(id) {
            let of = &self.all[&id];
            let container = of.around.and_then(|around| self.all[&around].shown);
            let Some(shown) = of.shown.filter(|shown| container != Some(*shown)) else {
                continue;
            };
            let number = self.channels.get(&shown);
            let number = number.and_then(|of| of.numbers.get(&id));
            self.gone.extend(number.map(|number| (shown, *number)));
        }
        let gone: BTreeSet<Id> = self.below(id).into_iter().collect();
        for of in self.all.values_mut() {
            of.opener = of.opener.filter(|opener| !gone.contains(opener));
        }
        for id in gone {
            // Whoever has the container of another said that it goes.
            self.is_shown(id, None);
            let of = self.all.remove(&id);
            self.kept.remove(&id);
            self.steps.retain(|(_, of), _| *of != id);
            let is_tabs = of.is_some_and(|of| of.around.is_none());
            for channel in self.channels.values_mut() {
                channel.told.remove(&id);
                channel.posted.retain(|windows, _| !windows.contains(&id));
                match channel.numbers.get(&id).copied() {
                    Some(number) if is_tabs || !number.is_given_here() => {
                        channel.news.insert(id);
                    }
                    Some(number) => {
                        channel.windows.remove(&number);
                        channel.numbers.remove(&id);
                    }
                    None => {}
                }
            }
        }
    }

    /// The other renderers of its group hear of this window.
    fn tells(&mut self, by: PageId, id: Id) {
        let pages = self.pages(id);
        for page in pages.into_iter().filter(|page| *page != by) {
            let channel = self.channels.get_mut(&page).expect("a page that shows one");
            channel.news.insert(id);
        }
    }

    /// The renderer of a page says this of its windows. What it says of any other is of one that is gone by now, or of none.
    pub fn changes(&mut self, page: PageId, change: Change) -> Option<(Navigable, Arc<Place>)> {
        match change {
            Change::Enters {
                window,
                around,
                place,
                name,
                entered,
            } => {
                let is_new = window != Navigable::OWN && self.of(page, window).is_none();
                let around = self.of(page, around);
                let around = around.filter(|_| is_new && window.is_given_here());
                let around = around.filter(|id| self.all.contains_key(id))?;
                if self.all[&around].shown != Some(page)
                    || self.below(self.outermost(around)).len() >= MOST
                {
                    return None;
                }
                let group = self.all[&around].group;
                let id = self.adds(Some(around), name, (Some(page), group));
                let key = self.key(around, id, (place, entered));
                let outermost = self.outermost(around);
                let kept = self.kept.get_mut(&outermost);
                let to = kept.and_then(|kept| kept.remove(&key));
                let of = self.all.get_mut(&id).expect("just made");
                of.key = key;
                of.place = to.clone().filter(|_| entered == Entered::Asks);
                let inner = &mut self.all.get_mut(&around).expect("just seen").inner;
                let place = inner.len().min(place as usize);
                inner.insert(place, id);
                let channel = self.channels.get_mut(&page).expect("just seen");
                channel.windows.insert(window, id);
                channel.numbers.insert(id, window);
                let told = Told {
                    name: Some(self.all[&id].name.clone()),
                    ..Told::default()
                };
                channel.told.insert(id, told);
                self.tells(page, id);
                return to
                    .filter(|to| entered == Entered::Rests && !to.is_made)
                    .map(|to| (window, to));
            }
            Change::Opener {
                window,
                opener: None,
            } => {
                let is_its = |id: &Id| self.all[id].shown == Some(page);
                let id = self.at(page, window).filter(is_its)?;
                self.all.get_mut(&id).expect("just seen").opener = None;
                let channel = self.channels.get_mut(&page).expect("just seen");
                channel.told.entry(id).or_default().opener = None;
                self.tells(page, id);
            }
            Change::Named { window, name } => {
                let id = self.of(page, window);
                let of = id.and_then(|id| Some((id, self.all.get_mut(&id)?)));
                if let Some((id, of)) = of.filter(|(_, of)| of.shown == Some(page)) {
                    of.name = name;
                    self.tells(page, id);
                }
            }
            // None of ours says that, but for one that opens, which `opened` has.
            Change::Shows { .. }
            | Change::Opens { .. }
            | Change::Opener { .. }
            | Change::Local { .. } => {}
            Change::Leaves { window } => {
                let id = self.of(page, window);
                let around = id.and_then(|id| Some((id, self.all.get(&id)?.around?)));
                let (id, around) = around.filter(|_| window.is_given_here())?;
                let inner = &mut self.all.get_mut(&around).expect("it is there").inner;
                inner.retain(|of| *of != id);
                self.leaves(id);
            }
        }
        None
    }

    /// Which frame of its page a window is that came into this one: by its name, where that is no other's beside it, or by its place, and one that a
    /// script made by nothing that another would have.
    fn key(&self, around: Id, id: Id, (place, entered): (u32, Entered)) -> Key {
        let own = |id: &Id| self.all[id].key.clone();
        let (outer, name) = (own(&around), &self.all[&id].name);
        let key = |own: &str| -> Key {
            match outer.is_empty() {
                true => own.into(),
                false => format!("{outer}/{own}").into(),
            }
        };
        let is_free = |key: &Key| !self.all[&around].inner.iter().any(|id| own(id) == *key);
        let by_name = key(&format!("={}", name.replace('/', "\u{0}")));
        let by_place = key(&place.to_string());
        let mut all = [(!name.is_empty()).then_some(by_name), Some(by_place)].into_iter();
        let found = all.find_map(|key| key.filter(is_free));
        let found = found.filter(|_| entered != Entered::Script);
        found.unwrap_or_else(|| key(&format!("+{}", id.0)))
    }

    /// The tab that the window of this page is in, and which of its frames it is, or empty for its own.
    pub fn keyed(&self, page: PageId, window: Navigable) -> Option<(Id, Key)> {
        let id = self.of(page, window)?;
        let key = self.all.get(&id)?.key.clone();
        Some((self.outermost(id), key))
    }

    /// The window of a tab that is this frame, or its own.
    fn with_key(&self, tab: Id, key: &str) -> Option<Id> {
        let mut all = self.below(tab).into_iter();
        all.find(|id| *self.all[id].key == *key)
    }

    /// The page that shows a document in this frame of the tab, and the number of the window there.
    pub fn showing(&self, tab: Id, key: &str) -> Option<(PageId, Navigable)> {
        let id = self.with_key(tab, key)?;
        let page = self.all[&id].shown?;
        Some((page, *self.channels.get(&page)?.numbers.get(&id)?))
    }

    /// The same of the page that has the frame's container.
    pub fn holding(&self, tab: Id, key: &str) -> Option<(PageId, Navigable)> {
        let id = self.with_key(tab, key)?;
        let page = self.all[&self.all[&id].around?].shown?;
        Some((page, *self.channels.get(&page)?.numbers.get(&id)?))
    }

    /// Where the frame stands whose first document its page asks for, if that is an entry that it was led back to. It is said once.
    pub fn takes_place(&mut self, page: PageId, window: Navigable) -> Option<Arc<Place>> {
        let id = self.of(page, window)?;
        self.all.get_mut(&id)?.place.take()
    }

    /// The frame, or with an empty key the page, of a tab has a new document, in which the frames that come stand at these places.
    pub fn keeps(&mut self, tab: Id, key: &str, places: BTreeMap<Key, Arc<Place>>) {
        let kept = self.kept.entry(tab).or_default();
        kept.retain(|of, _| !key.is_empty() && !is_in(of, key));
        kept.extend(places);
        if kept.is_empty() {
            self.kept.remove(&tab);
        }
    }

    /// The pages that are to hear that the history of a tab is so, each with the number of the window there and how many entries it made itself.
    pub fn steps(&mut self, tab: Id, now: Steps) -> Vec<(PageId, Navigable, u32)> {
        let all = self.below(tab);
        let pages: BTreeSet<PageId> = all.iter().filter_map(|id| self.all[id].shown).collect();
        self.steps
            .retain(|(page, of), _| *of != tab || pages.contains(page));
        let mut told = Vec::new();
        for page in pages {
            let number = self.channels.get(&page);
            let Some(number) = number.and_then(|of| of.numbers.get(&tab)) else {
                continue;
            };
            // It began with what there was.
            let alone = Steps {
                is_joint: false,
                ..now
            };
            let (knows, made) = self.steps.entry((page, tab)).or_insert((alone, 0));
            if std::mem::replace(knows, now) != now {
                told.push((page, *number, *made));
            }
        }
        told
    }

    /// A document of this page went to another entry of its own, which its renderer counts by itself. The history is so by now.
    pub fn counts(&mut self, page: PageId, tab: Id, (how, now): (Within, Steps)) {
        let is_new = how == Within::Pushed;
        let Some((knows, made)) = self.steps.get_mut(&(page, tab)) else {
            let alone = Steps {
                is_joint: false,
                ..now
            };
            let knows = (alone, u32::from(is_new));
            self.steps.insert((page, tab), knows);
            return;
        };
        *made += u32::from(is_new);
        match how {
            Within::Pushed => {
                knows.count = (knows.at + 2).min(HISTORY as u32);
                knows.at = knows.count - 1;
            }
            // One that went to an entry of its own does not always know which one of all that is, and is told.
            Within::Replaced | Within::Went(_) => {}
        }
    }

    /// A document of this page opened a window, which is a tab's from now on, or is none where it may not. The window of the opener is one that the
    /// page shows.
    pub fn opened(
        &mut self,
        page: PageId,
        (window, opener, name): (Navigable, Navigable, Name),
    ) -> Option<Id> {
        let is_its = |id: &Id| self.all[id].shown == Some(page);
        let opener = self.at(page, opener).filter(is_its)?;
        if !window.is_given_here() || self.of(page, window).is_some() {
            return None;
        }
        let group = self.all[&opener].group;
        let id = self.adds(None, name.clone(), (Some(page), group));
        self.all.get_mut(&id).expect("just made").opener = Some(opener);
        let channel = self.channels.get_mut(&page).expect("just seen");
        channel.windows.insert(window, id);
        channel.numbers.insert(id, window);
        let told = Told {
            name: Some(name),
            origin: None,
            opener: Some(opener),
        };
        channel.told.insert(id, told);
        self.tells(page, id);
        Some(id)
    }

    /// Whether a document of this page opened the window of the tab.
    pub fn is_opened_by(&self, tab: Id, page: PageId) -> bool {
        let opener = self.all.get(&tab).and_then(|of| of.opener);
        opener.is_some_and(|opener| self.all[&opener].shown == Some(page))
    }

    /// The page that has the document which opened the window of this tab, where that is not to forget it.
    pub fn opener(&self, tab: Id) -> Option<PageId> {
        let opener = self.all.get(&tab)?.opener?;
        self.all.get(&opener)?.shown
    }

    /// Whether a page opened the window of this tab, and it was not told to forget that.
    pub fn is_opened(&self, tab: Id) -> bool {
        self.all.get(&tab).is_some_and(|of| of.opener.is_some())
    }

    /// Has the windows that have the most of what pages posted that are gone have none of that, until it is no more than there may be. All of it is
    /// weighed once, and as much goes as has to come before it is weighed again.
    fn drops_gone(&mut self) {
        let is_gone = |waits: &Waits, of: &Delivery| waits.is_gone(of.letter.by);
        let of = |channel: &Channel| -> u64 {
            let gone = channel.posts.iter().filter(|of| is_gone(&self.waits, of));
            gone.map(|of| u64::from(of.letter.weight)).sum()
        };
        let mut all = Vec::from_iter(self.channels.iter().map(|(id, channel)| (of(channel), *id)));
        all.sort_unstable();
        while !self.waits.are_few()
            && let Some((_, id)) = all.pop()
        {
            let channel = self.channels.get_mut(&id).expect("just seen");
            let posts = std::mem::take(&mut channel.posts);
            for post in posts {
                if !is_gone(&self.waits, &post) {
                    channel.posts.push_back(post);
                    continue;
                }
                channel.spoke(&post.to);
                if let Some(letter) = Arc::into_inner(post.letter) {
                    self.waits.is_done(letter.by, letter.weight);
                    self.ports.drops(letter.ports);
                }
            }
        }
    }

    /// Nobody is to have this message of the page, nor the ports that it took along.
    pub fn refuses(&mut self, page: PageId, post: &Post) {
        let ports = self.ports.go(page, &post.ports);
        self.ports.owed.push((page, post.weighs()));
        self.ports.drops(ports);
    }

    /// Takes a message of this page that goes to no window and to no port. `hears`: the page that is to have it, where it is for one.
    pub fn letter(
        &mut self,
        page: PageId,
        post: Post,
        (hears, is_acted): (Option<PageId>, bool),
    ) -> Letter {
        let weight = post.weighs();
        let ports = self.ports.go(page, &post.ports);
        let own = self.channels.get(&page).map(|of| of.origin.clone());
        let own = (own.unwrap_or(Str::cut("null")), is_acted);
        let stamp = self.exchange.posts((page, hears), post.came, own);
        self.waits.adds(page, weight);
        Letter {
            weight,
            by: page,
            stamp,
            value: post.value,
            ports,
        }
    }

    /// These pages are to have it, each as from here. One that goes to none is gone.
    pub fn delivers(&mut self, letter: Letter, to: Vec<(PageId, From)>) {
        debug_assert!(
            to.len() < 2 || letter.ports.is_empty(),
            "a port goes to one who owns it"
        );
        let letter = Arc::new(letter);
        for (page, from) in to {
            if let Some(channel) = self.channels.get_mut(&page) {
                channel.posts.push_back(Delivery {
                    to: Whither::Is(from),
                    letter: letter.clone(),
                });
            }
        }
        self.lets_go(letter);
    }

    /// One of those who were to have it has none of it, or is not the last.
    fn lets_go(&mut self, letter: Arc<Letter>) {
        if let Some(letter) = Arc::into_inner(letter) {
            self.waits.is_done(letter.by, letter.weight);
            self.ports.owed.push((letter.by, letter.weight));
            self.ports.drops(letter.ports);
        }
    }

    /// Takes a message of a document of this page. One that is for no window, or for no such origin, nobody is to have.
    pub fn posts(&mut self, page: PageId, post: Post, is_acted: bool) {
        let weight = post.weighs();
        let Post {
            to,
            ports,
            value,
            came,
        } = post;
        let ports = self.ports.go(page, &ports);
        let own = self.channels.get(&page).map(|of| of.origin.clone());
        let own = (own.unwrap_or(Str::cut("null")), is_acted);
        let (from, to, target) = match to {
            To::Port { port } => {
                let hears = self.ports.across((page, port));
                let stamp = self.exchange.posts((page, hears), came, own);
                return self
                    .ports
                    .posts((page, port), (weight, stamp), value, ports);
            }
            To::Window { from, to, target } => (from, to, target),
            To::Worker { .. } | To::Client { .. } | To::Channel { .. } => {
                unreachable!("`letter` takes these")
            }
        };
        let is_its = |id: &Id| self.all.get(id).is_some_and(|of| of.shown == Some(page));
        let from = self.of(page, from).filter(is_its);
        let to = self.of(page, to).filter(|to| self.all.contains_key(to));
        let hears = to
            .and_then(|to| self.all[&to].shown)
            .filter(|hears| *hears != page);
        let stamp = self.exchange.posts((page, hears), came, own);
        let place = from.zip(to).map(|(from, to)| {
            let own = self
                .channels
                .get_mut(&page)
                .expect("a window of it is there");
            let count = own.posted.entry([from, to]).or_default();
            *count += 1;
            *count
        });
        let is_for = |of: &&mut Channel| {
            let is_one = &of.origin[..] != "null" && of.origin == target;
            &target[..] == "*" || is_one
        };
        let channel = hears.and_then(|hears| self.channels.get_mut(&hears));
        let windows = from.zip(to).zip(place);
        let (Some(((from, to), place)), Some(channel)) = (windows, channel.filter(is_for)) else {
            self.ports.owed.push((page, weight));
            return self.ports.drops(ports);
        };
        *channel.speaks.entry(from).or_default() += 1;
        self.waits.adds(page, weight);
        channel.posts.push_back(Delivery {
            to: Whither::Window([from, to], place),
            letter: Arc::new(Letter {
                weight,
                by: page,
                stamp,
                value,
                ports,
            }),
        });
    }

    /// What a path of the page's solver posted, as the solver is to have it of the page that this is for, and that one. `None` where nobody is to have it: as
    /// for a message of the visit it goes from a window of the page to one that shows a document of the origin that was named.
    pub fn proposes(&self, page: PageId, of: Proposed) -> Option<(PageId, Proposed)> {
        let is_shown = |id: Id, by| self.all.get(&id).filter(|of| by == of.shown);
        let from = self.of(page, of.own)?;
        is_shown(from, Some(page))?;
        let to = self.of(page, of.other)?;
        let hears = self.all.get(&to)?.shown.filter(|hears| *hears != page)?;
        let (own, channel) = (self.channels.get(&page)?, self.channels.get(&hears)?);
        let is_one = &channel.origin[..] != "null" && channel.origin == of.origin;
        if &of.origin[..] != "*" && !is_one {
            return None;
        }
        let number = |id| channel.numbers.get(&id).copied();
        let said = Proposed {
            own: number(to)?,
            other: number(from)?,
            origin: own.origin.clone(),
            ..of
        };
        Some((hears, said))
    }

    /// The pages that are to hear something.
    pub fn waiting(&self) -> Vec<PageId> {
        let has = |(page, channel): (&PageId, &Channel)| {
            let is_told = channel.news.is_empty() && channel.posts.is_empty();
            (!is_told || channel.focus.is_some()).then_some(*page)
        };
        let all = self.channels.iter().filter_map(has);
        let all: BTreeSet<PageId> = all.chain(self.ports.waiting()).collect();
        all.into_iter().collect()
    }

    /// All that is new of the windows for the renderer of this page.
    pub fn news(&mut self, page: PageId) -> Vec<Change> {
        std::iter::from_fn(|| self.next_change(page)).collect()
    }

    /// What the renderer of this page hears next, all that is new of the windows before any message, but for the end of one that posted it.
    pub fn next(&mut self, page: PageId) -> Option<Goes> {
        if let Some(change) = self.next_change(page) {
            return Some(Goes::Window(change));
        }
        let channel = self.channels.get_mut(&page)?;
        if let Some((focus, is_left)) = channel.focus.take()
            && let Some(window) = channel.numbers.get(&focus)
        {
            return Some(Goes::Focus(*window, is_left));
        }
        let Some(delivery) = channel.posts.pop_front() else {
            return self.next_of_port(page);
        };
        channel.spoke(&delivery.to);
        let (from, place) = match delivery.to {
            // One that is gone by now is no window there.
            Whither::Window(all, place) => {
                let number = |id| channel.numbers.get(&id).copied();
                let [from, to] = all.map(|id| number(id).unwrap_or(Navigable(u32::MAX)));
                (From::Window { from, to }, place)
            }
            Whither::Is(from) => (from, 0),
        };
        let (value, stamp, ends) = match Arc::try_unwrap(delivery.letter) {
            Ok(letter) => {
                self.waits.is_done(letter.by, letter.weight);
                self.ports.owed.push((letter.by, letter.weight));
                (letter.value, letter.stamp, letter.ports)
            }
            Err(letter) => (letter.value.clone(), letter.stamp.clone(), Vec::new()),
        };
        let ports = self.ports.gives(page, ends);
        Some(self.brings(page, (from, place), (value, ports), stamp))
    }

    fn brings(
        &mut self,
        page: PageId,
        (from, place): (From, u32),
        (value, ports): (Bytes<LONGEST>, Numbers),
        stamp: Stamp,
    ) -> Goes {
        let (number, read) = self.exchange.brings(page, &stamp);
        Goes::Message(Posted {
            from,
            ports,
            value,
            origin: stamp.origin,
            number,
            read,
            place,
            is_acted: stamp.is_acted,
        })
    }

    fn next_of_port(&mut self, page: PageId) -> Option<Goes> {
        Some(match self.ports.next(page)? {
            Comes::Closes(port) => Goes::PortCloses(port),
            Comes::Letter {
                to,
                stamp,
                value,
                ports,
            } => {
                let from = (From::Port { port: to }, 0);
                self.brings(page, from, (value, ports), stamp)
            }
        })
    }

    fn next_change(&mut self, page: PageId) -> Option<Change> {
        loop {
            let channel = self.channels.get(&page)?;
            // One that is gone goes behind the messages that it posted.
            let speaks = |id| channel.speaks.contains_key(&id);
            let mut news = channel.news.iter().copied();
            let mut id = news.find(|id| self.all.contains_key(id) || !speaks(*id))?;
            // The one that it is in comes before it, or that opened it.
            while let Some(of) = self.all.get(&id)
                && let Some(before) = of.around.or(of.opener)
                && !channel.numbers.contains_key(&before)
            {
                id = before;
            }
            let known = channel.numbers.get(&id).copied();
            let Some(of) = self.all.get(&id) else {
                let channel = self.channels.get_mut(&page).expect("just seen");
                if channel.apart.remove(&id)
                    && let Some(window) = known
                {
                    let origin = Str::cut("null");
                    return Some(Change::Shows { window, origin });
                }
                channel.news.remove(&id);
                channel.numbers.remove(&id);
                if let Some(window) = known {
                    channel.windows.remove(&window);
                    return Some(Change::Leaves { window });
                }
                continue;
            };
            let (name, shown, opener) = (of.name.clone(), of.shown, of.opener);
            let numbers = &channel.numbers;
            let openers = opener.map(|opener| numbers[&opener]);
            // Of one without a document that runs that is of nobody's origin.
            let origin = match shown {
                Some(shown) => self.channels.get(&shown).map(|of| of.origin.clone()),
                None => Some(Str::cut("null")),
            };
            let told = Told {
                name: Some(name.clone()),
                origin: None,
                opener,
            };
            let Some(window) = known else {
                let Some(around) = of.around else {
                    let channel = self.channels.get_mut(&page).expect("just seen");
                    channel.told.insert(id, told);
                    return Some(Change::Opens {
                        window: channel.number(id),
                        opener: openers,
                        name,
                        popup: None,
                    });
                };
                // Those before it that the renderer does not know come later and stand where they are then.
                let inner = self.all[&around].inner.iter();
                let place = inner
                    .take_while(|of| **of != id)
                    .filter(|of| channel.numbers.contains_key(of));
                let place = place.count() as u32;
                let around = channel.numbers[&around];
                let channel = self.channels.get_mut(&page).expect("just seen");
                channel.told.insert(id, told);
                return Some(Change::Enters {
                    window: channel.number(id),
                    around,
                    place,
                    name,
                    entered: Entered::Script,
                });
            };
            let channel = self.channels.get_mut(&page).expect("just seen");
            let told = channel.told.entry(id).or_default();
            if told.name.as_ref() != Some(&name) {
                told.name = Some(name.clone());
                return Some(Change::Named { window, name });
            }
            if told.opener != opener {
                told.opener = opener;
                return Some(Change::Opener {
                    window,
                    opener: openers,
                });
            }
            // A renderer knows its own.
            if shown != Some(page) && told.origin != origin {
                told.origin.clone_from(&origin);
                if let Some(origin) = origin {
                    return Some(Change::Shows { window, origin });
                }
            }
            channel.news.remove(&id);
        }
    }

    /// A document of the page has this window have the focus.
    pub fn focuses(&mut self, page: PageId, window: Navigable, is_left: bool) {
        let Some(id) = self.of(page, window).filter(|id| self.all.contains_key(id)) else {
            return;
        };
        self.focused.insert(self.outermost(id), id);
        self.is_looked_at(id);
        for of in self.pages(id) {
            let channel = self.channels.get_mut(&of).expect("a page that shows one");
            // Who says it hears of none that was before. What another lost by one that nobody told it of yet it lost all the same.
            let is_left = is_left || channel.focus.is_some_and(|(_, is_left)| is_left);
            channel.focus = (of != page).then_some((id, is_left));
        }
    }

    fn is_looked_at(&mut self, id: Id) {
        self.looks += 1;
        if let Some(of) = self.all.get_mut(&id) {
            of.looked = self.looks;
        }
    }

    /// Which focus of all this window had last: the greater the later, and 0 for none.
    pub fn looked(&self, id: Id) -> u64 {
        self.all.get(&id).map_or(0, |of| of.looked)
    }

    fn focus_of(&self, tab: Id) -> Id {
        let focus = self.focused.get(&tab).copied();
        focus.filter(|id| self.all.contains_key(id)).unwrap_or(tab)
    }

    /// This tab stands before the person now, and the window in it that has the focus has it among those of all tabs in its group.
    pub fn comes_to_front(&mut self, tab: Id) {
        let focus = self.focus_of(tab);
        self.is_looked_at(focus);
        for page in self.pages(tab) {
            let channel = self.channels.get_mut(&page).expect("a page that shows one");
            channel.focus = Some((focus, false));
        }
    }

    pub fn is_tab(&self, id: Id) -> bool {
        self.all[&id].around.is_none()
    }

    /// Whether this window has the focus of its tab, or one in it.
    pub fn has_focus(&self, id: Id) -> bool {
        let focus = self.focus_of(self.outermost(id));
        self.way(focus).any(|of| of == id)
    }

    /// The page whose renderer has the document that has the focus in this tab, and the number of its window there.
    pub fn focused(&self, tab: Id) -> Option<(PageId, Navigable)> {
        let focus = self.focus_of(tab);
        let shown = self.all.get(&focus)?.shown?;
        Some((shown, *self.channels.get(&shown)?.numbers.get(&focus)?))
    }

    /// The page that has the container of this window, and its number there.
    pub fn container(&self, page: PageId, window: Navigable) -> Option<(PageId, Navigable)> {
        let id = self.of(page, window)?;
        let around = self.all.get(&id)?.around?;
        let container = self.all[&around].shown?;
        let number = self.channels.get(&container)?.numbers.get(&id)?;
        Some((container, *number))
    }

    /// The page of which this window is a root, and its number there. Both are as this page names them.
    pub fn shows_document(&self, page: PageId, window: Navigable) -> Option<(PageId, Navigable)> {
        let id = self.of(page, window)?;
        let of = self.all.get(&id)?;
        let (container, shown) = (of.around.map(|around| self.all[&around].shown), of.shown?);
        let number = self.channels.get(&shown)?.numbers.get(&id)?;
        (container != Some(Some(shown))).then_some((shown, *number))
    }

    /// Whether the documents of this page may have the window go somewhere, as a renderer judges it as well: see `frames::may_go` of the renderer,
    /// which has Chrome's rule. The window of a tab, or the page that has the window's container, with its number there. `own`: the root of the page
    /// that the document is in. A sandbox within that is the renderer's to see to, whose documents all have the same origin.
    pub fn leads(
        &self,
        (page, own): (PageId, Navigable),
        window: Navigable,
        by: &By,
    ) -> Option<Leads> {
        let id = self.of(page, window)?;
        let Window { around, opener, .. } = self.all.get(&id)?;
        let way: Vec<Id> = self.way(id).collect();
        let own = self.at(page, own);
        let origin = |id: &Id| {
            let shown = self.channels.get(&self.all[id].shown?);
            shown.map(|of| &of.origin)
        };
        let its = &self.channels.get(&page)?.origin;
        let is_own = |id: &Id| &its[..] != "null" && origin(id) == Some(its);
        let is_top = around.is_none();
        let is_own_top = is_top && own.map(|own| self.outermost(own)) == Some(id);
        let is_shown = |id: &Id| self.all[id].shown == Some(page);
        let is_openers = || {
            let mut openers = self.all.values().filter(|of| of.shown == Some(page));
            openers.any(|of| of.opener == Some(id))
                || opener.is_some_and(|opener| self.way(opener).any(|id| is_own(&id)))
        };
        let is_kept = !by.sandbox.may_go_outside();
        let is_its = opener.as_ref().is_some_and(is_shown);
        let may = match is_kept {
            _ if own.is_some_and(|own| way.contains(&own)) => true,
            true if is_own_top => by.sandbox.may_go_top(by.is_active),
            true if !is_top || !by.sandbox.may_go_beside(is_its) => false,
            _ => {
                way.iter().any(is_own)
                    || is_top && is_openers()
                    || is_own_top && (by.is_touched || by.is_tops)
            }
        };
        if !may {
            return None;
        }
        let Some(around) = around else {
            return Some(Leads::Tab(id));
        };
        let container = self.all[around].shown?;
        let number = self.channels.get(&container)?.numbers.get(&id)?;
        Some(Leads::Frame(container, *number))
    }
}

/// Which window goes somewhere: that of a tab, or one whose container is in a document of this page, with its number there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leads {
    Tab(Id),
    Frame(PageId, Navigable),
}

/// What the zone knows of a document that has a window go somewhere, and of where to.
#[derive(Clone, Copy, Default, Debug)]
pub struct By {
    pub sandbox: Flags,
    /// Whether the person did something in it, and whether just now.
    pub is_touched: bool,
    pub is_active: bool,
    /// Whether the address is of the site of the page around all.
    pub is_tops: bool,
}

impl Channel {
    /// Its number of a window that another renderer has the container of.
    fn number(&mut self, id: Id) -> Navigable {
        if let Some(number) = self.numbers.get(&id) {
            return *number;
        }
        let number = Navigable(Navigable::OTHERS + self.last);
        self.last += 1;
        self.numbers.insert(id, number);
        self.windows.insert(number, id);
        number
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::List;

    fn name(of: &str) -> Name {
        Str::new(of).expect("it is short")
    }

    fn enters(window: u32, around: u32, place: u32, of: &str) -> Change {
        Change::Enters {
            window: Navigable(window),
            around: Navigable(around),
            place,
            name: name(of),
            entered: Entered::Script,
        }
    }

    fn origin(of: &str) -> Str<1024> {
        Str::new(of).expect("it is short")
    }

    fn shows(window: Navigable, of: &str) -> Change {
        let origin = origin(of);
        Change::Shows { window, origin }
    }

    fn other(number: u32) -> Navigable {
        Navigable(Navigable::OTHERS + number)
    }

    fn post(from: Navigable, to: Navigable, target: &str) -> Post {
        let target = Str::new(target).expect("it is short");
        Post {
            to: To::Window { from, to, target },
            ports: List::new(Vec::new()).expect("none"),
            value: Bytes::new(*b"abc").expect("it is short"),
            came: 0,
        }
    }

    const A: &str = "http://a.test";
    const B: &str = "http://b.test";

    /// A page of A with three frames, of which the second's document of B and that of its frame have renderers of their own.
    fn tab() -> (Windows, [PageId; 3]) {
        let pages = [1, 2, 3].map(PageId);
        let mut windows = Windows::default();
        let top = windows.tab();
        windows.opens(pages[0], top, origin(A));
        assert_eq!(windows.news(pages[0]), []);
        for (window, place) in [(1, 0), (2, 0), (3, 1)] {
            windows.changes(pages[0], enters(window, 0, place, &format!("n{window}")));
        }
        let around = windows.begins(pages[1], (pages[0], Navigable(3)), origin(B));
        assert_eq!(around, [other(0)]);
        // In the order of the document: 2, 3, 1.
        let window = other(0);
        let known = [
            Change::Named {
                window,
                name: name(""),
            },
            shows(other(0), A),
            enters(other(1).0, other(0).0, 1, "n1"),
            shows(other(1), A),
            enters(other(2).0, other(0).0, 0, "n2"),
            shows(other(2), A),
        ];
        assert_eq!(windows.news(pages[1]), known);
        windows.changes(pages[1], enters(1, 0, 0, "inner"));
        let news = [
            shows(Navigable(3), B),
            enters(other(0).0, 3, 0, "inner"),
            shows(other(0), B),
        ];
        assert_eq!(windows.news(pages[0]), news);
        let around = windows.begins(pages[2], (pages[1], Navigable(1)), origin("null"));
        assert_eq!(around, [other(0), other(1)]);
        assert_eq!(windows.news(pages[2]).len(), 8);
        assert_eq!(windows.news(pages[0]), [shows(other(0), "null")]);
        assert_eq!(windows.news(pages[1]), [shows(Navigable(1), "null")]);
        for (page, top) in [(1, 0), (2, 1)] {
            let focus = windows.next(pages[page]);
            assert!(matches!(focus, Some(Goes::Focus(of, false)) if of == other(top)));
        }
        (windows, pages)
    }

    #[test]
    fn a_page_has_a_say_in_the_documents_of_its_own_frames_alone() {
        let (mut windows, pages) = tab();
        let name = (Navigable(9), Navigable::OWN, name("popup"));
        windows.opened(pages[0], name).expect("a tab of its own");
        let its = |window: Navigable| windows.frame(pages[0], window).is_some();
        assert!([1, 2, 3].into_iter().map(Navigable).all(its));
        // The tab that it opened, itself, one that nobody has said, and the frame of another page in the third of its own.
        assert!(
            ![Navigable(9), Navigable::OWN, Navigable(4), other(0)]
                .into_iter()
                .any(its)
        );
        // The window around another page is none of that one's.
        assert!(windows.frame(pages[1], other(0)).is_none());
    }

    #[test]
    fn each_renderer_hears_of_the_windows_of_the_others() {
        let (mut windows, pages) = tab();
        let own = Navigable::OWN;
        // Many changes before a renderer hears of any are one.
        for i in 0..9 {
            let window = own;
            let name = name(&format!("m{i}"));
            windows.changes(pages[1], Change::Named { window, name });
        }
        let named = |window| Change::Named {
            window,
            name: name("m8"),
        };
        assert_eq!(windows.news(pages[0]), [named(Navigable(3))]);
        assert_eq!(windows.news(pages[2]), [named(other(0))]);
        // What nobody has said is nothing, and no renderer speaks for a window of another.
        for change in [
            enters(1, 0, 0, "again"),
            enters(9, 7, 0, "nowhere"),
            enters(other(9).0, 0, 0, "another's"),
            enters(9, other(0).0, 0, "in another's"),
            Change::Leaves { window: other(1) },
            Change::Leaves {
                window: Navigable::OWN,
            },
        ] {
            windows.changes(pages[1], change);
        }
        assert_eq!(windows.waiting(), []);
        // Its frame is gone, with all that is in it.
        let window = Navigable(3);
        windows.changes(pages[0], Change::Leaves { window });
        assert_eq!(windows.news(pages[2]).len(), 2);
        let window = other(0);
        assert_eq!(windows.news(pages[0]), [Change::Leaves { window }]);
        let gone = std::iter::from_fn(|| windows.next_gone());
        let gone: BTreeSet<_> = gone.collect();
        assert_eq!(gone, BTreeSet::from([1, 2].map(|i| (pages[i], own))));
        for page in [1, 2] {
            windows.is_near((pages[page], own), Some(pages[0]));
            windows.forgets(pages[page]);
        }
        windows.changes(pages[0], enters(4, 0, 9, "new"));
        assert_eq!(windows.waiting(), []);
        let top = windows.at(pages[0], own).expect("it is there");
        windows.closes(top);
        assert_eq!(windows.next_gone(), Some((pages[0], own)));
        windows.forgets(pages[0]);
        assert!(windows.all.is_empty() && windows.channels.is_empty());
    }

    #[test]
    fn a_page_has_a_root_for_each_of_its_documents() {
        let (mut windows, pages) = tab();
        let own = Navigable::OWN;
        windows.changes(pages[2], enters(1, 0, 0, "deep"));
        // The innermost frame shows a document of the origin of the outermost one.
        let place = (pages[2], Navigable(1));
        let id = windows.at(place.0, place.1).expect("it is there");
        windows.joins(pages[0], id);
        let news = windows.news(pages[0]);
        assert_eq!(news, [enters(other(1).0, other(0).0, 0, "deep")]);
        assert_eq!(windows.number(pages[0], place), Some(other(1)));
        assert_eq!(
            windows.shows_document(pages[2], Navigable(1)),
            Some((pages[0], other(1)))
        );
        assert_eq!(windows.root_around(pages[0], other(1)), None);
        assert_eq!(windows.root_around(pages[0], Navigable(3)), Some(own));
        assert_eq!(
            windows.around(pages[0], other(1)),
            [pages[2], pages[1], pages[0]]
        );
        assert_eq!(windows.container(pages[0], other(1)), Some(place));
        // It speaks for that window, and for the frames in it.
        windows.changes(pages[0], enters(4, other(1).0, 0, "deeper"));
        assert_eq!(windows.root_around(pages[0], Navigable(4)), Some(other(1)));
        assert_eq!(windows.news(pages[2]).len(), 3);
        let by = By::default();
        let leads = windows.leads((pages[0], other(1)), Navigable(4), &by);
        assert_eq!(leads, Some(Leads::Frame(pages[0], Navigable(4))));
        // What was in it goes with the document, and the page stays.
        windows.is_near((pages[0], other(1)), Some(pages[2]));
        assert_eq!(windows.of(pages[0], Navigable(4)), None);
        assert_eq!(windows.news(pages[0]), [shows(other(1), "null")]);
        assert_eq!(windows.next_gone(), None);
        // A frame that goes takes the roots in it along, whosever they are.
        let id = windows.at(place.0, place.1).expect("it is there");
        windows.joins(pages[0], id);
        let window = Navigable(3);
        windows.changes(pages[0], Change::Leaves { window });
        let gone = std::iter::from_fn(|| windows.next_gone());
        let gone: BTreeSet<_> = gone.collect();
        let all = [(pages[0], other(1)), (pages[1], own), (pages[2], own)];
        assert_eq!(gone, BTreeSet::from(all));
    }

    #[test]
    fn a_message_goes_to_the_origin_that_it_is_for() {
        let (mut windows, pages) = tab();
        let mut posts = |post| {
            windows.posts(pages[1], post, false);
            std::mem::take(&mut windows.ports.owed)
        };
        let own = Navigable::OWN;
        assert_eq!(posts(post(own, other(0), "*")), []);
        assert_eq!(posts(post(own, other(0), "http://a.test")), []);
        assert_eq!(posts(post(own, Navigable(1), "*")), []);
        // The one below has an origin of its own, and no other is one that this page speaks for.
        for wrong in [
            post(own, other(0), "http://b.test"),
            post(own, Navigable(1), "null"),
            post(own, Navigable(9), "*"),
            post(other(1), other(0), "*"),
            post(own, own, "*"),
        ] {
            assert_eq!(posts(wrong), [(pages[1], Post::weight(3, 0))]);
        }
        for (page, from, count) in [(pages[0], Navigable(3), 2), (pages[2], other(0), 1)] {
            for _ in 0..count {
                let Some(Goes::Message(posted)) = windows.next(page) else {
                    panic!("a message comes");
                };
                let window = From::Window { from, to: own };
                assert_eq!((posted.from, posted.origin), (window, origin(B)));
                assert_eq!(
                    std::mem::take(&mut windows.ports.owed),
                    [(pages[1], Post::weight(3, 0))]
                );
            }
        }
        assert_eq!(windows.waiting(), []);
    }

    #[test]
    fn a_document_has_those_windows_go_that_it_may() {
        let (windows, pages) = tab();
        let own = Navigable::OWN;
        let quiet = By::default();
        let leads = |page: usize, window, by| windows.leads((pages[page], own), window, &by);
        let top = windows.at(pages[0], own).expect("it is there");
        // Its own goes as its container has it, and what is in a document of its origin is its own too.
        assert_eq!(leads(0, own, quiet), Some(Leads::Tab(top)));
        let third = Some(Leads::Frame(pages[0], Navigable(3)));
        assert_eq!(leads(1, own, quiet), third);
        assert_eq!(
            leads(0, other(0), quiet),
            Some(Leads::Frame(pages[1], Navigable(1)))
        );
        // One of the page around it is not, nor is the outermost, but to its own site or once the person did something.
        assert_eq!(leads(1, other(1), quiet), None);
        assert_eq!(leads(1, other(0), quiet), None);
        let is_tops = true;
        let is_touched = true;
        for by in [
            By { is_tops, ..quiet },
            By {
                is_touched,
                ..quiet
            },
        ] {
            assert_eq!(leads(1, other(1), by), None);
            assert_eq!(leads(1, other(0), by), Some(Leads::Tab(top)));
        }
        // An origin that is no one else's is that of nobody else.
        assert_eq!(leads(2, other(1), quiet), None);
        assert_eq!(leads(2, Navigable(9), quiet), None);
        // In a sandbox its words decide.
        let sandbox = Flags::of(Some("allow-top-navigation-by-user-activation"));
        let by = By {
            sandbox,
            is_touched,
            is_tops,
            is_active: false,
        };
        assert_eq!(leads(1, own, by), third);
        assert_eq!(leads(1, other(0), by), None);
        let by = By {
            is_active: true,
            ..by
        };
        assert_eq!(leads(1, other(0), by), Some(Leads::Tab(top)));
        assert_eq!(leads(1, other(1), by), None);
    }

    #[test]
    fn one_window_of_a_tab_has_the_focus() {
        let (mut windows, pages) = tab();
        let own = Navigable::OWN;
        let top = windows.at(pages[0], own).expect("it is there");
        assert_eq!(windows.focused(top), Some((pages[0], own)));
        let has = |windows: &mut Windows, page: usize| match windows.next(pages[page]) {
            Some(Goes::Focus(window, is_left)) => Some((window, is_left)),
            None => None,
            _ => panic!("nothing else is new"),
        };
        assert_eq!(
            windows.container(pages[2], own),
            Some((pages[1], Navigable(1)))
        );
        // Those that began hear who has it, and the last word is all that they hear.
        windows.focuses(pages[0], Navigable(1), true);
        windows.focuses(pages[2], Navigable::OWN, false);
        assert_eq!(has(&mut windows, 0), Some((other(0), false)));
        assert_eq!(has(&mut windows, 1), Some((Navigable(1), true)));
        assert_eq!(has(&mut windows, 2), None);
        assert_eq!(windows.focused(top), Some((pages[2], own)));
        windows.focuses(pages[2], Navigable(9), false);
        // The outermost has it where the window that had it is gone.
        let window = Navigable(3);
        windows.changes(pages[0], Change::Leaves { window });
        assert_eq!(windows.focused(top), Some((pages[0], own)));
        assert_eq!(windows.container(pages[0], own), None);
    }
    #[test]
    fn tabs_that_opened_each_other_are_in_reach() {
        let (mut windows, pages) = tab();
        let (own, new) = (Navigable::OWN, PageId(4));
        // A frame of another origin opens one, which shows a document of its own origin first.
        let opens = |number| (Navigable(number), own, name("popup"));
        assert!(windows.opened(pages[1], opens(1)).is_none());
        let popup = windows.opened(pages[1], opens(5)).expect("it may");
        let top = windows.at(pages[0], own).expect("it is there");
        assert!(!windows.is_alone(popup) && !windows.is_alone(top));
        assert_eq!(windows.tab_of(pages[1], Navigable(5)), Some(popup));
        assert_eq!(windows.tab_of(pages[1], own), Some(top));
        let window = other(1);
        let known = [
            Change::Opens {
                window,
                opener: Some(Navigable(3)),
                name: name("popup"),
                popup: None,
            },
            shows(window, B),
        ];
        assert_eq!(windows.news(pages[0]), known);
        assert_eq!(windows.news(pages[2]).len(), 2);
        // Another document comes into it, with the names of all that it can reach.
        windows.is_near((pages[1], Navigable(5)), None);
        windows.opens(new, popup, origin("http://c.test"));
        let news = windows.news(new);
        let opener = Change::Opener {
            window: own,
            opener: Some(other(3)),
        };
        assert!(news.contains(&opener), "{news:?}");
        let news = windows.news(pages[1]);
        assert_eq!(news, [shows(Navigable(5), "http://c.test")]);
        // It may have its opener's tab go, and that one it, and no other of them.
        let by = By::default();
        let leads = |page, window| windows.leads((page, own), window, &by);
        assert_eq!(leads(pages[1], Navigable(5)), Some(Leads::Tab(popup)));
        assert_eq!(leads(pages[2], other(3)), None);
        assert_eq!(leads(new, other(0)), None);
        assert_eq!(leads(new, own), Some(Leads::Tab(popup)));
        // Told to forget it, it has none, and closed it is gone for the others.
        let window = own;
        let opener = None;
        windows.changes(new, Change::Opener { window, opener });
        assert!(!windows.is_opened(popup));
        let window = Navigable(5);
        assert_eq!(windows.news(pages[1]), [Change::Opener { window, opener }]);
        windows.posts(new, post(own, other(3), "*"), false);
        windows.closes(popup);
        assert_eq!(windows.next_gone(), Some((new, own)));
        // What it posted comes before its end.
        assert_eq!(windows.news(pages[1]), []);
        let Some(Goes::Message(posted)) = windows.next(pages[1]) else {
            panic!("a message comes");
        };
        let from = |of: From| matches!(of, From::Window { from, .. } if from == window);
        assert!(from(posted.from));
        assert_eq!(windows.news(pages[1]), [Change::Leaves { window }]);
        assert!(windows.is_alone(top));
    }

    /// What goes to several is one letter: its room is given back to who posted it once the last has it, or is gone.
    #[test]
    fn a_letter_to_several_is_done_with_once() {
        let (mut windows, pages) = tab();
        let name = Str::cut("one");
        let from = Navigable::OWN;
        let letter = |windows: &mut Windows, to: &[PageId]| {
            let to_channel = Post {
                to: To::Channel {
                    from,
                    name: name.clone(),
                },
                ..post(from, from, "*")
            };
            let weight = to_channel.weighs();
            assert_eq!(weight, Post::weight(3 + 3, 0));
            let letter = windows.letter(pages[0], to_channel, (None, false));
            let as_from = |page: &PageId| {
                let name = name.clone();
                (*page, From::Channel { to: from, name })
            };
            windows.delivers(letter, to.iter().map(as_from).collect());
            weight
        };
        let owed = |windows: &mut Windows| std::mem::take(&mut windows.ports.owed);
        let hears = |windows: &mut Windows, page| {
            let next = windows.next(page);
            let Some(Goes::Message(posted)) = next else {
                panic!("a message comes");
            };
            assert_eq!((posted.origin, &posted.value[..]), (origin(A), &b"abc"[..]));
            assert!(matches!(posted.from, From::Channel { .. }));
        };
        let weight = letter(&mut windows, &pages[1..]);
        assert_eq!(windows.waiting(), pages[1..]);
        hears(&mut windows, pages[2]);
        assert_eq!(owed(&mut windows), []);
        hears(&mut windows, pages[1]);
        assert_eq!(owed(&mut windows), [(pages[0], weight)]);
        letter(&mut windows, &[]);
        assert_eq!(owed(&mut windows), [(pages[0], weight)]);
        letter(&mut windows, &pages[1..]);
        hears(&mut windows, pages[1]);
        windows.forgets(pages[2]);
        assert_eq!(owed(&mut windows), [(pages[0], weight)]);
    }
}
