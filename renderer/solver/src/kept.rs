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
use renderer_js::spot::{self, Sort, Spot};
use renderer_js::store::Name;
use renderer_js::unknown::{self, Question, as_unknown};
use renderer_page::source::is_item;
use renderer_string_domain::Test;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// What a setting holds that a page leaves empty until it has one: a text that is also a token of who signed in, as RFC 7519 §3 "JSON Web Token
/// (JWT) Overview" has it, whose time ends in 2100.
const SIGNED: &str =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxIiwiZXhwIjo0MTAyNDQ0ODAwfQ.c2lnbmF0dXJl";

/// How much work a path that parted from another of the visitor's is behind one that parted from none.
///
/// A placeholder: docs/scheduler-policy.md.
const ASIDE: u64 = 50_000;

/// Of how many turns of these paths one is the others'.
///
/// A placeholder: docs/scheduler-policy.md.
const LEADS: u32 = 4;

/// Where a path of the visitor stands among those of [`Kept`].
#[derive(Clone, Copy, Default)]
pub(crate) struct Visitor {
    /// How much it did since it, or the one that it parted from, last came to code or to a request that no path had.
    done: u64,
    /// How many answers it has since then that are other than those of the path which it parted from.
    parted: u32,
    /// Whether it was the one that has most of the turns when it had its last.
    leads: bool,
    /// Which of them it is, for [`Kept::sides`].
    number: u32,
}

impl Visitor {
    /// It had a turn of so much work.
    pub fn goes_on(&mut self, work: u64, brings: bool) {
        *self = match brings {
            true => Visitor {
                done: 0,
                parted: 0,
                ..*self
            },
            false => Visitor {
                done: self.done + work,
                ..*self
            },
        };
    }

    /// The path which has the other answer to a question that this one was asked.
    pub fn beside(self) -> Visitor {
        Visitor {
            parted: self.parted + 1,
            leads: false,
            ..self
        }
    }

    /// The one that did the least for nothing goes first.
    fn place(self) -> u64 {
        self.done + u64::from(self.parted) * ASIDE
    }
}

/// The paths of the visitor, where they can go on: that which has every item that the page asks for and takes to be there what it asks of them, and
/// those that part from it. They are a lane among the others, as docs/scheduler-policy.md states.
#[derive(Default)]
pub(crate) struct Kept {
    /// The one whose page is drawn now.
    leader: Option<Box<Waiting>>,
    others: BTreeMap<(u64, u64), Box<Waiting>>,
    count: u64,
    has_begun: bool,
    turns: u32,
    /// The answers that one of these went on with beside another: where in the code each was asked for, and of which member.
    parted: HashSet<((u32, u32), Option<Name>, bool)>,
    /// The paths that parted at what is said of a member, by its name as [`Held`](crate::fact::Held) has it.
    sides: Vec<(Name, u32)>,
    /// The one that leads as soon as it can go on.
    heir: Option<u32>,
}

impl Kept {
    /// The path goes on, and is none that is only woken for nothing. The one that led waits elsewhere for a reply, and another leads meanwhile: of
    /// these the first that comes back does.
    pub fn put(&mut self, path: Box<Waiting>) {
        let of = path.rank.visitors.expect("it is one of the visitor's");
        if self.heir == Some(of.number) {
            self.heir = None;
            if let Some(led) = self.leader.replace(path) {
                self.waits_behind(led);
            }
        } else if of.leads && self.leader.is_none() {
            self.leader = Some(path);
        } else {
            self.waits_behind(path);
        }
    }

    fn waits_behind(&mut self, path: Box<Waiting>) {
        let of = path.rank.visitors.expect("it is one of the visitor's");
        self.count += 1;
        self.others.insert((of.place(), self.count), path);
    }

    /// Whether none of these went on with this answer there yet. Another that would, and differs from the one that did by what it was asked before,
    /// waits for the arm as any other path does: a page that asks ten things in a row has a thousand such.
    pub fn parts(&mut self, place: (u32, u32), member: Option<Name>, answer: bool) -> bool {
        self.parted.insert((place, member, answer))
    }

    /// The path parts from another at what is said of this member.
    pub fn numbers(&mut self, visitor: &mut Visitor, member: Option<Name>) {
        visitor.number = 1 + u32::try_from(self.sides.len()).expect("paths that are in memory");
        self.sides
            .push((member.unwrap_or(Name::EMPTY), visitor.number));
    }

    /// The one that parted last from another at what is said of this member leads from now on. Whether there is one.
    fn follows(&mut self, member: Name) -> bool {
        let Some(at) = self.sides.iter().rposition(|(of, _)| *of == member) else {
            return false;
        };
        // Each takes over once.
        let (_, number) = std::mem::replace(&mut self.sides[at], (Name::EMPTY, 0));
        self.heir = Some(number);
        let is_it = |path: &Waiting| path.rank.visitors.is_some_and(|of| of.number == number);
        let found = self.others.iter().find(|(_, path)| is_it(path));
        if let Some(key) = found.map(|(key, _)| *key) {
            let path = self.others.remove(&key).expect("just seen");
            self.put(path);
        }
        true
    }

    pub fn waits(&self) -> bool {
        self.leader.is_some() || !self.others.is_empty()
    }

    /// The next of them. One leads until it ends or is woken for nothing again and again, with all turns but one in `LEADS`: a page asks for
    /// what it shows once it is drawn, which takes long, and of two that are half drawn neither asks. Then the one leads that did the least for nothing.
    pub fn take(&mut self) -> Option<Box<Waiting>> {
        self.turns += 1;
        let is_others = self.turns.is_multiple_of(LEADS) && !self.others.is_empty();
        let leader = self.leader.take_if(|_| !is_others);
        let mut next = leader.or_else(|| self.others.pop_first().map(|(_, path)| path))?;
        let of = next.rank.visitors.as_mut().expect("it was put here");
        of.leads = self.leader.is_none();
        Some(next)
    }

    pub fn paths(&mut self) -> impl DoubleEndedIterator<Item = &mut Waiting> {
        let all = self.leader.iter_mut().chain(self.others.values_mut());
        all.map(|path| &mut **path)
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
        if !here.way.is_kept || here.aim.is_some() {
            return false;
        }
        let filled =
            (self.with_settings(here, question)).or_else(|| self.with_token(here, question));
        let Some((source, text)) = filled else {
            return false;
        };
        drop(self.leave());
        if std::env::var_os("TRACE_KEPT").is_some() {
            println!("K{} {} BACK to {} with {:.200}", here.way.tid, self.worked, self.store.text(source), text.to_string());
        }
        let stand = self.back(&here.way, source, text);
        self.goes_on(Box::new(Waiting {
            stand,
            from: here.way.questions(),
            others: here.way.asked(),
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
            let above = Spot::covers_nothing(store, mem, spot::of(mem, v)?)?;
            let (whole, pointer) = Spot::place(store, mem, above);
            let source = mem.get(as_unknown(whole)?).source()?;
            if !pointer.is_empty() || !is_item(&store.text(source).to_string()) {
                return None;
            }
            let held = here.way.source(source)?.held.to_string();
            let mut text = held.strip_suffix('}')?.to_owned();
            for key in Spot::settings(mem, above) {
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

    /// The page called a member of a value in a made-up reply, which no server's reply lets it do: what the path took that value for is wrong, though
    /// the page may catch what it throws and go on with an error in the place of what it shows. The path that took it for something else there leads
    /// in the place of this one, which goes on as one of the others.
    pub(crate) fn hands_over(&mut self, here: &mut Here) {
        let Some(mut at) = self.pages.interpreter.no_function.take() else {
            return;
        };
        let Some(visitor) = here.rank.visitors.as_mut().filter(|of| of.leads) else {
            return;
        };
        loop {
            let (whole, pointer) = Spot::place(self.store, &self.world.mem, at);
            let source = as_unknown(whole).and_then(|of| self.world.mem.get(of).source());
            let Some(source) = source.filter(|_| !pointer.is_empty()) else {
                return;
            };
            let source = self.store.text(source);
            if self
                .kept
                .follows(self.store.name(&format!("{source} {pointer}")))
            {
                *visitor = visitor.beside();
                return;
            }
            let Some(above) = self.world.mem.get(at).above.some() else {
                return;
            };
            at = above;
        }
    }

    /// Whether nothing on the path says yet if the member of JSON is there that a question is about.
    pub(crate) fn asks_first(&self, question: Question) -> bool {
        let (store, mem) = (self.store, &self.world.mem);
        let of = match unknown::behind(store, mem, question).0 {
            Question::Truth(v) | Question::Nullish(v) | Question::Is(v, _) => [v, Value::HOLE],
            Question::Compare(_, a, b) => [a, b],
            Question::Match(..) | Question::Json(_) => return false,
        };
        of.into_iter().any(|v| {
            let is_none = Question::Is(v, Sort::Nothing);
            spot::of(mem, v).is_some() && unknown::fixed(store, mem, is_none).is_none()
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
        let has_all = here.way.is_kept;
        let begins = here.is_visits() && !std::mem::replace(&mut self.kept.has_begun, true);
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        way.is_kept |= begins;
        if begins {
            way.tid = 1;
        }
        if !has_all {
            self.finds_item(&mut way, source, Text::from(MADE));
        }
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let rank = match begins {
            true => Rank::of_visitor(Visitor::default(), &way),
            false => {
                let arm = self.queue.arm(To::Item(source));
                here.rank.behind(arm, &way)
            }
        };
        let mut path = Waiting::at(Stand::at(other, way));
        path.rank = rank;
        match begins {
            true => self.kept.put(path.into()),
            false => self.queue.put(Item::World(path.into())),
        }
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
        let read = Rc::new(Read {
            root,
            way: before.into(),
        });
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
