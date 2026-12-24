//! The session history of the person's top-level traversable, kept by the zone (Chromium's NavigationController):
//! HTML §7.4.1.1 Session history entries, the current session history step, and the navigable's ongoing
//! navigation (§7.4.2.1 Supporting concepts). Each document the person's navigations seat runs in an engine
//! instance of its own, so the traversable's entries live here; the presented instance states the history steps
//! its document applies (§7.4.4, §7.4.2.3.3, §7.4.3), which add or select entries of its own document state.
//! No child navigable is tracked, so every used step is an entry's (§7.4.1.4) and a step is its entry's index.
//! Before the first navigation the one entry is the initial about:blank document's, which that navigation
//! replaces; `entries` is empty then.
//!
//! Named residual. Not covered: entries the active document's instance does not hold (its document state's entries
//! from before a traversal or reload repopulated it). Next diff hands an instance its document state's entries when it
//! is seated. How its absence would show: Back to such an entry loading the document anew where Chrome fires `popstate`.

use crate::fetch::DocumentRecord;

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

/// A history step the active document applied (§7.4.6.1's NavigationType): a same-document push or replace
/// (§7.4.2.3.3 finalize a same-document navigation), or a traversal between its own entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    Push,
    Replace,
    Traverse,
}

/// What traversing the history by a delta asks (§7.4.3): the active document's instance to traverse its own
/// entries, or a navigation that populates the target entry's document (§7.4.5), none being kept (no back/forward
/// cache).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Traversal {
    SameDocument(i32),
    CrossDocument(NavigationId, String),
}

/// Who a session history entry's document was asked for by, of its document state (§7.4.1.2): its request referrer, as
/// Referrer Policy left it, and the document that initiated the navigation, None for the person. Chrome 159.0.8154.112
/// asks for the entry again as that request was: a reload or Back to a page a cross-site link led to sends the
/// referrer it was sent, `Sec-Fetch-Site: cross-site`, and no `SameSite=Strict` cookie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub referrer: String,
    pub initiator: Option<DocumentRecord>,
}

/// A session history entry (§7.4.1.1): its URL, and its document state (§7.4.1.2) by the zone's identity for it, with
/// that state's source.
/// Named residual. Not covered: the state's POST resource, which a navigation to the entry sends again. Next diff keeps
/// its body and type here, and asks the person before they are sent. Absence shows as: Back to a page a form's POST made
/// asking for its address with GET, where Chrome asks to confirm the form's resubmission.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    url: String,
    document_state: u64,
    source: Source,
    /// Its scroll restoration mode, scroll position and serialized state, as its document's instance stated them last
    /// (`history.entry`): text the zone hands to the next document at the entry and does not read.
    kept: Option<String>,
}

impl Entry {
    /// The entry's document was populated again, from `url`, its response's. Another origin's is handed nothing the
    /// first one's stated.
    fn moved(&mut self, url: &str) {
        let origin = |u: &str| url::Url::parse(u, None).map(|u| u.origin());
        let same = origin(url).zip(origin(&self.url));
        if !same.is_some_and(|(a, b)| a.is_same(&b)) {
            self.kept = None;
        }
        url.clone_into(&mut self.url);
    }
}

pub struct NavigationController {
    entries: Vec<Entry>,
    /// The current session history step; None while the initial about:blank entry is current.
    current: Option<usize>,
    /// The steps whose entries the active document's instance holds, a run its own history steps stay inside;
    /// empty once that instance no longer presents the document.
    held: std::ops::Range<usize>,
    /// Those of the document an ongoing navigation of the person's leaves, which has it still if the navigation is
    /// stopped.
    kept: std::ops::Range<usize>,
    /// The ongoing navigation and how its document will be applied.
    ongoing: Option<(NavigationId, Application)>,
    minted: u64,
}

impl NavigationController {
    pub fn new() -> NavigationController {
        NavigationController {
            entries: Vec::new(),
            current: None,
            held: 0..0,
            kept: 0..0,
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

    /// Whether `url` is a fragment navigation of the active document (§7.4.2.2 navigate step 16): its entry's URL but for
    /// the fragment, and a fragment. Chrome 159.0.8154.112 asks no request for one typed, the entry's own URL included,
    /// and loads an address typed without a fragment.
    /// Named residual. Not covered: one entered while a cross-document navigation is ongoing, which Chrome navigates to
    /// in the document it still shows. Next diff aborts the ongoing one (§7.4.2.5). Its absence shows as that address
    /// loading its document anew.
    pub fn is_fragment(&self, url: &str) -> bool {
        let bare = |u: &str| {
            let mut u = url::Url::parse(u, None)?;
            u.set_fragment(None);
            Some(u)
        };
        let Some(current) = self.current.filter(|_| self.ongoing.is_none()) else {
            return false;
        };
        self.held.contains(&current)
            && url.contains('#')
            && bare(url).is_some_and(|u| bare(&self.entries[current].url) == Some(u))
    }

    /// The person's reload begun (§7.4.3 reload, from the browser UI): the active entry's document repopulated.
    pub fn reload(&mut self) -> NavigationId {
        assert!(
            self.current.is_some(),
            "a reload of the traversable before its first document"
        );
        self.begin(Application::Reload)
    }

    /// §7.4.3 traverse the history by a delta, from the browser UI; None where no entry is there ("abort these
    /// steps"). An entry the active document's instance holds is that document's to traverse to; any other is
    /// reached by a navigation to its URL.
    pub fn traverse_by_delta(&mut self, delta: i32) -> Option<Traversal> {
        assert!(delta != 0, "a traversal by a zero delta, which is a reload");
        let target = self
            .current?
            .checked_add_signed(isize::try_from(delta).ok()?)?;
        let url = self.entries.get(target)?.url.clone();
        if self.held.contains(&target) {
            return Some(Traversal::SameDocument(delta));
        }
        let id = self.begin(Application::Traverse(target));
        Some(Traversal::CrossDocument(id, url))
    }

    fn begin(&mut self, application: Application) -> NavigationId {
        self.minted += 1;
        let id = NavigationId(self.minted);
        self.ongoing = Some((id, application));
        id
    }

    /// The source of the request the ongoing navigation `id` sends: its entry's for a reload or a traversal, and the
    /// person alone for an address they typed.
    pub fn source(&self, id: NavigationId) -> Source {
        let entry = match self.ongoing {
            Some((o, Application::Reload)) if o == id => self.current,
            Some((o, Application::Traverse(t))) if o == id => Some(t),
            _ => None,
        };
        entry.map_or_else(Source::default, |e| self.entries[e].source.clone())
    }

    /// Whether `id` is still the ongoing navigation: one a later navigation or traversal superseded is aborted
    /// (§7.4.2.5 Aborting navigation), and its response makes no document of the traversable.
    pub fn is_ongoing(&self, id: NavigationId) -> bool {
        self.ongoing.is_some_and(|(o, _)| o == id)
    }

    /// The ongoing navigation `id`'s document, at `url` (its response's URL), made the traversable's active one:
    /// §7.4.2.3.1 finalize a cross-document navigation for a push or a replace, which clears the forward session
    /// history (§7.4.1.4) before appending, and for a reload or a traversal the target entry's URL set to the
    /// response's, as §7.4.5's redirects set it. The new document's instance holds that one entry.
    pub fn finalize(&mut self, id: NavigationId, url: &str) {
        let Some((ongoing, application)) = self.ongoing.take() else {
            panic!("a navigation finalized with none ongoing");
        };
        assert_eq!(ongoing, id, "a superseded navigation was finalized");
        self.apply(application, url, None);
    }

    /// A navigation of the page's own, asked for by `source`, made a document at `url` the traversable's active one, as
    /// `finalize` does the person's; an ongoing one of theirs goes on.
    pub fn loaded(
        &mut self,
        handling: Application,
        url: &str,
        source: Source,
    ) -> Result<(), String> {
        if self.current.is_none() || matches!(handling, Application::Traverse(_)) {
            return Err(format!(
                "a {handling:?} of a traversable's document that has none"
            ));
        }
        self.apply(handling, url, Some(source));
        Ok(())
    }

    /// `source` is None for the person's navigation, which leaves its entry the one it has.
    fn apply(&mut self, application: Application, url: &str, source: Option<Source>) {
        self.minted += 1;
        let fresh = Entry {
            url: url.to_owned(),
            document_state: self.minted,
            source: source.clone().unwrap_or_default(),
            kept: None,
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
                self.entries[c].moved(url);
                if let Some(source) = source {
                    self.entries[c].source = source;
                }
                c
            }
            (Application::Traverse(t), Some(_)) => {
                self.entries[t].moved(url);
                t
            }
            (Application::Reload | Application::Traverse(_), None) => {
                unreachable!("reload and traverse begin only with an active entry")
            }
        };
        self.current = Some(step);
        self.held = step..step + 1;
        self.kept = 0..0;
    }

    /// The active document's instance is gone, so none of its entries can be traversed to in it.
    pub fn document_gone(&mut self) {
        self.held = 0..0;
        self.kept = 0..0;
    }

    /// The person's navigation away from the active document has begun its fetch: until it is stopped, no entry is
    /// that document's to traverse to.
    pub fn document_left(&mut self) {
        if !self.held.is_empty() {
            self.kept = std::mem::take(&mut self.held);
        }
    }

    /// The person's ongoing navigation, if any, aborted (§7.4.2.5): the active document stays, with its entries.
    pub fn stop(&mut self) {
        self.ongoing = None;
        if !self.kept.is_empty() {
            self.held = std::mem::take(&mut self.kept);
        }
    }

    /// A history step the active document's instance states it applied, `delta` steps from the current one, to an
    /// entry at `url`: a push appends an entry of its document state after clearing the forward history
    /// (§7.4.2.3.3 finalize a same-document navigation), a replace sets the current entry's URL, and a traversal
    /// selects an entry it holds. The instance is untrusted, so a step the zone's own record refutes is refused:
    /// a URL its document cannot be rewritten to (§7.2.5 The History interface), or an entry it does not hold.
    pub fn applied(&mut self, step: Applied, delta: i64, url: &str) -> Result<(), String> {
        let Some(c) = self.current.filter(|c| self.held.contains(c)) else {
            return Err("a history step from an instance holding no entry".to_owned());
        };
        let rewritable = |from: &str| can_have_url_rewritten(from, url);
        match step {
            Applied::Push if delta == 1 && rewritable(&self.entries[c].url) => {
                let Entry {
                    document_state,
                    source,
                    ..
                } = self.entries[c].clone();
                self.entries.truncate(c + 1);
                self.entries.push(Entry {
                    url: url.to_owned(),
                    document_state,
                    source,
                    kept: None,
                });
                self.current = Some(c + 1);
                self.held = self.held.start..c + 2;
            }
            Applied::Replace if delta == 0 && rewritable(&self.entries[c].url) => {
                self.entries[c].url = url.to_owned();
            }
            Applied::Traverse => {
                let target = isize::try_from(delta)
                    .ok()
                    .and_then(|d| c.checked_add_signed(d))
                    .filter(|t| delta != 0 && self.held.contains(t) && self.entries[*t].url == url)
                    .ok_or_else(|| format!("a traversal by {delta} to {url}, no entry it holds"))?;
                self.current = Some(target);
            }
            _ => {
                return Err(format!(
                    "a {step:?} by {delta} to {url}, which its document cannot make"
                ));
            }
        }
        Ok(())
    }

    /// What the current entry's document stated of it (`Entry::kept`).
    pub fn stated(&mut self, kept: String) {
        if let Some(c) = self.current {
            self.entries[c].kept = Some(kept);
        }
    }

    /// The record the current entry's document is seated with (core/frame/session_history.h's
    /// session_history_seat_entry), once there is one.
    pub fn seat_record(&self) -> Option<String> {
        let c = self.current?;
        let kept = self.entries[c].kept.as_deref().unwrap_or("auto\t\t\t");
        Some(format!("{}\t{c}\t{kept}", self.entries.len()))
    }

    /// The current entry's URL, which the omnibox shows.
    pub fn current_url(&self) -> Option<&str> {
        self.current.map(|c| self.entries[c].url.as_str())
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

/// HTML §7.2.5 The History interface's "can have its URL rewritten", for a document at `document_url` and a
/// `target` URL; both are serialized URLs, and one that does not parse cannot be rewritten to.
fn can_have_url_rewritten(document_url: &str, target: &str) -> bool {
    let (Some(d), Some(t)) = (
        url::Url::parse(document_url, None),
        url::Url::parse(target, None),
    ) else {
        return false;
    };
    if t.scheme() != d.scheme()
        || t.username() != d.username()
        || t.password() != d.password()
        || t.host_str() != d.host_str()
        || t.port() != d.port()
    {
        return false;
    }
    match t.scheme() {
        "http" | "https" => true,
        "file" => t.path() == d.path(),
        _ => t.path() == d.path() && t.query() == d.query(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(h: &mut NavigationController, url: &str) {
        let id = h.navigate(url);
        h.finalize(id, url);
    }

    fn back_across(h: &mut NavigationController, delta: i32) -> String {
        let Some(Traversal::CrossDocument(id, url)) = h.traverse_by_delta(delta) else {
            panic!("a cross-document traversal by {delta}");
        };
        h.finalize(id, &url);
        url
    }

    fn urls(h: &NavigationController) -> Vec<&str> {
        h.entries.iter().map(|e| e.url.as_str()).collect()
    }

    #[test]
    fn an_entry_is_seated_with_what_its_document_stated() {
        let mut h = NavigationController::new();
        assert_eq!(h.seat_record(), None);
        go(&mut h, "https://a.test/x");
        assert_eq!(h.seat_record().as_deref(), Some("1\t0\tauto\t\t\t"));
        h.stated("auto\t0\t700\tAA==".to_owned());
        go(&mut h, "https://a.test/y");
        assert_eq!(h.seat_record().as_deref(), Some("2\t1\tauto\t\t\t"));
        back_across(&mut h, -1);
        assert_eq!(h.seat_record().as_deref(), Some("2\t0\tauto\t0\t700\tAA=="));
        let r = h.reload();
        h.finalize(r, "https://b.test/x");
        assert_eq!(h.seat_record().as_deref(), Some("2\t0\tauto\t\t\t"));
    }

    #[test]
    fn a_stopped_navigation_leaves_the_document_its_entries() {
        let mut h = NavigationController::new();
        h.stop();
        go(&mut h, "https://a.test/x");
        h.applied(Applied::Push, 1, "https://a.test/x#y")
            .expect("a push");
        let first = h.navigate("https://b.test/");
        h.document_left();
        let second = h.navigate("https://c.test/");
        h.document_left();
        assert!(!h.is_ongoing(first) && h.is_ongoing(second));
        h.stop();
        assert!(!h.is_ongoing(second));
        assert_eq!(h.current_url(), Some("https://a.test/x#y"));
        assert_eq!(h.traverse_by_delta(-1), Some(Traversal::SameDocument(-1)));
        h.document_gone();
        h.stop();
        assert!(matches!(
            h.traverse_by_delta(-1),
            Some(Traversal::CrossDocument(..))
        ));
    }

    #[test]
    fn an_address_is_a_fragment_of_the_presented_entry() {
        let mut h = NavigationController::new();
        assert!(!h.is_fragment("https://a.test/x#y"));
        go(&mut h, "https://a.test/x");
        assert!(h.is_fragment("https://a.test/x#y") && h.is_fragment("https://a.test/x#"));
        assert!(!h.is_fragment("https://a.test/x") && !h.is_fragment("https://a.test/z#y"));
        h.applied(Applied::Push, 1, "https://a.test/x#y")
            .expect("a push");
        assert!(h.is_fragment("https://a.test/x#y"));
        assert!(!h.is_fragment("https://a.test/x"), "no fragment is a load");
        h.document_gone();
        assert!(!h.is_fragment("https://a.test/x#z"));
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
        assert_eq!(back_across(&mut h, -2), "https://a.test/");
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
        let Some(Traversal::CrossDocument(back, _)) = h.traverse_by_delta(-1) else {
            panic!("a cross-document traversal");
        };
        assert!(!h.is_ongoing(typed) && h.is_ongoing(back));
        // A redirect during the traversal's population sets the entry's URL.
        h.finalize(back, "https://a.test/home");
        assert_eq!(urls(&h), ["https://a.test/home", "https://b.test/"]);
        let r = h.reload();
        h.finalize(r, "https://a.test/home");
        assert_eq!(h.current, Some(0));
    }

    #[test]
    fn a_pages_own_load_is_an_entry_of_its_own() {
        let mut h = NavigationController::new();
        assert!(
            h.loaded(Application::Push, "https://a.test/", Source::default())
                .is_err()
        );
        go(&mut h, "https://a.test/");
        h.applied(Applied::Push, 1, "https://a.test/#b")
            .expect("a push");
        // A person's navigation under way is of the document the page leads to meanwhile.
        let typed = h.navigate("https://c.test/");
        let linked = Source {
            referrer: "https://a.test/".to_owned(),
            initiator: None,
        };
        h.loaded(Application::Push, "https://a.test/linked", linked.clone())
            .expect("a link followed");
        assert!(h.is_ongoing(typed));
        let again = h.reload();
        assert_eq!(h.source(again), linked);
        h.stop();
        h.loaded(
            Application::Replace,
            "https://a.test/moved",
            Source::default(),
        )
        .expect("location.replace");
        assert_eq!(
            urls(&h),
            [
                "https://a.test/",
                "https://a.test/#b",
                "https://a.test/moved"
            ]
        );
        // The instance holds none of the entries of the document it left.
        assert_eq!(back_across(&mut h, -1), "https://a.test/#b");
    }

    #[test]
    fn same_document_steps() {
        let mut h = NavigationController::new();
        go(&mut h, "https://a.test/");
        go(&mut h, "https://b.test/");
        // pushState and a fragment navigation add entries of the document's state.
        h.applied(Applied::Push, 1, "https://b.test/route").unwrap();
        h.applied(Applied::Push, 1, "https://b.test/route#x")
            .unwrap();
        h.applied(Applied::Replace, 0, "https://b.test/route#y")
            .unwrap();
        assert_eq!(h.current_url(), Some("https://b.test/route#y"));
        // Back within the document is the instance's; across documents it is a navigation.
        assert_eq!(h.traverse_by_delta(-1), Some(Traversal::SameDocument(-1)));
        h.applied(Applied::Traverse, -2, "https://b.test/").unwrap();
        assert!(matches!(
            h.traverse_by_delta(-1),
            Some(Traversal::CrossDocument(_, ref u)) if u == "https://a.test/"
        ));
        // A step the zone's record refutes is refused.
        assert!(h.applied(Applied::Push, 1, "https://evil.test/").is_err());
        assert!(h.applied(Applied::Traverse, -1, "https://a.test/").is_err());
        assert!(
            h.applied(Applied::Traverse, 1, "https://b.test/elsewhere")
                .is_err()
        );
        assert!(h.applied(Applied::Push, 2, "https://b.test/x").is_err());
        // A push after going back clears the entries after it.
        h.applied(Applied::Push, 1, "https://b.test/other").unwrap();
        assert_eq!(
            urls(&h),
            ["https://a.test/", "https://b.test/", "https://b.test/other"]
        );
        // A document whose instance is gone holds nothing, so going back to its entries navigates.
        h.document_gone();
        assert!(h.applied(Applied::Replace, 0, "https://b.test/x").is_err());
        assert!(matches!(
            h.traverse_by_delta(-1),
            Some(Traversal::CrossDocument(..))
        ));
    }

    #[test]
    fn url_rewriting() {
        assert!(can_have_url_rewritten(
            "https://a.test/x?q",
            "https://a.test/y?r#f"
        ));
        assert!(!can_have_url_rewritten(
            "https://a.test/",
            "https://a.test:8443/"
        ));
        assert!(!can_have_url_rewritten("https://a.test/", "http://a.test/"));
        assert!(!can_have_url_rewritten(
            "https://u@a.test/",
            "https://a.test/"
        ));
        assert!(can_have_url_rewritten("file:///a?x", "file:///a?y"));
        assert!(!can_have_url_rewritten("file:///a", "file:///b"));
        assert!(can_have_url_rewritten(
            "data:text/html,x",
            "data:text/html,x#f"
        ));
        assert!(!can_have_url_rewritten("about:blank", "about:blank?q"));
    }
}
