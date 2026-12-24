//! The session history of the person's top-level traversable, kept by the zone (Chromium's NavigationController): HTML §7.4.1.1
//! Session history entries, the current session history step, and the navigable's ongoing navigation (§7.4.2.1 Supporting
//! concepts). No child navigable is tracked, so every used step is an entry's (§7.4.1.4) and a step is its entry's index.
//!
//! Residual. Not covered: the navigations of a page itself and the entries that its scripts make, which the renderer does not
//! state yet. The next diff takes them from its messages. Absence shows as Back that leaves a page whose address its script changed.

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

#[derive(Default)]
pub struct NavigationController {
    /// The entries' addresses, oldest first, and the current one's index: None before the first document.
    entries: Vec<String>,
    current: Option<usize>,
    /// §7.4.2.1's ongoing navigation. A later one replaces it.
    ongoing: Option<(NavigationId, Application)>,
    minted: u64,
}

impl NavigationController {
    /// The person's navigation to `url` begins: §7.4.2.2 Beginning navigation replaces the entry where the address is its own.
    pub fn navigate(&mut self, url: &str) -> NavigationId {
        let replaces = self.current_url().is_none_or(|current| current == url);
        self.begin(if replaces {
            Application::Replace
        } else {
            Application::Push
        })
    }

    /// The reload of the current entry begins; None before the first document.
    pub fn reload(&mut self) -> Option<NavigationId> {
        self.current?;
        Some(self.begin(Application::Reload))
    }

    /// The traversal by `delta` entries begins, with the address it leads to; None where there is no such entry.
    pub fn traverse_by_delta(&mut self, delta: isize) -> Option<(NavigationId, String)> {
        let target = self.current?.checked_add_signed(delta)?;
        let url = self.entries.get(target)?.clone();
        Some((self.begin(Application::Traverse(target)), url))
    }

    fn begin(&mut self, application: Application) -> NavigationId {
        self.minted += 1;
        let id = NavigationId(self.minted);
        self.ongoing = Some((id, application));
        id
    }

    /// Whether `id` is the ongoing navigation, which none replaced or stopped.
    pub fn is_ongoing(&self, id: NavigationId) -> bool {
        self.ongoing.is_some_and(|(ongoing, _)| ongoing == id)
    }

    /// The document of the ongoing navigation becomes the traversable's, at the address `url`.
    pub fn finalize(&mut self, url: &str) {
        let (_, application) = self
            .ongoing
            .take()
            .expect("a document commits for the ongoing navigation");
        let at = match (application, self.current) {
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
            self.entries.push(String::new());
        }
        url.clone_into(&mut self.entries[at]);
        self.current = Some(at);
    }

    /// The person stopped the ongoing navigation.
    pub fn stop(&mut self) {
        self.ongoing = None;
    }

    pub fn is_loading(&self) -> bool {
        self.ongoing.is_some()
    }

    pub fn current_url(&self) -> Option<&str> {
        self.current.map(|current| self.entries[current].as_str())
    }

    pub fn can_go_back(&self) -> bool {
        self.current.is_some_and(|current| current > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        self.current
            .is_some_and(|current| current + 1 < self.entries.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(history: &mut NavigationController, url: &str) {
        history.navigate(url);
        history.finalize(url);
    }

    #[test]
    fn a_navigation_drops_what_lay_ahead() {
        let mut history = NavigationController::default();
        assert_eq!(history.reload(), None);
        for url in ["a:1", "a:2", "a:3", "a:3"] {
            go(&mut history, url);
        }
        assert_eq!(history.entries, ["a:1", "a:2", "a:3"]);
        let (_, url) = history.traverse_by_delta(-2).expect("two entries back");
        history.finalize(&url);
        assert!(!history.can_go_back() && history.can_go_forward());
        assert_eq!(history.traverse_by_delta(-1), None);
        go(&mut history, "a:4");
        assert_eq!(history.entries, ["a:1", "a:4"]);
        assert!(history.can_go_back() && !history.can_go_forward());
    }

    /// A reload that a server leads elsewhere changes its entry, and a stopped or replaced navigation none.
    #[test]
    fn only_the_ongoing_navigation_commits() {
        let mut history = NavigationController::default();
        go(&mut history, "a:1");
        let first = history.navigate("a:2");
        let second = history.reload().expect("a document");
        assert!(!history.is_ongoing(first) && history.is_ongoing(second));
        history.finalize("a:9");
        assert_eq!(history.current_url(), Some("a:9"));
        let third = history.navigate("a:2");
        history.stop();
        assert!(!history.is_ongoing(third) && !history.is_loading());
    }
}
