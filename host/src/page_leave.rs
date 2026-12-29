//! HTML §7.5.9 Unloading documents, "checking if unloading is canceled": what waits until the documents of a tab have said whether the person
//! is to be asked first, and the box that asks. A page that does not say it in time is left without, as Chrome does it
//! (render_frame_host_impl.cc's kUnloadTimeout, 159.0.8154.112).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use apiclient_zone::chrome_request::CacheMode;

use crate::navigation_controller::{Entry, NavigationId};
use crate::page_dialog::{CANCEL, Shown};
use crate::solving::Root;
use crate::visit::Form;

pub const HELD: Duration = Duration::from_millis(500);

/// Whose act a navigation is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose {
    Person,
    /// The page's, whose request may state that a person did it all the same: see `visit::request`.
    Page {
        is_active: bool,
    },
}

/// The request of a navigation, made once the page that stands there may be left.
#[derive(Clone)]
pub struct Load {
    pub entry: Entry,
    pub cache_mode: CacheMode,
    pub navigation: NavigationId,
    pub whose: Whose,
    pub form: Option<Form>,
}

/// What the page is left for.
pub enum Why {
    Loads(Box<Load>),
    TabCloses,
    WindowCloses,
}

impl Why {
    pub fn is_window(&self) -> bool {
        matches!(self, Why::WindowCloses)
    }

    /// In Chrome's words.
    pub fn shown(&self) -> Shown {
        let is_reload = matches!(self, Why::Loads(load) if load.cache_mode == CacheMode::NoCache);
        let (title, ok) = match is_reload {
            true => ("Reload site?", "Reload"),
            false => ("Leave site?", "Leave"),
        };
        Shown {
            title: title.to_owned(),
            said: "Changes you made may not be saved.".to_owned(),
            ok: ok.into(),
            cancel: Some(CANCEL.into()),
            is_question: false,
            on: None,
            fields: Vec::new(),
            at: 0,
            rows: None,
            covers: false,
        }
    }
}

pub struct PageLeave {
    pub why: Why,
    /// The documents that have not said it yet.
    waits: BTreeSet<Root>,
    until: Instant,
    /// The person is asked, and what is left waits for them.
    pub is_asked: bool,
}

/// What follows from what a document said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Waits,
    Asks,
    Goes,
}

impl PageLeave {
    pub fn new(why: Why, waits: BTreeSet<Root>, now: Instant) -> PageLeave {
        let until = now + HELD;
        PageLeave {
            why,
            waits,
            until,
            is_asked: false,
        }
    }

    pub fn waits_for(&self, root: Root) -> bool {
        self.waits.contains(&root)
    }

    /// This document said whether it wants the person to be asked. One that nobody waits for says nothing.
    pub fn said(&mut self, root: Root, asks: bool) -> Then {
        if !self.waits.remove(&root) || self.is_asked {
            return Then::Waits;
        }
        self.is_asked = asks;
        match asks {
            true => Then::Asks,
            false if self.waits.is_empty() => Then::Goes,
            false => Then::Waits,
        }
    }

    /// When nothing more is waited for.
    pub fn due(&self) -> Option<Instant> {
        (!self.is_asked).then_some(self.until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solving::{DOCUMENT, PageId};

    #[test]
    fn each_document_says_it_once_and_one_is_enough() {
        let [one, other] = [1, 2].map(|id| (PageId::for_test(id), DOCUMENT));
        let now = Instant::now();
        let of = || PageLeave::new(Why::TabCloses, BTreeSet::from([one, other]), now);
        let mut leaving = of();
        assert_eq!(leaving.said(one, false), Then::Waits);
        assert_eq!(leaving.said(one, true), Then::Waits, "it had its say");
        assert_eq!(leaving.said(other, false), Then::Goes);
        let mut leaving = of();
        assert_eq!(leaving.due(), Some(now + HELD));
        assert_eq!(leaving.said(other, true), Then::Asks);
        assert_eq!(leaving.said(one, false), Then::Waits, "the person says it");
        assert_eq!(leaving.due(), None);
    }
}
