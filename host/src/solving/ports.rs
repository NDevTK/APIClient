//! HTML §9.4 "Channel messaging" between renderers: the channels that have an end in one of them, or one that is on its way. A port has an
//! owner, which is a page here, and a message that takes it along gives it another. What is posted to a port waits here until its owner starts it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use apiclient_messages::ports::{self, Does, Goes, Port};
use apiclient_messages::visit::LONGEST;
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Bytes, List};

use super::PageId;
use super::exchange::Stamp;

/// One end of a channel: which channel, and which of its two.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct End(u64, usize);

impl End {
    /// That of no channel.
    const NONE: End = End(0, 0);

    fn other(self) -> End {
        End(self.0, 1 - self.1)
    }
}

/// The numbers by which the owner of ports knows them.
pub type Numbers = List<Port, { ports::MOST }>;

/// A message to a port.
#[derive(Clone)]
struct Letter {
    /// See `Post::weight`.
    weight: u32,
    stamp: Stamp,
    value: Bytes<LONGEST>,
    /// None of these has an owner.
    ports: Vec<End>,
    /// The page that posted it, and whether that waits for the word that it went on.
    by: PageId,
    is_owed: bool,
}

/// One that the owner of the port was sent, and by which numbers it has the ports that came along.
struct Sent {
    letter: Letter,
    given: Numbers,
}

#[derive(Default)]
struct Kept {
    owner: Option<(PageId, Port)>,
    is_started: bool,
    is_closed: bool,
    waits: VecDeque<Letter>,
    /// Those that the owner was sent and did not say that it heard: another owner has them. How large they are, and how many before them it
    /// heard.
    sent: VecDeque<Sent>,
    size: usize,
    heard: u32,
}

/// What a page is told of a port of its own.
pub enum Comes {
    /// A message, with the ports that came along.
    Letter {
        to: Port,
        stamp: Stamp,
        value: Bytes<LONGEST>,
        ports: Numbers,
    },
    Closes(Port),
}

/// How much waits here of what a page posted before the next is not said to have gone on, so that it posts nothing more: see `windows::ROOM`.
const ROOM: u64 = 16 << 20;

/// How much waits of what pages posted that are gone. Beyond that who has the most of it has none, until half of this is left.
const GONE: u64 = 64 << 20;

/// How much is kept of what an owner was sent by a port and did not say that it heard, beside the last one, and by all of its ports. One of ours
/// says it long before.
const SENT: usize = 1 << 20;
const ALL_SENT: usize = 64 << 20;

/// How many ports a page may own. No page of ours has a use for so many, and one more is closed.
const MOST: usize = 1 << 16;

/// How much waits for others of what each page posted, by `Post::weight`, and of what those posted that are gone.
#[derive(Default)]
pub struct Waits {
    of: BTreeMap<PageId, u64>,
    gone: u64,
}

impl Waits {
    /// All that waits of the page's now.
    pub fn adds(&mut self, by: PageId, weight: u32) -> u64 {
        let of = self.of.entry(by).or_default();
        *of += u64::from(weight);
        *of
    }

    /// The page posts nothing more, and what waits of its is of one that is gone.
    pub fn leaves(&mut self, by: PageId) {
        self.gone += self.of.remove(&by).unwrap_or(0);
    }

    pub fn is_gone(&self, by: PageId) -> bool {
        !self.of.contains_key(&by)
    }

    fn of(&mut self, by: PageId) -> &mut u64 {
        self.of.get_mut(&by).unwrap_or(&mut self.gone)
    }

    /// So much waits no more.
    pub fn is_done(&mut self, by: PageId, weight: u32) {
        *self.of(by) -= u64::from(weight);
    }

    pub fn are_too_much(&self) -> bool {
        self.gone > GONE
    }

    pub fn are_few(&self) -> bool {
        self.gone <= GONE / 2
    }
}

#[derive(Default)]
pub struct Ports {
    all: BTreeMap<u64, [Kept; 2]>,
    owned: BTreeMap<(PageId, Port), End>,
    /// How many each page owns.
    counts: BTreeMap<PageId, usize>,
    /// Those whose owner is to be told something.
    ready: BTreeMap<PageId, BTreeSet<Port>>,
    waits: Waits,
    /// How much is kept of what each page was sent by its ports.
    sent: BTreeMap<PageId, usize>,
    /// How many channels began, and how many ports were given numbers.
    last: u64,
    given: u32,
    /// How many letters `drops_gone` went over, for its test.
    #[cfg(test)]
    weighed: u64,
    /// How much of messages went on, or goes nowhere, and who waits for the word of that.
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

    /// Whether the owner of this port is to be told something of it.
    fn is_ready(&mut self, (page, port): (PageId, Port), is: bool) {
        if is {
            self.ready.entry(page).or_default().insert(port);
        } else if let Some(ports) = self.ready.get_mut(&page) {
            ports.remove(&port);
            if ports.is_empty() {
                self.ready.remove(&page);
            }
        }
    }

    fn leaves(&mut self, owner: (PageId, Port)) {
        self.is_ready(owner, false);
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

    /// The port has no owner from now on. What the one that it had did not hear waits for the next, with the ports that came along where that owner
    /// has them still, so that it takes back none that it passed on.
    fn moves(&mut self, end: End) {
        let mut all = vec![end];
        while let Some(end) = all.pop() {
            let kept = self.end(end).expect("a port that is there");
            let owner = kept.owner.take();
            (kept.is_started, kept.heard) = (false, 0);
            let sent = std::mem::take(&mut kept.sent);
            let size = std::mem::take(&mut kept.size);
            let Some((page, _)) = owner else {
                debug_assert!(sent.is_empty(), "nobody was sent anything");
                continue;
            };
            self.forgets_sent(page, size);
            for Sent { mut letter, given } in sent.into_iter().rev() {
                for (end, number) in letter.ports.iter_mut().zip(given.iter()) {
                    match self.owned.get(&(page, *number)) == Some(end) {
                        true => all.push(*end),
                        false => *end = End::NONE,
                    }
                }
                // Its sender was told that it went on.
                letter.is_owed = false;
                *self.waits.of(letter.by) += u64::from(letter.weight);
                let kept = self.end(end).expect("just seen");
                kept.waits.push_front(letter);
            }
            self.leaves((page, owner.expect("just seen").1));
        }
    }

    /// It waits no more: it went on, or goes nowhere.
    fn is_done(&mut self, letter: &Letter) {
        self.waits.is_done(letter.by, letter.weight);
        if letter.is_owed {
            self.owed.push((letter.by, letter.weight));
        }
    }

    fn forgets_sent(&mut self, page: PageId, size: usize) {
        let all = self.sent.get_mut(&page).filter(|_| size > 0);
        if let Some(all) = all {
            *all -= size;
        }
    }

    /// The owner of a port has the first of what it was sent, or is not to be waited for. Whether there was one.
    fn forgets(&mut self, end: End) -> bool {
        let kept = self.end(end).expect("a port that has an owner");
        let Some(first) = kept.sent.pop_front() else {
            return false;
        };
        let size = first.letter.weight as usize;
        kept.size -= size;
        kept.heard += 1;
        let (page, _) = kept.owner.expect("it was sent something");
        self.forgets_sent(page, size);
        true
    }

    /// The owner heard so many since it has the port.
    fn hears(&mut self, end: End, count: u32) {
        while self.end(end).expect("a port that has an owner").heard < count && self.forgets(end) {}
    }

    /// The page that has the port at the other end of this one now.
    pub fn across(&self, of: (PageId, Port)) -> Option<PageId> {
        let end = self.owned.get(&of)?.other();
        let (page, _) = self.all.get(&end.0)?[end.1].owner?;
        Some(page)
    }

    /// The page posts something of this weight by a port of its own.
    pub fn posts(
        &mut self,
        (page, port): (PageId, Port),
        (weight, stamp): (u32, Stamp),
        value: Bytes<LONGEST>,
        ports: Vec<End>,
    ) {
        let to = self.owned.get(&(page, port)).map(|end| end.other());
        let to = to.filter(|to| !ports.contains(to));
        let kept = to.and_then(|to| self.end(to)).filter(|of| !of.is_closed);
        let (Some(to), Some(_)) = (to, kept) else {
            self.owed.push((page, weight));
            return self.drops(ports);
        };
        let is_owed = self.waits.adds(page, weight) > ROOM;
        if !is_owed {
            self.owed.push((page, weight));
        }
        let kept = self.end(to).expect("just seen");
        kept.waits.push_back(Letter {
            weight,
            stamp,
            value,
            ports,
            by: page,
            is_owed,
        });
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
            self.is_ready(owner, has_news);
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
                self.forgets_sent(owner.0, gone.size);
                self.leaves(owner);
            }
            for letter in gone.waits {
                self.is_done(&letter);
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
        self.sent.remove(&page);
        self.waits.leaves(page);
        if self.waits.are_too_much() {
            self.drops_gone();
        }
    }

    /// Closes the ports that have the most of what pages posted that are gone, until it is no more than there may be. All of it is weighed once, and
    /// as much goes as has to come before it is weighed again.
    fn drops_gone(&mut self) {
        #[cfg(test)]
        {
            let all = self.all.values().flatten();
            self.weighed += all.map(|of| of.waits.len() as u64).sum::<u64>();
        }
        let of = |kept: &Kept| -> u64 {
            let gone = kept.waits.iter().filter(|of| self.waits.is_gone(of.by));
            gone.map(|of| u64::from(of.weight)).sum()
        };
        let ends = self
            .all
            .iter()
            .flat_map(|(id, ends)| [0, 1].map(|side| (of(&ends[side]), End(*id, side))));
        let mut ends = Vec::from_iter(ends.filter(|(weight, _)| *weight > 0));
        ends.sort_unstable();
        while !self.waits.are_few()
            && let Some((_, end)) = ends.pop()
        {
            self.drops(vec![end]);
        }
    }

    /// The pages that are to be told something.
    pub fn waiting(&self) -> impl Iterator<Item = PageId> {
        self.ready.keys().copied()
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
            let was = self.end(end).expect("just seen").owner.replace(owner);
            assert!(was.is_none(), "{end:?} is on its way and {was:?} has it");
            self.owns(owner, end);
            self.looks(end);
        }
        List::new(numbers).expect("as many as a message had")
    }

    /// What the page hears next of its ports.
    pub fn next(&mut self, page: PageId) -> Option<Comes> {
        let owner = (page, *self.ready.get(&page)?.first()?);
        let end = self.owned[&owner];
        let kept = self.end(end).expect("a port that has an owner");
        let Some(letter) = kept.waits.pop_front() else {
            // The other end is closed, and all that it said came.
            self.drops(vec![end]);
            return Some(Comes::Closes(owner.1));
        };
        self.is_done(&letter);
        let given = self.gives(page, letter.ports.clone());
        let (size, value) = (letter.weight as usize, letter.value.clone());
        let stamp = letter.stamp.clone();
        let ports = given.clone();
        let all = self.sent.entry(page).or_default();
        *all += size;
        let is_much = *all > ALL_SENT;
        let kept = self.end(end).expect("it has its owner still");
        kept.size += size;
        kept.sent.push_back(Sent { letter, given });
        let is_long = |of: &mut Ports| {
            let kept = of.end(end).expect("just seen");
            is_much || kept.size > SENT && kept.sent.len() > 1
        };
        while is_long(self) && self.forgets(end) {}
        self.looks(end);
        let to = owner.1;
        Some(Comes::Letter {
            to,
            stamp,
            value,
            ports,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::exchange::Exchange;
    use super::*;
    use apiclient_messages::Str;

    const A: PageId = PageId(1);
    const B: PageId = PageId(2);
    const C: PageId = PageId(3);
    const D: PageId = PageId(4);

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

    /// One of this weight, with a stamp that no test of these reads.
    fn weighs(weight: u32) -> (u32, Stamp) {
        let stamp = Exchange::default().posts((A, None), 0, (Str::cut(""), false));
        (weight, stamp)
    }

    fn says(ports: &mut Ports, page: PageId, port: Port, text: &str) {
        ports.posts(
            (page, port),
            weighs(text.len() as u32),
            value(text),
            Vec::new(),
        );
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
        assert!(
            ports.all.is_empty()
                && ports.owned.is_empty()
                && ports.waits.of.values().all(|of| *of == 0)
        );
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
        assert!(ports.all.is_empty() && ports.waits.of.values().all(|of| *of == 0));
    }

    #[test]
    fn ports_in_what_nobody_hears_are_closed() {
        let mut ports = Ports::default();
        let [a, b] = channel(&mut ports);
        let own = Port(2);
        let ends = ports.go(A, &[goes(own, true, 0)]);
        ports.posts((A, a), weighs(8), value("with one"), ends);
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
        assert!(
            ports.all.is_empty()
                && ports.owned.is_empty()
                && ports.waits.of.values().all(|of| *of == 0)
        );
    }

    #[test]
    fn no_port_is_taken_back_that_was_passed_on() {
        let mut ports = Ports::default();
        let [a, b] = channel(&mut ports);
        ports.does(B, &Does::Starts { port: b });
        let [one, two] = [Port(2), Port(3)];
        let ends = ports.go(A, &[goes(one, true, 0), goes(two, true, 0)]);
        ports.posts((A, a), weighs(8), value("with two"), ends);
        let came = hears(&mut ports, B).remove(0).2;
        // B passes the first on, and says of the message that brought it that it did not hear it.
        let ends = ports.go(B, &[goes(came[0], false, 0)]);
        let c = ports.gives(C, ends)[0];
        let ends = ports.go(B, &[goes(b, false, 0)]);
        assert!(!ports.owned.contains_key(&(B, came[1])));
        let d = ports.gives(D, ends)[0];
        ports.does(D, &Does::Starts { port: d });
        let again = hears(&mut ports, D).remove(0).2;
        for (port, text) in [(one, "for C"), (two, "for D")] {
            says(&mut ports, A, port, text);
        }
        for (page, port) in [(C, c), (D, again[0]), (D, again[1])] {
            ports.does(page, &Does::Starts { port });
        }
        assert_eq!(hears(&mut ports, C), [(c, "for C".to_owned(), vec![])]);
        assert_eq!(
            hears(&mut ports, D),
            [(again[1], "for D".to_owned(), vec![])]
        );
        for page in [A, B, C, D] {
            ports.closes(page);
        }
        assert!(ports.all.is_empty() && ports.waits.gone == 0);
    }

    #[test]
    fn what_waits_for_ports_ends_somewhere() {
        const WEIGHT: u32 = 1 << 20;
        let mut ports = Ports::default();
        let large = |ports: &mut Ports, page, port| {
            ports.posts((page, port), weighs(WEIGHT), value("x"), Vec::new());
            std::mem::take(&mut ports.owed).len()
        };
        // One that nobody starts: its page hears of no more than there is room for, and another page's go on.
        let own = Port(1);
        let ends = ports.go(A, &[goes(own, true, 0)]);
        ports.gives(B, ends);
        let went: usize = (0..20).map(|_| large(&mut ports, A, own)).sum();
        assert_eq!(went, 16);
        let ends = ports.go(C, &[goes(own, true, 0)]);
        let c = ports.gives(B, ends)[0];
        assert_eq!(large(&mut ports, C, own), 1);
        // Those of pages that are gone wait too, until they are too much.
        ports.closes(A);
        for page in (10..13).map(PageId) {
            let ends = ports.go(page, &[goes(own, true, 0)]);
            ports.gives(B, ends);
            (0..20).for_each(|_| _ = large(&mut ports, page, own));
            ports.closes(page);
            assert!(ports.waits.gone <= GONE);
        }
        // The fourth was more than there may be, and three went.
        assert_eq!(ports.waits.gone, 20 << 20);
        // Of a port that is started no more is kept than a little, whatever its page says that it heard.
        ports.does(B, &Does::Starts { port: c });
        for _ in 0..20 {
            large(&mut ports, C, own);
            assert!(!hears(&mut ports, B).is_empty());
        }
        assert_eq!(ports.sent[&B], WEIGHT as usize);
        assert_eq!(ports.waits.of[&C], 0);
    }

    /// Pages that post little to many ports and are gone have it weighed no more often than it takes.
    #[test]
    fn what_is_dropped_is_weighed_once() {
        const EACH: u32 = 1 << 14;
        let mut ports = Ports::default();
        for page in (10..34).map(PageId) {
            for own in (1..=EACH).map(Port) {
                let ends = ports.go(page, &[goes(own, true, 0)]);
                ports.gives(PageId(1000 + page.0), ends);
                ports.posts((page, own), weighs(256), value(""), Vec::new());
            }
            ports.closes(page);
        }
        let waits = |of: &[Kept; 2]| of.iter().map(|of| of.waits.len()).sum::<usize>();
        let left: usize = ports.all.values().map(waits).sum();
        assert_eq!(left as u64 * 256, ports.waits.gone);
        assert!(ports.waits.gone <= GONE && ports.weighed <= 24 * u64::from(EACH) * 2);
    }
}
