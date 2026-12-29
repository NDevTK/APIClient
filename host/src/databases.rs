//! Indexed Database API 3.0 §2.8.2 Connection queues and §2.7.2 Transaction scheduling among the pages of the person's visits: whose turn it is with a
//! database, who has a connection to it, and which transactions may go on beside one another. What a database has is the disk's (`site_store`), and
//! each page has a copy of those that it opened.
//!
//! A page says what it does; it is taken at its word where that costs nobody but itself, and what it may not do comes to nothing.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use apiclient_messages::databases::{Change, Commit, Does, Done, Units};

/// What the session is to do, in this order. `O`: what an answer is owed by. `P`: a page.
#[derive(Debug, PartialEq, Eq)]
pub enum Act<P, O> {
    Answers(O, Done),
    /// The page hears of what another did.
    Tells(P, Change),
    /// The disk is to say what the database has, for `was_read`.
    Reads(O, Units, u32),
    /// It is to keep this, for `was_kept`.
    Keeps(Commits<P, O>),
}

/// A commit on its way to the disk.
#[derive(Debug, PartialEq, Eq)]
pub struct Commits<P, O> {
    pub page: P,
    pub owed: O,
    pub name: Units,
    /// As `Does::Commits` has it.
    pub number: u32,
    pub commit: Commit,
    /// `Databases::ended` as it began.
    ended: u32,
}

/// What came of that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Came {
    IsKept,
    TooMuch,
    /// Nothing is kept of what the page does.
    Apart,
}

struct Comes<P, O> {
    page: P,
    reads: bool,
    /// None once its turn has come.
    owed: Option<O>,
}

struct Lock<P, O> {
    page: P,
    number: u32,
    stores: BTreeSet<u32>,
    writes: bool,
    /// None once it has it.
    owed: Option<O>,
}

impl<P: PartialEq, O> Lock<P, O> {
    /// Whether one of them waits for the other.
    fn is_against(&self, other: &Lock<P, O>) -> bool {
        (self.writes || other.writes) && !self.stores.is_disjoint(&other.stores)
    }
}

struct Database<P, O> {
    /// The pages that have a connection open.
    holders: BTreeSet<P>,
    /// Those that have a copy, and hear of each change.
    known: BTreeSet<P>,
    /// The requests to open or to delete it, of which the first has the turn of this number, or 0 while its page was not told yet.
    queue: VecDeque<Comes<P, O>>,
    turn: u32,
    /// Whether the disk is to say for that turn what the database has.
    is_read: bool,
    /// The pages that did not say yet that their connections heard of the version that is wanted.
    told: BTreeSet<P>,
    /// Who waits for that, or, where it is true, for the end of all connections of others.
    waits: Option<(bool, O)>,
    locks: Vec<Lock<P, O>>,
}

/// Those of one storage key.
pub struct Databases<P, O> {
    all: BTreeMap<Units, Database<P, O>>,
    /// The number of the last turn.
    last: u32,
    /// How often all of them ended.
    ended: u32,
}

impl<P, O> Default for Databases<P, O> {
    fn default() -> Databases<P, O> {
        Databases {
            all: BTreeMap::new(),
            last: 0,
            ended: 0,
        }
    }
}

type Acts<P, O> = Vec<Act<P, O>>;

impl<P: Copy + Ord, O> Database<P, O> {
    fn new() -> Database<P, O> {
        Database {
            holders: BTreeSet::new(),
            known: BTreeSet::new(),
            queue: VecDeque::new(),
            turn: 0,
            is_read: false,
            told: BTreeSet::new(),
            waits: None,
            locks: Vec::new(),
        }
    }

    fn is_idle(&self) -> bool {
        self.holders.is_empty() && self.known.is_empty() && self.queue.is_empty()
    }

    /// Whether the page has this turn.
    fn is_at(&self, page: P, turn: u32) -> bool {
        turn != 0 && self.turn == turn && self.queue.front().is_some_and(|of| of.page == page)
    }

    fn holds(&mut self, page: P, holds: bool) {
        match holds {
            true => self.holders.insert(page),
            false => self.holders.remove(&page),
        };
    }

    /// Whether no page but the one at its turn has a connection.
    fn is_alone(&self) -> bool {
        let first = self.queue.front().map(|of| of.page);
        self.holders.iter().all(|page| Some(*page) == first)
    }

    /// Goes on as far as it can.
    fn goes_on(&mut self, name: &Units, last: &mut u32, acts: &mut Acts<P, O>) {
        if self.told.is_empty()
            && let Some((is_for_end, _)) = self.waits
        {
            let is_alone = self.is_alone();
            if is_alone || !is_for_end {
                let (_, owed) = self.waits.take().expect("just seen");
                acts.push(Act::Answers(owed, Done::Told { is_alone }));
            }
        }
        if self.turn == 0
            && let Some(first) = self.queue.front_mut()
        {
            *last += 1;
            self.turn = *last;
            self.is_read = first.reads;
            let owed = first.owed.take().expect("its turn did not come yet");
            acts.push(match first.reads {
                true => Act::Reads(owed, name.clone(), self.turn),
                false => Act::Answers(
                    owed,
                    Done::Turn {
                        turn: self.turn,
                        found: None,
                    },
                ),
            });
        }
        for at in 0..self.locks.len() {
            let (before, rest) = self.locks.split_at_mut(at);
            let of = &mut rest[0];
            if !before.iter().any(|other| of.is_against(other))
                && let Some(owed) = of.owed.take()
            {
                acts.push(Act::Answers(owed, Done::Did));
            }
        }
    }

    /// The turn is over, whatever it came to.
    fn ends_turn(&mut self, acts: &mut Acts<P, O>) {
        let waits = self.waits.take().map(|(_, owed)| owed);
        let done = Done::Told { is_alone: false };
        acts.extend(waits.map(|owed| Act::Answers(owed, done)));
        self.queue.pop_front();
        (self.turn, self.is_read) = (0, false);
        self.told.clear();
    }

    /// The page is gone, or has the database for itself from now on. Those that waited for an answer have it.
    fn leaves(&mut self, page: P, acts: &mut Acts<P, O>) {
        if self.queue.front().is_some_and(|of| of.page == page) && self.turn != 0 {
            self.ends_turn(acts);
        }
        for of in std::mem::take(&mut self.queue) {
            match of.page == page {
                true => acts.extend(of.owed.map(|owed| Act::Answers(owed, Done::Apart))),
                false => self.queue.push_back(of),
            }
        }
        for of in self.locks.extract_if(.., |of| of.page == page) {
            acts.extend(of.owed.map(|owed| Act::Answers(owed, Done::Apart)));
        }
        self.holders.remove(&page);
        self.known.remove(&page);
        self.told.remove(&page);
    }

    /// Whether the page may do this: at its turn, while nobody else has a connection, or by a lock to write what is in the stores of that.
    fn may_keep(&self, page: P, number: u32, commit: &Commit) -> bool {
        if number == 0 {
            return self.is_at(page, self.turn) && self.is_alone();
        }
        let mut locks = self.locks.iter();
        let lock = locks.find(|of| of.page == page && of.number == number);
        let is_its = |lock: &Lock<P, O>| {
            let mut stores = commit.stores.iter();
            stores.all(|of| of.head.is_none() && lock.stores.contains(&of.number))
        };
        commit.version != 0
            && commit.gone.is_empty()
            && lock.is_some_and(|of| of.writes && of.owed.is_none() && is_its(of))
    }
}

impl<P: Copy + Ord, O> Databases<P, O> {
    /// The page of a visit does this. `Does::Lists` is the disk's to answer.
    pub fn does(&mut self, page: P, does: Does, owed: O) -> Acts<P, O> {
        let mut acts = Vec::new();
        let name = match &does {
            Does::Lists => unreachable!("the disk has the names"),
            Does::Comes { name, .. }
            | Does::Tells { name, .. }
            | Does::Waits { name, .. }
            | Does::Leaves { name, .. }
            | Does::Closes { name }
            | Does::Heard { name, .. }
            | Does::Locks { name, .. }
            | Does::Commits { name, .. }
            | Does::Unlocks { name, .. } => name.clone(),
        };
        let of = self.all.entry(name.clone()).or_insert_with(Database::new);
        match does {
            Does::Lists => {}
            Does::Comes { reads, .. } => of.queue.push_back(Comes {
                page,
                reads,
                owed: Some(owed),
            }),
            Does::Tells { turn, old, new, .. } if of.is_at(page, turn) && of.waits.is_none() => {
                of.told = of
                    .holders
                    .iter()
                    .copied()
                    .filter(|to| *to != page)
                    .collect();
                let name = &name;
                let tells = |to: &P| {
                    let name = name.clone();
                    let change = Change::Tells {
                        name,
                        turn,
                        old,
                        new,
                    };
                    Act::Tells(*to, change)
                };
                acts.extend(of.told.iter().map(tells));
                of.waits = Some((false, owed));
            }
            Does::Waits { turn, .. } if of.is_at(page, turn) && of.waits.is_none() => {
                of.waits = Some((true, owed));
            }
            // Its turn went with the page's databases: nobody is there to wait for.
            Does::Tells { .. } | Does::Waits { .. } => {
                acts.push(Act::Answers(owed, Done::Told { is_alone: true }));
            }
            Does::Leaves { turn, holds, .. } => {
                if of.is_at(page, turn) {
                    of.holds(page, holds);
                    of.ends_turn(&mut acts);
                }
                acts.push(Act::Answers(owed, Done::Did));
            }
            Does::Closes { .. } => {
                of.holds(page, false);
                acts.push(Act::Answers(owed, Done::Did));
            }
            Does::Heard { turn, holds, .. } => {
                if turn == of.turn {
                    of.told.remove(&page);
                }
                if !holds {
                    of.holds(page, false);
                }
                acts.push(Act::Answers(owed, Done::Did));
            }
            Does::Locks {
                number,
                stores,
                writes,
                ..
            } if of.holders.contains(&page) => of.locks.push(Lock {
                page,
                number,
                stores: stores.iter().copied().collect(),
                writes,
                owed: Some(owed),
            }),
            // All ended, of which the page is to hear yet: it may go on, and nothing is kept of it.
            Does::Locks { .. } => acts.push(Act::Answers(owed, Done::Did)),
            Does::Commits { number, commit, .. } => {
                acts.push(match of.may_keep(page, number, &commit) {
                    true => Act::Keeps(Commits {
                        page,
                        owed,
                        name: name.clone(),
                        number,
                        commit,
                        ended: self.ended,
                    }),
                    // The database went meanwhile, of which the page is to hear yet.
                    false => Act::Answers(owed, Done::Did),
                });
            }
            Does::Unlocks { number, .. } => {
                let is_it = |of: &mut Lock<P, O>| of.page == page && of.number == number;
                for of in of.locks.extract_if(.., is_it) {
                    acts.extend(of.owed.map(|owed| Act::Answers(owed, Done::Did)));
                }
                acts.push(Act::Answers(owed, Done::Did));
            }
        }
        of.goes_on(&name, &mut self.last, &mut acts);
        self.settles(&name);
        acts
    }

    fn settles(&mut self, name: &Units) {
        if self.all.get(name).is_some_and(Database::is_idle) {
            self.all.remove(name);
        }
    }

    /// The disk said what the database of this turn has, or that it keeps nothing.
    pub fn was_read(
        &mut self,
        (page, owed): (P, O),
        (name, turn): (&Units, u32),
        found: Option<Commit>,
    ) -> Acts<P, O> {
        let mut acts = Vec::new();
        let of = self.all.get_mut(name);
        let of = of.filter(|of| of.is_at(page, of.turn));
        match (of, found) {
            // It ended meanwhile, and what was read is what there was before.
            (Some(of), _) if of.is_read && of.turn != turn => {
                acts.push(Act::Reads(owed, name.clone(), of.turn));
            }
            (Some(of), Some(found)) => {
                of.is_read = false;
                of.known.insert(page);
                let found = Some(found);
                acts.push(Act::Answers(owed, Done::Turn { turn, found }));
            }
            (Some(of), None) => {
                acts.push(Act::Answers(owed, Done::Apart));
                of.leaves(page, &mut acts);
                of.goes_on(name, &mut self.last, &mut acts);
                self.settles(name);
            }
            (None, _) => acts.push(Act::Answers(owed, Done::Apart)),
        }
        acts
    }

    /// This came of a commit. The other pages hear of it before anybody goes on.
    pub fn was_kept(&mut self, of: Commits<P, O>, came: Came) -> Acts<P, O> {
        let Commits {
            page,
            owed,
            name,
            number,
            commit,
            ended,
        } = of;
        let mut acts = Vec::new();
        // What ended meanwhile is no change to those that begin.
        let of = self.all.get_mut(&name).filter(|_| ended == self.ended);
        let Some(of) = of else {
            acts.push(Act::Answers(owed, Done::Did));
            return acts;
        };
        if came == Came::IsKept {
            for to in of.known.iter().filter(|to| **to != page) {
                let (name, commit) = (name.clone(), commit.clone());
                acts.push(Act::Tells(*to, Change::Commits { name, commit }));
            }
        }
        let done = match came {
            Came::IsKept => Done::Did,
            Came::TooMuch => Done::TooMuch,
            Came::Apart => Done::Apart,
        };
        acts.push(Act::Answers(owed, done));
        of.locks.retain(|of| (of.page, of.number) != (page, number));
        if came == Came::Apart {
            of.leaves(page, &mut acts);
        }
        of.goes_on(&name, &mut self.last, &mut acts);
        self.settles(&name);
        acts
    }

    /// The page is gone.
    pub fn leaves(&mut self, page: P) -> Acts<P, O> {
        let mut acts = Vec::new();
        for name in self.all.keys().cloned().collect::<Vec<_>>() {
            let of = self.all.get_mut(&name).expect("just seen");
            of.leaves(page, &mut acts);
            of.goes_on(&name, &mut self.last, &mut acts);
            self.settles(&name);
        }
        acts
    }

    /// All of them are gone from the disk, and the pages close their connections as they hear of it. What a page says before it does comes to
    /// nothing: it has no turn, no connection and no lock from here on.
    pub fn ends(&mut self) -> Acts<P, O> {
        let mut acts = Vec::new();
        self.ended += 1;
        for page in self.pages() {
            acts.push(Act::Tells(page, Change::Ends));
        }
        for (name, of) in &mut self.all {
            of.holders.clear();
            of.told.clear();
            for of in of.locks.drain(..) {
                acts.extend(of.owed.map(|owed| Act::Answers(owed, Done::Did)));
            }
            match of.is_read {
                // The page did not hear of its turn yet, and has it with what the disk has now.
                true => {
                    self.last += 1;
                    of.turn = self.last;
                }
                false if of.turn != 0 => of.ends_turn(&mut acts),
                false => {}
            }
            of.goes_on(name, &mut self.last, &mut acts);
        }
        acts
    }

    pub fn pages(&self) -> BTreeSet<P> {
        let its = |of: &Database<P, O>| -> Vec<P> {
            let queue = of.queue.iter().map(|of| of.page);
            let all = of.holders.iter().chain(&of.known).copied().chain(queue);
            all.collect()
        };
        self.all.values().flat_map(its).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::databases::Store;
    use apiclient_messages::{Bytes, List};

    type All = Databases<u8, u32>;

    fn name() -> Units {
        Bytes::new(&b"d\0"[..]).expect("short")
    }

    fn list<T, const N: usize>(all: Vec<T>) -> List<T, N> {
        List::new(all).expect("few")
    }

    fn commit(version: u64, stores: &[u32]) -> Commit {
        let store = |number: &u32| Store {
            number: *number,
            head: None,
            next: 0,
            is_cleared: false,
            gone: list(Vec::new()),
            entries: list(Vec::new()),
        };
        Commit {
            version,
            last: 0,
            gone: list(Vec::new()),
            stores: list(stores.iter().map(store).collect()),
        }
    }

    fn comes(all: &mut All, page: u8, owed: u32) -> u32 {
        let does = Does::Comes {
            name: name(),
            reads: true,
        };
        let acts = all.does(page, does, owed);
        match &acts[..] {
            [Act::Reads(of, _, turn)] if *of == owed => {
                let turn = *turn;
                let acts = all.was_read((page, owed), (&name(), turn), Some(commit(1, &[])));
                assert!(matches!(&acts[..], [Act::Answers(_, Done::Turn { .. })]));
                turn
            }
            [] => 0,
            acts => panic!("{acts:?}"),
        }
    }

    fn leaves(all: &mut All, page: u8, turn: u32, holds: bool) -> Acts<u8, u32> {
        let name = name();
        all.does(page, Does::Leaves { name, turn, holds }, 90)
    }

    fn locks(all: &mut All, page: u8, number: u32, stores: &[u32], writes: bool) -> bool {
        let does = Does::Locks {
            name: name(),
            number,
            stores: list(stores.to_vec()),
            writes,
        };
        let acts = all.does(page, does, 50 + number);
        acts == [Act::Answers(50 + number, Done::Did)]
    }

    /// Two pages with a connection each.
    fn two() -> All {
        let mut all = All::default();
        for page in [1, 2] {
            let turn = comes(&mut all, page, page.into());
            leaves(&mut all, page, turn, true);
        }
        all
    }

    #[test]
    fn an_upgrade_waits_for_the_connections_of_other_pages() {
        let mut all = two();
        let turn = comes(&mut all, 1, 3);
        let tells = |turn| Does::Tells {
            name: name(),
            turn,
            old: 1,
            new: 2,
        };
        // Whose turn it is not hears that nobody is there, and changes nothing.
        assert_eq!(
            all.does(2, tells(turn), 4),
            [Act::Answers(4, Done::Told { is_alone: true })]
        );
        let acts = all.does(1, tells(turn), 5);
        assert!(matches!(&acts[..], [Act::Tells(2, Change::Tells { .. })]));
        let heard = Does::Heard {
            name: name(),
            turn,
            holds: true,
        };
        assert_eq!(
            all.does(2, heard, 6),
            [
                Act::Answers(6, Done::Did),
                Act::Answers(5, Done::Told { is_alone: false })
            ]
        );
        let commits = |number| Does::Commits {
            name: name(),
            number,
            commit: commit(2, &[1]),
        };
        // It is not alone yet.
        assert_eq!(all.does(1, commits(0), 7), [Act::Answers(7, Done::Did)]);
        assert_eq!(all.does(1, Does::Waits { name: name(), turn }, 8), []);
        // A third page waits meanwhile.
        assert_eq!(comes(&mut all, 3, 9), 0);
        assert_eq!(
            all.does(2, Does::Closes { name: name() }, 10),
            [
                Act::Answers(10, Done::Did),
                Act::Answers(8, Done::Told { is_alone: true })
            ]
        );
        let Ok([Act::Keeps(kept)]) = <[_; 1]>::try_from(all.does(1, commits(0), 11)) else {
            panic!("it may upgrade");
        };
        // Page 2 has a copy still.
        let acts = all.was_kept(kept, Came::IsKept);
        assert!(matches!(
            &acts[..],
            [
                Act::Tells(2, Change::Commits { .. }),
                Act::Answers(11, Done::Did)
            ]
        ));
        let acts = leaves(&mut all, 1, turn, true);
        assert!(matches!(&acts[..], [_, Act::Reads(9, ..)]));
    }

    #[test]
    fn those_that_write_the_same_store_go_one_behind_another() {
        let mut all = two();
        assert!(locks(&mut all, 1, 1, &[1], true));
        assert!(locks(&mut all, 2, 1, &[2], true));
        assert!(!locks(&mut all, 2, 2, &[1, 3], false));
        // One that asks later waits for that one, not to go before it for ever.
        assert!(!locks(&mut all, 1, 3, &[3], true));
        let commits = |number, store| Does::Commits {
            name: name(),
            number,
            commit: commit(1, &[store]),
        };
        // Not what is no store of the lock, nor by one that waits or that another has.
        for (page, number, store) in [(1, 1, 2), (2, 2, 1), (2, 7, 1)] {
            let acts = all.does(page, commits(number, store), 20);
            assert_eq!(acts, [Act::Answers(20, Done::Did)]);
        }
        let Ok([Act::Keeps(kept)]) = <[_; 1]>::try_from(all.does(1, commits(1, 1), 21)) else {
            panic!("it has the lock");
        };
        let acts = all.was_kept(kept, Came::IsKept);
        assert!(matches!(
            &acts[..],
            [
                Act::Tells(2, _),
                Act::Answers(21, Done::Did),
                Act::Answers(52, Done::Did)
            ]
        ));
        let name = name();
        assert_eq!(
            all.does(2, Does::Unlocks { name, number: 2 }, 22),
            [Act::Answers(22, Done::Did), Act::Answers(53, Done::Did)]
        );
    }

    #[test]
    fn who_waits_for_a_page_that_is_gone_goes_on() {
        let mut all = two();
        assert!(locks(&mut all, 1, 1, &[1], true));
        assert!(!locks(&mut all, 2, 1, &[1], true));
        assert_eq!(all.leaves(1), [Act::Answers(51, Done::Did)]);
        let turn = comes(&mut all, 3, 5);
        let does = Does::Tells {
            name: name(),
            turn,
            old: 1,
            new: 0,
        };
        assert_eq!(all.does(3, does, 6).len(), 1);
        assert_eq!(
            all.leaves(2),
            [Act::Answers(6, Done::Told { is_alone: true })]
        );
        // One whose turn it is, too.
        assert_eq!(comes(&mut all, 4, 7), 0);
        assert!(matches!(&all.leaves(3)[..], [Act::Reads(7, ..)]));
        all.leaves(4);
        assert!(all.is_empty());
    }

    #[test]
    fn nothing_is_kept_of_what_was_before_the_end_of_all() {
        let mut all = two();
        assert!(locks(&mut all, 1, 1, &[1], true));
        assert!(!locks(&mut all, 2, 1, &[1], true));
        let acts = all.ends();
        assert_eq!(
            acts,
            [
                Act::Tells(1, Change::Ends),
                Act::Tells(2, Change::Ends),
                Act::Answers(51, Done::Did)
            ]
        );
        let commits = Does::Commits {
            name: name(),
            number: 1,
            commit: commit(1, &[1]),
        };
        assert_eq!(all.does(1, commits, 3), [Act::Answers(3, Done::Did)]);
    }

    fn commits(version: u64, number: u32, stores: &[u32]) -> Does {
        Does::Commits {
            name: name(),
            number,
            commit: commit(version, stores),
        }
    }

    /// The page that upgrades did not hear of it yet as it says what it made.
    #[test]
    fn nothing_is_kept_of_an_upgrade_that_was_there_at_the_end_of_all() {
        let mut all = All::default();
        comes(&mut all, 1, 1);
        assert_eq!(comes(&mut all, 2, 2), 0);
        // The next has the turn, for which the disk is asked behind what it lost.
        let acts = all.ends();
        assert!(matches!(
            &acts[..],
            [Act::Tells(1, _), Act::Tells(2, _), Act::Reads(2, ..)]
        ));
        let nothing = [Act::Answers(3, Done::Did)];
        assert_eq!(all.does(1, commits(2, 0, &[1]), 3), nothing);
        assert_eq!(leaves(&mut all, 1, 1, true), [Act::Answers(90, Done::Did)]);
        // It has no connection either, so no lock and nothing to change by one.
        assert!(locks(&mut all, 1, 1, &[1], true));
        assert_eq!(all.does(1, commits(2, 1, &[1]), 3), nothing);
    }

    #[test]
    fn what_was_read_or_kept_before_the_end_of_all_is_not_told_behind_it() {
        let mut all = two();
        assert!(locks(&mut all, 1, 1, &[1], true));
        let Ok([Act::Keeps(kept)]) = <[_; 1]>::try_from(all.does(1, commits(1, 1, &[1]), 3)) else {
            panic!("it has the lock");
        };
        let does = Does::Comes {
            name: name(),
            reads: true,
        };
        let [Act::Reads(4, _, turn)] = all.does(3, does, 4)[..] else {
            panic!("its turn comes");
        };
        all.ends();
        assert_eq!(
            all.was_kept(kept, Came::IsKept),
            [Act::Answers(3, Done::Did)]
        );
        let old = Some(commit(1, &[1]));
        let [Act::Reads(4, _, again)] = all.was_read((3, 4), (&name(), turn), old)[..] else {
            panic!("the disk is asked again");
        };
        let acts = all.was_read((3, 4), (&name(), again), Some(commit(0, &[])));
        let found = Some(commit(0, &[]));
        let done = Done::Turn { turn: again, found };
        assert_eq!(acts, [Act::Answers(4, done)]);
        assert!(all.does(3, commits(1, 0, &[1]), 5).len() == 1);
    }
}
