//! The windows that the person has, each with its tabs, in the order that they used them: Chromium's BrowserList and its Browser. A tab is one of
//! exactly one of them, and keeps its number where it goes to another.

use std::ops::{Index, IndexMut};

use crate::tab_strip_model::{Opened, TabId, TabStripModel};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct BrowserId(u32);

/// There is always one of them.
pub struct BrowserList<T> {
    /// The one that the person used last is the last.
    all: Vec<(BrowserId, TabStripModel<T>)>,
    /// How many windows and how many tabs there were.
    windows: u32,
    tabs: u32,
}

impl<T> BrowserList<T> {
    pub fn new(tab: T) -> BrowserList<T> {
        let mut own = BrowserList {
            all: Vec::new(),
            windows: 0,
            tabs: 0,
        };
        own.opens(tab);
        own
    }

    fn next_tab(&mut self) -> TabId {
        self.tabs += 1;
        TabId(self.tabs)
    }

    /// Another window, in front of the others, with this tab in it.
    pub fn opens(&mut self, tab: T) -> (BrowserId, TabId) {
        let id = self.next_tab();
        (self.puts(id, tab), id)
    }

    fn puts(&mut self, id: TabId, tab: T) -> BrowserId {
        self.windows += 1;
        let own = BrowserId(self.windows);
        self.all.push((own, TabStripModel::new(id, tab)));
        own
    }

    /// Takes a tab out of its window into this one, to a place among those there or, for none, into one of its own in front of the others. Gives
    /// the window that it was in, and the one that it is in now. None where nothing goes: that is its window already, or it is alone in it and
    /// has no other to go to.
    pub fn moves(
        &mut self,
        tab: TabId,
        to: Option<(BrowserId, usize)>,
    ) -> Option<(BrowserId, BrowserId)> {
        let from = self.of(tab)?;
        if to.is_some_and(|(to, _)| to == from) {
            return None;
        }
        let own = match (self.strip_mut(from).close(tab), to) {
            (Some(own), _) => own,
            (None, None) => return None,
            (None, Some(_)) => self.closes(from)?.into_last(),
        };
        let now = match to {
            Some((to, place)) => {
                let strip = self.strip_mut(to);
                strip.add(tab, own, Opened::ByPerson);
                strip.moves(tab, place);
                to
            }
            None => self.puts(tab, own),
        };
        Some((from, now))
    }

    /// The window that the person used last.
    pub fn front(&self) -> BrowserId {
        self.all.last().expect("there is always one").0
    }

    pub fn is_only(&self) -> bool {
        self.all.len() == 1
    }

    pub fn ids(&self) -> Vec<BrowserId> {
        self.all.iter().map(|of| of.0).collect()
    }

    /// The person goes on in this window.
    pub fn uses(&mut self, id: BrowserId) {
        if let Some(at) = self.all.iter().position(|of| of.0 == id) {
            let own = self.all.remove(at);
            self.all.push(own);
        }
    }

    /// Takes a window out with its tabs. None where it is the last one, which stays, or none of them.
    pub fn closes(&mut self, id: BrowserId) -> Option<TabStripModel<T>> {
        let at = self.all.iter().position(|of| of.0 == id);
        let at = at.filter(|_| !self.is_only())?;
        Some(self.all.remove(at).1)
    }

    pub fn strip(&self, id: BrowserId) -> &TabStripModel<T> {
        let own = self.all.iter().find(|of| of.0 == id);
        &own.expect("a window that is there").1
    }

    pub fn strip_mut(&mut self, id: BrowserId) -> &mut TabStripModel<T> {
        let own = self.all.iter_mut().find(|of| of.0 == id);
        &mut own.expect("a window that is there").1
    }

    /// The tab that stands before the person in this window.
    pub fn active(&self, id: BrowserId) -> TabId {
        self.strip(id).active()
    }

    /// The window that has the tab.
    pub fn of(&self, tab: TabId) -> Option<BrowserId> {
        let own = self.all.iter().find(|(_, strip)| strip.has(tab));
        own.map(|of| of.0)
    }

    /// Whether the tab stands before the person in its window.
    pub fn is_active(&self, tab: TabId) -> bool {
        self.all.iter().any(|(_, strip)| strip.active() == tab)
    }

    /// Puts a new tab into a window.
    pub fn adds(&mut self, id: BrowserId, tab: T, opened: Opened) -> TabId {
        let new = self.next_tab();
        self.strip_mut(id).add(new, tab, opened);
        new
    }

    /// The tabs of all windows.
    pub fn all(&self) -> impl Iterator<Item = (TabId, &T)> {
        self.all.iter().flat_map(|(_, strip)| strip.all())
    }

    pub fn tabs(&self) -> Vec<TabId> {
        self.all().map(|(id, _)| id).collect()
    }

    pub fn get_mut(&mut self, tab: TabId) -> Option<&mut T> {
        let mut all = self.all.iter_mut();
        all.find_map(|(_, strip)| strip.get_mut(tab))
    }
}

impl<T> Index<TabId> for BrowserList<T> {
    type Output = T;

    fn index(&self, tab: TabId) -> &T {
        let own = self.all.iter().find(|(_, strip)| strip.has(tab));
        &own.expect("a tab that is there").1[tab]
    }
}

impl<T> IndexMut<TabId> for BrowserList<T> {
    fn index_mut(&mut self, tab: TabId) -> &mut T {
        self.get_mut(tab).expect("a tab that is there")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_found_in_its_window_and_the_last_window_stays() {
        let mut all = BrowserList::new("a");
        let first = all.front();
        let a = all.active(first);
        let b = all.adds(first, "b", Opened::ByPerson);
        let (second, c) = all.opens("c");
        assert_eq!(
            [a, b, c].map(|tab| all.of(tab)),
            [Some(first), Some(first), Some(second)]
        );
        assert_eq!([a, b, c].map(|tab| all.is_active(tab)), [false, true, true]);
        assert_eq!(
            (all.front(), all[c], all.tabs()),
            (second, "c", vec![a, b, c])
        );
        all.uses(first);
        assert_eq!(all.front(), first);
        let gone = all.closes(first).expect("it is not the last");
        assert_eq!(
            gone.all().map(|(_, name)| *name).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!((all.front(), all.of(a)), (second, None));
        assert!(all.closes(second).is_none() && all.is_only());
        // A tab keeps its number where it goes.
        let d = all.adds(second, "d", Opened::ByPerson);
        let (_, third) = all.moves(d, None).expect("it has one beside it");
        assert_eq!(
            (all.of(d), all.active(third), all[d]),
            (Some(third), d, "d")
        );
        assert!(all.moves(d, None).is_none() && all.moves(d, Some((third, 0))).is_none());
        assert_eq!(all.moves(d, Some((second, 0))), Some((third, second)));
        assert_eq!((all.tabs(), all.is_only()), (vec![d, c], true));
        // No number comes again.
        assert!(all.adds(second, "d", Opened::ByPerson) > c);
    }
}
