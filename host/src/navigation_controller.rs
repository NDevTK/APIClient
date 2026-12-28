//! The session history of the person's top-level traversable, kept by the zone (Chromium's NavigationController): HTML §7.4.1.1
//! Session history entries, the current session history step, and the navigable's ongoing navigation (§7.4.2.1 Supporting
//! concepts). No child navigable is tracked, so every used step is an entry's (§7.4.1.4) and a step is its entry's index.
//!
//! Residual. Not covered: an entry of the page that the person has before them, which is loaded again where Chrome tells its
//! document of it (`popstate`). The next diff has the renderer take the person's acts, this one first. Absence shows as Back in an
//! application of one page that asks its server for the document again.

use std::sync::Arc;

use apiclient_messages::visit::NavigationType;
use apiclient_net::MAX_URL_CHARS;

use crate::fetch::DocumentRecord;
use crate::visit::Form;

/// How many entries there are at the most: blink::kMaxSessionHistoryEntries.
const MOST: usize = 50;

/// How many bytes the states of all of them have. Chrome 159 has no such bound; what a page says of itself is kept in the zone here, so the
/// oldest have none where there would be more: who goes back to one of these finds `history.state` null, as a restored session does.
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

/// §7.4.1.1 "session history entry", with what of its "document state" asks for the document again.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub address: String,
    /// What the document called itself last.
    pub title: String,
    /// The person typed the address.
    pub is_typed: bool,
    /// It is there to show an attack, which nothing keeps beyond the session.
    pub is_attack: bool,
    /// The "classic history API state" as the page's renderer serialized it, empty for null.
    pub state: Vec<u8>,
    /// The document that asked for this one, as it was then: its "initiator origin" and "request referrer". None for one that the
    /// person named.
    pub by: Option<DocumentRecord>,
    /// The form whose body the document came of, which a reload sends again.
    pub form: Option<Arc<Form>>,
    /// The navigation that brought the document that stood here last: its other entries have the same.
    pub document: Option<NavigationId>,
}

/// How a page came to another entry of its own document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Within {
    Pushed,
    Replaced,
    Went(i32),
}

#[derive(Clone, Copy)]
struct Ongoing {
    id: NavigationId,
    application: Application,
    is_person: bool,
}

#[derive(Default)]
pub struct NavigationController {
    /// Oldest first, and the current one's index: None before the first document.
    entries: Vec<Entry>,
    current: Option<usize>,
    /// §7.4.2.1's ongoing navigation. A later one replaces it.
    ongoing: Option<Ongoing>,
    minted: u64,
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

    /// The current entry of a tab that was closed begins to load as a traversal does. The documents that its entries had are gone.
    pub fn again(&mut self) -> Option<(NavigationId, Entry)> {
        self.entries.iter_mut().for_each(|of| of.document = None);
        let current = self.current?;
        let entry = self.entries[current].clone();
        Some((self.begin(Application::Traverse(current), true), entry))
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

    /// Whether the entry so many from the current one is of the same document, which then goes there without a load: §7.4.4.3 "apply
    /// the history step". A navigation that is under way is replaced by one of its own kind.
    pub fn is_within(&self, delta: i32) -> bool {
        let of = |at: usize| self.entries[at].document;
        let target = self.at(delta).map(of);
        self.ongoing.is_none() && target.is_some() && target == self.current.map(of)
    }

    /// The index of the entry so many from the current one.
    fn at(&self, delta: i32) -> Option<usize> {
        let target = self.current?.checked_add_signed(delta as isize)?;
        (target < self.entries.len()).then_some(target)
    }

    fn begin(&mut self, application: Application, is_person: bool) -> NavigationId {
        self.minted += 1;
        let id = NavigationId(self.minted);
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

    /// The document of the ongoing navigation becomes the traversable's, at this entry.
    pub fn finalize(&mut self, mut entry: Entry) {
        let of = self.ongoing.take();
        let of = of.expect("a document commits for the ongoing navigation");
        entry.document = Some(of.id);
        let at = match (of.application, self.current) {
            (Application::Push, Some(current)) => {
                self.entries.truncate(current + 1);
                current + 1
            }
            (Application::Push | Application::Replace, None) => 0,
            (Application::Replace | Application::Reload, Some(current)) => current,
            (Application::Traverse(target), _) => target,
            (Application::Reload, None) => unreachable!("only a document is reloaded"),
        };
        if at == self.entries.len() {
            self.entries.push(entry);
        } else {
            self.entries[at] = entry;
        }
        self.current = Some(at);
        self.prunes();
    }

    /// Lets go of what is more than the zone keeps, the oldest first: PruneOldestSkippableEntryIfFull.
    fn prunes(&mut self) {
        let over = self.entries.len().saturating_sub(MOST);
        self.entries.drain(..over);
        // The current one is the last where one was added.
        self.current = self.current.map(|at| at - over);
        self.ongoing = self.ongoing.and_then(|of| match of.application {
            Application::Traverse(target) => Some(Ongoing {
                application: Application::Traverse(target.checked_sub(over)?),
                ..of
            }),
            _ => Some(of),
        });
        let mut size = 0;
        let last_first = self.entries.iter_mut().rev();
        for entry in last_first {
            size += entry.state.len();
            if size > STATES {
                entry.state = Vec::new();
            }
        }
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
                self.entries.truncate(current + 1);
                let entry = self.entries[current].clone();
                self.entries.push(entry);
                // What was under way led to an entry that is gone.
                self.ongoing = self.ongoing.filter(|of| match of.application {
                    Application::Traverse(target) => target <= current,
                    _ => true,
                });
                Some(current + 1)
            }
            Within::Replaced => Some(current),
            Within::Went(delta) => self.at(delta),
        };
        let Some(at) = at else {
            return false;
        };
        let entry = &mut self.entries[at];
        (entry.address, entry.state) = (address, state);
        self.current = Some(at);
        self.prunes();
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
        NavigationController {
            entries,
            current: Some(current),
            ..NavigationController::default()
        }
    }

    /// How many entries are before the current one and behind it.
    pub fn around(&self) -> (usize, usize) {
        let before = self.current.unwrap_or(0);
        (before, self.entries.len().saturating_sub(before + 1))
    }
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

    #[test]
    fn a_page_has_only_so_many_entries() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        go(&mut history, "a:2");
        for i in 0..100 {
            let state = vec![0; if i < 90 { 0 } else { 10 << 20 }];
            assert!(history.stands(format!("a:2#{i}"), state, Within::Pushed));
        }
        assert_eq!(history.around(), (49, 0));
        assert_eq!(history.current_url(), Some("a:2#99"));
        let (all, _) = history.entries().expect("it has some");
        let states = all.iter().filter(|of| !of.state.is_empty());
        assert_eq!((states.count(), all[49].state.len()), (6, 10 << 20));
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
