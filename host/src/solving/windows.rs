//! HTML §7.3.1 "Navigables": the windows of the pages of a tab, of which the zone alone has all. The renderer of a container says of its window that
//! it is there, and each other renderer of the page is told what became of it, by a number that is its own for that window.
//!
//! §9.3 "Cross-document messaging" between two renderers goes by these too: who sends and who hears are windows here, and the origins are those of
//! the zone's records.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use apiclient_messages::Str;
use apiclient_messages::windows::{Change, Name, Navigable, Post, Posted};

use super::PageId;

/// A window, by a number that no other has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Id(u64);

struct Window {
    around: Option<Id>,
    /// Those in the document that it shows, in their order.
    inner: Vec<Id>,
    name: Name,
    /// The page whose renderer has that document.
    shown: PageId,
}

/// What a renderer is to be told.
#[derive(Default)]
struct Channel {
    /// The windows that it knows by numbers, its own ones among them.
    numbers: BTreeMap<Id, Navigable>,
    windows: BTreeMap<Navigable, Id>,
    /// How many numbers it was given.
    last: u32,
    /// Those of others that may be otherwise than it knows. However often one changes before the renderer hears of it, it is here once.
    news: BTreeSet<Id>,
    /// Messages for its documents, each with who sent it and how many bytes that one said.
    posts: VecDeque<Delivery>,
}

/// A message that goes to a renderer once that reads what it was sent before.
struct Delivery {
    from: (PageId, Id),
    to: Id,
    origin: Str<1024>,
    post: Post,
}

/// What goes to the renderer of a page now.
pub enum Goes {
    Window(Change),
    /// The message, and the page that sent it, whose message went on.
    Message {
        posted: Posted,
        by: PageId,
    },
}

/// How many windows a tab may have: beyond that no renderer of ours says one.
const MOST: usize = 1001;

#[derive(Default)]
pub struct Windows {
    all: BTreeMap<Id, Window>,
    channels: BTreeMap<PageId, Channel>,
    last: u64,
}

impl Windows {
    /// The page of a tab is there.
    pub fn opens(&mut self, page: PageId, name: &str) {
        let id = self.adds(None, name, page);
        self.shows(page, id);
    }

    fn adds(&mut self, around: Option<Id>, name: &str, shown: PageId) -> Id {
        self.last += 1;
        let id = Id(self.last);
        let window = Window {
            around,
            inner: Vec::new(),
            name: Str::cut(name),
            shown,
        };
        self.all.insert(id, window);
        id
    }

    /// The renderer of this page has the document of the window from now on, and knows it by the number of its own.
    fn shows(&mut self, page: PageId, id: Id) {
        let mut channel = Channel::default();
        channel.numbers.insert(id, Navigable::OWN);
        channel.windows.insert(Navigable::OWN, id);
        self.channels.insert(page, channel);
        self.all.get_mut(&id).expect("a window that is there").shown = page;
    }

    fn of(&self, page: PageId, window: Navigable) -> Option<Id> {
        self.channels.get(&page)?.windows.get(&window).copied()
    }

    fn outermost(&self, id: Id) -> Id {
        let above = |id: &Id| self.all[id].around;
        let way = std::iter::successors(Some(id), above);
        way.last().expect("it begins with one")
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

    /// Whether the renderer of this container's page said its window, so that another may have its document.
    pub fn has(&self, container: PageId, window: Navigable) -> bool {
        window.0 < Navigable::OTHERS && self.of(container, window).is_some()
    }

    /// The document of this window, whose container is in a document of `container`, is that of another page from now on. The numbers that the
    /// page knows the windows around its own by, the innermost first. Their names are among its news.
    pub fn begins(
        &mut self,
        page: PageId,
        (container, window): (PageId, Navigable),
    ) -> Vec<Navigable> {
        let id = self.of(container, window).expect("it was asked for");
        self.empties(id);
        self.shows(page, id);
        let top = self.outermost(id);
        let around = std::iter::successors(self.all[&id].around, |id| self.all[id].around);
        let around: Vec<Id> = around.collect();
        let all = self.below(top);
        let channel = self.channels.get_mut(&page).expect("it was just made");
        let numbers = around.iter().map(|id| channel.number(*id)).collect();
        channel.news.extend(all.into_iter().filter(|of| *of != id));
        numbers
    }

    /// The renderer of the container has the document of this window again, or nobody has.
    pub fn is_near(&mut self, page: PageId, container: PageId) {
        let id = self.of(page, Navigable::OWN);
        self.channels.remove(&page);
        let Some(id) = id else {
            return;
        };
        self.empties(id);
        if let Some(of) = self.all.get_mut(&id) {
            of.shown = container;
        }
    }

    /// A page of a tab is gone, with its windows.
    pub fn closes(&mut self, page: PageId) {
        if let Some(id) = self.of(page, Navigable::OWN) {
            self.empties(id);
            self.all.remove(&id);
        }
        self.channels.remove(&page);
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
            self.all.remove(&id);
            for channel in self.channels.values_mut() {
                match channel.numbers.get(&id).copied() {
                    Some(number) if number.0 >= Navigable::OTHERS => {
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

    /// The other renderers of the tab hear of this window.
    fn tells(&mut self, by: PageId, id: Id) {
        let all = self.below(self.outermost(id));
        let pages: BTreeSet<PageId> = all.iter().map(|id| self.all[id].shown).collect();
        for page in pages.into_iter().filter(|page| *page != by) {
            let channel = self.channels.get_mut(&page).expect("a page that shows one");
            channel.news.insert(id);
        }
    }

    /// The renderer of a page says this of its windows. What it says of any other is of one that is gone by now, or of none.
    pub fn changes(&mut self, page: PageId, change: Change) {
        let is_its = |window: &Navigable| window.0 < Navigable::OTHERS;
        match change {
            Change::Enters {
                window,
                around,
                place,
                name,
            } => {
                let is_new = window != Navigable::OWN && self.of(page, window).is_none();
                let around = self.of(page, around).filter(|_| is_its(&around));
                let Some(around) = around.filter(|_| is_new && is_its(&window)) else {
                    return;
                };
                if self.all[&around].shown != page
                    || self.below(self.outermost(around)).len() >= MOST
                {
                    return;
                }
                let id = self.adds(Some(around), &name, page);
                let inner = &mut self.all.get_mut(&around).expect("just seen").inner;
                let place = inner.len().min(place as usize);
                inner.insert(place, id);
                let channel = self.channels.get_mut(&page).expect("just seen");
                channel.windows.insert(window, id);
                channel.numbers.insert(id, window);
                self.tells(page, id);
            }
            Change::Named { window, name } => {
                let Some(id) = self.of(page, window).filter(|_| is_its(&window)) else {
                    return;
                };
                let of = self
                    .all
                    .get_mut(&id)
                    .expect("a number is of one that is there");
                if of.shown == page {
                    of.name = name;
                    self.tells(page, id);
                }
            }
            Change::Leaves { window } => {
                let is_child = window != Navigable::OWN && is_its(&window);
                let Some(id) = self.of(page, window).filter(|_| is_child) else {
                    return;
                };
                let around = self.all[&id].around.expect("it is in a document");
                let inner = &mut self.all.get_mut(&around).expect("it is there").inner;
                inner.retain(|of| *of != id);
                self.leaves(id);
            }
        }
    }

    /// Takes a message of a document of this page, whose origin is as given. `origins`: that of the documents of a page. How many bytes went on
    /// that nobody is to have, of one that is for no window or for no such origin.
    pub fn posts(
        &mut self,
        page: PageId,
        post: Post,
        origin: Str<1024>,
        origins: impl Fn(PageId) -> Option<String>,
    ) -> Option<u32> {
        let count = post.value.len() as u32;
        let from = self
            .of(page, post.from)
            .filter(|_| post.from.0 < Navigable::OTHERS);
        let (Some(from), Some(to)) = (from, self.of(page, post.to)) else {
            return Some(count);
        };
        let Some(window) = self.all.get(&to) else {
            return Some(count);
        };
        let hears = window.shown;
        let own = origins(hears).unwrap_or_else(|| "null".to_owned());
        let is_for = &post.target[..] == "*" || own != "null" && post.target[..] == own;
        if !is_for || self.all[&from].shown != page || hears == page {
            return Some(count);
        }
        let channel = self
            .channels
            .get_mut(&hears)
            .expect("a page that shows one");
        channel.posts.push_back(Delivery {
            from: (page, from),
            to,
            origin,
            post,
        });
        None
    }

    /// The pages that are to hear something.
    pub fn waiting(&self) -> Vec<PageId> {
        let has = |(page, channel): (&PageId, &Channel)| {
            (!channel.news.is_empty() || !channel.posts.is_empty()).then_some(*page)
        };
        self.channels.iter().filter_map(has).collect()
    }

    /// All that is new of the windows for the renderer of this page.
    pub fn news(&mut self, page: PageId) -> Vec<Change> {
        std::iter::from_fn(|| self.next_change(page)).collect()
    }

    /// What the renderer of this page hears next, all that is new of the windows before any message.
    pub fn next(&mut self, page: PageId) -> Option<Goes> {
        if let Some(change) = self.next_change(page) {
            return Some(Goes::Window(change));
        }
        let channel = self.channels.get_mut(&page)?;
        let delivery = channel.posts.pop_front()?;
        let (by, from) = delivery.from;
        let number = |id| channel.numbers.get(&id).copied();
        // One that is gone by now is no window there.
        let none = Navigable(u32::MAX);
        let posted = Posted {
            from: number(from).unwrap_or(none),
            to: number(delivery.to).unwrap_or(none),
            origin: delivery.origin,
            value: delivery.post.value,
        };
        Some(Goes::Message { posted, by })
    }

    fn next_change(&mut self, page: PageId) -> Option<Change> {
        loop {
            let channel = self.channels.get_mut(&page)?;
            // The one that it is in comes before it.
            let mut id = channel.news.first().copied()?;
            while let Some(of) = self.all.get(&id)
                && let Some(around) = of.around
                && !channel.numbers.contains_key(&around)
            {
                id = around;
            }
            channel.news.remove(&id);
            let known = channel.numbers.get(&id).copied();
            let Some(of) = self.all.get(&id) else {
                if let Some(window) = known {
                    channel.numbers.remove(&id);
                    channel.windows.remove(&window);
                    return Some(Change::Leaves { window });
                }
                continue;
            };
            let name = of.name.clone();
            if let Some(window) = known {
                return Some(Change::Named { window, name });
            }
            let Some(around) = of.around else {
                continue;
            };
            // Those before it that the renderer does not know come later and stand where they are then.
            let inner = self.all[&around].inner.iter();
            let place = inner
                .take_while(|of| **of != id)
                .filter(|of| channel.numbers.contains_key(of));
            let place = place.count() as u32;
            let around = channel.numbers[&around];
            return Some(Change::Enters {
                window: channel.number(id),
                around,
                place,
                name,
            });
        }
    }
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
    use apiclient_messages::Bytes;

    fn name(of: &str) -> Name {
        Str::new(of).expect("it is short")
    }

    fn enters(window: u32, around: u32, place: u32, of: &str) -> Change {
        Change::Enters {
            window: Navigable(window),
            around: Navigable(around),
            place,
            name: name(of),
        }
    }

    fn other(number: u32) -> Navigable {
        Navigable(Navigable::OTHERS + number)
    }

    fn post(from: Navigable, to: Navigable, target: &str) -> Post {
        Post {
            from,
            to,
            target: Str::new(target).expect("it is short"),
            value: Bytes::new(*b"abc").expect("it is short"),
        }
    }

    /// A page with three frames, of which the second's document and that of its frame have renderers of their own.
    fn tab() -> (Windows, [PageId; 3]) {
        let pages = [1, 2, 3].map(PageId);
        let mut windows = Windows::default();
        windows.opens(pages[0], "");
        for (window, place) in [(1, 0), (2, 0), (3, 1)] {
            windows.changes(pages[0], enters(window, 0, place, &format!("n{window}")));
        }
        let around = windows.begins(pages[1], (pages[0], Navigable(3)));
        assert_eq!(around, [other(0)]);
        // In the order of the document: 2, 3, 1.
        let window = other(0);
        let known = [
            Change::Named {
                window,
                name: name(""),
            },
            enters(other(1).0, other(0).0, 1, "n1"),
            enters(other(2).0, other(0).0, 0, "n2"),
        ];
        assert_eq!(windows.news(pages[1]), known);
        windows.changes(pages[1], enters(1, 0, 0, "inner"));
        assert_eq!(windows.news(pages[0]), [enters(other(0).0, 3, 0, "inner")]);
        let around = windows.begins(pages[2], (pages[1], Navigable(1)));
        assert_eq!(around, [other(0), other(1)]);
        assert_eq!(windows.news(pages[2]).len(), 4);
        (windows, pages)
    }

    #[test]
    fn each_renderer_hears_of_the_windows_of_the_others() {
        let (mut windows, pages) = tab();
        // Many changes before a renderer hears of any are one.
        for i in 0..9 {
            let window = Navigable::OWN;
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
        assert_eq!(windows.news(pages[2]).len(), 1);
        let window = other(0);
        assert_eq!(windows.news(pages[0]), [Change::Leaves { window }]);
        windows.is_near(pages[1], pages[0]);
        windows.closes(pages[2]);
        windows.changes(pages[0], enters(4, 0, 9, "new"));
        assert_eq!(windows.waiting(), []);
        windows.closes(pages[0]);
        assert!(windows.all.is_empty() && windows.channels.is_empty());
    }

    #[test]
    fn a_message_goes_to_the_origin_that_it_is_for() {
        let (mut windows, pages) = tab();
        let origins = |page: PageId| match page {
            PageId(1) => Some("http://a.test".to_owned()),
            PageId(2) => Some("http://b.test".to_owned()),
            _ => None,
        };
        let from = || Str::new("http://b.test").expect("it is short");
        let mut posts = |post| windows.posts(pages[1], post, from(), origins);
        let own = Navigable::OWN;
        assert_eq!(posts(post(own, other(0), "*")), None);
        assert_eq!(posts(post(own, other(0), "http://a.test")), None);
        assert_eq!(posts(post(own, Navigable(1), "*")), None);
        // The one below has an origin of its own, and no other is one that this page speaks for.
        for wrong in [
            post(own, other(0), "http://b.test"),
            post(own, Navigable(1), "null"),
            post(own, Navigable(9), "*"),
            post(other(1), other(0), "*"),
            post(own, own, "*"),
        ] {
            assert_eq!(posts(wrong), Some(3));
        }
        for (page, from, count) in [(pages[0], Navigable(3), 2), (pages[2], other(0), 1)] {
            for _ in 0..count {
                let Some(Goes::Message { posted, by }) = windows.next(page) else {
                    panic!("a message comes");
                };
                assert_eq!((posted.from, posted.to, by), (from, own, pages[1]));
                assert_eq!(&posted.origin[..], "http://b.test");
            }
        }
        assert_eq!(windows.waiting(), []);
    }
}
