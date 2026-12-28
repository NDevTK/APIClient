//! Every member that the interfaces have, given values that are unknown: none takes one for a text, a number or an object that it is not yet.
//! The members are those that the page finds, so that a new one is met without a line here.

use renderer_base::Work;
use renderer_heap::{Root, Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_js::machine;
use renderer_js::store::Store;
use renderer_page::{Pages, Rest, Visit};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

const VISIT: [(&str, &str); 1] = [("location.href", "https://a.test/")];

/// The page: it says each call before it makes it, and begins with the one that `FIRST` is.
const PAGE: &str = include_str!("members.js");

/// Marsaglia's xorshift, by which a run is the same each time.
struct Random(u64);

impl Random {
    fn flips(&mut self) -> bool {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 40 & 1 == 1
    }
}

/// The page as it makes its calls.
struct Calls<'s> {
    pages: Pages<'s>,
    world: World,
    /// By which numbers it is drawn whether a question is answered otherwise than its example has it, as on a path that was given an answer:
    /// none are with none.
    strays: Option<Random>,
    asked: u32,
    /// How many turns of the quantum the call had.
    turns: u32,
    /// Why calls left the page, and how many did.
    left: BTreeMap<String, u32>,
}

impl<'s> Calls<'s> {
    fn new(store: &'s Store, first: usize, strays: Option<u64>) -> Calls<'s> {
        let mut world = World::new(&renderer_page::heap(1 << 30));
        let mut pages = Pages::new(store);
        (pages.interpreter.asks_sources, pages.asks_writes) = (true, true);
        pages.open(&mut world, &Visit::of(&VISIT));
        let parser = Pages::parser(&world);
        let source = PAGE.replace("FIRST", &first.to_string());
        let markup = format!("<p id=p>a</p><script>{source}</script>");
        Parser::feed(&mut world.mem, parser, Value::name(store.name(&markup).0));
        Parser::close(&mut world.mem, parser);
        let (asked, turns, left) = (0, 0, BTreeMap::new());
        Calls {
            pages,
            world,
            strays: strays.map(Random),
            asked,
            turns,
            left,
        }
    }

    /// Makes them all. One that rests for what only a host has, or at what is not built, is left out of the page as it was before it.
    fn run(&mut self) {
        let store = self.pages.store;
        let mut before = None;
        loop {
            match self.pages.run(&mut self.world, &mut Work::new(1 << 14)) {
                Rest::Quantum | Rest::Script(Script::Quantum) => {
                    self.turns += 1;
                    if self.turns > 32 && before.is_some() {
                        before = self.leaves(before, "it goes on and on".to_owned());
                    }
                }
                Rest::Full | Rest::Script(Script::Full) => {
                    self.turns += 1;
                    assert!(self.turns < 1000, "the page has no room any more");
                    self.world.collect();
                }
                Rest::Script(Script::Missing(code)) => {
                    renderer_js::make(store, code, 1 << 20).expect("built")
                }
                Rest::Script(Script::Read { text, entry, .. }) => {
                    let read = renderer_js::read(store, &mut self.world, text, entry, 1 << 20);
                    if let Err(gap) = read {
                        before = self.leaves(before, gap.to_owned());
                    }
                }
                Rest::Script(Script::Pattern(id)) => renderer_js::pattern::make(store, id, 1 << 20),
                Rest::Script(Script::Source {
                    source, example, ..
                }) => {
                    if *store.text(source).to_string() == *"goes" {
                        before = Some(self.world.fork());
                        (self.asked, self.turns) = (0, 0);
                    }
                    machine::give(&mut self.world.stack, example);
                }
                Rest::Script(Script::Fork { likely, .. }) => {
                    self.asked += 1;
                    if self.asked > 5000 {
                        before = self.leaves(before, "it asks on and on".to_owned());
                        continue;
                    }
                    // A text of ever more units would have no end.
                    // The first is whether the call is to be left out.
                    let turns = (2..1000).contains(&self.asked)
                        && self.strays.as_mut().is_some_and(Random::flips);
                    let path = Pages::path(&self.world);
                    let answer = likely.unwrap_or(true) ^ turns;
                    self.world.mem.edit(path).answer(answer);
                }
                Rest::Script(Script::Gap(gap)) => before = self.leaves(before, gap.to_owned()),
                // Nobody answers, and the page goes on.
                Rest::Ask(_)
                | Rest::Write { .. }
                | Rest::Leaves(_)
                | Rest::Goes { .. }
                | Rest::Fired(_)
                | Rest::Turn(_)
                | Rest::Missed(_) => {}
                rest if before.is_some() => {
                    let why = format!("{rest:?}").chars().take(12).collect();
                    before = self.leaves(before, why);
                }
                rest => return println!("the page rests for {rest:?}"),
            }
        }
    }

    fn leaves(&mut self, before: Option<Root>, why: String) -> Option<Root> {
        let said = &self.pages.interpreter.printed;
        println!("{}: {why}", said.last().map_or("", String::as_str));
        *self.left.entry(why).or_default() += 1;
        drop(self.world.switch(before.expect("a call was begun")));
        self.asked = 0;
        let not = Value::name(self.pages.store.name("not").0);
        machine::give(&mut self.world.stack, not);
        None
    }
}

/// What the page said last, whether that is that all were made, and why it broke.
fn from(first: usize, strays: Option<u64>) -> (String, bool, Option<String>) {
    let store = renderer_page::asked_store();
    let mut calls = Calls::new(&store, first, strays);
    let ended = catch_unwind(AssertUnwindSafe(|| calls.run()));
    let printed = std::mem::take(&mut calls.pages.interpreter.printed);
    let said = printed
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix("at "));
    let made = printed.last().and_then(|line| line.strip_prefix("made "));
    let made: Option<u32> = made.map(|made| made.parse().expect("how many calls"));
    let is_whole = made.is_some();
    assert!(
        first > 0 || made.is_none_or(|made| made > 100_000),
        "{made:?} calls"
    );
    let broke = ended.err().map(|why| {
        let text = why.downcast_ref::<String>().cloned();
        let text = text.or_else(|| why.downcast_ref::<&str>().map(|why| why.to_string()));
        text.unwrap_or_default()
    });
    println!("{:#?}", calls.left);
    (said.unwrap_or("0").to_owned(), is_whole, broke)
}

fn all(strays: Option<u64>) {
    let (mut next, mut failed) = (0, Vec::new());
    loop {
        let (last, is_whole, broke) = from(next, strays);
        let Some(why) = broke else {
            assert!(is_whole, "the page ended behind {last}");
            break;
        };
        failed.push(format!("{last}: {why}"));
        let at = last.split(' ').next().and_then(|at| at.parse().ok());
        next = at.map_or(usize::MAX, |at: usize| at + 1);
    }
    assert!(failed.is_empty(), "{} calls: {failed:#?}", failed.len());
}

#[test]
fn each_member_is_given_what_is_unknown() {
    all(None);
}

#[test]
fn each_member_is_given_what_is_unknown_and_answered_otherwise() {
    for seed in [1, 2] {
        all(Some(seed));
    }
}
