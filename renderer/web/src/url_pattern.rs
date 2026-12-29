//! URL Pattern §1.2 The URLPattern class: a pattern of `url::pattern`, whose parts are matched by the machine of the regular expressions.

use crate::address::{self, Resolved};
use crate::browser::object;
use crate::convert::given_back;
use crate::given::Given;
use crate::member::{Built, NEW, does, next_type_error, steps, web};
use crate::platform;
use encoding::Encoding;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, regexp};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;
use url::Url;
use url::pattern::{self, COMPONENTS, Component, Init, Input, SPECIAL, Stop};

record! {
    /// §1.3 The URL pattern struct: for each part a `Row` of its `CELLS` cells and the names of its groups.
    pub struct Pattern = 184 {
        has_regexp_groups: u16,
        ignores_case: u32,
        parts: List<Value>,
    }
}

/// The pattern string, and the number of its regular expression.
const PATTERN: u32 = 0;
const REGEXP: u32 = 1;
const CELLS: u32 = 2;

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Pattern> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a URLPattern has its state")
}

/// The cells of a part.
fn part(mem: &Mem, r: Ref<Pattern>, i: usize) -> Cells<Value> {
    let part = mem.get(r).parts.get(mem, i as u32);
    *mem.get(Row::at(part.expect("one of eight"))).cells
}

fn known(store: &Store, text: &str) -> Value {
    Value::name(store.name(text).0)
}

/// The members of a URLPatternInit in the order of their names, as `COMPONENTS` has them, and the last one.
const FIELDS: [u32; 8] = [6, 8, 3, 2, 5, 4, 7, 1];
const BASE: u32 = 0;

fn input(store: &Store, mem: &Mem, v: Value) -> Input {
    if text::is_text(v) {
        return Input::Text(text::whole(store, mem, v).to_string());
    }
    let cells = *mem.get(Row::at(v)).cells;
    let field = |i| {
        let v = cells.get(mem, i).expect("each member of a dictionary");
        (v != Value::HOLE).then(|| text::whole(store, mem, v).to_string())
    };
    Input::Init(Init {
        parts: FIELDS.map(field),
        base: field(BASE),
    })
}

/// The number of the regular expression of a part.
fn regexp_of(store: &Store, of: &Component, ignores_case: bool) -> u32 {
    let flags = if ignores_case { "vi" } else { "v" };
    store.pattern_of(store.name(&of.regexp), store.name(flags))
}

/// §1.4 "create a URL pattern" for the constructor.
fn new(s: &mut Step<'_, '_>) -> Next {
    let (base, options) = match text::is_text(s.given(1)) {
        true => (s.given(1), 2),
        false => (Value::HOLE, 1),
    };
    let ignores_case = s.given_field(options, 0) == Value::TRUE;
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    let given = (s.given(0), Base::Given(base), ignores_case);
    creates(s, given, context, |s, state| {
        let object = platform::make(s.interpreter, s.mem, Home::URLPattern, state);
        platform::made_by(s, object)
    })
}

/// The same for a member whose argument is a URLPatternCompatible (§4 "build a URL pattern from a Web IDL value"), which `A` has as it was converted,
/// but for a URLPattern itself. `B` is the base of one that has none, and `C` the context of the member. It gives back a `Pattern`.
pub fn makes(s: &mut Step<'_, '_>) -> Next {
    let context = s.at(C).as_int().expect("a number");
    let given = (s.at(A), Base::Lacking(s.at(B)), false);
    creates(s, given, context, |_, state| Next::Return(state))
}

/// The base of a pattern, a text or a hole.
#[derive(Clone, Copy)]
enum Base {
    /// By the script, beside a text alone.
    Given(Value),
    /// That of any pattern that has none itself.
    Lacking(Value),
}

fn creates(
    s: &mut Step<'_, '_>,
    (given, base, ignores_case): (Value, Base, bool),
    context: i32,
    made: fn(&mut Step<'_, '_>, Value) -> Next,
) -> Next {
    /// Whether the protocol matches a special scheme, once that was asked, and its regular expression.
    const IS_SPECIAL: usize = OWN;
    const ASKED: usize = OWN + 1;
    const FOUND: usize = OWN + 2;
    /// Which scheme, or which of those in `OWNS`, is next.
    const NEXT: usize = OWN + 3;
    const MADE: usize = OWN + 4;
    /// A `Row` of the regular expressions that the page wrote: the number of each, and what is said where it is none.
    const OWNS: usize = OWN + 5;
    const PROTOCOL: i32 = 1;
    const FOUND_IT: i32 = 2;
    const CHECKS: i32 = 3;
    let store = s.interpreter.store;
    let next = |s: &Step<'_, '_>| s.at(NEXT).as_int().expect("a count") as u32;
    let owns = |s: &mut Step<'_, '_>, of: &[Component]| {
        let mut cells = Vec::new();
        for of in of {
            let refusal = |own: &str| {
                let why = format!("Custom regular expression group '{own}' is invalid.");
                known(store, &(of.refusal.clone() + &why))
            };
            for own in &of.own {
                let id = store.pattern_of(store.name(own), store.name("v"));
                cells.extend([Value::int(id as i32), refusal(own)]);
            }
            if !of.own.is_empty() {
                let id = regexp_of(store, of, false);
                cells.extend([Value::int(id as i32), refusal(&of.regexp)]);
            }
        }
        let cells = List::default().extend(s.mem, cells);
        let row = Row::value(Row::of(s.mem, cells));
        s.set(OWNS, row);
        s.set(NEXT, Value::int(0));
    };
    match s.stage() {
        0 => {
            let (Base::Given(own) | Base::Lacking(own)) = base;
            let own = text::is_text(own).then(|| text::whole(store, s.mem, own).to_string());
            let mut given = input(store, s.mem, given);
            let base = match (&mut given, base) {
                (Input::Init(init), Base::Lacking(_)) => {
                    init.base = init.base.take().or(own);
                    None
                }
                _ => own,
            };
            let is_special = s.at(IS_SPECIAL);
            let is_special = (is_special != Value::HOLE).then_some(is_special == Value::TRUE);
            let pattern = match pattern::create(&given, base.as_deref(), ignores_case, is_special) {
                Ok(pattern) => pattern,
                Err(Stop::Wrong(wrong)) => return refuses(s, context, &wrong.0),
                Err(Stop::Asks(of)) => {
                    let id = regexp_of(store, &of, false);
                    s.set(ASKED, Value::int(id as i32));
                    owns(s, &[*of]);
                    return s.to(CHECKS);
                }
            };
            let mut parts = List::default();
            for (i, of) in pattern.parts.iter().enumerate() {
                // The path, the query and the fragment.
                let id = regexp_of(store, of, pattern.ignores_case && i >= 5);
                let cells = [known(store, &of.pattern), Value::int(id as i32)];
                let names = of.names.iter().map(|name| known(store, name));
                let cells = List::default().extend(s.mem, cells.into_iter().chain(names));
                let row = Row::value(Row::of(s.mem, cells));
                parts = parts.push(s.mem, row);
                s.work.charge(of.regexp.len() as u64);
            }
            let (r, new) = s.mem.make::<Pattern>(0);
            (new.parts, new.ignores_case) = (parts, pattern.ignores_case.into());
            new.has_regexp_groups = pattern.parts.iter().any(|of| !of.own.is_empty()).into();
            s.set(MADE, Value::handle::<{ tag::STATE }, _>(r));
            owns(s, &pattern.parts);
            s.to(CHECKS)
        }
        // Each regular expression that the page wrote has to be one.
        CHECKS => {
            let at = next(s);
            let cells = *s.mem.get(s.row(OWNS)).cells;
            let Some(id) = cells.get(s.mem, at) else {
                if s.at(MADE) == Value::HOLE {
                    return s.give(NEXT, Value::int(0), PROTOCOL);
                }
                let state = s.at(MADE);
                return made(s, state);
            };
            let id = id.as_int().expect("its number") as u32;
            if store.pattern(id).made().is_none() {
                return Next::Pattern(id);
            }
            if !is_one(s, id) {
                let why = cells.get(s.mem, at + 1).expect("what is said of it");
                let why = text::whole(store, s.mem, why).to_string();
                return refuses(s, context, &why);
            }
            s.give(NEXT, Value::int(at as i32 + 2), CHECKS)
        }
        PROTOCOL => {
            let id = s.at(ASKED).as_int().expect("its number") as u32;
            if store.pattern(id).made().is_none() {
                return Next::Pattern(id);
            }
            let is_one = is_one(s, id);
            debug_assert!(is_one, "one that was checked, or that the browser wrote");
            let scheme = known(store, SPECIAL[next(s) as usize]);
            let given = [s.at(ASKED), scheme, Value::int(0)];
            s.run(Machine::Find, given, FOUND, FOUND_IT)
        }
        _ => {
            let (is_one, at) = (s.at(FOUND) != Value::NULL, next(s) + 1);
            if is_one || at as usize == SPECIAL.len() {
                return s.give(IS_SPECIAL, Value::boolean(is_one), 0);
            }
            s.give(NEXT, Value::int(at as i32), PROTOCOL)
        }
    }
}

fn refuses(s: &mut Step<'_, '_>, context: i32, why: &str) -> Next {
    let why = web(s.interpreter.store).refusal(context, why);
    s.type_error(&why)
}

/// The `Pattern` of a URLPattern.
pub fn state(mem: &Mem, object: Value) -> Value {
    platform::state(mem, object.as_object().expect("a URLPattern"))
}

fn pattern_at(state: Value) -> Ref<Pattern> {
    let r = state.as_handle::<{ tag::STATE }, Pattern>();
    r.expect("the state of a URLPattern")
}

/// Which parts of a `Pattern` have a regular expression of its writer's, each with its pattern string, or none.
pub fn with_groups(store: &Store, mem: &Mem, state: Value) -> Option<String> {
    let r = pattern_at(state);
    if mem.get(r).has_regexp_groups == 0 {
        return None;
    }
    let (patterns, _) = stated(store, mem, state);
    let all = patterns.iter().enumerate();
    let all = all.filter(|(i, pattern)| pattern::has_groups(*i, pattern));
    let all = all.map(|(i, pattern)| format!("{} ({pattern})", COMPONENTS[i]));
    Some(all.collect::<Vec<_>>().join(", "))
}

/// The pattern strings of a `Pattern`, and whether it ignores the case of letters.
pub fn stated(store: &Store, mem: &Mem, state: Value) -> ([String; 8], bool) {
    let r = pattern_at(state);
    let text = |i| {
        let text = part(mem, r, i)
            .get(mem, PATTERN)
            .expect("each part has one");
        text::whole(store, mem, text).to_string()
    };
    (std::array::from_fn(text), mem.get(r).ignores_case != 0)
}

/// Whether the regular expression, whose program is made, is one.
fn is_one(s: &mut Step<'_, '_>, id: u32) -> bool {
    let pattern = s.interpreter.store.pattern(id);
    let made = pattern.made().expect("the driver made it");
    s.interpreter.pays_for(s.mem, id, made.work, s.work);
    made.program.is_ok()
}

/// §1.4 "match" as far as the texts for each part, as a `Row`, or none where the input is no address. The parts of a text say of their units what those
/// of that do.
///
/// Residual. Not covered: a member of a URLPatternInit whose units come from outside, which is known as its example alone. The next diff builds:
/// `url::places` for the parts that §3.1 Encoding callbacks write. Absence shows as: a route that a page takes by `test({ pathname })` of a part of its
/// address, of which the solver finds only the one that the visit took.
fn texts(s: &mut Step<'_, '_>) -> Option<Value> {
    let store = s.interpreter.store;
    let (given, base) = (s.given(0), s.given(1));
    let all = if text::is_text(given) {
        if base != Value::HOLE {
            Url::parse(&text::whole(store, s.mem, base).to_string(), None)?;
        }
        let found = address::resolve_with(s.interpreter, s.mem, (base, Encoding::UTF_8), given);
        let Resolved::Is(whole) = found else {
            return None;
        };
        let address = text::whole(store, s.mem, whole).to_string();
        let url = Url::parse(&address, None).expect("it was resolved");
        let front = url.front();
        let parts = [
            url.scheme(),
            front.username(),
            front.password(),
            front.host_name(),
            front.port(),
            url.path(),
            url.query().unwrap_or_default(),
            url.fragment().unwrap_or_default(),
        ];
        parts.map(|part| {
            let at = part
                .as_ptr()
                .addr()
                .wrapping_sub(url.as_str().as_ptr().addr());
            match part.len() {
                0 => known(store, ""),
                len => text::cut(store, s.mem, whole, at as u32, len as u32),
            }
        })
    } else {
        let all = pattern::texts(&input(store, s.mem, given), None)?;
        all.map(|own| known(store, &own))
    };
    let all = all.map(|own| given_back(store, s.mem, own));
    let row = List::default().extend(s.mem, all);
    Some(Row::value(Row::of(s.mem, row)))
}

/// The cells of `test` and of `exec`: the texts, what was found in them so far, and what one search found.
const TEXTS: usize = OWN;
const FOUND: usize = OWN + 1;
const GOT: usize = OWN + 2;
const MATCHES: i32 = 1;
const MATCHED: i32 = 2;
const IS_ONE: i32 = 3;

/// §1.4 "match" up to its result: goes to `IS_ONE` where every part matches, and else returns `none`.
fn matches(s: &mut Step<'_, '_>, none: Value) -> Next {
    let store = s.interpreter.store;
    let r = of(s.mem, s.object(B));
    if s.stage() == 0 {
        if !text::is_text(s.given(0)) && s.given(1) != Value::HOLE {
            let base = text::whole(store, s.mem, s.given(1)).to_string();
            return next_type_error(s, &pattern::has_base(&base).0);
        }
        let Some(texts) = texts(s) else {
            return Next::Return(none);
        };
        s.set(TEXTS, texts);
        let found = Row::value(Row::of(s.mem, List::default()));
        return s.give(FOUND, found, MATCHES);
    }
    if s.stage() == MATCHED {
        if s.at(GOT) == Value::NULL {
            return Next::Return(none);
        }
        Row::push(s.mem, s.row(FOUND), s.at(GOT));
        s.enter(MATCHES);
    }
    let at = s.mem.get(s.row(FOUND)).cells.len();
    let Some(text) = s.mem.get(s.row(TEXTS)).cells.get(s.mem, at) else {
        return s.to(IS_ONE);
    };
    let id = part(s.mem, r, at as usize)
        .get(s.mem, REGEXP)
        .expect("its number");
    let number = id.as_int().expect("a number") as u32;
    if store.pattern(number).made().is_none() {
        return Next::Pattern(number);
    }
    let is_one = is_one(s, number);
    debug_assert!(is_one, "what the constructor let through, or wrote itself");
    s.run(Machine::Find, [id, text, Value::int(0)], GOT, MATCHED)
}

fn test(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        IS_ONE => Next::Return(Value::TRUE),
        _ => matches(s, Value::FALSE),
    }
}

fn exec(s: &mut Step<'_, '_>) -> Next {
    /// The groups of all parts, one behind the other.
    const GROUPS: usize = OWN + 3;
    const READS: i32 = 4;
    let r = of(s.mem, s.object(B));
    match s.stage() {
        IS_ONE => {
            let groups = Row::value(Row::of(s.mem, List::default()));
            s.give(GROUPS, groups, READS)
        }
        READS => {
            // The part and the place in it of the group that is next.
            let done = s.mem.get(s.row(GROUPS)).cells.len();
            let mut left = done;
            for i in 0..COMPONENTS.len() {
                let cells = part(s.mem, r, i);
                let count = cells.len() - CELLS;
                if left >= count {
                    left -= count;
                    continue;
                }
                let cell = |of: usize| {
                    let cells = *s.mem.get(s.row(of)).cells;
                    cells.get(s.mem, i as u32).expect("one of eight")
                };
                let (text, found) = (cell(TEXTS), cell(FOUND));
                let id = cells.get(s.mem, REGEXP).and_then(Value::as_int);
                let id = id.expect("its number") as u32;
                let group = need!(regexp::group(s, found, text, id, left + 1));
                Row::push(s.mem, s.row(GROUPS), group);
                return s.to(READS);
            }
            let result = result(s, r, s.at(GROUPS));
            Next::Return(result)
        }
        _ => matches(s, Value::NULL),
    }
}

/// A URLPatternResult, whose members stand in the order of their names.
fn result(s: &mut Step<'_, '_>, r: Ref<Pattern>, groups: Value) -> Value {
    let store = s.interpreter.store;
    let mut groups = s
        .mem
        .get(Row::at(groups))
        .cells
        .iter(s.mem)
        .collect::<Vec<_>>()
        .into_iter();
    let mut all: Vec<(&'static str, Value)> = Vec::new();
    for (i, name) in COMPONENTS.into_iter().enumerate() {
        let cells = part(s.mem, r, i);
        let names: Vec<Value> = cells.iter(s.mem).skip(CELLS as usize).collect();
        let named = object(s.interpreter, s.mem, []);
        let own = named.as_object().expect("a new object");
        for (name, value) in names.into_iter().zip(&mut groups) {
            let key = Key::of(store, text::name(store, s.mem, name));
            s.interpreter.define_own(s.mem, own, key, value, PLAIN);
        }
        let input = s.mem.get(s.row(TEXTS)).cells.get(s.mem, i as u32);
        let input = input.expect("one of eight");
        let part = object(s.interpreter, s.mem, [("groups", named), ("input", input)]);
        all.push((name, part));
    }
    let given = s.given(0);
    let first = match text::is_text(given) {
        true => given_back(store, s.mem, given),
        false => {
            // As it was converted.
            let cells = *s.mem.get(Row::at(given)).cells;
            let names = [
                "baseURL", "hash", "hostname", "password", "pathname", "port", "protocol",
                "search", "username",
            ];
            let members = names.into_iter().zip(cells.iter(s.mem).collect::<Vec<_>>());
            let members = members.filter(|(_, v)| *v != Value::HOLE);
            let members: Vec<_> = members
                .map(|(name, v)| (name, given_back(store, s.mem, v)))
                .collect();
            object(s.interpreter, s.mem, members)
        }
    };
    let base = s.given(1);
    let base = (base != Value::HOLE).then(|| given_back(store, s.mem, base));
    let inputs = List::default().extend(s.mem, std::iter::once(first).chain(base));
    all.push(("inputs", s.interpreter.array(s.mem, inputs)));
    all.sort_by_key(|(name, _)| *name);
    object(s.interpreter, s.mem, all)
}

pub const PATTERNS: &[Built] = &[
    steps(NEW, 6, new),
    steps("test", 3, test),
    steps("exec", 4, exec),
    does("protocol", |call| Ok(pattern_of(call, 0))),
    does("username", |call| Ok(pattern_of(call, 1))),
    does("password", |call| Ok(pattern_of(call, 2))),
    does("hostname", |call| Ok(pattern_of(call, 3))),
    does("port", |call| Ok(pattern_of(call, 4))),
    does("pathname", |call| Ok(pattern_of(call, 5))),
    does("search", |call| Ok(pattern_of(call, 6))),
    does("hash", |call| Ok(pattern_of(call, 7))),
    does("hasRegExpGroups", |call| {
        let of = of(call.mem, this(call));
        Ok(Value::boolean(call.mem.get(of).has_regexp_groups != 0))
    }),
];

/// The pattern string of a part of `this`.
fn pattern_of(call: &Call<'_, '_>, i: usize) -> Value {
    let of = of(call.mem, this(call));
    let text = part(call.mem, of, i).get(call.mem, PATTERN);
    text.expect("each part has one")
}
