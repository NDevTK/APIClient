//! HTML §7.5.9 Unloading documents: which documents in the frames of a visit no frame shows any more, by the zone's own record of what it gave each
//! of them. The visit's word for the number of a document says no more than which one speaks: one that is gone is not heard, and nothing of it is
//! taken for that which came behind it.
//!
//! Residual. Not covered: a frame that goes to `about:blank`, of which the zone is not asked. The next diff builds: a word of the renderer for that.
//! Absence shows as: a script of the document before it that still sets a cookie.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use apiclient_messages::Document;
use apiclient_messages::windows::Navigable;

/// How long one that made place is heard at the most: Chrome's kUnloadTimeout (render_frame_host_impl.cc, 159.0.8154.112).
const HELD: Duration = crate::page_leave::HELD;

#[derive(Default)]
pub struct Stands {
    /// The document that each frame shows, or is about to.
    shown: HashMap<Navigable, Document>,
    /// That which each document of a frame stands in.
    around: HashMap<Document, Document>,
    /// Those that made place, each until it can have heard so: until the one behind it speaks, where that is here, and for `HELD` at the most.
    going: Vec<(Document, Option<Document>, Instant)>,
    gone: HashSet<Document>,
}

impl Stands {
    /// The frame has this document now, or one that no visit of this renderer has.
    pub fn comes(&mut self, window: Navigable, by: Document, new: Option<Document>, now: Instant) {
        let was = match new {
            Some(new) => {
                self.around.insert(new, by);
                self.shown.insert(window, new)
            }
            None => self.shown.remove(&window),
        };
        self.going.extend(was.map(|was| (was, new, now + HELD)));
    }

    /// This one is shown no more, be it in a frame or not.
    pub fn leaves(&mut self, document: Document, now: Instant) {
        self.shown.retain(|_, of| *of != document);
        self.going.push((document, None, now + HELD));
    }

    /// Whether this one is heard, which speaks now.
    pub fn hears(&mut self, document: Document, now: Instant) -> bool {
        let is_over =
            |of: &mut (Document, Option<Document>, Instant)| of.1 == Some(document) || of.2 <= now;
        let over = self.going.extract_if(.., is_over).map(|of| of.0);
        self.gone.extend(over);
        let mut all = std::iter::successors(Some(document), |of| self.around.get(of).copied());
        !all.any(|of| self.gone.contains(&of))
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
}
