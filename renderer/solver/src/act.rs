//! What somebody outside of a page does to it once it stands, where nothing of its own is due: the attacker's page posts a message to it,
//! and the person clicks. A path that stands goes on in one other for each such act, behind everything else that waits. None is ever cut off.
//!
//! Residual: the acts wait in the order in which they were found, a round of one of each path that stands at a time. The scheduler's order
//! by what an act brings comes with its design; until then a page of a thousand links that one listener hears is clicked at each in turn.

use crate::explorer::{Explorer, Here, Waiting};
use crate::stand::Stand;
use crate::step::{ATTACKER, Key, Step};
use crate::way::Way;
use renderer_js::store::{Name, Store};
use renderer_page::By;
use std::rc::Rc;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    /// The attacker's page, which opened this one, posts a message to it. It is the one of this number on its path.
    Post(u32),
    /// The person clicks an element, with the pointer until it is known where that stands. `None`: nobody can.
    Click(Rc<Target>, Option<By>),
    /// The act of this number among those that the page takes where it stands.
    Any(u32),
}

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
        !matches!(self, Act::Click(_, None))
    }

    /// The act as a step of a path on which it was done.
    pub fn step(&self, store: &Store, way: &Way) -> Step {
        match self {
            Act::Post(number) => {
                let [data, from] = renderer_page::message(*number).map(|name| {
                    let of = way.source(store.name(&name));
                    of.expect("a message is read as it comes").held.to_string()
                });
                Step::Post { data, from }
            }
            Act::Click(target, by) => {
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
            Act::Any(_) => unreachable!("a path has the act that was done"),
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
    /// Does the next act that the path is to have.
    pub(crate) fn acts(&mut self, here: &mut Here) -> Next {
        if here.way.due.is_empty() {
            return Next::Nothing;
        }
        let mut act = here.way.due.remove(0);
        if let Act::Any(number) = act {
            let mut all = self.taken(here).into_iter().skip(number as usize);
            let Some(found) = all.next() else {
                return Next::Lost;
            };
            if all.next().is_some() {
                self.waits_for(here, number + 1);
            }
            act = found;
        }
        let is_done = match &act {
            Act::Post(number) => {
                let origin = format!("https://{ATTACKER}");
                self.pages.post(&mut self.world, *number, &origin);
                self.has_posted = true;
                true
            }
            Act::Click(target, _) => {
                self.has_clicked = true;
                self.pages.click(&mut self.world, &target.place)
            }
            Act::Any(_) => unreachable!("one was found for it"),
        };
        if !is_done {
            return Next::Lost;
        }
        here.way.acts.push(act);
        Next::Done
    }

    /// How the last act is done, now that it is known where its element stands. What the page does at an element that nobody can click is
    /// of a forced path. Whether the path goes on: an attack does not that way.
    pub(crate) fn acts_by(&mut self, here: &mut Here, by: Option<By>) -> bool {
        let Some(Act::Click(target, way)) = here.way.acts.last_mut() else {
            unreachable!("a click was asked for");
        };
        *way = by;
        if by.is_none() {
            self.unreached.insert(target.selector.clone());
            here.way.force();
        }
        by.is_some() || here.attack().is_none()
    }

    /// What may be done to the page as it stands.
    fn taken(&mut self, here: &Here) -> Vec<Act> {
        let mut all = Vec::new();
        if self.pages.hears_messages(&mut self.world) {
            let posts = here
                .way
                .acts
                .iter()
                .filter(|act| matches!(act, Act::Post(_)));
            all.push(Act::Post(posts.count() as u32 + 1));
        }
        let clicks = self.pages.takes_clicks(&mut self.world).into_iter();
        all.extend(clicks.map(|(place, selector)| {
            let target = Rc::new(Target { place, selector });
            Act::Click(target, Some(By::Pointer))
        }));
        all
    }

    /// The page stands on this path. Another goes on from here for each thing that may be done to it.
    pub(crate) fn invites(&mut self, here: &Here) {
        if self.person.is_some() || here.aim.is_some() || here.is_made_again() {
            return;
        }
        if !self.taken(here).is_empty() {
            self.waits_for(here, 0);
        }
    }

    /// Has a path wait that does the act of this number here.
    fn waits_for(&mut self, here: &Here, number: u32) {
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        way.due = vec![Act::Any(number)];
        let path = Waiting::at(Stand::at(self.world.fork(), way));
        self.later.push_back(path.into());
    }
}
