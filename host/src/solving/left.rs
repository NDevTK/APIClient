//! HTML §7.5.9 Unloading documents: which documents in the frames of a visit no frame shows any more, by the zone's own record of what it gave each
//! of them. The visit's word for the number of a document says no more than which one speaks: one that is gone is not heard, and nothing of it is
//! taken for that which came behind it.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use apiclient_messages::Document;
use apiclient_messages::windows::Navigable;

/// How long one that made place is heard at the most: Chrome's kUnloadTimeout (render_frame_host_impl.cc, 159.0.8154.112).
const HELD: Duration = crate::page_leave::HELD;

#[derive(Default)]
pub struct Stands {
    /// The document that each frame shows, or is about to.
    shown: HashMap<Navigable, Document>,
    /// That in which each frame stands, which said that the frame came.
    inside: HashMap<Navigable, Document>,
    /// That which each document of a frame stands in, whose number is less.
    around: BTreeMap<Document, Document>,
    /// Those that made place, each until it can have heard so: until the one behind it speaks, where that is here, and for `HELD` at the most.
    going: Vec<(Document, Option<Document>, Instant)>,
    gone: Numbers,
}

/// Numbers of documents, by the first and the last of those that follow each other: a page may have a frame show one after the other all day.
#[derive(Default)]
struct Numbers(BTreeMap<u32, u32>);

impl Numbers {
    fn has(&self, of: Document) -> bool {
        let before = self.0.range(..=of.0).next_back();
        before.is_some_and(|(_, last)| of.0 <= *last)
    }

    fn adds(&mut self, of: Document) {
        if self.has(of) {
            return;
        }
        let last = self.0.remove(&(of.0 + 1)).unwrap_or(of.0);
        match self.0.range_mut(..of.0).next_back() {
            Some((_, end)) if *end + 1 == of.0 => *end = last,
            _ => _ = self.0.insert(of.0, last),
        }
    }
}

impl Stands {
    /// A frame came into this document.
    pub fn enters(&mut self, window: Navigable, around: Document) {
        self.inside.insert(window, around);
    }

    /// The frame has this document now, or one that no visit of this renderer has. `by`: who asked for it, which may be the one that stood there
    /// or one beside it.
    pub fn comes(&mut self, window: Navigable, by: Document, new: Option<Document>, now: Instant) {
        let around = self.inside.get(&window).copied().unwrap_or(by);
        let was = match new {
            // Its answer came behind the end of the one that the frame stood in.
            Some(new) if self.gone.has(around) => {
                self.gone.adds(new);
                self.shown.remove(&window)
            }
            Some(new) => {
                self.around.insert(new, around);
                self.shown.insert(window, new)
            }
            None => self.shown.remove(&window),
        };
        self.going.extend(was.map(|was| (was, new, now + HELD)));
    }

    /// The window of the frame that shows this document.
    pub fn window_of(&self, document: Document) -> Option<Navigable> {
        let mut all = self.shown.iter();
        all.find(|(_, of)| **of == document)
            .map(|(window, _)| *window)
    }

    /// The document that the frame shows, or the one that it stands in, as which an `about:blank` speaks there.
    pub fn document_of(&self, window: Navigable) -> Option<Document> {
        let around = || self.inside.get(&window).copied();
        self.shown_in(window).or_else(around)
    }

    pub fn shown_in(&self, window: Navigable) -> Option<Document> {
        self.shown.get(&window).copied()
    }

    /// The frame is there no more.
    pub fn removed(&mut self, window: Navigable, by: Document, now: Instant) {
        self.comes(window, by, None, now);
        self.inside.remove(&window);
    }

    /// This one is shown no more, be it in a frame or not.
    pub fn leaves(&mut self, document: Document, now: Instant) {
        self.shown.retain(|_, of| *of != document);
        self.going.push((document, None, now + HELD));
    }

    /// That of a worker, which nothing more comes of.
    pub fn ends(&mut self, document: Document) {
        self.gone.adds(document);
    }

    /// Whether it is shown, and all that it stands in.
    pub fn is_shown(&self, document: Document) -> bool {
        let mut of = Some(document);
        while let Some(here) = of {
            if self.gone.has(here) || self.going.iter().any(|(gone, ..)| *gone == here) {
                return false;
            }
            of = self.around.get(&here).copied();
        }
        true
    }

    /// Whether this one is heard, which speaks now.
    pub fn hears(&mut self, document: Document, now: Instant) -> bool {
        let is_over =
            |of: &mut (Document, Option<Document>, Instant)| of.1 == Some(document) || of.2 <= now;
        let mut is_one = false;
        for (of, ..) in self.going.extract_if(.., is_over) {
            self.gone.adds(of);
            is_one = true;
        }
        if is_one {
            let gone = &mut self.gone;
            // Those in it with it, each behind the one that it stands in.
            self.around.retain(|of, around| {
                if gone.has(*around) {
                    gone.adds(*of);
                }
                !gone.has(*of)
            });
            self.shown.retain(|_, of| !gone.has(*of));
            self.inside.retain(|_, of| !gone.has(*of));
        }
        !self.gone.has(document)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_heard_until_the_one_behind_it_speaks() {
        let (mut all, now) = (Stands::default(), Instant::now());
        let (page, frame, inner) = (Document(1), Navigable(1), Navigable(2));
        let [a, b, c, within] = [2, 3, 4, 5].map(Document);
        all.comes(frame, page, Some(a), now);
        all.comes(inner, a, Some(within), now);
        all.comes(frame, page, Some(b), now);
        // It hears that it goes, and may say a last word.
        assert!(
            [a, within, page]
                .map(|of| all.hears(of, now))
                .iter()
                .all(|is| *is)
        );
        assert!(all.hears(b, now));
        assert_eq!(
            [a, within, page, b].map(|of| all.hears(of, now)),
            [false, false, true, true]
        );
        // One that another renderer has says nothing here.
        all.comes(frame, page, None, now);
        assert!(all.hears(b, now));
        assert!(!all.hears(b, now + HELD));
        all.comes(frame, page, Some(c), now);
        assert!(all.hears(c, now) && all.hears(page, now));
        all.leaves(c, now);
        assert!(all.hears(c, now) && !all.hears(c, now + HELD));
    }

    #[test]
    fn one_that_goes_by_itself_or_by_its_neighbour_is_none_of_theirs() {
        let (mut all, now) = (Stands::default(), Instant::now());
        let (page, [one, other]) = (Document(1), [1, 2].map(Navigable));
        let [a, b, c, d, e] = [2, 3, 4, 5, 6].map(Document);
        all.enters(one, page);
        all.enters(other, page);
        all.comes(one, page, Some(a), now);
        all.comes(other, a, Some(b), now);
        // The first has itself go elsewhere, and its neighbour, which stays, by what it asked for before.
        all.comes(one, a, Some(c), now);
        assert!(
            [c, b, page]
                .map(|of| all.hears(of, now))
                .iter()
                .all(|is| *is)
        );
        assert!(!all.hears(a, now));
        all.comes(other, a, Some(d), now);
        assert!([d, c].map(|of| all.hears(of, now)).iter().all(|is| *is));
        // What comes into a frame of a document that is gone is gone with it.
        let within = Navigable(3);
        all.enters(within, c);
        all.comes(one, page, Some(e), now);
        assert!(all.hears(e, now));
        all.comes(within, c, Some(Document(7)), now);
        assert!(!all.hears(Document(7), now) && all.hears(page, now));
    }

    #[test]
    fn a_frame_that_goes_to_and_fro_leaves_no_more_than_it_shows() {
        let (mut all, now) = (Stands::default(), Instant::now());
        let (page, frame, inner) = (Document(1), Navigable(1), Navigable(2));
        // Each has a frame of its own.
        for number in (2..20_000).step_by(2) {
            let [own, within] = [number, number + 1].map(Document);
            all.comes(frame, page, Some(own), now);
            assert!(all.hears(own, now));
            all.comes(inner, own, Some(within), now);
            assert!(all.hears(within, now) && all.hears(page, now));
        }
        assert_eq!((all.around.len(), all.shown.len()), (2, 2));
        assert_eq!(Vec::from_iter(all.gone.0), [(2, 19_997)]);
    }

    #[test]
    fn numbers_are_one_span_where_they_follow_each_other() {
        let mut of = Numbers::default();
        for at in [5, 9, 7, 6, 8, 8, 2] {
            of.adds(Document(at));
        }
        assert_eq!(Vec::from_iter(&of.0), [(&2, &2), (&5, &9)]);
        let has = (1..=10).filter(|at| of.has(Document(*at)));
        assert_eq!(Vec::from_iter(has), [2, 5, 6, 7, 8, 9]);
    }
}
