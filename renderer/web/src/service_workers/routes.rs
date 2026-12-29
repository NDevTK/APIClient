//! Service Workers §4.5.1 event.addRoutes(rules): what a page may state, in Chrome's words and by its order. Which routes a worker has, and how many it may
//! have, who runs the page says: `Does::Routes`.

use super::acts::{self, Act};
use super::does::{Condition, Is, Route, Source};
use super::scope;
use crate::exception;
use crate::given::Given;
use crate::headers::is_token;
use crate::member::{Built, next_type_error, steps, web};
use crate::url_pattern;
use crate::window;
use renderer_heap::{List, Mem, Value};
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text;

/// "Check Router Registration Limit": how deep the conditions of one may lie in each other. Of how many it is made Chrome 159 does not ask.
const DEEPEST: usize = 10;
/// How many rules a worker may have: `routes::MOST` of the messages.
pub const MOST: usize = 255;

/// The members of a RouterRule and of a RouterCondition, in the order of their names.
const CONDITION: u32 = 0;
const SOURCE: u32 = 1;
const NOT: u32 = 0;
const OR: u32 = 1;
const DESTINATION: u32 = 2;
const METHOD: u32 = 3;
const MODE: u32 = 4;
const STATUS: u32 = 5;
const PATTERN: u32 = 6;

fn cells(mem: &Mem, row: Value) -> Vec<Value> {
    mem.get(Row::at(row)).cells.iter(mem).collect()
}

fn as_row(v: Value) -> Option<Value> {
    v.as_handle::<{ tag::STATE }, Row>().map(|_| v)
}

fn row(mem: &mut Mem, all: impl IntoIterator<Item = Value>) -> Value {
    let all = Vec::from_iter(all);
    let cells = List::default().extend(mem, all);
    Row::value(Row::of(mem, cells))
}

/// The rules that a RouterRule or a sequence of them was converted to. A rule has two members, of which the second is no row that has two itself.
fn rules(mem: &Mem, given: Value) -> Vec<Value> {
    let all = cells(mem, given);
    let is_rule = |v: Value| as_row(v).is_some_and(|v| cells(mem, v).len() == 2);
    match all[..] {
        [_, source] if !is_rule(source) => vec![given],
        _ => all,
    }
}

/// The source of a rule, and the parts of its condition: each as the cells that `read` reads.
type Rule = (Value, Vec<Vec<Value>>);

/// Reads what the page stated, as far as it is right.
struct Reads<'a> {
    store: &'a Store,
    mem: &'a Mem,
    /// What each URLPatternCompatible was given as, in the order in which these are looked at.
    patterns: Vec<Value>,
    /// The parts of the condition that is read: `Act::Routes` has each as cells.
    parts: Vec<Vec<Value>>,
}

impl Reads<'_> {
    fn text(&self, v: Value) -> String {
        text::whole(self.store, self.mem, v).to_string()
    }

    /// "Verify Router Condition".
    fn condition(&mut self, given: Value, depth: usize) -> Result<(), String> {
        let of = cells(self.mem, given);
        let member = |i: u32| Some(of[i as usize]).filter(|v| *v != Value::HOLE);
        if depth == DEEPEST {
            return Err("Conditions are nested too much".to_owned());
        }
        let pattern = member(PATTERN).map(|given| {
            self.patterns.push(given);
            Value::int(self.patterns.len() as i32 - 1)
        });
        if let Some(method) = member(METHOD) {
            let method = self.text(method);
            if !is_token(&method) {
                return Err(format!("'{method}' is not a valid HTTP method."));
            }
            let is = |of: &&str| method.eq_ignore_ascii_case(of);
            if ["CONNECT", "TRACE", "TRACK"].iter().any(is) {
                return Err(format!("'{method}' HTTP method is unsupported."));
            }
        }
        let plain = [METHOD, MODE, DESTINATION, STATUS].map(member);
        let is_plain = pattern.is_some() || plain.iter().any(Option::is_some);
        if is_plain {
            let part = [pattern].into_iter().chain(plain);
            let part = part.map(|v| v.unwrap_or(Value::HOLE));
            self.parts.push(part.collect());
        }
        let any = member(OR).map(|any| cells(self.mem, any));
        if let Some(any) = &any {
            for one in any {
                self.condition(*one, depth + 1)?;
            }
            self.parts.push(vec![Value::int(any.len() as i32)]);
        }
        let not = member(NOT);
        if let Some(not) = not {
            self.condition(not, depth + 1)?;
            self.parts.push(Vec::new());
        }
        let only = |which| {
            Err(format!(
                "Cannot set other conditions when the `{which}` condition is specified"
            ))
        };
        match (any.is_some(), not.is_some()) {
            (true, has_not) if is_plain || has_not => only("or"),
            (false, true) if is_plain => only("not"),
            (false, false) if !is_plain => Err(
                "At least one condition must be set, but no condition has been set to the rule."
                    .to_owned(),
            ),
            _ => Ok(()),
        }
    }

    fn rule(&mut self, rule: Value) -> Result<Value, String> {
        let of = cells(self.mem, rule);
        let member = |i: u32| of.get(i as usize).copied().filter(|v| *v != Value::HOLE);
        let missing = |what| format!("No input {what} has been set.");
        let condition = member(CONDITION).ok_or_else(|| missing("condition"))?;
        self.condition(condition, 0)?;
        let source = member(SOURCE).ok_or_else(|| missing("source"))?;
        let name = as_row(source).map(|source| cells(self.mem, source)[0]);
        match name {
            Some(Value::HOLE) => Err("Got a dictionary for source but no field is set".to_owned()),
            _ => Ok(source),
        }
    }

    fn all(&mut self, rules: &[Value]) -> Result<Vec<Rule>, String> {
        let mut all = Vec::with_capacity(rules.len());
        for rule in rules {
            let source = self.rule(*rule)?;
            all.push((source, std::mem::take(&mut self.parts)));
        }
        match all.len() {
            0..=MOST => Ok(all),
            _ => Err("Too many router rules.".to_owned()),
        }
    }
}

fn adds(s: &mut Step<'_, '_>) -> Next {
    /// The patterns that were given, those that were made of them, and what the last one came to.
    const GIVEN: usize = OWN;
    const MADE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    /// What is wrong behind the patterns, or a hole.
    const WRONG: usize = OWN + 3;
    const PATTERNS: i32 = 1;
    const IS_MADE: i32 = 2;
    let store = s.interpreter.store;
    let reads = |mem: &Mem, given: Value| {
        let mut reads = Reads {
            store,
            mem,
            patterns: Vec::new(),
            parts: Vec::new(),
        };
        let all = reads.all(&rules(mem, given));
        (all, reads.patterns)
    };
    match s.stage() {
        0 => {
            let refusal = match scope::extended(s.mem, s.this_node()) {
                None => "Can not call addRoutes on a script constructed InstallEvent.",
                Some(r) if !scope::is_active(s.mem, r) => {
                    "The event handler is already finished and no extend lifetime promises are outstanding."
                }
                Some(_) => "",
            };
            if !refusal.is_empty() {
                return exception::next(s, "InvalidStateError", refusal);
            }
            let (all, patterns) = reads(s.mem, s.given(0));
            if let Err(why) = all {
                let why = text::of_str(s.mem, &why);
                s.set(WRONG, why);
            }
            s.work.charge(patterns.len() as u64);
            for (cell, all) in [(GIVEN, patterns), (MADE, Vec::new())] {
                let row = row(s.mem, all);
                s.set(cell, row);
            }
            s.to(PATTERNS)
        }
        PATTERNS => {
            let next = s.mem.get(s.row(MADE)).cells.len();
            let given = *s.mem.get(s.row(GIVEN)).cells;
            let Some(given) = given.get(s.mem, next) else {
                if s.at(WRONG) != Value::HOLE {
                    let why = text::whole(store, s.mem, s.at(WRONG)).to_string();
                    return next_type_error(s, &why);
                }
                let (all, _) = reads(s.mem, s.given(0));
                let all = all.expect("nothing was wrong with them");
                return states(s, all, MADE);
            };
            if given.as_object().is_some() {
                let state = url_pattern::state(s.mem, given);
                return s.give(GOT, state, IS_MADE);
            }
            let base = match text::is_text(given) {
                true => {
                    let own = window::window(s.interpreter, s.mem);
                    window::held_by(s.mem, own, "location.href")
                }
                false => Value::HOLE,
            };
            let context = web(store).context_of(store, s.mem, s.object(A));
            let given = [given, base, Value::int(context)];
            s.run(web(store).url_pattern, given, GOT, IS_MADE)
        }
        _ => {
            if let Some(which) = url_pattern::with_groups(store, s.mem, s.at(GOT)) {
                let why = "The pattern cannot contain regexp groups, but did in the following components: ";
                return next_type_error(s, &format!("{why}{which}"));
            }
            Row::push(s.mem, s.row(MADE), s.at(GOT));
            s.to(PATTERNS)
        }
    }
}

/// Has who runs the page add them. The event lasts until that is done.
fn states(s: &mut Step<'_, '_>, all: Vec<Rule>, made: usize) -> Next {
    let made = *s.mem.get(s.row(made)).cells;
    let mut routes = Vec::with_capacity(all.len());
    for (source, parts) in all {
        let mut route = vec![source];
        for mut part in parts {
            // The place of its pattern.
            if part.len() > 1
                && let Some(at) = part[0].as_int()
            {
                part[0] = made.get(s.mem, at as u32).expect("it was made");
            }
            route.push(row(s.mem, part));
        }
        s.work.charge(route.len() as u64);
        routes.push(row(s.mem, route));
    }
    let routes = row(s.mem, routes);
    let promise = acts::does(s.interpreter, s.mem, Act::Routes, &[routes]);
    let r = scope::extended(s.mem, s.this_node()).expect("it was looked at first");
    scope::waits(s.mem, r);
    let done: Machine = web(s.interpreter.store).service_done;
    scope::upon(s, promise, done, r);
    Next::Return(promise)
}

/// What `Act::Routes` was given.
pub fn read(store: &Store, mem: &Mem, routes: Value) -> Vec<Route> {
    let text = |v: Value| text::whole(store, mem, v).to_string();
    let part = |part: Value| match cells(mem, part)[..] {
        [] => Condition::Not,
        [count] => Condition::Or(count.as_int().expect("a count") as u32),
        [pattern, method, mode, destination, status] => {
            let word = |v: Value| (v != Value::HOLE).then(|| text(v));
            Condition::Is(Box::new(Is {
                pattern: (pattern != Value::HOLE).then(|| url_pattern::stated(store, mem, pattern)),
                method: word(method),
                mode: word(mode),
                destination: word(destination),
                runs: word(status).map(|status| status == "running"),
            }))
        }
        ref other => unreachable!("a part of {} cells", other.len()),
    };
    let route = |route: Value| {
        let all = cells(mem, route);
        let (source, parts) = all.split_first().expect("the source is first");
        Route {
            condition: parts.iter().map(|of| part(*of)).collect(),
            source: match as_row(*source) {
                Some(of) => Source::Cache(text(cells(mem, of)[0])),
                None => Source::Is(text(*source)),
            },
        }
    };
    cells(mem, routes).into_iter().map(route).collect()
}

pub const INSTALL: &[Built] = &[steps("addRoutes", 4, adds)];
