//! The pictures of the visit: whenever its path rests and its page shows something else, the page is painted as it stands there.
//!
//! Residual. Not covered: a page whose script never rests, which has no picture before it does, and a box that a script scrolled and
//! nothing else changed. The next diffs build: the task of a frame between the page's others in a renderer of the visit's own, which has
//! real time to go by; and scroll areas beside the list. Absence shows as: a window that stays white while a page computes.

use crate::explorer::Explorer;
use renderer_base::Work;
use renderer_faces::Shared;
use renderer_heap::Root;
use renderer_page::picture::{Painting, Picture};
use std::task::Poll;

/// The page as it stood at a moment, in milliseconds since it began, by its own clock.
struct Moment {
    at: f64,
    root: Root,
}

pub(crate) struct Pictures {
    faces: Shared,
    now: Option<(Moment, Painting)>,
    /// The last one behind it: those between are not painted.
    next: Option<Moment>,
    /// The number of the change that the last one shows.
    seen: Option<u32>,
    /// Whether it needs a font that comes.
    waits: bool,
}

impl Pictures {
    /// Lets the worlds go that are kept for what is not painted yet.
    pub fn let_go(&mut self) {
        (self.now, self.next, self.seen) = (None, None, None);
    }
}

impl Explorer<'_> {
    /// Has the visit painted, with these fonts.
    pub fn paints_with(&mut self, faces: Shared) {
        self.pictures = Some(Pictures {
            faces,
            now: None,
            next: None,
            seen: None,
            waits: false,
        });
    }

    /// Whether [`Explorer::paint`] has something to do.
    pub fn is_painting(&self) -> bool {
        let pictures = self.pictures.as_ref();
        pictures.is_some_and(|of| of.now.is_some() && !of.waits)
    }

    /// The path that runs is the visit, and rests.
    pub(crate) fn visit_rests(&mut self) {
        let Some(shows) = self.pages.shows(&self.world) else {
            return;
        };
        let at = self.since();
        let Some(pictures) = &mut self.pictures else {
            return;
        };
        if pictures.seen.replace(shows) == Some(shows) {
            return;
        }
        let moment = Moment {
            at,
            root: self.world.fork(),
        };
        match &pictures.now {
            None => pictures.now = Some((moment, Painting::default())),
            Some(_) => pictures.next = Some(moment),
        }
    }

    pub(crate) fn picture_hears(&mut self) {
        if let Some(pictures) = &mut self.pictures {
            pictures.waits = false;
        }
    }

    /// Goes on with the next picture by so much work, which is none of the solver's. The picture once it is whole, and when the page
    /// was so.
    pub fn paint(&mut self, quantum: u32) -> Option<(f64, Picture)> {
        let pictures = self.pictures.as_mut().filter(|of| !of.waits)?;
        let faces = pictures.faces.clone();
        let (Moment { at, root }, mut painting) = pictures.now.take()?;
        self.enter(root);
        let work = &mut Work::new(quantum);
        let step = self
            .pages
            .paint(&mut self.world, &mut painting, &faces, work);
        let root = self.leave();
        let pictures = self.pictures.as_mut().expect("just seen");
        match step {
            Poll::Ready(Some(picture)) => {
                let next = pictures.next.take();
                pictures.now = next.map(|next| (next, Painting::default()));
                Some((at, picture))
            }
            step => {
                pictures.waits = step.is_ready();
                // Where it waits a later page can as well be the one that is painted.
                let moment = match pictures.next.take_if(|_| step.is_ready()) {
                    Some(next) => next,
                    None => Moment { at, root },
                };
                if step.is_ready() {
                    painting = Painting::default();
                }
                pictures.now = Some((moment, painting));
                None
            }
        }
    }
}
