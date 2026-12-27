//! HTML §9.4 "Channel messaging" between renderers: the channels that have an end in one of them, or one that is on its way. A port has an
//! owner, which is a page here, and a message that takes it along gives it another. What is posted to a port waits here until its owner starts it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use apiclient_messages::ports::{self, Does, Goes, Port};
use apiclient_messages::visit::LONGEST;
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Bytes, List};

use super::PageId;

/// One end of a channel: which channel, and which of its two.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct End(u64, usize);

impl End {
    fn other(self) -> End {
        End(self.0, 1 - self.1)
    }
}

/// The numbers by which the owner of ports knows them.
pub type Numbers = List<Port, { ports::MOST }>;

/// A message to a port.
#[derive(Clone)]
struct Letter {
    value: Bytes<LONGEST>,
    ports: Vec<End>,
    /// The page that waits for the word that it went on.
    by: Option<PageId>,
}

impl Letter {
    /// What it counts for, which is something for an empty one too.
    fn size(&self) -> usize {
        self.value.len() + 64
    }
}

#[derive(Default)]
struct Kept {
    owner: Option<(PageId, Port)>,
    is_started: bool,
    is_closed: bool,
    waits: VecDeque<Letter>,
    /// Those that the owner was sent and did not say that it heard: another owner has them. How large they are, and how many before them it
    /// heard.
    sent: VecDeque<Letter>,
    size: usize,
    heard: u32,
}

impl Kept {
    /// The owner has the first of what it was sent, or is not to be waited for.
    fn forgets(&mut self) -> bool {
        let first = self.sent.pop_front();
        self.size -= first.as_ref().map_or(0, Letter::size);
        self.heard += u32::from(first.is_some());
        first.is_some()
    }
}

/// What a page is told of a port of its own.
pub enum Comes {
    /// A message, with the ports that came along, and who waits for the word that it went on.
    Letter {
        to: Port,
        value: Bytes<LONGEST>,
        ports: Numbers,
        by: Option<PageId>,
    },
    Closes(Port),
}

/// How much waits here for the ports of all pages before the next is not said to have gone on.
const ROOM: usize = 16 << 20;

/// How much is kept of what an owner was sent and did not say that it heard. One of ours says it long before.
const SENT: usize = 1 << 20;

/// How many ports a page may own. No page of ours has a use for so many, and one more is closed.
const MOST: usize = 1 << 16;

#[derive(Default)]
pub struct Ports {
    all: BTreeMap<u64, [Kept; 2]>,
    owned: BTreeMap<(PageId, Port), End>,
    /// How many each page owns.
    counts: BTreeMap<PageId, usize>,
    /// Those whose owner is to be told something.
    ready: BTreeSet<(PageId, Port)>,
    /// How much waits.
    waits: usize,
    /// How many channels began, and how many ports were given numbers.
    last: u64,
    given: u32,
    /// How many bytes of messages went on, or go nowhere, and who waits for the word of that.
    pub owed: Vec<(PageId, u32)>,
}

impl Ports {
    fn end(&mut self, end: End) -> Option<&mut Kept> {
        self.all.get_mut(&end.0).map(|ends| &mut ends[end.1])
    }

    fn has_room(&self, page: PageId) -> bool {
        self.counts.get(&page).is_none_or(|count| *count < MOST)
    }

    fn owns(&mut self, owner: (PageId, Port), end: End) {
        self.owned.insert(owner, end);
        *self.counts.entry(owner.0).or_default() += 1;
    }

    fn leaves(&mut self, owner: (PageId, Port)) {
        self.ready.remove(&owner);
        if self.owned.remove(&owner).is_some()
            && let Some(count) = self.counts.get_mut(&owner.0)
        {
            *count -= 1;
        }
    }

    /// The ports that go along with a message of this page: none of them has an owner now. What it says of a port that it does not own is
    /// nothing.
    pub fn go(&mut self, page: PageId, ports: &[Goes]) -> Vec<End> {
        let ends = ports.iter().map(|of| self.goes(page, of));
        ends.collect::<Vec<_>>().into_iter().flatten().collect()
    }

    fn goes(&mut self, page: PageId, of: &Goes) -> Option<End> {
        let owner = (page, of.port);
        if !of.is_new {
            let end = self.owned.get(&owner).copied()?;
            self.hears(end, of.heard);
            self.moves(end);
            return Some(end);
        }
        if of.port.is_zones() || self.owned.contains_key(&owner) || !self.has_room(page) {
            return None;
        }
        self.last += 1;
        let stays = End(self.last, 0);
        let kept = Kept {
            owner: Some(owner),
            ..Kept::default()
        };
        self.all.insert(self.last, [kept, Kept::default()]);
        self.owns(owner, stays);
        Some(stays.other())
    }

    /// The port has no owner from now on. What the one that it had did not hear waits for the next.
    fn moves(&mut self, end: End) {
        let kept = self.end(end).expect("a port that is there");
        let owner = kept.owner.take();
        (kept.is_started, kept.heard) = (false, 0);
        let size = std::mem::take(&mut kept.size);
        for mut letter in std::mem::take(&mut kept.sent).into_iter().rev() {
            // Its sender was told that it went on.
            letter.by = None;
            kept.waits.push_front(letter);
        }
        self.waits += size;
        if let Some(owner) = owner {
            self.leaves(owner);
        }
    }

    /// The owner heard so many since it has the port.
    fn hears(&mut self, end: End, count: u32) {
        let kept = self.end(end).expect("a port that has an owner");
        while kept.heard < count && kept.forgets() {}
    }

    /// The page posts something by a port of its own.
    pub fn posts(&mut self, page: PageId, port: Port, value: Bytes<LONGEST>, ports: Vec<End>) {
        let to = self.owned.get(&(page, port)).map(|end| end.other());
        let bytes = value.len() as u32;
        let to = to.filter(|to| !ports.contains(to));
        let kept = to.and_then(|to| self.end(to)).filter(|of| !of.is_closed);
        let (Some(to), Some(_)) = (to, kept) else {
            self.owed.push((page, bytes));
            return self.drops(ports);
        };
        let by = (self.waits > ROOM).then_some(page);
        if by.is_none() {
            self.owed.push((page, bytes));
        }
        let letter = Letter { value, ports, by };
        self.waits += letter.size();
        let kept = self.end(to).expect("just seen");
        kept.waits.push_back(letter);
        self.looks(to);
    }

    /// Whether there is something to tell the owner of this one.
    fn looks(&mut self, end: End) {
        let is_over = self.end(end.other()).is_some_and(|of| of.is_closed);
        let Some(kept) = self.end(end) else {
            return;
        };
        let has_news = match kept.waits.is_empty() {
            true => is_over,
            false => kept.is_started,
        };
        if let Some(owner) = kept.owner {
            match has_news {
                true => self.ready.insert(owner),
                false => self.ready.remove(&owner),
            };
        }
    }

    pub fn does(&mut self, page: PageId, does: &Does) {
        let port = match does {
            Does::Starts { port } | Does::Closes { port } | Does::Heard { port, .. } => *port,
        };
        let Some(end) = self.owned.get(&(page, port)).copied() else {
            return;
        };
        match does {
            Does::Starts { .. } => {
                self.end(end).expect("it has an owner").is_started = true;
                self.looks(end);
            }
            Does::Heard { count, .. } => self.hears(end, *count),
            Does::Closes { .. } => self.drops(vec![end]),
        }
    }

    /// Nobody is to have these any more, nor what waits for them.
    pub fn drops(&mut self, mut ends: Vec<End>) {
        while let Some(end) = ends.pop() {
            let Some(kept) = self.end(end).filter(|of| !of.is_closed) else {
                continue;
            };
            let gone = std::mem::take(kept);
            kept.is_closed = true;
            if let Some(owner) = gone.owner {
                self.leaves(owner);
            }
            for letter in gone.waits {
                self.waits -= letter.size();
                let bytes = letter.value.len() as u32;
                self.owed.extend(letter.by.map(|by| (by, bytes)));
                // Those of one that comes again may have an owner, who never heard of them.
                ends.extend(letter.ports);
            }
            match self.end(end.other()).is_some_and(|of| of.is_closed) {
                true => drop(self.all.remove(&end.0)),
                false => self.looks(end.other()),
            }
        }
    }

    /// The page is gone, with its ports.
    pub fn closes(&mut self, page: PageId) {
        let of_page = (page, Port(0))..=(page, Port(u32::MAX));
        let ends = self.owned.range(of_page).map(|(_, end)| *end);
        self.drops(ends.collect());
        self.counts.remove(&page);
    }

    /// The pages that are to be told something, each once for each such port.
    pub fn waiting(&self) -> impl Iterator<Item = PageId> {
        self.ready.iter().map(|(page, _)| *page)
    }

    /// The numbers by which this page has the ports from now on.
    pub fn gives(&mut self, page: PageId, ends: Vec<End>) -> Numbers {
        let mut numbers = Vec::new();
        for end in ends {
            self.given = (self.given + 1) % Navigable::OTHERS;
            let owner = (page, Port(Navigable::OTHERS + self.given));
            numbers.push(owner.1);
            let is_free = !self.owned.contains_key(&owner) && self.has_room(page);
            if self.end(end).is_none_or(|of| of.is_closed) || !is_free {
                // It comes, and nothing is at its other end.
                self.drops(vec![end]);
                continue;
            }
            self.moves(end);
            self.end(end).expect("just seen").owner = Some(owner);
            self.owns(owner, end);
            self.looks(end);
        }
        List::new(numbers).expect("as many as a message had")
    }

    /// What the page hears next of its ports.
    pub fn next(&mut self, page: PageId) -> Option<Comes> {
        let of_page = (page, Port(0))..=(page, Port(u32::MAX));
        let owner = self.ready.range(of_page).next().copied()?;
        let end = self.owned[&owner];
        let kept = self.end(end).expect("a port that has an owner");
        let Some(letter) = kept.waits.pop_front() else {
            // The other end is closed, and all that it said came.
            self.drops(vec![end]);
            return Some(Comes::Closes(owner.1));
        };
        let size = letter.size();
        kept.sent.push_back(letter.clone());
        kept.size += size;
        while kept.size > SENT && kept.sent.len() > 1 {
            kept.forgets();
        }
        self.waits -= size;
        self.looks(end);
        let Letter { value, ports, by } = letter;
        let ports = self.gives(page, ports);
        Some(Comes::Letter {
            to: owner.1,
            value,
            ports,
            by,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: PageId = PageId(1);
    const B: PageId = PageId(2);
    const C: PageId = PageId(3);

    fn value(of: &str) -> Bytes<LONGEST> {
        Bytes::new(of).expect("it is short")
    }

    fn goes(port: Port, is_new: bool, heard: u32) -> Goes {
        Goes {
            port,
            is_new,
            heard,
        }
    }

    /// What the page hears of its ports.
    fn hears(ports: &mut Ports, page: PageId) -> Vec<(Port, String, Vec<Port>)> {
        let next = std::iter::from_fn(|| ports.next(page));
        let all = next.map(|of| match of {
            Comes::Letter {
                to, value, ports, ..
            } => {
                let text = String::from_utf8(value.to_vec()).expect("a text");
                (to, text, ports.to_vec())
            }
            Comes::Closes(port) => (port, "closes".to_owned(), Vec::new()),
        });
        all.collect()
    }

    /// A channel between A and B: the port of each.
    fn channel(ports: &mut Ports) -> [Port; 2] {
        let own = Port(1);
        let ends = ports.go(A, &[goes(own, true, 0)]);
        [own, ports.gives(B, ends)[0]]
    }

    fn says(ports: &mut Ports, page: PageId, port: Port, text: &str) {
        ports.posts(page, port, value(text), Vec::new());
    }

    #[test]
    fn a_message_waits_until_its_port_is_started() {
        let mut ports = Ports::default();
        let [a, b] = channel(&mut ports);
        says(&mut ports, A, a, "one");
        assert_eq!(hears(&mut ports, B), []);
        assert_eq!(std::mem::take(&mut ports.owed), [(A, 3)]);
        ports.does(B, &Does::Starts { port: b });
        assert_eq!(Vec::from_iter(ports.waiting()), [B]);
        says(&mut ports, A, a, "two");
        let of = |text: &str| (b, text.to_owned(), Vec::new());
        assert_eq!(hears(&mut ports, B), [of("one"), of("two")]);
        // Nobody speaks by a port of another.
        says(&mut ports, C, a, "no");
        says(&mut ports, A, b, "no");
        ports.does(C, &Does::Closes { port: b });
        assert_eq!(hears(&mut ports, B), []);
        says(&mut ports, A, a, "last");
        ports.does(A, &Does::Closes { port: a });
        assert_eq!(hears(&mut ports, B), [of("last"), of("closes")]);
        assert!(ports.all.is_empty() && ports.owned.is_empty() && ports.waits == 0);
    }

    #[test]
    fn a_port_takes_along_what_its_owner_did_not_hear() {
        let mut ports = Ports::default();
        let [a, b] = channel(&mut ports);
        ports.does(B, &Does::Starts { port: b });
        for text in ["1", "2", "3"] {
            says(&mut ports, A, a, text);
        }
        assert_eq!(hears(&mut ports, B).len(), 3);
        says(&mut ports, A, a, "4");
        let ends = ports.go(B, &[goes(b, false, 1), goes(b, false, 1)]);
        assert_eq!(ends.len(), 1);
        says(&mut ports, A, a, "5");
        assert_eq!(Vec::from_iter(ports.waiting()), []);
        let c = ports.gives(C, ends)[0];
        ports.does(C, &Does::Starts { port: c });
        let texts = hears(&mut ports, C).into_iter().map(|of| of.1);
        assert_eq!(Vec::from_iter(texts), ["2", "3", "4", "5"]);
        says(&mut ports, C, c, "back");
        ports.does(A, &Does::Starts { port: a });
        assert_eq!(hears(&mut ports, A)[0].1, "back");
        ports.closes(C);
        assert_eq!(hears(&mut ports, A)[0].1, "closes");
        assert!(ports.all.is_empty() && ports.waits == 0);
    }

    #[test]
    fn ports_in_what_nobody_hears_are_closed() {
        let mut ports = Ports::default();
        let [a, b] = channel(&mut ports);
        let own = Port(2);
        let ends = ports.go(A, &[goes(own, true, 0)]);
        ports.posts(A, a, value("with one"), ends);
        ports.does(B, &Does::Starts { port: b });
        let came = hears(&mut ports, B);
        assert_eq!(came[0].2.len(), 1);
        // B did not hear of it before the port went on, so it has not that one either.
        let ends = ports.go(B, &[goes(b, false, 0)]);
        says(&mut ports, B, came[0].2[0], "a port that it has not");
        ports.does(A, &Does::Starts { port: own });
        let c = ports.gives(C, ends)[0];
        ports.does(C, &Does::Starts { port: c });
        let again = hears(&mut ports, C);
        assert_eq!((&again[0].1[..], again[0].2.len()), ("with one", 1));
        ports.closes(C);
        let ends = ports.go(A, &[goes(a, false, 0)]);
        ports.drops(ends);
        let came: Vec<_> = hears(&mut ports, A).into_iter().map(|of| of.1).collect();
        assert_eq!(came.last().map(String::as_str), Some("closes"));
        assert!(ports.all.is_empty() && ports.owned.is_empty() && ports.waits == 0);
    }
}
