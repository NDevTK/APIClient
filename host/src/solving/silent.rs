//! Whether a page answers the person: Chrome's RenderInputRouter (components/input/render_input_router.cc, 159.0.8154.112). Behind what they do in
//! it goes a ping, which its event loop answers in its turn. Where none came for 15 s, and none in another second, they are asked whether they
//! wait. A page that computes behind a tab that nobody sees is asked about nothing. A renderer that does not read what it is sent
//! (host/renderer/src/unread.rs) is another reason to ask, where they see it, and else its end.

use super::{PageId, Solving, State, WindowId};
use apiclient_messages::Document;
use apiclient_messages::visit::Input;
use apiclient_messages::windows::Navigable;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use url::Url;

const PATIENCE: Duration = Duration::from_secs(15);
/// For one more look: the machine may have slept, or this process had no turn.
const ONCE_MORE: Duration = Duration::from_secs(1);

/// A ping that has no answer yet.
pub(super) struct Pinged {
    document: Document,
    number: u32,
    due: Instant,
    is_late: bool,
    /// The person did something since, behind which the next goes.
    is_more: bool,
}

/// A page that does not answer.
pub struct Silent {
    pub tab: WindowId,
    pub page: PageId,
    /// The host of its document, where that is in a frame of the tab's own.
    pub frame: Option<String>,
}

impl Pinged {
    fn waits(&mut self, now: Instant) {
        (self.due, self.is_late) = (now + PATIENCE, false);
    }

    /// Whether the person is to be asked.
    fn is_silent(&mut self, now: Instant) -> bool {
        if now < self.due {
            return false;
        }
        if !self.is_late {
            (self.due, self.is_late) = (now + ONCE_MORE, true);
            return false;
        }
        true
    }
}

impl Solving {
    /// The person did something in this document.
    pub(super) fn pings(&mut self, id: PageId, document: Document) {
        let Some(page) = self.pages.get_mut(&id).filter(|page| !page.is_own) else {
            return;
        };
        if let Some(before) = &mut page.pinged {
            before.is_more = true;
            return;
        }
        self.acts_at += 1;
        let number = self.acts_at;
        page.pinged = Some(Pinged {
            document,
            number,
            due: Instant::now() + PATIENCE,
            is_late: false,
            is_more: false,
        });
        self.tells(id, document, Input::Pings { number });
    }

    /// The page answered the ping of this number.
    pub fn had_ping(&mut self, id: PageId, number: u32) {
        let page = self.pages.get_mut(&id);
        let its = page.and_then(|page| page.pinged.take_if(|of| of.number == number));
        if let Some(of) = its.filter(|of| of.is_more) {
            self.pings(id, of.document);
        }
    }

    /// The pages that do not answer, of the tabs in `seen`. When the next one may be.
    pub fn silent(
        &mut self,
        seen: &BTreeSet<WindowId>,
        now: Instant,
    ) -> (Vec<Silent>, Option<Instant>) {
        let (mut all, mut next) = (Vec::new(), None);
        for (id, page) in &mut self.pages {
            if let Some(solver) = &mut page.solver
                && solver.renderer.is_deaf()
            {
                solver.renderer.gives_up();
            }
            let tab_of = |window: Navigable| self.windows.tab_of(*id, window);
            let mut tabs = page.roots.values().filter_map(|of| tab_of(of.window));
            let tab = tabs.find(|tab| seen.contains(tab));
            let visit = page.visit.as_mut();
            let Some(visit) = visit.filter(|visit| visit.state != State::Ends) else {
                page.pinged = None;
                continue;
            };
            let is_deaf = visit.renderer.is_deaf();
            if is_deaf && tab.is_none() {
                visit.renderer.gives_up();
            }
            page.pinged
                .take_if(|of| !page.roots.contains_key(&of.document));
            let mut is_silent = is_deaf;
            if let Some(of) = &mut page.pinged {
                if tab.is_none() {
                    of.waits(now);
                }
                is_silent |= of.is_silent(now);
                next = next
                    .into_iter()
                    .chain([of.due])
                    .filter(|due| *due > now)
                    .min();
            }
            all.extend(tab.filter(|_| is_silent).map(|tab| {
                let is_whole = self.windows.shown(tab).is_some_and(|(of, _)| of == *id);
                let url = Url::parse(page.document.url(), None);
                let host = url.and_then(|url| url.host_str().map(str::to_owned));
                Silent {
                    tab,
                    page: *id,
                    frame: host.filter(|_| !is_whole),
                }
            }));
        }
        (all, next)
    }

    /// The person waits for the page, or has something else before them.
    pub fn waits_for(&mut self, id: PageId, now: Instant) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        if let Some(of) = &mut page.pinged {
            of.waits(now);
        }
        if let Some(visit) = &mut page.visit {
            visit.renderer.waits();
        }
    }

    /// They do not wait for it.
    pub fn gives_up(&mut self, id: PageId) {
        let visit = self.pages.get_mut(&id).and_then(|page| page.visit.as_mut());
        if let Some(visit) = visit {
            visit.renderer.gives_up();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_is_no_reason_to_ask() {
        let now = Instant::now();
        let mut of = Pinged {
            document: Document(1),
            number: 1,
            due: now + PATIENCE,
            is_late: false,
            is_more: false,
        };
        let after = |seconds| now + Duration::from_secs(seconds);
        assert!(!of.is_silent(after(14)));
        assert!(!of.is_silent(after(30_000)) && !of.is_silent(after(30_000)));
        assert!(of.is_silent(after(30_001)) && of.is_silent(after(30_002)));
        of.waits(after(30_003));
        assert!(!of.is_silent(after(30_017)));
        assert!(!of.is_silent(after(30_018)) && of.is_silent(after(30_019)));
    }
}
