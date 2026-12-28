//! The page as a visitor has it who was here before: its storage holds items that the visit does not find.

use crate::explorer::{Explorer, Here, Item, Waiting};
use crate::fact::{Outside, Said, said};
use crate::network::{MADE, Made};
use crate::queue::{Rank, To};
use crate::sources::{Read, Source};
use crate::stand::Stand;
use crate::way::Way;
use renderer_base::{Text, json};
use renderer_heap::Value;
use renderer_js::spot::{self, Spot};
use renderer_js::store::Name;
use renderer_js::unknown::{self, Question, as_unknown};
use renderer_page::source::is_item;
use renderer_string_domain::Test;
use std::cell::RefCell;
use std::rc::Rc;

/// What a setting holds that a page leaves empty until it has one: a text that is also a token of who signed in, as RFC 7519 §3 "JSON Web Token
/// (JWT) Overview" has it, whose time ends in 2100.
const SIGNED: &str =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxIiwiZXhwIjo0MTAyNDQ0ODAwfQ.c2lnbmF0dXJl";

/// The path that has every item which it asks for, where it can go on. It has a share of the turns, as docs/scheduler-policy.md states.
#[derive(Default)]
pub(crate) struct Kept {
    path: Option<Box<Waiting>>,
    has_begun: bool,
    /// How many turns others had since, and how much work it had done when it last came to code or to a request that no path had.
    others: u64,
    brought: u64,
    /// It waits for its own clock and brought nothing since.
    is_idle: bool,
}

impl Kept {
    /// Gives it back where it has the share of a lane.
    pub fn put(&mut self, path: Box<Waiting>) -> Option<Box<Waiting>> {
        if self.is_idle {
            return Some(path);
        }
        let other = self.path.replace(path);
        debug_assert!(other.is_none(), "two paths have every item");
        None
    }

    pub fn waits(&self) -> bool {
        self.path.is_some()
    }

    /// Takes it where the turn is its own: every second one until it did as much work as the visit had done when that brought something last,
    /// and then the fewer the longer it brings nothing new itself.
    pub fn take(&mut self, visit: u64, is_alone: bool) -> Option<Box<Waiting>> {
        let done = self.path.as_ref()?.stand.way.work;
        let brought = self.brought.max(visit);
        let is_due = self.others > done.saturating_sub(brought) / brought.max(1);
        if !is_due && !is_alone {
            self.others += 1;
            return None;
        }
        self.others = 0;
        self.path.take()
    }

    pub fn brings(&mut self, work: u64) {
        (self.brought, self.is_idle) = (work, false);
    }

    pub fn idles(&mut self) {
        self.is_idle = true;
    }

    pub fn path(&mut self) -> Option<&mut Waiting> {
        self.path.as_deref_mut()
    }
}

impl Explorer<'_> {
    /// The path that has every item is asked about a setting that the page leaves empty until it has one, or whether an item has the point that
    /// parts a token. It goes back to where it read the item, and on with a token there, in all such settings of the item. Whether it did, and is
    /// over where it stands.
    ///
    /// Residual. Not covered: a member that the page asks an item for where it has nothing in its place, and settings in settings. The next diff
    /// builds: the same for the first member that a page's own code asks an item for by its name. Absence shows as: a page that reads its token
    /// out of an item without settings of its own has no view behind the sign-in on this path.
    pub(crate) fn fills_item(&mut self, here: &Here, question: Question) -> bool {
        if !here.rank.is_kept(&here.way) {
            return false;
        }
        let filled =
            (self.with_settings(here, question)).or_else(|| self.with_token(here, question));
        let Some((source, text)) = filled else {
            return false;
        };
        drop(self.leave());
        let stand = self.back(&here.way, source, text);
        self.goes_on(Box::new(Waiting {
            stand,
            from: here.way.questions(),
            others: here.way.places().clone(),
            aim: None,
            rank: here.rank.clone(),
        }));
        true
    }

    /// The item of which the question asks whether there is a point in it, and what it holds instead of nothing.
    fn with_token(&self, here: &Here, question: Question) -> Option<(Name, Text)> {
        let mut outside = Outside::default();
        let asked = said(self.store, &self.world.mem, question, true, &mut outside);
        let Said::Fact(fact) = asked else {
            return None;
        };
        let is_point = matches!(&fact.test, Test::Holds { text, .. } if *text == Text::from("."));
        let source = fact.sources().next().filter(|_| is_point)?;
        let is_empty = here.way.source(source)?.held == Text::from(MADE);
        let is_it = is_empty && is_item(&self.store.text(source).to_string());
        is_it.then(|| (source, Text::from(SIGNED)))
    }

    /// The item of which the question asks for a setting that covers nothing, and what it holds with all of them.
    fn with_settings(&self, here: &Here, question: Question) -> Option<(Name, Text)> {
        let (store, mem) = (self.store, &self.world.mem);
        let of = match unknown::behind(store, mem, question).0 {
            Question::Truth(v) | Question::Nullish(v) | Question::Is(v, _) => [v, Value::HOLE],
            Question::Compare(_, a, b) => [a, b],
            Question::Match(..) | Question::Json(_) => return None,
        };
        of.into_iter().find_map(|v| {
            let (above, keys) = Spot::covers_nothing(mem, spot::of(mem, v)?)?;
            let (whole, pointer) = Spot::place(store, mem, above);
            let source = mem.get(as_unknown(whole)?).source()?;
            if !pointer.is_empty() || !is_item(&store.text(source).to_string()) {
                return None;
            }
            let held = here.way.source(source)?.held.to_string();
            let mut text = held.strip_suffix('}')?.to_owned();
            for key in keys {
                if !text.ends_with('{') {
                    text.push(',');
                }
                let key: Vec<u16> = store.text(key).units().collect();
                let key = String::from_utf16_lossy(&json::quoted(&key));
                text += &format!("{key}:\"{SIGNED}\"");
            }
            text.push('}');
            Some((source, Text::from(&text[..])))
        })
    }

    /// The page asks its storage for an item that is not there, which a visit that was here before may have left: what the page does for who
    /// signed in stands behind such an item. What it says is made up, and is sought by what the page asks of it, as that of a reply that nobody
    /// sent. Another path goes on from here with one. The first of them that parts from the visit is the page as such a visitor has it: it has
    /// every item that it asks for from there on, and the paths without one of them part from it.
    pub(crate) fn may_have(&mut self, here: &mut Here, source: Name) {
        let is_new = !here.is_made_again() && here.way.questions() >= here.from;
        if !is_new || self.person.is_some() || !is_item(&self.store.text(source).to_string()) {
            return;
        }
        let has_all = here.rank.is_kept(&here.way);
        let begins = here.is_visits() && !std::mem::replace(&mut self.kept.has_begun, true);
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        if !has_all {
            self.finds_item(&mut way, source, Text::from(MADE));
        }
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let rank = match begins {
            true => Rank::of([].into(), &way),
            false => {
                let arm = self.queue.arm(To::Item(source));
                here.rank.behind(arm, &way)
            }
        };
        let mut path = Waiting::at(Stand::at(other, way));
        path.rank = rank;
        self.queue.put(Item::World(path.into()));
        if has_all {
            self.finds_item(&mut here.way, source, Text::from(MADE));
        }
    }

    /// The path has an item in the storage that the visit has not.
    pub(crate) fn finds_item(&mut self, way: &mut Way, source: Name, text: Text) {
        way.force();
        let to = self.store.text(source).to_string();
        way.made = way.made.with(Rc::new(Made { id: 0, to }));
        let mut before = way.clone();
        before.printed = self.pages.interpreter.printed.clone();
        let root = RefCell::new(Some(self.world.fork()));
        let read = Rc::new(Read { root, way: before });
        self.find(text.clone());
        way.reads(Source {
            is_made: true,
            name: source,
            held: text,
            visit: Text::from(MADE),
            class: self.class_of(source),
            facts: self.texts(source),
            is_sought: false,
            asked: RefCell::default(),
            digest: 0,
            read,
            within: None,
        });
    }
}
