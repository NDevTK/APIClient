//! The pictures of the visit: whenever its page shows something else, the page is painted as it stands where its path rests, and between two
//! of its tasks while it does not. Each document whose container is in another renderer has its own, by the number of `Pages::feed`.

use crate::explorer::Explorer;
use renderer_base::Work;
use renderer_faces::Shared;
use renderer_heap::Root;
use renderer_page::picture::{Further, Motion, Painting, Parts, Picture, Shows, Styled};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::task::Poll;

/// How much more work than a picture took the page does before it has another while it does not rest: a load is made a fifth longer by its
/// pictures at most.
///
/// A placeholder: Chrome 159 has a frame every 100 ms at least while it parses, and how long a picture takes was measured on no real site.
const BETWEEN: u64 = 4;

/// A frame of a screen that shows 60 of them in a second.
const FRAME: f64 = 1000.0 / 60.0;

/// The page as it stood at a moment, in milliseconds since it began, by its own clock.
struct Moment {
    at: f64,
    root: Root,
}

#[derive(Default)]
pub(crate) struct Pictures {
    faces: Shared,
    of: BTreeMap<u32, Pictured>,
}

/// Those of one document.
struct Pictured {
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
    /// Whether the window takes another picture, as Chrome's BeginFrame says it.
    looks: bool,
    /// When the page shows something else by its animations alone, in milliseconds since it began: known once it is painted.
    moves: Option<f64>,
    /// What is painted of the page by parts, for the next picture.
    parts: Parts,
    /// What its next pictures are made of as long as nothing else changes it, and the last of these, which nobody has yet.
    motion: Option<Motion>,
    moved: Option<(f64, Further)>,
    /// What the page has of the last one: see `Pages::takes`.
    ahead: Option<Arc<Styled>>,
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
            next: None,
            seen: None,
            waits: false,
            heard: false,
            last: 0,
            spent: 0,
            looks: true,
            moves: None,
            parts: Parts::default(),
            motion: None,
            moved: None,
            ahead: None,
            asked: Vec::new(),
        }
    }
}

impl Pictures {
    /// Lets the worlds go that are kept for what is not painted yet.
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
        (self.now, self.next, self.seen) = (None, None, None);
        (self.motion, self.ahead) = (None, None);
    }

    /// It is painted as it was at this moment.
    fn is_painted(&mut self, at: f64) {
        let own = self.asked.iter_mut().filter(|(_, asked, _)| *asked <= at);
        own.for_each(|(.., is_painted)| *is_painted = true);
    }

    /// When what moves in the picture that the window has last has a frame, as long as the window takes any.
    fn moves_at(&self) -> Option<f64> {
        let is_free = self.looks && self.now.is_none();
        self.moves.filter(|_| is_free)
    }
}

impl Explorer<'_> {
    /// Has the visit painted, with these fonts.
    pub fn paints_with(&mut self, faces: Shared) {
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

    /// The window takes another picture of a document from now on, or no more until it says so: while it takes none nothing moves.
    pub fn looks(&mut self, number: u32, is_on: bool) {
        if let Some(pictures) = self.pictured(number) {
            pictures.looks = is_on;
        }
    }

    /// The visit is at a moment that its animations have a frame at.
    pub(crate) fn moved(&mut self) {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        for number in numbers.unwrap_or_default() {
            self.pages.moves(&mut self.world, number);
            if !self.follows(number)
                && let Some(pictures) = self.pictured(number)
            {
                // The next picture says when something moves, be the page the same or not.
                (pictures.moves, pictures.seen) = (None, None);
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

    /// The page went on to this while a picture of it was painted, which is the last one by now.
    fn goes_on_with(&mut self, number: u32, Moment { at, root }: Moment) {
        self.enter(root);
        let is_followed = self.follows(number);
        let root = self.leave();
        if !is_followed {
            let pictures = self.pictured(number).expect("it paints");
            pictures.now = Some((Moment { at, root }, Painting::default()));
        }
    }

    /// Whether [`Explorer::paint`] has something to do.
    pub fn is_painting(&self) -> bool {
        let mut all = self.pictures.iter().flat_map(|of| of.of.values());
        all.any(|of| of.moved.is_some() || of.now.is_some() && !of.waits)
    }

    /// Whether the visit, which did so much work, has another picture before it rests.
    pub(crate) fn shows_more(&self, work: u64) -> bool {
        let is_due = |of: &Pictured| {
            let is_painted = of.now.is_none();
            is_painted && work.saturating_sub(of.last) > of.spent * BETWEEN
        };
        let mut all = self.pictures.iter().flat_map(|of| of.of.values());
        all.any(is_due)
    }

    /// The path that runs is the visit, which did so much work, and no task of it runs or it rests.
    pub(crate) fn visit_shows(&mut self, work: u64) {
        let numbers = self.pictures.as_ref().map(Pictures::numbers);
        for number in numbers.unwrap_or_default() {
            self.document_shows(number, work);
        }
    }

    fn document_shows(&mut self, number: u32, work: u64) {
        let ahead = self.pictured(number).and_then(|of| of.ahead.take());
        if let Some(ahead) = ahead {
            self.pages.takes(&mut self.world, number, &ahead);
        }
        let shows = self.pages.shows(&mut self.world, number);
        let at = self.since();
        let Some(pictures) = self.pictured(number) else {
            return;
        };
        // It is asked again once more is done, be there a picture or none.
        (pictures.last, pictures.spent) = (work, 0);
        let Some(shows) = shows else {
            return;
        };
        if pictures.seen == Some(shows) {
            if pictures.now.is_none() && pictures.moved.is_none() {
                pictures.is_painted(at);
            }
            return;
        }
        if self.follows(number) {
            return;
        }
        let root = self.world.fork_to_show();
        let pictures = self.pictured(number).expect("just seen");
        pictures.seen = Some(shows);
        (pictures.motion, pictures.moved) = (None, None);
        let moment = Moment { at, root };
        match &pictures.now {
            None => pictures.now = Some((moment, Painting::default())),
            Some(_) => pictures.next = Some(moment),
        }
    }

    pub(crate) fn picture_hears(&mut self) {
        let all = self.pictures.iter_mut().flat_map(|of| of.of.values_mut());
        for pictures in all {
            (pictures.waits, pictures.heard) = (false, true);
        }
    }

    /// Goes on with the next picture of each document by so much work, which is none of the solver's. One that is whole, with the number of
    /// its document, and when the page was so.
    pub fn paint(&mut self, quantum: u32) -> Option<(u32, f64, Shown)> {
        let numbers = self.pictures.as_ref()?.numbers();
        numbers.into_iter().find_map(|number| {
            let (at, shown) = self.paint_of(number, quantum)?;
            Some((number, at, shown))
        })
    }

    fn paint_of(&mut self, number: u32, quantum: u32) -> Option<(f64, Shown)> {
        let faces = self.pictures.as_ref()?.faces.clone();
        let pictures = self.pictured(number)?;
        if let Some((at, moves)) = pictures.moved.take() {
            pictures.is_painted(at);
            return Some((at, Shown::Moves(moves)));
        }
        let pictures = self.pictured(number).filter(|of| !of.waits)?;
        let (Moment { at, root }, mut painting) = pictures.now.take()?;
        let parts = std::mem::take(&mut pictures.parts);
        self.enter(root);
        let work = &mut Work::new(quantum);
        painting.parts = parts;
        let step = self
            .pages
            .paint(&mut self.world, number, &mut painting, &faces, work);
        let root = self.leave();
        let pictures = self.pictured(number).expect("just seen");
        pictures.spent += work.charged();
        pictures.parts = std::mem::take(&mut painting.parts);
        match step {
            Poll::Ready(Some(picture)) => {
                pictures.ahead = painting.ahead();
                let (later, motion) = painting.moves();
                pictures.moves = later.map(|later| frame_at(at, later));
                pictures.motion = motion;
                pictures.is_painted(at);
                if let Some(next) = pictures.next.take() {
                    self.goes_on_with(number, next);
                }
                Some((at, Shown::Page(Box::new(picture))))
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
