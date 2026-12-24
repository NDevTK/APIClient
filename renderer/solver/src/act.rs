//! What somebody outside of a page does to it once it stands, where nothing of its own is due: the attacker's page posts a message to it,
//! and the person clicks. A path that stands goes on in one other for each such act, behind everything else that waits. None is ever cut off.
//!
//! Residual: the acts wait in the order in which they were found, a round of one of each path that stands at a time. The scheduler's order
//! by what an act brings comes with its design; until then a page of a thousand links that one listener hears is clicked at each in turn.

use crate::explorer::{Explorer, Here, Waiting};
use crate::stand::Stand;
use crate::step::{ATTACKER, Step};
use crate::way::Way;
use renderer_js::store::{Name, Store};
use std::rc::Rc;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    /// The attacker's page, which opened this one, posts a message to it. It is the one of this number on its path.
    Post(u32),
    /// The person clicks an element.
    Click(Rc<Target>),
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

/// The name of a message, or of a value in one, without the number of the message; any other name as it is.
pub(crate) fn of_any(store: &Store, name: Name) -> Name {
    let text = store.text(name).to_string();
    let Some(rest) = text.strip_prefix("message ") else {
        return name;
    };
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    store.name(&format!("message{rest}"))
}

impl Act {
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
            Act::Click(target) => Step::Click {
                on: target.selector.clone(),
            },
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
            Act::Click(target) => {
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
        all.extend(clicks.map(|(place, selector)| Act::Click(Rc::new(Target { place, selector }))));
        all
    }

    /// The page stands on this path. Another goes on from here for each thing that may be done to it.
    pub(crate) fn invites(&mut self, here: &Here) {
        if here.aim.is_none() && !here.is_made_again() && !self.taken(here).is_empty() {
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
