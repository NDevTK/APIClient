//! Web Locks API §2.5 "lock request queue map" of one storage key, among the pages of the person's visits: which request has its lock. A page says what it
//! asks for and when it is done; what it says of a request that is none of its own comes to nothing.

use std::collections::BTreeMap;

use apiclient_messages::databases::Units;
use apiclient_messages::locks::{Broken, Does, Done, How, Info};
use apiclient_messages::{List, Str};

/// What the session is to do, in this order. `O`: what an answer is owed by. `P`: a page.
#[derive(Debug, PartialEq, Eq)]
pub enum Act<P, O> {
    Answers(O, Done),
    Tells(P, Broken),
}

type Acts<P, O> = Vec<Act<P, O>>;

/// How much of the browser's memory the requests of a page may have, each counted as its name and this.
const ROOM: usize = 1 << 20;
const EACH: usize = 64;

struct Request<P, O> {
    page: P,
    number: u32,
    client: Str<64>,
    is_exclusive: bool,
    /// None once it has its lock.
    owed: Option<O>,
}

/// The requests for one name by the order in which they came.
struct Queue<P, O> {
    held: BTreeMap<u64, Request<P, O>>,
    waiting: BTreeMap<u64, Request<P, O>>,
}

pub struct Locks<P, O> {
    all: BTreeMap<Units, Queue<P, O>>,
    /// Where the request of this number of a page is.
    places: BTreeMap<(P, u32), (Units, u64)>,
    /// What the requests of each page count.
    sizes: BTreeMap<P, usize>,
    last: u64,
}

impl<P, O> Default for Locks<P, O> {
    fn default() -> Locks<P, O> {
        Locks {
            all: BTreeMap::new(),
            places: BTreeMap::new(),
            sizes: BTreeMap::new(),
            last: 0,
        }
    }
}

impl<P: Copy, O> Queue<P, O> {
    /// Whether one that comes behind those that have the lock may have it as well. Those are one that is exclusive, or all are shared.
    fn is_free(&self, is_exclusive: bool) -> bool {
        let mut held = self.held.values();
        held.next()
            .is_none_or(|of| !of.is_exclusive && !is_exclusive)
    }

    /// §2.6.2 "process the lock request queue".
    fn goes_on(&mut self, acts: &mut Acts<P, O>) {
        while let Some(first) = self.waiting.first_entry() {
            let is_exclusive = first.get().is_exclusive;
            if self
                .held
                .values()
                .next()
                .is_some_and(|of| of.is_exclusive || is_exclusive)
            {
                break;
            }
            let (at, mut first) = first.remove_entry();
            acts.extend(first.owed.take().map(|owed| Act::Answers(owed, Done::Has)));
            self.held.insert(at, first);
        }
    }
}

impl<P: Copy + Ord, O> Locks<P, O> {
    /// `client`: what a snapshot calls the document that asks.
    pub fn does(&mut self, (page, client): (P, Str<64>), does: Does, owed: O) -> Acts<P, O> {
        let mut acts = Vec::new();
        match does {
            Does::Asks {
                number,
                name,
                is_exclusive,
                how,
            } => {
                let size = self.sizes.get(&page).copied().unwrap_or(0) + name.len() + EACH;
                if size > ROOM || self.places.contains_key(&(page, number)) {
                    acts.push(Act::Answers(owed, Done::Apart));
                    return acts;
                }
                let new = Request {
                    page,
                    number,
                    client,
                    is_exclusive,
                    owed: Some(owed),
                };
                self.asks((name, size), new, how, &mut acts);
            }
            Does::Ends { number } => {
                if let Some((name, was_held)) = self.ends((page, number), &mut acts) {
                    self.goes_on(&name, was_held, &mut acts);
                }
                acts.push(Act::Answers(owed, Done::Did));
            }
            Does::Lists => {
                let [held, waiting] = [true, false].map(|is_held| List::new(self.lists(is_held)));
                let done = match (held, waiting) {
                    (Some(held), Some(waiting)) => Done::Lists { held, waiting },
                    _ => Done::Apart,
                };
                acts.push(Act::Answers(owed, done));
            }
        }
        acts
    }

    fn asks(
        &mut self,
        (name, size): (Units, usize),
        mut new: Request<P, O>,
        how: How,
        acts: &mut Acts<P, O>,
    ) {
        let of = self.all.entry(name.clone()).or_insert_with(|| Queue {
            held: BTreeMap::new(),
            waiting: BTreeMap::new(),
        });
        let is_free = of.waiting.is_empty() && of.is_free(new.is_exclusive);
        if matches!(how, How::IfFree) && !is_free {
            acts.extend(new.owed.map(|owed| Act::Answers(owed, Done::Not)));
            return;
        }
        let mut broken = Vec::new();
        if matches!(how, How::Steals) {
            broken.extend(std::mem::take(&mut of.held).into_values());
            // Nothing is shared with a thief.
            new.is_exclusive = true;
        }
        self.last += 1;
        let page = new.page;
        self.places
            .insert((page, new.number), (name.clone(), self.last));
        self.sizes.insert(page, size);
        if is_free || matches!(how, How::Steals) {
            acts.extend(new.owed.take().map(|owed| Act::Answers(owed, Done::Has)));
            of.held.insert(self.last, new);
        } else {
            of.waiting.insert(self.last, new);
        }
        for of in broken {
            self.places.remove(&(of.page, of.number));
            self.shrinks(of.page, &name);
            // The page hears of it before the thief has the lock.
            acts.insert(0, Act::Tells(of.page, Broken { number: of.number }));
        }
    }

    fn shrinks(&mut self, page: P, name: &Units) {
        let left = self.sizes.get_mut(&page).expect("it had a request");
        *left -= name.len() + EACH;
        if *left == 0 {
            self.sizes.remove(&page);
        }
    }

    /// The request is no more. Its name, and whether it had its lock.
    fn ends(&mut self, of: (P, u32), acts: &mut Acts<P, O>) -> Option<(Units, bool)> {
        let (name, at) = self.places.remove(&of)?;
        self.shrinks(of.0, &name);
        let queue = self.all.get_mut(&name).expect("a request is in its queue");
        let was_held = queue.held.remove(&at).is_some();
        if let Some(waited) = queue.waiting.remove(&at) {
            acts.extend(waited.owed.map(|owed| Act::Answers(owed, Done::Not)));
        }
        Some((name, was_held))
    }

    /// `is_freed`: whether a lock of the name is free now. Chrome 159 has those behind a request that is given up wait until one is.
    fn goes_on(&mut self, name: &Units, is_freed: bool, acts: &mut Acts<P, O>) {
        let queue = self.all.get_mut(name).expect("a request is in its queue");
        if is_freed {
            queue.goes_on(acts);
        }
        if queue.held.is_empty() && queue.waiting.is_empty() {
            self.all.remove(name);
        }
    }

    /// The page is gone.
    pub fn leaves(&mut self, page: P) -> Acts<P, O> {
        let mut acts = Vec::new();
        let its = self.places.range((page, 0)..=(page, u32::MAX));
        for of in its.map(|(of, _)| *of).collect::<Vec<_>>() {
            let (name, was_held) = self.ends(of, &mut acts).expect("just seen");
            self.goes_on(&name, was_held, &mut acts);
        }
        acts
    }

    fn lists(&self, is_held: bool) -> Vec<Info> {
        let of = |(name, queue): (&Units, &Queue<P, O>)| {
            let all = if is_held { &queue.held } else { &queue.waiting };
            let info = |(at, of): (&u64, &Request<P, O>)| {
                let info = Info {
                    name: name.clone(),
                    is_exclusive: of.is_exclusive,
                    client: of.client.clone(),
                };
                (*at, info)
            };
            all.iter().map(info).collect::<Vec<_>>()
        };
        let all: BTreeMap<u64, Info> = self.all.iter().flat_map(of).collect();
        all.into_values().collect()
    }

    pub fn pages(&self) -> Vec<P> {
        self.sizes.keys().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Bytes;

    type All = Locks<u8, u32>;

    fn asks(all: &mut All, page: u8, number: u32, is_exclusive: bool, how: How) -> Acts<u8, u32> {
        let does = Does::Asks {
            number,
            name: Bytes::new(*b"a\0").unwrap(),
            is_exclusive,
            how,
        };
        let client = Str::new("c").unwrap();
        all.does((page, client), does, u32::from(page) * 100 + number)
    }

    fn ends(all: &mut All, page: u8, number: u32) -> Acts<u8, u32> {
        let client = Str::new("c").unwrap();
        let mut acts = all.does((page, client), Does::Ends { number }, 0);
        assert_eq!(acts.pop(), Some(Act::Answers(0, Done::Did)));
        acts
    }

    #[test]
    fn requests_have_their_locks_in_the_order_they_came() {
        let mut all = All::default();
        assert_eq!(
            asks(&mut all, 1, 1, false, How::Waits),
            [Act::Answers(101, Done::Has)]
        );
        assert_eq!(
            asks(&mut all, 2, 1, false, How::Waits),
            [Act::Answers(201, Done::Has)]
        );
        assert_eq!(asks(&mut all, 2, 2, true, How::Waits), []);
        // A shared one does not go before that.
        assert_eq!(asks(&mut all, 1, 2, false, How::Waits), []);
        assert_eq!(
            asks(&mut all, 1, 3, false, How::IfFree),
            [Act::Answers(103, Done::Not)]
        );
        // Another page's word of a request is about its own.
        assert_eq!(ends(&mut all, 3, 1), []);
        assert_eq!(ends(&mut all, 1, 1), []);
        assert_eq!(ends(&mut all, 2, 1), [Act::Answers(202, Done::Has)]);
        assert_eq!(all.leaves(2), [Act::Answers(102, Done::Has)]);
        assert_eq!(all.pages(), [1]);
        ends(&mut all, 1, 2);
        assert!(all.is_empty() && all.all.is_empty() && all.sizes.is_empty());
    }

    #[test]
    fn who_had_a_lock_hears_that_it_was_taken() {
        let mut all = All::default();
        asks(&mut all, 1, 1, false, How::Waits);
        assert_eq!(asks(&mut all, 2, 1, true, How::Waits), []);
        let stolen = [
            Act::Tells(1, Broken { number: 1 }),
            Act::Answers(303, Done::Has),
        ];
        assert_eq!(asks(&mut all, 3, 3, true, How::Steals), stolen);
        assert_eq!(ends(&mut all, 1, 1), []);
        assert_eq!(all.leaves(3), [Act::Answers(201, Done::Has)]);
    }

    /// One that waits and is given up has its answer, and the browser holds no more than some for a page.
    #[test]
    fn a_page_has_so_much_room() {
        let mut all = All::default();
        asks(&mut all, 1, 0, true, How::Waits);
        let most = (ROOM / (EACH + 2)) as u32;
        for number in 1..most {
            assert_eq!(asks(&mut all, 1, number, true, How::Waits), []);
        }
        let apart = [Act::Answers(100 + most, Done::Apart)];
        assert_eq!(asks(&mut all, 1, most, true, How::Waits), apart);
        assert_eq!(asks(&mut all, 2, 1, false, How::Waits), []);
        assert_eq!(ends(&mut all, 1, 7), [Act::Answers(107, Done::Not)]);
        assert_eq!(all.leaves(1).last(), Some(&Act::Answers(201, Done::Has)));
    }
}
