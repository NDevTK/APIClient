//! A path that waits with neither its world nor what the driver knows of it: no more than makes both again, most of which it shares with those
//! that it parted from.

use crate::explorer::{Aim, Item, Side, Waiting};
use crate::queue::Rank;
use crate::stand::{Parts, Replay, Stand};
use crate::trail::Trail;
use crate::way::{Answered, Start, Way};
use std::rc::Rc;

pub(crate) struct Gone {
    pub start: Start,
    replay: Replay,
    /// It is the other side of the next question of that path, with this answer.
    parts: Option<(u32, bool)>,
    from: u32,
    others: Trail<Answered>,
    pub aim: Option<Box<Aim>>,
    pub rank: Rank,
    pub lane: Laned,
}

/// What the lane of an item takes from its path.
#[derive(Clone, Copy)]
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
        Gone {
            start: Start::of(of, of.all_texts()),
            replay: Replay::of(of),
            parts: Some((of.question().expect("it was asked it"), side.answer)),
            from: of.questions() + 1,
            others: Trail::default(),
            aim: None,
            rank: side.rank.clone(),
            lane: Laned::beside(of),
        }
    }

    fn question(&self) -> Option<u32> {
        self.parts.map(|(question, _)| question)
    }

    /// The path that comes to where this one was.
    pub fn stands(self) -> Waiting {
        let replay = match self.parts {
            Some((question, answer)) => self.replay.parts(Parts {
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
            Item::None => unreachable!("it is there but while it goes"),
        }
    }
}
