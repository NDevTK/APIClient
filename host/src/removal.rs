//! The question before what a site keeps goes, in the row that says what that is: nothing brings it back, and the site signs the person out by it. So the
//! first press on "Remove" asks and a second one does it, in the box of the site (site_box.rs) and in the list of all (site_data_page.rs) alike.

use std::time::Instant;

use crate::confirmation::PROTECTION;
use crate::tab_strip_model::TabId;

pub const QUESTION: &str = "Remove it all? You may be signed out";

/// The one that stands before the person, if one does: they press "Remove" in one place at a time.
#[derive(Default)]
pub struct Removal {
    asks: Option<Asks>,
}

struct Asks {
    /// The tab whose box or list it stands in, and the host of the site.
    of: (TabId, String),
    /// Since when it is seen.
    since: Option<Instant>,
}

impl Removal {
    /// Whether the row of this site asks there.
    pub fn asks(&self, tab: TabId, host: &str) -> bool {
        let of = self.asks.as_ref().map(|asks| &asks.of);
        of.is_some_and(|(at, of)| (*at, &of[..]) == (tab, host))
    }

    /// "Remove" is pressed in the row of this site. Whether it goes now: a press right behind the one before is a part of that, as a double click has it.
    pub fn is_pressed(&mut self, tab: TabId, host: &str, now: Instant) -> bool {
        if !self.asks(tab, host) {
            let of = (tab, host.to_owned());
            self.asks = Some(Asks { of, since: None });
            return false;
        }
        let since = self.asks.as_ref().and_then(|asks| asks.since);
        let is_meant = since.is_some_and(|since| now.duration_since(since) >= PROTECTION);
        if is_meant {
            self.ends();
        }
        is_meant
    }

    /// The window has it, as the tab is drawn.
    pub fn is_shown(&mut self, tab: TabId, now: Instant) {
        if let Some(asks) = self.asks.as_mut().filter(|asks| asks.of.0 == tab) {
            asks.since.get_or_insert(now);
        }
    }

    /// The person did something else. Whether it stood there.
    pub fn ends(&mut self) -> bool {
        self.asks.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_by_a_second_press_on_the_same_row() {
        let (one, other) = (TabId(1), TabId(2));
        let mut removal = Removal::default();
        let now = Instant::now();
        assert!(!removal.is_pressed(one, "a.test", now));
        assert!(!removal.is_pressed(one, "a.test", now), "it is not seen");
        removal.is_shown(other, now);
        assert!(!removal.is_pressed(one, "a.test", now + PROTECTION));
        removal.is_shown(one, now);
        assert!(!removal.is_pressed(one, "a.test", now), "a double click");
        assert!(removal.is_pressed(one, "a.test", now + PROTECTION));
        assert!(!removal.asks(one, "a.test"), "it is done");
    }

    #[test]
    fn a_press_elsewhere_takes_it_back() {
        let (one, other) = (TabId(1), TabId(2));
        for (tab, host) in [(other, "a.test"), (one, "b.test")] {
            let mut removal = Removal::default();
            let now = Instant::now();
            assert!(!removal.is_pressed(one, "a.test", now));
            removal.is_shown(one, now);
            assert!(!removal.is_pressed(tab, host, now + PROTECTION));
            assert!(!removal.asks(one, "a.test"), "the other one asks now");
        }
        let mut removal = Removal::default();
        assert!(!removal.ends());
        assert!(!removal.is_pressed(one, "a.test", Instant::now()));
        assert!(removal.ends() && !removal.asks(one, "a.test"));
    }
}
