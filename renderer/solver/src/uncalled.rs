//! The functions of a page that no path called, and a call of each: docs/scheduler-policy.md. What they ask a server for is learned so where
//! nothing brings the page there, or nothing that a path does in time.

use crate::act::{Act, Does, Stands};
use crate::explorer::{Explorer, Here, Item, Waiting};
use crate::queue::{Rank, To};
use crate::stand::Stand;
use crate::way::Way;
use renderer_js::closures::{Closure, closures};
use renderer_js::store::{Name, Store};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// A function of the page that nothing in it was seen to call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Called {
    closure: Closure,
    /// Its arguments, as the source that says what they are.
    source: Name,
}

/// Those that one world has, the next first, each to be called where that stands.
pub(crate) struct Uncalled {
    pub stand: Stand,
    /// When they are called: see `Explorer::moment`.
    at: u32,
    left: VecDeque<Closure>,
    pub rank: Rank,
}

/// What the source of a function's arguments is called, before the function.
const ARGUMENTS: &str = "arguments of ";

/// The words of a script that ask a server for something by their own name. Of a function nothing is known before its first call, so those
/// that have one are called first, and nothing else goes by it.
///
/// Evidence: of the 452 endpoints that the scripts of Open WebUI 0.14.3 spell, 448 stood in functions that no path had called after 20M units
/// of work, 215 of them behind a `fetch(` and the others in files that a function with an `import(` asks for (2026-12-27).
const ASKS: [&str; 6] = [
    "fetch(",
    "import(",
    "XMLHttpRequest",
    "sendBeacon",
    "WebSocket(",
    "EventSource(",
];

/// How many functions may stand around one of `ASKS` in one that is called before all others: a function that has another ask, as
/// `() => preload(() => import("./page.js"), files)`, is the only way to that.
const NEAR: u32 = 1;

/// For how many turns the path of such a call goes on before others, as long as it asked for nothing.
///
/// A placeholder: the functions of Open WebUI 0.14.3 that load the parts of its pages take some hundred, for they look at each `link` of the
/// page once for each file.
const TURNS: u32 = 256;

/// How many records a walk through a world looks at for a unit of work.
const LOOKS: u64 = 4;

/// Whether the source is what a function was given that nothing was seen to call.
pub(crate) fn is_arguments(name: &str) -> bool {
    name.starts_with(ARGUMENTS)
}

impl Uncalled {
    /// How many acts and made up replies the path of a call has.
    pub fn steps(&self) -> usize {
        self.stand.way.count_steps() + 1
    }
}

impl Called {
    /// The function, for a person.
    pub fn words(&self, store: &Store) -> String {
        let source = store.text(self.source).to_string();
        source[ARGUMENTS.len()..].to_owned()
    }
}

impl Explorer<'_> {
    /// The page stands on this path. What it can reach by now that no path called, and that no other world was seen to have, waits to be called
    /// from here.
    pub(crate) fn finds_uncalled(&mut self, here: &mut Here, stands: Stands) {
        let is_loaded = stands == Stands::Over || self.pages.is_loaded(&self.world);
        if !self.calls_uncalled || !here.way.is_new || !is_loaded || self.worked < self.walks_at {
            return;
        }
        here.way.is_new = false;
        let is_wanted = |code: u32| !self.called.contains(&code) && !self.uncalled.contains(&code);
        let (found, looked) = closures(&self.world, is_wanted);
        // As much work of others lies between two walks as twice what this one was.
        self.walks_at = self.worked + 2 * looked as u64 / LOOKS;
        self.uncalled.extend(found.iter().map(|of| of.code));
        let mut found: Vec<(u32, Closure)> = found
            .into_iter()
            .map(|of| (self.is_from_asking(of.code), of))
            .collect();
        found.sort_by_key(|(far, _)| *far);
        let others = found.split_off(found.partition_point(|(far, _)| *far <= NEAR));
        let [first, others]: [VecDeque<Closure>; 2] =
            [found, others].map(|all| all.into_iter().map(|(_, of)| of).collect());
        for (left, is_first) in [(first, true), (others, false)] {
            if left.is_empty() {
                continue;
            }
            let mut way = here.way.clone();
            way.printed = self.pages.interpreter.printed.clone();
            let other = self.world.fork();
            let mine = self.world.switch(other);
            self.pages.waits_again(&mut self.world);
            let other = self.world.switch(mine);
            self.waits_to_call(Uncalled {
                at: self.moment(here),
                rank: Rank::before_others(is_first),
                stand: Stand::at(other, way),
                left,
            });
        }
    }

    /// How many functions stand in the text of this one around the nearest of `ASKS`, or all that there can be where it has none.
    fn is_from_asking(&mut self, code: u32) -> u32 {
        let (source, number) = self.store.source_of(code);
        let all = self.asking.entry(source.first_code).or_insert_with(|| {
            let text = source.text.to_string();
            // The places of the functions are of UTF-16 units.
            let mut units = 0;
            let mut before = 0;
            let mut places: Vec<usize> = ASKS
                .iter()
                .flat_map(|word| text.match_indices(word))
                .map(|(at, _)| at)
                .collect();
            places.sort_unstable();
            let functions = &source.tree.functions;
            let mut all = HashMap::new();
            for at in places {
                units += text[before..at].encode_utf16().count() as u32;
                before = at;
                let around = (0..).zip(functions);
                let around = around.filter(|(_, of)| of.from <= units && units < of.to);
                let mut around: Vec<(u32, u32)> =
                    around.map(|(i, of)| (of.to - of.from, i)).collect();
                around.sort_unstable();
                for (far, (_, function)) in (0..).zip(around) {
                    let least = all.entry(function).or_insert(far);
                    *least = far.min(*least);
                }
            }
            all
        });
        all.get(&number).copied().unwrap_or(u32::MAX)
    }

    fn waits_to_call(&mut self, mut all: Uncalled) {
        // Another path may have called some meanwhile.
        while let Some(next) = all.left.front() {
            if self.called.contains(&next.code) {
                all.left.pop_front();
                continue;
            }
            let arm = self.queue.arm(To::Call(next.code));
            all.rank = all.rank.of_arm(arm);
            self.queue.put(Item::Uncalled(all.into()));
            return;
        }
    }

    /// Another path goes on from there with a call of the next of them, which it has at once.
    pub(crate) fn calls_next(&mut self, mut all: Uncalled) -> Option<Box<Waiting>> {
        let next = all.left.pop_front()?;
        let closure = next.clone();
        let source = self.arguments_of(next.code);
        let mut stand = self.beside(&mut all.stand);
        stand.way.due = vec![Act {
            at: all.at,
            does: Does::Call(Rc::new(Called { closure, source })),
        }];
        stand.way.is_to_ask = all.rank.brought;
        let mut path = Waiting::at(stand);
        path.rank = all.rank.clone();
        path.rank.brought = false;
        self.waits_to_call(all);
        Some(path.into())
    }

    /// What the source of its arguments is called.
    fn arguments_of(&self, code: u32) -> Name {
        let (source, number) = self.store.source_of(code);
        let function = &source.tree.functions[number as usize];
        let (line, column) = source.position(function.from);
        let name = self.store.text(function.name).to_string();
        let name = if name.is_empty() { "a function" } else { &name };
        let script = self.store.source_number(code);
        let of = format!("{ARGUMENTS}{name} at {line}:{column} of script {script}");
        self.store.name(&of)
    }

    /// The path calls it. What the page does with that is of a forced path. Whether it is there: a world that was made again has it at the same
    /// place.
    pub(crate) fn call(&mut self, here: &mut Here, called: &Called) -> bool {
        let of = &called.closure;
        if !of.is_in(&self.world.mem) {
            return false;
        }
        self.pages.call(&mut self.world, of, called.source);
        here.way.force();
        true
    }
}

impl Here {
    /// Whether the path goes on before others for what its function is there for.
    pub fn is_to_ask(&self) -> bool {
        self.way.is_to_ask && self.rank.turns < TURNS
    }
}

impl Way {
    /// The function of the page that it was given a call of.
    pub fn called(&self) -> Option<&Rc<Called>> {
        let acts = self.acts.iter().chain(&self.due);
        acts.filter_map(|act| match &act.does {
            Does::Call(called) => Some(called),
            _ => None,
        })
        .next()
    }
}
