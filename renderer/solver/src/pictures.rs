//! The pictures of the visit: a page that shows something else has a frame of its own, and is painted as it stands behind that, as HTML §8.1.7.3
//! has it: it goes on once the picture is whole, which is made of its own styles and boxes. What moves by its animations alone has pictures
//! without a frame, as Chrome's compositor makes them. Each document whose container is in another renderer has its own, by the number of
//! `Pages::feed`.

use crate::explorer::Explorer;
use renderer_base::Work;
use renderer_faces::Shared;
use renderer_page::picture::{Further, Motion, Painting, Parts, Picture, Shows};
use std::collections::BTreeMap;
use std::task::Poll;

/// A frame of a screen that shows 60 of them in a second.
const FRAME: f64 = 1000.0 / 60.0;

#[derive(Default)]
pub(crate) struct Pictures {
    faces: Shared,
    of: BTreeMap<u32, Pictured>,
}

/// Those of one document.
struct Pictured {
    /// The one that is made, of the page at a moment in milliseconds since it began, by its own clock.
    now: Option<(f64, Painting)>,
    /// One that nobody has yet, and when the page was so.
    done: Option<(f64, Box<Picture>)>,
    /// What the last one shows.
    seen: Option<Shows>,
    /// Whether the last one needs a font that comes, and whether one came since it was begun.
    waits: bool,
    heard: bool,
    /// Whether the window takes another picture, as Chrome's BeginFrame says it, and whether the page at rest is to have a frame for one, since
    /// it showed something else while the window took none or since a font came.
    looks: bool,
    is_owed: bool,
    /// When the page shows something else by its animations alone, in milliseconds since it began: known once it is painted.
    moves: Option<f64>,
    /// What is painted of the page by parts, for the next picture.
    parts: Parts,
    /// What its next pictures are made of as long as nothing else changes it, and the last of these, which nobody has yet.
    motion: Option<Motion>,
    moved: Option<(f64, Further)>,
    /// Until when the page showed what these show, where that was asked before anybody had them.
    until: f64,
    /// Who wants to know when it is painted as it was at a moment, by a number, and whether it is.
    asked: Vec<(u32, f64, bool)>,
}

/// What the visit shows now.
pub enum Shown {
    Page(Box<Picture>),
    /// The picture before with this in it.
    Moves(Further),
}

/// The first frame that is no sooner than so many milliseconds after that moment, and behind it.
fn frame_at(at: f64, later: f64) -> f64 {
    let next = (at / FRAME + 0.01).floor() * FRAME + FRAME;
    (at + later).max(next)
}

impl Default for Pictured {
    fn default() -> Pictured {
        Pictured {
            now: None,
            done: None,
            seen: None,
            waits: false,
            heard: false,
            looks: true,
            is_owed: false,
            moves: None,
            parts: Parts::default(),
            motion: None,
            moved: None,
            until: 0.0,
            asked: Vec::new(),
        }
    }
}

impl Pictures {
    /// Lets go of what is kept for the next ones.
    pub fn let_go(&mut self) {
        self.of.values_mut().for_each(Pictured::let_go);
    }

    /// When what moves in the pictures that the window has last has a frame, as long as the window takes any.
    pub(crate) fn moves_at(&self) -> Option<f64> {
        let all = self.of.values().filter_map(Pictured::moves_at);
        all.min_by(f64::total_cmp)
    }

    /// Another document stands beside the first.
    pub(crate) fn begins(&mut self, number: u32) {
        self.of.insert(number, Pictured::default());
    }

    fn numbers(&self) -> Vec<u32> {
        self.of.keys().copied().collect()
    }
}

impl Pictured {
    fn let_go(&mut self) {
        (self.now, self.seen, self.motion) = (None, None, None);
    }

    /// What it shows at this moment is what the last picture shows, which may be on its way.
    fn stands(&mut self, at: f64) {
        if self.is_told() {
            self.until = at;
        } else if !self.waits {
            self.is_painted(at);
        }
    }

    /// It is painted as it was at this moment.
    fn is_painted(&mut self, at: f64) {
        let own = self.asked.iter_mut().filter(|(_, asked, _)| *asked <= at);
        own.for_each(|(.., is_painted)| *is_painted = true);
    }

    /// Whether there is one that nobody has yet.
    fn is_told(&self) -> bool {
        self.done.is_some() || self.moved.is_some()
    }

    /// When what moves in the picture that the window has last has a frame, as long as the window takes any. At once where one is owed.
    fn moves_at(&self) -> Option<f64> {
        let at = if self.is_owed { Some(0.0) } else { self.moves };
        at.filter(|_| self.looks && self.now.is_none() && self.done.is_none())
    }
}

impl Explorer<'_> {
    /// Has the visit of a person painted, with these fonts.
    pub fn paints_with(&mut self, faces: Shared) {
        debug_assert!(self.person.is_some(), "nobody looks at a path of many");
        self.pictures = Some(Pictures {
            faces,
            of: BTreeMap::from([(0, Pictured::default())]),
        });
    }

    /// Lets those go of documents that are gone.
    pub(crate) fn drops_gone(&mut self) {
        let Some(pictures) = &mut self.pictures else {
            return;
        };
        let (pages, world) = (&mut self.pages, &mut self.world);
        pictures
            .of
            .retain(|number, _| pages.has_document(world, *number));
    }

    /// The document is to be painted as it is now, which `is_drawn` says under this number.
    pub(crate) fn draws(&mut self, document: u32, number: u32) {
        let at = self.since();
        if let Some(pictures) = self.pictured(document) {
            pictures.asked.push((number, at, false));
        }
    }

    /// What was asked by `draws` and has its picture, or had it before: the document, the number, and the moment of the asking.
    pub fn is_drawn(&mut self) -> Vec<(u32, u32, f64)> {
        let mut all = Vec::new();
        for (document, of) in self.pictures.iter_mut().flat_map(|of| &mut of.of) {
            let own = of.asked.extract_if(.., |(.., is_painted)| *is_painted);
            all.extend(own.map(|(number, at, _)| (*document, number, at)));
        }
        all
    }

    /// Those of a document, while it is there.
    fn pictured(&mut self, number: u32) -> Option<&mut Pictured> {
        self.pictures.as_mut()?.of.get_mut(&number)
    }

    /// The window takes another picture of a document from now on, or no more until it says so: while it takes none nothing moves. Whether the
    /// visit goes on for one.
    pub fn looks(&mut self, number: u32, is_on: bool) -> bool {
        let Some(pictures) = self.pictured(number) else {
            return false;
        };
        pictures.looks = is_on;
        let goes_on = is_on && pictures.is_owed;
        if goes_on {
            self.wakes();
        }
        goes_on
    }

    /// The visit is at a moment that its animations have a frame at.
    pub(crate) fn moved(&mut self) {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        for number in numbers.unwrap_or_default() {
            // It has a frame of the page.
            if self.pictured(number).is_some_and(|of| of.is_owed) {
                continue;
            }
            self.pages.moves(&mut self.world, number);
            if !self.follows(number)
                && let Some(pictures) = self.pictured(number)
            {
                // The next picture says when something moves, be the page the same or not.
                (pictures.moves, pictures.seen) = (None, None);
                self.document_shows(number);
            }
        }
    }

    /// Has the page shown by the last picture with other maps and opacities in it, if it is no more than that.
    fn follows(&mut self, number: u32) -> bool {
        let motion = self.pictured(number).and_then(|of| of.motion.take());
        let Some(mut motion) = motion else {
            return false;
        };
        let faces = &self.pictures.as_ref().expect("just seen").faces;
        let world = &mut self.world;
        let followed = self.pages.follows(world, number, &mut motion, faces);
        let Some((further, next)) = followed else {
            return false;
        };
        let shows = self.pages.shows(&mut self.world, number);
        let at = self.since();
        let pictures = self.pictured(number).expect("just seen");
        pictures.seen = shows;
        (pictures.motion, pictures.moves) = (Some(motion), next.map(|later| frame_at(at, later)));
        if let Some(further) = further {
            let (_, mut all) = pictures.moved.take().unwrap_or_default();
            all.follow(further);
            pictures.moved = Some((at, all));
        }
        true
    }

    /// Whether there is a picture that [`Explorer::picture`] gives.
    pub fn is_painted(&self) -> bool {
        let mut all = self.pictures.iter().flat_map(|of| of.of.values());
        all.any(Pictured::is_told)
    }

    /// Has the page that runs, which is the visit's, have a frame where it shows something else than its last picture. Whether it had none to
    /// come.
    pub(crate) fn asks_frames(&mut self) -> bool {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        let mut is_new = false;
        for number in numbers.unwrap_or_default() {
            let has_one = self.pages.has_frame(&mut self.world, number);
            let pictures = self.pictured(number).expect("it is one of them");
            pictures.is_owed = false;
            // Behind the frame that is to come `visit_shows` looks.
            if has_one && pictures.looks {
                continue;
            }
            let shows = self.pages.shows(&mut self.world, number);
            let at = self.since();
            let pictures = self.pictured(number).expect("it is one of them");
            if shows.is_none() {
                continue;
            }
            if shows == pictures.seen {
                pictures.stands(at);
            } else if pictures.looks {
                is_new |= self.pages.asks_frame(&mut self.world, number);
            } else {
                pictures.is_owed = true;
            }
        }
        is_new
    }

    /// The path that runs is the visit, and a frame of it is over.
    pub(crate) fn visit_shows(&mut self) {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        for number in numbers.unwrap_or_default() {
            self.document_shows(number);
        }
    }

    fn document_shows(&mut self, number: u32) {
        let shows = self.pages.shows(&mut self.world, number);
        let at = self.since();
        let Some((pictures, shows)) = self.pictured(number).zip(shows) else {
            return;
        };
        if pictures.seen == Some(shows) {
            pictures.stands(at);
            return;
        }
        if self.follows(number) {
            return;
        }
        let pictures = self.pictured(number).expect("just seen");
        pictures.seen = Some(shows);
        (pictures.motion, pictures.heard) = (None, false);
        pictures.now = Some((at, Painting::default()));
    }

    /// A font came. Whether the visit goes on for a picture that waited for one.
    pub(crate) fn picture_hears(&mut self) -> bool {
        let all = self.pictures.iter_mut().flat_map(|of| of.of.values_mut());
        let mut has_waited = false;
        for pictures in all {
            pictures.heard = true;
            if std::mem::take(&mut pictures.waits) {
                (pictures.seen, pictures.is_owed) = (None, true);
                has_waited = true;
            }
        }
        if has_waited {
            self.wakes();
        }
        has_waited
    }

    /// Goes on with the pictures of the visit, which runs, by this work, which is none of the page's. Ready once none is to be made, and the
    /// page goes on.
    pub(crate) fn paints(&mut self, work: &mut Work) -> Poll<()> {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        for number in numbers.unwrap_or_default() {
            let faces = self.pictures.as_ref().expect("just seen").faces.clone();
            let pictures = self.pictured(number).expect("it is one of them");
            let Some((at, mut painting)) = pictures.now.take() else {
                continue;
            };
            let parts = std::mem::take(&mut pictures.parts);
            painting.parts = parts;
            let world = &mut self.world;
            let step = self.pages.paint(world, number, &mut painting, &faces, work);
            let pictures = self.pictured(number).expect("just seen");
            pictures.parts = std::mem::take(&mut painting.parts);
            match step {
                Poll::Pending => {
                    pictures.now = Some((at, painting));
                    return Poll::Pending;
                }
                Poll::Ready(Some(picture)) => {
                    let (later, motion) = painting.moves();
                    // As it stands now, since the picture may have brought its animations to its time.
                    let shows = self.pages.shows(&mut self.world, number);
                    let pictures = self.pictured(number).expect("just seen");
                    pictures.seen = shows;
                    pictures.moves = later.map(|later| frame_at(at, later));
                    pictures.motion = motion;
                    (pictures.done, pictures.moved) = (Some((at, Box::new(picture))), None);
                    pictures.waits = false;
                }
                // It may have come since the picture saw that it needs it.
                Poll::Ready(None) if pictures.heard => pictures.seen = None,
                Poll::Ready(None) => pictures.waits = true,
            }
            self.pages.is_painted(&mut self.world, number);
        }
        Poll::Ready(())
    }

    /// The next picture that is whole, with the number of its document, and when the page was so.
    pub fn picture(&mut self) -> Option<(u32, f64, Shown)> {
        let mut all = self.pictures.iter_mut().flat_map(|of| &mut of.of);
        all.find_map(|(number, of)| {
            let (at, shown) = match of.done.take() {
                Some((at, picture)) => (at, Shown::Page(picture)),
                None => {
                    let (at, moves) = of.moved.take()?;
                    (at, Shown::Moves(moves))
                }
            };
            let is_last = !of.is_told();
            of.is_painted(if is_last { at.max(of.until) } else { at });
            Some((*number, at, shown))
        })
    }
}
