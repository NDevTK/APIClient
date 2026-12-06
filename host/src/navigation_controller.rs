//! The session history of the person's top-level traversable, kept by the zone (Chromium's NavigationController):
//! HTML §7.4.1.1 Session history entries, the current session history step, and the navigable's ongoing
//! navigation (§7.4.2.1 Supporting concepts). Each document the person's navigations seat runs in an engine
//! instance of its own, so the traversable's entries live here. No child navigable is tracked, so every used step
//! is an entry's (§7.4.1.4) and a step is its entry's index. Before the first navigation the one entry is the
//! initial about:blank document's, which that navigation replaces; `entries` is empty then.
//!
//! Named residual. Not covered: same-document entries (§7.4.4 URL and history update steps, §7.4.2.3.3 navigate
//! to a fragment) and the page's own cross-document navigations of the traversable; every entry is the person's
//! navigation with a document state of its own, so every traversal is cross-document. Next diff builds the
//! presented instance stating its applied history steps to the zone, and a traversal between entries of one
//! document state handed to that instance's §7.4.3 traverse the history by a delta. How its absence would show:
//! Back after a `pushState` or a fragment link leaving the document.

/// A navigation of the traversable (§7.4.2.1's navigation ID), which the zone mints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavigationId(u64);

/// How a navigation's document becomes the traversable's: §7.4.2.3.1 finalize a cross-document navigation's
/// history handling (`Push`, `Replace`), §7.4.3's apply the reload history step (`Reload`), or apply the traverse
/// history step to the entry at a step (`Traverse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Application {
    Push,
    Replace,
    Reload,
    Traverse(usize),
}

/// A session history entry (§7.4.1.1): its URL, and its document state (§7.4.1.2) by the zone's identity for it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    url: String,
    document_state: u64,
}

pub struct NavigationController {
    entries: Vec<Entry>,
    /// The current session history step; None while the initial about:blank entry is current.
    current: Option<usize>,
    /// The ongoing navigation and how its document will be applied.
    ongoing: Option<(NavigationId, Application)>,
    minted: u64,
}

impl NavigationController {
    pub fn new() -> NavigationController {
        NavigationController {
            entries: Vec::new(),
            current: None,
            ongoing: None,
            minted: 0,
        }
    }

    /// The person's navigation to `url` from the browser UI begun (§7.4.2.2 navigate, userInvolvement "browser
    /// UI"), superseding any ongoing one: its history handling is "replace" where `url` is the active document's,
    /// or the initial about:blank document is active, and "push" otherwise (step 13's "auto" arm).
    pub fn navigate(&mut self, url: &str) -> NavigationId {
        let replace = self.current.is_none_or(|c| self.entries[c].url == url);
        self.begin(if replace {
            Application::Replace
        } else {
            Application::Push
        })
    }

    /// The person's reload begun (§7.4.3 reload, from the browser UI): the active entry's document repopulated.
    pub fn reload(&mut self) -> NavigationId {
        assert!(
            self.current.is_some(),
            "a reload of the traversable before its first document"
        );
        self.begin(Application::Reload)
    }

    /// §7.4.3 traverse the history by a delta, from the browser UI: the entry `delta` steps from the current one,
    /// its URL, and the navigation that repopulates its document; None where no entry is there ("abort these
    /// steps"). The zone keeps no document of an entry that is not active (no back/forward cache), so §7.4.6.1's
    /// apply the history step always populates the target's document (§7.4.5).
    pub fn traverse_by_delta(&mut self, delta: isize) -> Option<(NavigationId, String)> {
        assert!(delta != 0, "a traversal by a zero delta, which is a reload");
        let target = self.current?.checked_add_signed(delta)?;
        let url = self.entries.get(target)?.url.clone();
        Some((self.begin(Application::Traverse(target)), url))
    }

    fn begin(&mut self, application: Application) -> NavigationId {
        self.minted += 1;
        let id = NavigationId(self.minted);
        self.ongoing = Some((id, application));
        id
    }

    /// Whether `id` is still the ongoing navigation: one a later navigation or traversal superseded is aborted
    /// (§7.4.2.5 Aborting navigation), and its response makes no document of the traversable.
    pub fn is_ongoing(&self, id: NavigationId) -> bool {
        self.ongoing.is_some_and(|(o, _)| o == id)
    }

    /// The ongoing navigation `id`'s document, at `url` (its response's URL), made the traversable's active one:
    /// §7.4.2.3.1 finalize a cross-document navigation for a push or a replace, which clears the forward session
    /// history (§7.4.1.4) before appending, and for a reload or a traversal the target entry's URL set to the
    /// response's, as §7.4.5's redirects set it.
    pub fn finalize(&mut self, id: NavigationId, url: &str) {
        let Some((ongoing, application)) = self.ongoing.take() else {
            panic!("a navigation finalized with none ongoing");
        };
        assert_eq!(ongoing, id, "a superseded navigation was finalized");
        self.minted += 1;
        let fresh = Entry {
            url: url.to_owned(),
            document_state: self.minted,
        };
        let step = match (application, self.current) {
            (Application::Replace, Some(c)) => {
                self.entries[c] = fresh;
                c
            }
            (Application::Push, Some(c)) => {
                self.entries.truncate(c + 1);
                self.entries.push(fresh);
                c + 1
            }
            (Application::Push | Application::Replace, None) => {
                debug_assert!(self.entries.is_empty(), "entries before the first document");
                self.entries.push(fresh);
                0
            }
            (Application::Reload, Some(c)) => {
                self.entries[c].url = url.to_owned();
                c
            }
            (Application::Traverse(t), Some(_)) => {
                self.entries[t].url = url.to_owned();
                t
            }
            (Application::Reload | Application::Traverse(_), None) => {
                unreachable!("reload and traverse begin only with an active entry")
            }
        };
        self.current = Some(step);
    }

    /// Whether an entry precedes the current one, which the chrome's back button shows.
    pub fn can_go_back(&self) -> bool {
        self.current.is_some_and(|c| c > 0)
    }

    /// Whether an entry follows the current one, which the chrome's forward button shows.
    pub fn can_go_forward(&self) -> bool {
        self.current.is_some_and(|c| c + 1 < self.entries.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(h: &mut NavigationController, url: &str) {
        let id = h.navigate(url);
        h.finalize(id, url);
    }

    fn urls(h: &NavigationController) -> Vec<&str> {
        h.entries.iter().map(|e| e.url.as_str()).collect()
    }

    #[test]
    fn push_replace_and_the_forward_history() {
        let mut h = NavigationController::new();
        assert!(!h.can_go_back() && !h.can_go_forward());
        go(&mut h, "https://a.test/");
        go(&mut h, "https://b.test/");
        go(&mut h, "https://c.test/");
        assert_eq!(
            urls(&h),
            ["https://a.test/", "https://b.test/", "https://c.test/"]
        );
        assert!(h.can_go_back() && !h.can_go_forward());
        // The active document's own URL navigates as a replace, keeping the history's length.
        go(&mut h, "https://c.test/");
        assert_eq!(h.entries.len(), 3);
        let (id, url) = h.traverse_by_delta(-2).expect("two entries precede");
        assert_eq!(url, "https://a.test/");
        h.finalize(id, &url);
        assert!(!h.can_go_back() && h.can_go_forward());
        assert!(h.traverse_by_delta(-1).is_none());
        // A push from the first entry clears the two after it.
        go(&mut h, "https://d.test/");
        assert_eq!(urls(&h), ["https://a.test/", "https://d.test/"]);
        assert!(!h.can_go_forward());
    }

    #[test]
    fn a_later_navigation_aborts_the_ongoing_one() {
        let mut h = NavigationController::new();
        go(&mut h, "https://a.test/");
        go(&mut h, "https://b.test/");
        let typed = h.navigate("https://c.test/");
        let (back, _) = h.traverse_by_delta(-1).expect("one entry precedes");
        assert!(!h.is_ongoing(typed) && h.is_ongoing(back));
        // A redirect during the traversal's population sets the entry's URL.
        h.finalize(back, "https://a.test/home");
        assert_eq!(urls(&h), ["https://a.test/home", "https://b.test/"]);
        let r = h.reload();
        h.finalize(r, "https://a.test/home");
        assert_eq!(h.current, Some(0));
    }
}
