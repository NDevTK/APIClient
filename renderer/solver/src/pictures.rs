//! The pictures of the visit: whenever its page shows something else, the page is painted as it stands where its path rests, and between two
//! of its tasks while it does not.

use crate::explorer::Explorer;
use renderer_base::Work;
use renderer_faces::Shared;
use renderer_heap::Root;
use renderer_page::picture::{Painting, Picture, Shows};
use std::task::Poll;

/// How much more work than a picture took the page does before it has another while it does not rest: a load is made a fifth longer by its
/// pictures at most.
///
/// A placeholder: Chrome 159 has a frame every 100 ms at least while it parses, and how long a picture takes was measured on no real site.
const BETWEEN: u64 = 4;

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
    /// What the last one shows.
    seen: Option<Shows>,
    /// Whether it needs a font that comes, and whether one came since it was begun.
    waits: bool,
    heard: bool,
    /// The work of the visit's path as it was seen last, and that of the pictures since.
    last: u64,
    spent: u64,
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
            heard: false,
            last: 0,
            spent: 0,
        });
    }

    /// Whether [`Explorer::paint`] has something to do.
    pub fn is_painting(&self) -> bool {
        let pictures = self.pictures.as_ref();
        pictures.is_some_and(|of| of.now.is_some() && !of.waits)
    }

    /// Whether the visit, which did so much work, has another picture before it rests.
    pub(crate) fn shows_more(&self, work: u64) -> bool {
        let is_due = |of: &Pictures| {
            let is_painted = of.now.is_none();
            is_painted && work.saturating_sub(of.last) > of.spent * BETWEEN
        };
        self.pictures.as_ref().is_some_and(is_due)
    }

    /// The path that runs is the visit, which did so much work, and no task of it runs or it rests.
    pub(crate) fn visit_shows(&mut self, work: u64) {
        let (shows, at) = (self.pages.shows(&self.world), self.since());
        let Some(pictures) = &mut self.pictures else {
            return;
        };
        // It is asked again once more is done, be there a picture or none.
        (pictures.last, pictures.spent) = (work, 0);
        let Some(shows) = shows else {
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
            (pictures.waits, pictures.heard) = (false, true);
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
        pictures.spent += work.charged();
        match step {
            Poll::Ready(Some(picture)) => {
                let next = pictures.next.take();
                pictures.now = next.map(|next| (next, Painting::default()));
                Some((at, picture))
            }
            step => {
                // It rested since it saw what it needs, which may have come by now.
                let heard = std::mem::take(&mut pictures.heard);
                pictures.waits = step.is_ready() && !heard;
                pictures.heard = heard && !step.is_ready();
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
