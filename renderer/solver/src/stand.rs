//! Where a path stands: its world, or what makes the world again. A path is what its sources held and what it answered, so a
//! world that waits is kept only for the work it saves, and goes where memory is short.

use crate::explorer::{Explorer, Item};
use crate::network::Given;
use crate::way::{Later, Way};
use renderer_base::Text;
use renderer_heap::Root;
use renderer_js::store::Name;
use std::rc::Rc;

/// Where a path stood whose world went.
pub(crate) struct Replay {
    answers: Vec<bool>,
    /// How many of them its texts do not give, which the page has to say again.
    given: u32,
    /// The answers to its requests that it had, the first first.
    came: Vec<Given>,
    /// How many acts were done to it.
    acts: usize,
    /// What the page did until there.
    work: u64,
}

impl Replay {
    fn of(way: &Way) -> Rc<Replay> {
        let mut answers: Vec<bool> = way.answers().iter().copied().collect();
        answers.reverse();
        let mut came: Vec<Given> = way.requests.given.iter().copied().collect();
        came.reverse();
        Rc::new(Replay {
            answers,
            given: way.given_answers(),
            came,
            acts: way.acts.len(),
            work: way.work,
        })
    }

    /// Whether the page has come to where the path stood.
    pub fn is_there(&self, way: &Way) -> bool {
        way.questions() as usize >= self.answers.len()
            && way.work >= self.work
            && way.requests.count as usize >= self.came.len()
            && way.acts.len() >= self.acts
    }

    /// The next answer to a request, if the path had one more.
    pub fn given(&self, way: &Way) -> Option<Given> {
        self.came.get(way.requests.count as usize).copied()
    }

    /// The answer to the next question, or `None` where the path had not come to it.
    pub fn next(&self, way: &Way) -> Option<bool> {
        self.answers.get(way.questions() as usize).copied()
    }

    /// Whether the page answered the questions of the path by itself where it did, once it was asked them all.
    pub fn has_answered(&self, way: &Way) -> bool {
        (way.questions() as usize) < self.answers.len() || way.given_answers() == self.given
    }

    /// How far the path is on its way there.
    pub fn says(&self, way: &Way) -> String {
        format!(
            "{} of {} questions, {} of {} of which were told, {} of {} answers to requests, {} of {} acts, {} of {} units of work",
            way.questions(),
            self.answers.len(),
            way.given_answers(),
            self.given,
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
    /// `None` where a page has to run again with the path's texts from the start, and is told its answers.
    pub root: Option<Root>,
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
            way,
            replay: None,
            owed: 0,
        }
    }

    /// A path that has yet to begin.
    pub fn new(way: Way) -> Stand {
        Stand {
            root: None,
            way,
            replay: None,
            owed: 0,
        }
    }

    /// The path `of` as it was when it read the source first, `way`, where it finds this text, and in others what it held.
    pub fn behind(way: &Way, of: &Way, source: Name, held: Text) -> Stand {
        let mut start = way.start(Later::behind(&Way::default(), of, source, held));
        start.due = of.all_acts(0);
        Stand {
            root: None,
            way: start,
            replay: Some(Replay::of(way)),
            owed: 0,
        }
    }

    /// The same of a path whose world went.
    pub fn gone(way: Way) -> Stand {
        Stand {
            root: None,
            replay: Some(Replay::of(&way)),
            way: way.start(way.all_texts()),
            owed: 0,
        }
    }

    /// Lets the world go.
    ///
    /// Residual: it is made again from the page's start and not from the nearest world that still stands on its way there. The diff that
    /// keeps some of those for the paths that parted behind them shortens the way back; it shows as turns in which nothing new is asked.
    pub fn let_go(&mut self) {
        self.way.let_go();
        if self.root.take().is_none() {
            return;
        }
        let replay = self.replay.take();
        self.owed = 0;
        self.replay = Some(replay.unwrap_or_else(|| Replay::of(&self.way)));
        self.way = self.way.start(self.way.all_texts());
    }
}

impl Item {
    pub(crate) fn let_go(&mut self) {
        match self {
            Item::World(waiting) => {
                waiting.stand.let_go();
                if let Some(aim) = &mut waiting.aim {
                    aim.let_go();
                }
            }
            Item::Side(side) => side.let_go(),
            Item::Seek(seek) => seek.let_go(),
            Item::Attack(attack) => attack.let_go(),
        }
    }
}

impl Explorer<'_> {
    /// Lets worlds go until there is memory for the next step of the path that runs. Those go first that would wait longest,
    /// twice as many each time, since only a look at the whole heap says what that gave back. Whether there is any: without
    /// it nothing that waits has a world left.
    pub(crate) fn make_room(&mut self) -> bool {
        let heap = self.heap.clone();
        let (mut gone, mut look) = (0, 1);
        let mut has_room = || {
            gone += 1;
            if gone < look {
                return false;
            }
            look *= 2;
            heap.trim();
            heap.has_room()
        };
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
        if let Some(pictures) = &mut self.pictures {
            pictures.let_go();
            if has_room() {
                return true;
            }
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
        self.heap.has_room()
    }
}
