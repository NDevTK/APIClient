//! A path that waits with neither its world nor what the driver knows of it: no more than makes both again, most of which it shares with those
//! that it parted from.

use crate::explorer::{Aim, Item, Side, Waiting};
use crate::queue::Rank;
use crate::rounds::Round;
use crate::stand::{Parts, Replay, Stand};
use crate::trail::Trail;
use crate::way::{Answered, LOOP, Start, Way};
use std::rc::Rc;

pub(crate) struct Gone {
    pub start: Start,
    replay: Replay,
    /// It is the other side of the next question of that path, at this place, with this answer.
    parts: Option<(u32, (u32, u32), bool)>,
    from: u32,
    others: Trail<Answered>,
    pub aim: Option<Box<Aim>>,
    pub rank: Rank,
    pub lane: Laned,
}

/// What the lane of an item takes from its path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Laned {
    /// See [`Way::count_steps`].
    pub steps: usize,
    /// See [`Way::repeats`].
    pub repeats: u32,
    /// Its path is the visit's until the first act on it, and goes on from there with what is there.
    pub is_visits_with_acts: bool,
    /// Its path found an item in the storage that the visit has not.
    pub has_items: bool,
}

impl Laned {
    pub fn of(way: &Way) -> Laned {
        let is_visits = way.given() == 0 && way.sources.count_changed() == 0;
        Laned {
            steps: way.count_steps(),
            repeats: way.repeats,
            is_visits_with_acts: is_visits && way.made.len() == 0 && way.has_acts(),
            has_items: way.has_items(),
        }
    }

    /// Of what parted from the path.
    pub fn beside(way: &Way) -> Laned {
        Laned {
            is_visits_with_acts: false,
            ..Laned::of(way)
        }
    }
}

impl Gone {
    fn of_path(path: Waiting) -> Gone {
        let Waiting {
            stand,
            from,
            others,
            aim,
            rank,
        } = path;
        stand.way.let_go();
        let lane = Laned::of(&stand.way);
        let (start, replay) = stand.traced();
        Gone {
            start,
            replay,
            parts: None,
            from,
            others,
            aim: aim.map(|mut aim| {
                aim.let_go();
                aim.into()
            }),
            rank,
            lane,
        }
    }

    /// The path that was asked is made again up to the question, where the side parts from it as it did before.
    pub fn of_side(side: &Side) -> Gone {
        let of = &side.from;
        let (question, place) = of.question_at().expect("it was asked it");
        Gone {
            start: Start::of(of, of.all_texts()),
            replay: Replay::of(of),
            parts: Some((question, place, side.answer)),
            from: of.questions() + 1,
            others: Trail::default(),
            aim: None,
            rank: side.rank.clone(),
            lane: Laned::beside(of),
        }
    }

    pub fn question(&self) -> Option<u32> {
        self.parts.map(|(question, ..)| question)
    }

    /// Whether it is a side that waits for its first turn. `number`: its own in the queue.
    pub fn is_side(&self, number: u64) -> bool {
        let is_side = self.parts.is_some() && self.aim.is_none() && self.others.len() == 0;
        is_side && self.rank.one_arm().is_some() && self.rank.is_new(number)
    }

    /// Whether both are sides of one path, at questions of one arm.
    pub fn is_beside(&self, other: &Gone) -> bool {
        let asked = |of: &Gone| of.parts.map(|(_, place, answer)| (place, answer));
        asked(self) == asked(other)
            && self.lane == other.lane
            && self.rank.call == other.rank.call
            && self.rank.one_arm() == other.rank.one_arm()
            && self.start.is_same(&other.start)
            && self.replay.is_beside(&other.replay)
    }

    /// The question before that of a side which its path was asked at the same place, where it is not far, and answered as it did this one.
    pub fn previous(&self) -> Option<u32> {
        let (_, place, answer) = self.parts?;
        let mut last = self.replay.answers().iter().take(LOOP);
        let found = last.find(|of| of.place == place && of.answer != answer);
        found.map(|of| of.question)
    }

    /// Whether the path was asked more here than there.
    pub fn is_behind(&self, other: &Gone) -> bool {
        self.replay.counts().0 > other.replay.counts().0
    }

    pub fn round(&self, number: u64) -> Round {
        let (answers, told, work, station) = self.replay.counts();
        debug_assert_eq!(
            self.from,
            answers + 1,
            "a side is asked what is behind its question"
        );
        Round {
            question: self.question().expect("a side stands at one"),
            answers,
            told,
            asked: self.rank.asked,
            led: self.rank.led(),
            number,
            work,
            station,
        }
    }

    /// The side of its path that was there at this round.
    pub fn at(&self, of: Round) -> Gone {
        let mut rank = self.rank.clone();
        rank.stands(&of);
        let (_, place, answer) = self.parts.expect("a side stands at a question");
        Gone {
            start: self.start.clone(),
            replay: (self.replay).at((of.answers, of.told, of.work, of.station)),
            parts: Some((of.question, place, answer)),
            from: of.answers + 1,
            others: Trail::default(),
            aim: None,
            rank,
            lane: self.lane,
        }
    }

    /// The path that comes to where this one was.
    pub fn stands(self) -> Waiting {
        let replay = match self.parts {
            Some((question, _, answer)) => self.replay.parts(Parts {
                question,
                answer,
                rank: self.rank.clone(),
            }),
            None => self.replay,
        };
        let stand = Stand {
            replay: Some(Rc::new(replay)),
            ..Stand::start(self.start.way())
        };
        Waiting {
            stand,
            from: self.from,
            others: self.others,
            aim: self.aim.map(|aim| *aim),
            rank: self.rank,
        }
    }
}

impl Item {
    /// Of a side that went the question that it is one of.
    pub fn question(&self) -> Option<u32> {
        match self {
            Item::Gone(gone) => gone.question(),
            Item::Rounds(all) => all.first().map(|of| of.question),
            _ => None,
        }
    }

    /// Lets the world go that it has, and what the driver knows of its path.
    pub fn let_go(&mut self) {
        match std::mem::replace(self, Item::None) {
            Item::World(path) => *self = Item::Gone(Gone::of_path(*path).into()),
            Item::Side(side) => {
                side.from.let_last_go();
                *self = Item::Gone(Gone::of_side(&side).into());
            }
            Item::Seek(mut seek) => {
                seek.let_go();
                *self = Item::Seek(seek);
            }
            Item::Attack(attack) => {
                attack.let_go();
                *self = Item::Attack(attack);
            }
            Item::Gone(gone) => *self = Item::Gone(gone),
            Item::Rounds(_) => unreachable!("they have no world"),
            Item::None => unreachable!("it is there but while it goes"),
        }
    }
}
