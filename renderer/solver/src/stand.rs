//! Where a path stands: its world, or what makes the world again. A path is what its sources held and what it answered, so a
//! world that waits is kept only for the work it saves, and goes where memory is short.

use crate::explorer::Explorer;
use crate::network::Given;
use crate::queue::Rank;
use crate::station::Station;
use crate::trail::Trail;
use crate::way::{Answered, Later, Start, Way};
use renderer_base::Text;
use renderer_heap::Root;
use renderer_js::store::Name;
use std::rc::Rc;

/// Where a path stood whose world went.
#[derive(Clone)]
pub(crate) struct Replay {
    answers: Trail<Answered>,
    /// Those of them that its texts do not give, which the page has to say again.
    told: Trail<u32>,
    /// The answers to its requests that it had.
    came: Trail<Given>,
    /// How many acts were done to it.
    acts: usize,
    /// The last station on its way.
    pub station: Option<Rc<Station>>,
    /// What the page did until there.
    work: u64,
    /// It is there for the other side of its next question.
    pub parts: Option<Box<Parts>>,
}

/// What of a side is there before the path has come to its question.
#[derive(Clone)]
pub(crate) struct Parts {
    pub question: u32,
    pub answer: bool,
    /// Its place in the order.
    pub rank: Rank,
}

impl Replay {
    pub fn of(way: &Way) -> Replay {
        Replay {
            answers: way.answers().clone(),
            told: way.told().clone(),
            came: way.requests.given.clone(),
            acts: way.acts.len(),
            station: way.station.clone(),
            work: way.work,
            parts: None,
        }
    }

    pub fn answers(&self) -> &Trail<Answered> {
        &self.answers
    }

    /// Whether one of the two is the other as it was further back.
    pub fn is_beside(&self, other: &Replay) -> bool {
        let (first, last) = match self.answers.len() <= other.answers.len() {
            true => (self, other),
            false => (other, self),
        };
        self.acts == other.acts
            && self.came.is_same(&other.came)
            && last
                .answers
                .first(first.answers.len())
                .is_same(&first.answers)
            && last.told.first(first.told.len()).is_same(&first.told)
    }

    /// How many questions it was asked, how many of the answers it was told, what the page had done, and the last station.
    pub fn counts(&self) -> (u32, u32, u64, Option<Rc<Station>>) {
        (
            self.answers.len(),
            self.told.len(),
            self.work,
            self.station.clone(),
        )
    }

    /// The path as it was where these were its `counts`.
    pub fn at(
        &self,
        (answers, told, work, station): (u32, u32, u64, Option<Rc<Station>>),
    ) -> Replay {
        Replay {
            answers: self.answers.first(answers),
            told: self.told.first(told),
            work,
            station,
            ..self.clone()
        }
    }

    pub fn parts(self, parts: Parts) -> Replay {
        Replay {
            parts: Some(parts.into()),
            ..self
        }
    }

    /// Whether the page has come to where the path stood.
    pub fn is_there(&self, way: &Way) -> bool {
        self.parts.is_none()
            && way.questions() >= self.answers.len()
            && way.work >= self.work
            && way.requests.count >= self.came.len()
            && way.acts.len() >= self.acts
    }

    /// The next answer to a request, if the path had one more.
    pub fn given(&self, way: &Way) -> Option<Given> {
        self.came.get(way.requests.count).copied()
    }

    /// The next question and its answer, or `None` where the path had not come to it.
    pub fn next(&self, way: &Way) -> Option<Answered> {
        self.answers.get(way.questions()).copied()
    }

    /// The number of the next question, where the path had come to it.
    pub fn question(&self, way: &Way) -> Option<u32> {
        let next = self.next(way).map(|asked| asked.question);
        next.or_else(|| self.parts.as_ref().map(|of| of.question))
    }

    /// The page is where the path stood: it has what that had, and not once more.
    pub fn is_over(&self, way: &mut Way) {
        way.joins(&self.answers, &self.told, &self.came);
        way.station.clone_from(&self.station);
    }

    /// Whether the page answered the questions of the path by itself where it did, once it was asked them all.
    pub fn has_answered(&self, way: &Way) -> bool {
        way.questions() < self.answers.len() || way.told().len() == self.told.len()
    }

    /// The path is asked its next question at this place. In a build with asserts, whether that is where the path of before was asked it, and behind
    /// as much work.
    #[cfg(not(debug_assertions))]
    pub fn meets(&self, _: &Way, _: (u32, u32)) {}

    #[cfg(debug_assertions)]
    pub fn meets(&self, way: &Way, place: (u32, u32)) {
        let was = self.answers.get(way.questions());
        // Behind the last there is the one of a side, or none before the path has done as much.
        let is_other = match was {
            Some(was) => (was.place, was.work) != (place, way.work),
            None if self.parts.is_some() => self.work != way.work,
            None => way.work < self.work,
        };
        if is_other {
            drifts(&format!(
                "it is asked at {place:?} what was {was:?}: {}",
                self.says(way)
            ));
        }
    }

    /// How far the path is on its way there.
    pub fn says(&self, way: &Way) -> String {
        format!(
            "{} of {} questions, {} of {} of which were told, {} of {} answers to requests, {} of {} acts, {} of {} units of work",
            way.questions(),
            self.answers.len(),
            way.told().len(),
            self.told.len(),
            way.requests.count,
            self.came.len(),
            way.acts.len(),
            self.acts,
            way.work,
            self.work,
        )
    }
}

/// A page that ran again did not come to where the path stood: something that it read is not in what the path keeps. In a dev build that ends
/// the program, and in a release the path.
#[cold]
pub(crate) fn drifts(words: &str) {
    if cfg!(debug_assertions) {
        panic!("a page that ran again went another way than the path: {words}");
    }
    renderer_base::check::reached(
        file!(),
        line!(),
        "a page that ran again went another way than the path did, which ends there",
    );
}

pub(crate) struct Stand {
    /// `None` where a page has to run again with the path's texts, from the last station on its way that stands or from the start, and is told its
    /// answers.
    pub root: Option<Root>,
    /// The answer of the path's last question, where its world was not told it yet: writing it takes more than all else that a side which waits for
    /// its first turn has for itself.
    pub tells: Option<bool>,
    pub way: Way,
    /// The answers, as long as the page is on its way there.
    pub replay: Option<Rc<Replay>>,
    /// The work that the page took on its way there, less what it did since. It goes on before others until that is even: two
    /// paths that push each other out would run in place.
    pub owed: u64,
}

impl Stand {
    pub fn at(root: Root, way: Way) -> Stand {
        Stand {
            root: Some(root),
            tells: None,
            way,
            replay: None,
            owed: 0,
        }
    }

    /// The side of a question that a path which goes on did not take: `root` is where it was asked.
    pub fn beside(root: Root, way: Way, answer: bool) -> Stand {
        Stand {
            tells: Some(answer),
            ..Stand::at(root, way)
        }
    }

    /// A path before its first step.
    pub fn start(way: Way) -> Stand {
        Stand {
            root: None,
            tells: None,
            way,
            replay: None,
            owed: 0,
        }
    }

    /// What makes it again.
    pub fn traced(self) -> (Start, Replay) {
        let replay = self.replay.map(|of| Replay::clone(&of));
        let replay = replay.unwrap_or_else(|| Replay::of(&self.way));
        (Start::of(&self.way, self.way.all_texts()), replay)
    }

    /// The path `of` as it was when it read the source first, `way`, where it finds this text, and in others what it held.
    pub fn behind(way: &Way, of: &Way, source: Name, held: Text) -> Stand {
        let mut start = way.start(Later::behind(&Way::default(), of, source, held));
        start.due = of.all_acts(0);
        Stand {
            root: None,
            tells: None,
            way: start,
            replay: Some(Replay::of(way).into()),
            owed: 0,
        }
    }

    /// Lets the world go.
    pub fn let_go(&mut self) {
        self.way.let_go();
        if self.root.take().is_none() {
            return;
        }
        self.tells = None;
        let replay = self.replay.take();
        self.owed = 0;
        self.replay = Some(replay.unwrap_or_else(|| Replay::of(&self.way).into()));
        self.way = self.way.start(self.way.all_texts());
    }
}

impl Explorer<'_> {
    /// Lets what waits go until there is memory for the next step of the path that runs, and for a part of all beside that, so that it is not looked at
    /// again with the next. Those go first that would wait longest, twice as many each time, since only a look at the whole heap says what that
    /// gave back. Whether there is any: without it nothing that waits has a world left.
    pub(crate) fn make_room(&mut self) -> bool {
        let (heap, most) = (self.heap.clone(), self.most);
        let (mut gone, mut look) = (0, 1);
        let mut has_room = || {
            gone += 1;
            if gone < look {
                return false;
            }
            look *= 2;
            heap.trim();
            let beside = renderer_heap::taken().saturating_sub(heap.taken());
            heap.limit((most - most / SPARE).saturating_sub(beside));
            heap.has_room()
        };
        self.lets_go(&mut has_room);
        // What there is may do, though less went than was to.
        self.has_memory()
    }

    fn lets_go(&mut self, mut has_room: &mut dyn FnMut() -> bool) -> bool {
        for seek in self.again.iter_mut().rev() {
            seek.let_go();
            if has_room() {
                return true;
            }
        }
        if self.queue.let_go(&mut has_room) {
            return true;
        }
        let placed = self.uncalled.in_place.bases();
        for base in placed.chain(self.uncalled.bases.iter_mut().rev()) {
            base.stand.let_go();
            if has_room() {
                return true;
            }
        }
        for base in self.talks.bases() {
            base.stand.let_go();
            if has_room() {
                return true;
            }
        }
        if self.stations.let_go(&mut has_room) {
            return true;
        }
        if let Some(pictures) = &mut self.pictures {
            pictures.let_go();
            if has_room() {
                return true;
            }
        }
        // One that comes back goes on before all others until it has done more than that took.
        if self.queue.lets_owed_go(&mut has_room) {
            return true;
        }
        if self.person.is_some() {
            // What the person did to it would not be done to it again.
            return false;
        }
        let visit = self.visit.iter_mut().map(|path| &mut **path);
        let outside = self.outside.iter_mut();
        let kept = self.kept.paths().rev();
        for path in self.network.paths().chain(outside).chain(kept).chain(visit) {
            path.stand.let_go();
            if has_room() {
                return true;
            }
        }
        self.heap.trim();
        false
    }
}

/// One part in so many of all memory is won back at once.
///
/// A placeholder: a part of what waits goes earlier than it had to, and is made again for that if its turn comes meanwhile.
const SPARE: usize = 16;
