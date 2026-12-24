//! What somebody outside of a page does to it once it stands, where nothing of its own is due: the attacker's page posts a message to it.
//! A path that stands goes on in one other for each such act, behind everything else that waits. None is ever cut off.
//!
//! Residual: the person does nothing yet. A click, a key and what else a page listens for are acts of the next diff; until then the result
//! says of each kind that it was not done.

use crate::explorer::{Explorer, Here, Waiting};
use crate::stand::Stand;
use crate::step::Step;
use crate::way::Way;
use renderer_js::store::{Name, Store};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    /// The attacker's page, which opened this one, posts a message to it. It is the one of this number on its path.
    Post(u32),
}

/// The origin of the message of this number where the page asks nothing of it.
pub(crate) const ORIGIN: &str = "https://attacker.test";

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
    pub fn step(self, store: &Store, way: &Way) -> Step {
        let Act::Post(number) = self;
        let [data, from] = renderer_page::message(number).map(|name| {
            let of = way.source(store.name(&name));
            of.expect("a message is read as it comes").held.to_string()
        });
        Step::Post { data, from }
    }
}

impl Explorer<'_> {
    /// Does the next act that the path is to have, if there is one.
    pub(crate) fn acts(&mut self, here: &mut Here) -> bool {
        if here.way.due.is_empty() {
            return false;
        }
        let act = here.way.due.remove(0);
        let Act::Post(number) = act;
        self.pages.post(&mut self.world, number, ORIGIN);
        self.has_posted = true;
        here.way.acts.push(act);
        true
    }

    /// The page stands on this path. Another goes on from here for each thing that may be done to it.
    pub(crate) fn invites(&mut self, here: &Here) {
        if here.aim.is_some() || here.is_made_again() || !self.pages.hears_messages(&mut self.world)
        {
            return;
        }
        let act = Act::Post(here.way.acts.len() as u32 + 1);
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        way.due = vec![act];
        let path = Waiting::at(Stand::at(self.world.fork(), way));
        self.later.push_back(path.into());
    }
}
