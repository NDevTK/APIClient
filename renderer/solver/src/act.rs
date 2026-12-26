//! What somebody outside of a page does to it once it stands, where nothing of its own is due: the attacker's page posts a message to it,
//! and the person clicks. A path that stands goes on in one other for each such act, in the order that all paths have. None is ever cut off.

use crate::explorer::{Explorer, Here, Item, Waiting};
use crate::queue::{Arm, Rank, To};
use crate::stand::Stand;
use crate::step::{ATTACKER, Key, Step};
use crate::way::Way;
use renderer_js::store::{Name, Store};
use renderer_page::By;
use std::rc::Rc;

/// What is done to the page, and when: as it waits for its own clock or has nothing left to do, after it did so this often before.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Act {
    pub at: u32,
    pub does: Does,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Does {
    /// The attacker's page, which opened this one, posts a message to it. It is the one of this number on its path.
    Post(u32),
    /// The person clicks an element, with the pointer until it is known where that stands. `None`: nobody can.
    Click(Rc<Target>, Option<By>),
    /// One of the acts of these numbers among those that the page takes there: the one that the path's rank has come for.
    Any(Rc<[u32]>),
}

/// How many milliseconds behind the load of the page, or behind what was done to it last, somebody does something; then after twice as
/// many, and so on.
///
/// A placeholder: what a page does in its first moment, as taking up its markup, is done by then. What settles it is when the last listener of
/// a load stands on the live pages, by their own clocks.
const LOOKS: f64 = 1000.0;

/// An element.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Target {
    /// Where it stands: see `Pages::takes_clicks`.
    place: Vec<u32>,
    selector: String,
}

/// The name of a message or of a reply, or of a value in one, without its number; any other name as it is.
pub(crate) fn of_any(store: &Store, name: Name) -> Name {
    let text = store.text(name).to_string();
    let numbered = ["message", "reply"].iter().find_map(|kind| {
        let rest = text.strip_prefix(kind)?.strip_prefix(' ')?;
        Some((kind, rest.trim_start_matches(|c: char| c.is_ascii_digit())))
    });
    numbered.map_or(name, |(kind, rest)| store.name(&format!("{kind}{rest}")))
}

impl Act {
    /// Whether it is one that somebody can do.
    pub fn is_done(&self) -> bool {
        !matches!(self.does, Does::Click(_, None))
    }

    /// The act as a step of a path on which it was done.
    pub fn step(&self, store: &Store, way: &Way) -> Step {
        match &self.does {
            Does::Post(number) => {
                let [data, from] = renderer_page::message(*number).map(|name| {
                    let of = way.source(store.name(&name));
                    of.expect("a message is read as it comes").held.to_string()
                });
                Step::Post { data, from }
            }
            Does::Click(target, by) => {
                let on = target.selector.clone();
                match by.expect("a finding is made of what somebody can do") {
                    By::Pointer => Step::Click { on },
                    By::Enter => Step::Press {
                        on,
                        key: Key::Enter,
                    },
                    By::Space => Step::Press {
                        on,
                        key: Key::Space,
                    },
                }
            }
            Does::Any(_) => unreachable!("a path has the act that was done"),
        }
    }
}

/// What came of the next act that a path is to have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Next {
    /// It is to have none.
    Nothing,
    Done,
    /// The page does not take it where it stands: another text led it past that.
    Lost,
}

impl Explorer<'_> {
    /// Does the next act that the path is to have, if this is when it had it. `is_over`: nothing comes any more that would be waited for.
    pub(crate) fn acts(&mut self, here: &mut Here, is_over: bool) -> Next {
        let Some(next) = here.way.due.first() else {
            return Next::Nothing;
        };
        if !is_over && next.at > here.way.stood {
            return Next::Nothing;
        }
        let mut does = here.way.due.remove(0).does;
        if let Does::Any(left) = does {
            let chosen = here.rank.chosen();
            let left: Vec<u32> = left.iter().copied().collect();
            let Some((found, _)) = self.taken(here).into_iter().nth(left[chosen] as usize) else {
                return Next::Lost;
            };
            let others = left.iter().filter(|number| **number != left[chosen]);
            self.waits_for(here, Some(others.copied().collect()));
            here.rank.takes();
            does = found;
        }
        let is_done = match &does {
            Does::Post(number) => {
                let origin = format!("https://{ATTACKER}");
                self.pages.post(&mut self.world, *number, &origin);
                self.has_posted = true;
                true
            }
            Does::Click(target, _) => {
                self.has_clicked = true;
                self.pages.click(&mut self.world, &target.place)
            }
            Does::Any(_) => unreachable!("one was found for it"),
        };
        if !is_done {
            return Next::Lost;
        }
        let at = here.way.stood;
        here.way.acts.push(Act { at, does });
        here.way.stood += 1;
        here.way.invites = None;
        Next::Done
    }

    /// The page waits for its own clock, so many milliseconds.
    pub(crate) fn passes(&mut self, here: &mut Here, time: f64) -> Next {
        let next = self.acts(here, false);
        if next == Next::Nothing {
            self.invites(here, Some(time));
            here.way.stood += 1;
        }
        next
    }

    /// How the last act is done, now that it is known where its element stands. What the page does at an element that nobody can click is
    /// of a forced path. Whether the path goes on: an attack does not that way.
    pub(crate) fn acts_by(&mut self, here: &mut Here, by: Option<By>) -> bool {
        let Some(Does::Click(target, way)) = here.way.acts.last_mut().map(|act| &mut act.does)
        else {
            unreachable!("a click was asked for");
        };
        *way = by;
        if by.is_none() {
            self.unreached.insert(target.selector.clone());
            here.way.force();
        }
        by.is_some() || here.attack().is_none()
    }

    /// What may be done to the page as it stands, and the arm that each is.
    fn taken(&mut self, here: &Here) -> Vec<(Does, Arm)> {
        let mut all = Vec::new();
        if self.pages.hears_messages(&mut self.world) {
            let acts = here.way.acts.iter();
            let posts = acts.filter(|act| matches!(act.does, Does::Post(_)));
            let arm = self.queue.arm(To::Message);
            all.push((Does::Post(posts.count() as u32 + 1), arm));
        }
        for (place, selector, kind) in self.pages.takes_clicks(&mut self.world) {
            let target = Rc::new(Target { place, selector });
            let arm = self.queue.arm(To::Click(kind));
            all.push((Does::Click(target, Some(By::Pointer)), arm));
        }
        all
    }

    /// The page stands on this path. Another goes on from here for each thing that may be done to it: where it has nothing left to do, and
    /// while it waits so many milliseconds, if that is when somebody would do something.
    pub(crate) fn invites(&mut self, here: &mut Here, time: Option<f64>) {
        if self.person.is_some() || here.aim.is_some() || here.is_made_again() {
            return;
        }
        if let Some(time) = time {
            if !self.pages.is_loaded(&self.world) {
                return;
            }
            let now = self.since();
            let (at, wait) = here.way.invites.unwrap_or((now + LOOKS, LOOKS));
            let is_now = at <= now + time;
            here.way.invites = Some(match is_now {
                true => (at.max(now) + 2.0 * wait, 2.0 * wait),
                false => (at, wait),
            });
            if !is_now {
                return;
            }
        }
        self.waits_for(here, None);
    }

    /// Has a path wait that does one of the acts of these numbers here, or of all.
    fn waits_for(&mut self, here: &Here, left: Option<Rc<[u32]>>) {
        let all = self.taken(here);
        let left = left.unwrap_or_else(|| (0..all.len() as u32).collect());
        let arms: Rc<[Arm]> = left.iter().map(|number| all[*number as usize].1).collect();
        if arms.is_empty() {
            return;
        }
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        way.due = vec![Act {
            at: way.stood,
            does: Does::Any(left),
        }];
        let other = self.world.fork();
        let mine = self.world.switch(other);
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let rank = Rank::of(arms, &way);
        let mut path = Waiting::at(Stand::at(other, way));
        path.rank = rank;
        self.queue.put(Item::World(path.into()));
    }
}
