//! The tabs of a window in their order, which of them stands before the person, and who opened whom, by which it is known where a new one
//! goes and who comes to the front as one is closed: Chromium's TabStripModel (159.0.8154.112), without its groups and pinned tabs.

use std::ops::{Index, IndexMut};

/// Its number is given by `browser_list`, and is its own as long as the session is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TabId(pub(crate) u32);

/// How a tab came to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opened {
    /// The person asked for one, which comes to the front, behind all others.
    ByPerson,
    /// By the tab that this names, in front of the person or behind that.
    ByTab { opener: TabId, is_front: bool },
}

struct Held<T> {
    id: TabId,
    opener: Option<TabId>,
    /// It forgets that as another tab comes to the front: one that the person opened to look something up.
    is_glance: bool,
    tab: T,
}

/// There is always one of them.
pub struct TabStripModel<T> {
    tabs: Vec<Held<T>>,
    active: usize,
}

impl<T> TabStripModel<T> {
    pub fn new(id: TabId, tab: T) -> TabStripModel<T> {
        let first = Held {
            id,
            opener: None,
            is_glance: false,
            tab,
        };
        TabStripModel {
            tabs: vec![first],
            active: 0,
        }
    }

    /// That which stands before the person.
    pub fn active(&self) -> TabId {
        self.tabs[self.active].id
    }

    pub fn ids(&self) -> impl Iterator<Item = TabId> + '_ {
        self.tabs.iter().map(|of| of.id)
    }

    pub fn all(&self) -> impl Iterator<Item = (TabId, &T)> {
        self.tabs.iter().map(|of| (of.id, &of.tab))
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut T> {
        let at = self.place(id)?;
        Some(&mut self.tabs[at].tab)
    }

    pub fn has(&self, id: TabId) -> bool {
        self.place(id).is_some()
    }

    pub fn place(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|of| of.id == id)
    }

    /// AddWebContents and DetermineInsertionIndex.
    pub fn add(&mut self, id: TabId, tab: T, opened: Opened) {
        let (opener, is_front) = match opened {
            Opened::ByPerson => (self.active(), true),
            Opened::ByTab { opener, is_front } => (opener, is_front),
        };
        let at = match (opened, self.place(opener)) {
            (Opened::ByTab { .. }, Some(from)) if is_front => from + 1,
            (Opened::ByTab { .. }, Some(from)) => self.behind_those_of(from),
            _ => self.tabs.len(),
        };
        if is_front {
            self.forget_openers();
        }
        let new = Held {
            id,
            opener: Some(opener).filter(|of| self.place(*of).is_some()),
            is_glance: opened == Opened::ByPerson,
            tab,
        };
        self.tabs.insert(at, new);
        if at <= self.active {
            self.active += 1;
        }
        if is_front {
            self.goes_to(at);
        }
    }

    /// Behind the last of the tabs beside this one that it opened, or that one of these did.
    fn behind_those_of(&self, from: usize) -> usize {
        let mut all = vec![self.tabs[from].id];
        for of in &self.tabs[from + 1..] {
            if !of.opener.is_some_and(|opener| all.contains(&opener)) {
                break;
            }
            all.push(of.id);
        }
        from + all.len()
    }

    fn goes_to(&mut self, at: usize) {
        if at != self.active {
            let was = &mut self.tabs[self.active];
            if was.is_glance {
                (was.opener, was.is_glance) = (None, false);
            }
        }
        self.active = at;
    }

    fn forget_openers(&mut self) {
        self.tabs.iter_mut().for_each(|of| of.opener = None);
    }

    /// The person chose this tab. OnActiveTabChanged: going elsewhere than to one of the same task ends that.
    pub fn select(&mut self, id: TabId) {
        let Some(at) = self.place(id) else {
            return;
        };
        let (old, old_opener) = (self.active(), self.tabs[self.active].opener);
        self.goes_to(at);
        let opener = self.tabs[at].opener;
        if old != id && opener != old_opener && opener != Some(old) && old_opener != Some(id) {
            self.forget_openers();
        }
    }

    /// The one so many beside that before the person, around the ends.
    pub fn beside(&self, by: isize) -> TabId {
        let count = self.tabs.len() as isize;
        self.tabs[(self.active as isize + by).rem_euclid(count) as usize].id
    }

    /// The tab at a place, from 0 on, or the last.
    pub fn at(&self, place: Option<usize>) -> Option<TabId> {
        let place = place.unwrap_or(self.tabs.len() - 1);
        self.tabs.get(place).map(|of| of.id)
    }

    /// The person names an address in this tab, and goes on with something else: TabNavigating. `is_new`: nothing was in it before.
    pub fn navigates(&mut self, id: TabId, is_new: bool) {
        let is_last = self.place(id) == Some(self.tabs.len() - 1);
        if !(is_new && is_last) {
            self.forget_openers();
        }
    }

    /// Puts it at another place among the others.
    pub fn moves(&mut self, id: TabId, to: usize) {
        let Some(at) = self.place(id) else {
            return;
        };
        let active = self.active();
        let own = self.tabs.remove(at);
        self.tabs.insert(to.min(self.tabs.len()), own);
        self.active = self.place(active).expect("it is one of them");
    }

    /// Takes a tab out. None where it is the last one, which stays, or none of them.
    pub fn close(&mut self, id: TabId) -> Option<T> {
        let at = self.place(id).filter(|_| self.tabs.len() > 1)?;
        let next = self.next_of(at);
        let is_active = at == self.active;
        // FixOpeners: whom it opened its own opener has.
        let own = self.tabs.remove(at);
        for of in &mut self.tabs {
            if of.opener == Some(id) {
                of.opener = own.opener.filter(|opener| *opener != of.id);
            }
        }
        if at < self.active {
            self.active -= 1;
        }
        if is_active {
            let next = self.place(next).expect("it is another one");
            // The one that was before the person is no more, so `goes_to` has nothing to look at.
            self.active = next;
        }
        Some(own.tab)
    }

    /// The one before the person, of a window that goes.
    pub fn into_last(mut self) -> T {
        self.tabs.swap_remove(self.active).tab
    }

    /// DetermineNewSelectedIndex: who comes to the front as this one goes.
    fn next_of(&self, at: usize) -> TabId {
        let (left, right) = (&self.tabs[..at], &self.tabs[at + 1..]);
        let near = || right.iter().chain(left.iter().rev());
        let by = |opener: Option<TabId>| {
            let opener = opener?;
            near().find(|of| of.opener == Some(opener))
        };
        let of = &self.tabs[at];
        let opener = || self.tabs.iter().find(|one| Some(one.id) == of.opener);
        let next = by(Some(of.id)).or_else(|| by(of.opener)).or_else(opener);
        let next = next.or_else(|| near().next());
        next.expect("there is another one").id
    }
}

impl<T> Index<TabId> for TabStripModel<T> {
    type Output = T;

    fn index(&self, id: TabId) -> &T {
        let at = self.place(id).expect("a tab that is there");
        &self.tabs[at].tab
    }
}

impl<T> IndexMut<TabId> for TabStripModel<T> {
    fn index_mut(&mut self, id: TabId) -> &mut T {
        let at = self.place(id).expect("a tab that is there");
        &mut self.tabs[at].tab
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Adds one with the next number.
    fn add(of: &mut TabStripModel<&'static str>, name: &'static str, opened: Opened) -> TabId {
        let id = TabId(COUNT.fetch_add(1, Ordering::Relaxed));
        of.add(id, name, opened);
        id
    }

    static COUNT: AtomicU32 = AtomicU32::new(1);

    fn names(of: &TabStripModel<&'static str>) -> String {
        let active = of.active();
        let name = |(id, name): (TabId, &&str)| match id == active {
            true => format!("[{name}]"),
            false => (*name).to_owned(),
        };
        of.all().map(name).collect::<Vec<_>>().join(" ")
    }

    fn behind(opener: TabId) -> Opened {
        Opened::ByTab {
            opener,
            is_front: false,
        }
    }

    fn before(opener: TabId) -> Opened {
        Opened::ByTab {
            opener,
            is_front: true,
        }
    }

    /// TabStripModelTest.TestInsertionIndexDetermination and TestSelectOnClose.
    #[test]
    fn a_tab_that_another_opened_stands_behind_it() {
        let mut all = TabStripModel::new(TabId(0), "page");
        let page = all.active();
        add(&mut all, "other", Opened::ByPerson);
        all.select(page);
        add(&mut all, "a", behind(page));
        let b = add(&mut all, "b", behind(page));
        add(&mut all, "of b", behind(b));
        add(&mut all, "c", behind(page));
        assert_eq!(names(&all), "[page] a b of b c other");
        add(&mut all, "front", before(page));
        assert_eq!(names(&all), "page [front] a b of b c other");
        // The front one closed, its opener comes again.
        all.close(all.active());
        assert_eq!(names(&all), "[page] a b of b c other");
    }

    #[test]
    fn those_that_one_opened_come_before_it_comes_again() {
        let mut all = TabStripModel::new(TabId(0), "page");
        let page = all.active();
        add(&mut all, "other", Opened::ByPerson);
        all.select(page);
        let a = add(&mut all, "a", behind(page));
        add(&mut all, "b", behind(page));
        add(&mut all, "c", behind(page));
        all.select(a);
        all.close(a);
        assert_eq!(names(&all), "page [b] c other");
        let active = all.active();
        all.close(active);
        assert_eq!(names(&all), "page [c] other");
        all.close(all.active());
        assert_eq!(names(&all), "[page] other");
        // One closed behind the person changes nothing before them.
        let other = all.at(None).expect("the last");
        all.close(other);
        assert_eq!(all.close(page), None);
        assert_eq!(names(&all), "[page]");
    }

    /// TabStripModelTest.AddWebContents_NewTabAtEndOfStripInheritsOpener: a look at something else, and back.
    #[test]
    fn a_tab_of_the_persons_goes_back_to_where_they_were() {
        let mut all = TabStripModel::new(TabId(0), "a");
        let a = all.active();
        add(&mut all, "b", Opened::ByPerson);
        add(&mut all, "c", Opened::ByPerson);
        all.select(a);
        let new = add(&mut all, "new", Opened::ByPerson);
        all.navigates(new, true);
        all.close(new);
        assert_eq!(names(&all), "[a] b c");
        // Once they were elsewhere, the next one beside it comes.
        let new = add(&mut all, "new", Opened::ByPerson);
        let b = all.at(Some(1)).expect("the second");
        all.select(b);
        all.select(new);
        all.close(new);
        assert_eq!(names(&all), "a b [c]");
        assert_eq!(all.beside(1), a);
        assert_eq!(all.beside(-1), b);
    }

    #[test]
    fn a_tab_that_is_moved_stays_before_the_person() {
        let mut all = TabStripModel::new(TabId(0), "a");
        let a = all.active();
        let b = add(&mut all, "b", Opened::ByPerson);
        add(&mut all, "c", Opened::ByPerson);
        all.moves(a, 9);
        assert_eq!(names(&all), "b [c] a");
        all.select(b);
        all.moves(b, 1);
        assert_eq!(names(&all), "c [b] a");
    }
}
