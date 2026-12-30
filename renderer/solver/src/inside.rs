//! The functions that nobody made, since the one that they stand in did not come so far: docs/scheduler-policy.md. One that calls a function
//! which sent what it was given makes that, so it is called with the scopes around it made up, and says which fields there are.

use crate::callers::{Callers, Member};
use crate::explorer::{Explorer, Here, Waiting};
use crate::in_place::Ground;
use crate::record::{Body, Kind, Record};
use crate::uncalled::{Base, Called, For, Place};
use crate::way::Way;
use renderer_heap::{Mem, Value};
use renderer_js::closures::{Closure, closures};
use renderer_js::inside::{function_named, is_inside, value_named};
use renderer_js::property::Key;
use renderer_js::spot::{self, SCOPE};
use renderer_js::store::{Name, Store};
use renderer_js::{operate, text, unknown};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;

/// The functions of the page whose calls led to requests, by the names that their objects have them under.
pub(crate) type Asked = HashMap<Name, Vec<(Member, Closure)>>;

/// In the script of a [`Place`]: the call is of a function that nobody made. The one that somebody makes there later is another.
const NOBODYS: u32 = 1 << 31;

#[derive(Default)]
pub(crate) struct Inside {
    pub callers: Callers,
    /// A function of each script that stands, and the number of the world that it stands in.
    beside: HashMap<u32, (Closure, usize)>,
    asked: Rc<Asked>,
    /// Those that sent what they were given and named nothing of it, by their scripts and codes, and the number of a world that has each.
    open: BTreeMap<(u32, u32), (usize, Closure)>,
    /// The function whose call made each record that has a body, by the record's number.
    made: HashMap<u32, (u32, u32)>,
    /// Those that are to be called, each in the world of the one that it calls, and all that ever were.
    wants: VecDeque<(Place, usize, Closure)>,
    had: HashSet<u32>,
    /// The code of those that ran so and were never called as somebody made them.
    pub alone: HashSet<u32>,
}

impl Inside {
    pub fn next(&self) -> Option<Place> {
        self.wants.front().map(|of| of.0)
    }
}

/// Whether the request sends what the function was given and says nothing of what that has.
fn sends_whole(of: &Record) -> bool {
    match &of.body {
        Some(Body::Json { nodes, .. }) => nodes.iter().all(|node| node.name.is_none()),
        Some(Body::Text { runs, .. }) => runs.iter().any(|run| !run.from.is_empty()),
        _ => false,
    }
}

/// The text, the number or the truth that a value is.
fn constant(store: &Store, mem: &Mem, v: Value) -> Option<(Kind, String)> {
    let v = unknown::known(mem, v)?;
    if text::is_text(v) {
        let is_whole = !text::has_parts(store, mem, v);
        let text = is_whole.then(|| text::whole(store, mem, v).to_string())?;
        return (!text.is_empty()).then_some((Kind::Text, text));
    }
    match operate::kind(v) {
        operate::Kind::Boolean(v) => Some((Kind::Truth, v.to_string())),
        operate::Kind::Number(v) => Some((Kind::Number, renderer_js::number::text(v))),
        _ => None,
    }
}

impl Explorer<'_> {
    /// Whether a path called the function of this code. What one did with a scope that is made up says nothing of the function that somebody makes
    /// there later.
    pub(crate) fn is_called(&self, code: u32) -> bool {
        self.called.contains(&code) && !self.uncalled.inside.alone.contains(&code)
    }

    /// The path is the first that runs this code.
    pub(crate) fn is_nobodys(&mut self, way: &Way, code: u32) {
        let inside = way.called().and_then(|of| of.inside.as_ref());
        if inside.is_some_and(|(of, _)| *of == code) {
            self.uncalled.inside.alone.insert(code);
        }
    }

    /// Of a record with a body that a call of ours made: how many functions of the scripts that ran call the one that was called, and the
    /// member that it is, as `client.save`, for who looks into the others.
    pub fn callers_of(&self, record: u32) -> Option<(usize, Option<String>)> {
        let inside = &self.uncalled.inside;
        let (script, code) = *inside.made.get(&record)?;
        let member = inside.callers.member(script, code).map(|member| {
            let of = member.of.map(|of| format!("{}.", self.store.text(of)));
            format!("{}{}", of.unwrap_or_default(), self.store.text(member.name))
        });
        Some((inside.callers.of(script, code).len(), member))
    }

    /// These functions stand in the world of this number: who calls others in their scripts is known from now on.
    pub(crate) fn reads_callers(&mut self, found: &[Closure], base: usize) {
        let mut calls = Vec::new();
        for closure in found {
            let (source, _) = self.store.source_of(closure.code);
            let inside = &mut self.uncalled.inside;
            if !inside.callers.has(source.first_code) {
                let (store, mem) = (self.store, &self.world.mem);
                let value = |binding| function_named(store, mem, closure.function, binding);
                let constant = |binding| {
                    constant(
                        store,
                        mem,
                        value_named(store, mem, closure.function, binding)?,
                    )
                };
                calls.push(inside.callers.comes(source, value, constant));
                let beside = (closure.clone(), base);
                inside.beside.insert(source.first_code, beside);
            }
        }
        for calls in &calls {
            let callers = &self.uncalled.inside.callers;
            let better = self.examples.hears_calls(self.store, callers, calls);
            self.is_better(better);
        }
        if !calls.is_empty() {
            let open = self.uncalled.inside.open.clone();
            open.into_iter()
                .for_each(|(of, stands)| self.wants_callers(of, &stands));
        }
    }

    fn wants_callers(&mut self, (script, code): (u32, u32), stands: &(usize, Closure)) {
        let inside = &mut self.uncalled.inside;
        let all = inside.callers.of(script, code);
        for (script, by) in all {
            let (source, number) = self.store.source_of(by);
            if is_inside(source, number) && inside.had.insert(by) {
                inside
                    .wants
                    .push_back(((script | NOBODYS, by), stands.0, stands.1.clone()));
            }
        }
    }

    /// The path of this call made the record.
    pub(crate) fn asks_callers(&mut self, called: &Called, of: &Record) {
        let code = called.code();
        let (source, _) = self.store.source_of(code);
        let script = source.first_code;
        let inside = &mut self.uncalled.inside;
        if of.body.is_some() {
            inside.made.insert(of.number, (script, code));
        }
        if called.inside.is_none()
            && let Some(member) = inside.callers.member(script, code)
        {
            let all = Rc::make_mut(&mut inside.asked)
                .entry(member.name)
                .or_default();
            if all.iter().all(|(_, of)| of.code != code) {
                all.push((member, called.closure.clone()));
            }
        }
        let Ground::Moment(base) = called.ground else {
            return;
        };
        let stands = (base, called.closure.clone());
        if sends_whole(of) && inside.open.insert((script, code), stands.clone()).is_none() {
            self.wants_callers((script, code), &stands);
            self.waits_to_call();
        }
    }

    /// Another path goes on from where the one stands that this one calls, and calls it as if it had been made. `None` where its script has nothing
    /// there.
    pub(crate) fn calls_inside(&mut self, place: Place) -> Option<Box<Waiting>> {
        let inside = &mut self.uncalled.inside;
        let (_, base, of) = inside.wants.pop_front()?;
        let mut bases = std::mem::take(&mut self.uncalled.bases);
        // Where its own script was found, if the other is there too.
        let script = place.0 & !NOBODYS;
        let (_, own) = self.uncalled.inside.beside[&script];
        let base = match self.stands_in(&mut bases[own], &of) {
            true => own,
            false => base,
        };
        let of = &mut bases[base];
        // In a world that is made again it is looked for by its code.
        let mut closure = Some(self.uncalled.inside.beside[&script].0.clone());
        if let Some(root) = of.stand.root.take() {
            self.enter(root);
            closure = self.beside_it(script);
            of.stand.root = Some(self.leave());
        }
        let stand = closure.map(|closure| (closure, self.beside(&mut of.stand), of.at));
        self.uncalled.bases = bases;
        let (closure, stand, at) = stand?;
        let called = Called {
            source: self.source_of(SCOPE, place.1),
            closure,
            place,
            instead: None,
            ground: Ground::Moment(base),
            is_again: false,
            threw: false,
            name: None,
            by: None,
            inside: Some((place.1, self.uncalled.inside.asked.clone())),
        };
        Some(self.goes_with(stand, at, called, For::Inside))
    }

    /// Whether the function stands in the world of this one, as far as that is known without making it again.
    fn stands_in(&mut self, base: &mut Base, of: &Closure) -> bool {
        base.stand.root.take().is_some_and(|root| {
            self.enter(root);
            let is_in = self.walks.find(&self.world, of).is_some();
            base.stand.root = Some(self.leave());
            is_in
        })
    }

    /// A function of the script that stands in this world.
    fn beside_it(&mut self, script: u32) -> Option<Closure> {
        let (known, _) = &self.uncalled.inside.beside[&script];
        if known.is_in(&self.world.mem) {
            return Some(known.clone());
        }
        let count = self
            .store
            .source(self.store.source_number(script))
            .tree
            .functions
            .len() as u32;
        let all = script..script + count;
        let is_wanted = |code| all.contains(&code);
        let (found, looked) = closures(&self.world, 0, None, is_wanted, &mut |_, _| ());
        self.looked += looked as u64;
        found.into_iter().next()
    }

    /// Such a function calls what a name around it says.
    pub(crate) fn says_whose(&mut self, here: &Here, value: Value) {
        let of = self.whose(here, value);
        self.pages.is_whose(&mut self.world, of.as_ref());
    }

    /// The function of the page that this is: one that had led to a request when the path began, whose object has it under this name.
    fn whose(&mut self, here: &Here, value: Value) -> Option<Closure> {
        let mem = &self.world.mem;
        let spot = mem.get(spot::of(mem, value)?);
        let name = |key: Value| match Key::from_kept(key) {
            Key::Name(name) if !name.is_symbol() => Some(name),
            _ => None,
        };
        let above = mem.get(spot.above.some()?);
        let of = above.above.some().and_then(|_| name(above.key));
        let member = Member {
            name: name(spot.key)?,
            of,
        };
        let (_, asked) = here.way.called()?.inside.as_ref()?;
        let callers = &self.uncalled.inside.callers;
        let mut all = asked.get(&member.name)?.iter();
        let (_, own) = all.find(|(own, _)| callers.is(member, *own))?;
        let own = own.clone();
        self.walks.find(&self.world, &own)
    }
}
