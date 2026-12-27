//! HTML §7.2.5 The History interface, the setters of §7.2.4 The Location interface, and what of §7.4 Navigation and session history
//! stays in one document.
//!
//! A document that a navigation brings is for who runs the page (`Aim`, `tasks::leave`): until that one ends this one, the page
//! goes on behind `location.href = ...`.
//!
//! Residual: the Navigation API and its events. The diff that builds them has `navigate` ask its listeners first; until then
//! `navigation` is absent, and a router that needs it takes its other way.

use crate::address::{self, Resolved};
use crate::boxes;
use crate::clone;
use crate::event;
use crate::exception;
use crate::fragment::Why;
use crate::frames;
use crate::given::Given;
use crate::javascript;
use crate::kept;
use crate::member::{Act, Built, attribute, does, steps, thread, web};
use crate::platform;
use crate::request::{self, Aim, Request, Use};
use crate::tasks;
use crate::visit::{self, Entry, Happened, How};
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;
use url::Url;

record! {
    /// The entries of the session history that are of this document.
        pub struct Past = 63 {
        /// Whether the document had the place of an entry given back: see `fragment`.
        has_restored: u16,
        /// How many entries of other documents are before and behind those of this one.
        before: u32,
        behind: u32,
        /// The active one.
        index: u32,
        /// `EACH` values an entry: its address, its serialized state, which is a copy that no script sees, and whether its "scroll
        /// restoration mode" is `manual`, and its "scroll position data", a row of how far the window was scrolled once it was left.
        entries: List<Value>,
        /// History's "state".
        state: Value,
    }
}

const EACH: u32 = 4;
const ADDRESS: u32 = 0;
const STATE: u32 = 1;
const MANUAL: u32 = 2;
const PLACE: u32 = 3;

/// Makes the entry that a new window is at the one that the visit brings: its state as it is kept and as scripts get it.
pub fn stands(interpreter: &Interpreter<'_>, mem: &mut Mem, state: [Value; 2], entry: Entry<'_>) {
    let r = past(interpreter, mem);
    let of = mem.edit(r);
    (of.before, of.behind, of.state) = (entry.before, entry.behind, state[1]);
    let entries = of.entries;
    entries.set(mem, STATE, state[0]);
}

/// The history of a window that opens at the address.
pub fn new(mem: &mut Mem, address: Value) -> Ref<Past> {
    let entries = List::default().extend(mem, [address, Value::NULL, Value::FALSE, Value::NULL]);
    let (r, new) = mem.make::<Past>(0);
    (new.entries, new.state) = (entries, Value::NULL);
    r
}

fn past(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Past> {
    mem.get(window::window(interpreter, mem)).past
}

/// "Save persisted state" to the active entry, which another takes the place of.
fn save(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let r = past(interpreter, mem);
    let at = boxes::window_at(interpreter, mem).map(|side| Value::number(side.pixels()));
    let at = List::default().extend(mem, at);
    let place = Row::of(mem, at);
    let of = mem.get(r);
    let (entries, i) = (of.entries, of.index * EACH + PLACE);
    entries.set(mem, i, Row::value(place));
}

/// "Restore scroll position data": how far the window was scrolled at the active entry, unless the page sees to that.
pub fn place(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[f64; 2]> {
    let of = mem.get(past(interpreter, mem));
    if of.part(mem, MANUAL) == Value::TRUE {
        return None;
    }
    let place = Row::at(of.part(mem, PLACE));
    let cells = mem.get(place).cells;
    Some([0, 1].map(|axis| {
        let side = cells.get(mem, axis).and_then(Value::as_number);
        side.expect("a number for each axis")
    }))
}

/// Whether the document had a place given back before, which it has now.
pub fn has_restored(interpreter: &Interpreter<'_>, mem: &mut Mem) -> bool {
    let r = past(interpreter, mem);
    std::mem::replace(&mut mem.edit(r).has_restored, 1) != 0
}

impl Past {
    fn count(&self) -> u32 {
        self.before + self.entries.len() / EACH + self.behind
    }

    fn part(&self, mem: &Mem, part: u32) -> Value {
        let value = self.entries.get(mem, self.index * EACH + part);
        value.expect("the active entry has each part")
    }

    /// Makes an entry the active one: in the place of the one that is, or behind it, where those that were go.
    fn enter(mem: &mut Mem, r: Ref<Past>, address: Value, state: Value, replaces: bool) {
        let of = mem.get(r);
        let (mut index, entries, manual) = (of.index, of.entries, of.part(mem, MANUAL));
        if !replaces {
            index += 1;
        }
        let kept = entries.cut(mem, index * EACH);
        let rest: Vec<Value> = if replaces {
            let rest = (index + 1) * EACH..entries.len();
            rest.filter_map(|i| entries.get(mem, i)).collect()
        } else {
            Vec::new()
        };
        let entries = kept.extend(
            mem,
            [address, state, manual, Value::NULL]
                .into_iter()
                .chain(rest),
        );
        let of = mem.edit(r);
        (of.index, of.entries) = (index, entries);
        of.behind = if replaces { of.behind } else { 0 };
    }
}

pub const WINDOW: &[Built] = &[
    does("history", |call| {
        platform::same(call, "history", Home::History)
    }),
    steps("open", 1, open),
    // Scripts close what scripts opened, and that this window is not.
    does("close", |_| Ok(Value::UNDEFINED)),
];

/// §7.2.2.1 "window open steps".
///
/// Residual: the window that opens is given to no script: null stands for it, as where a browser holds pop-ups back. The diff that
/// builds the WindowProxy of another window gives it; until then a page that writes into its pop-up throws.
pub fn open(s: &mut Step<'_, '_>) -> Next {
    let (given, target, features) = (s.given(0), s.given(1), s.given(2));
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 && text::has_parts(store, s.mem, given) {
        return tell_host(s, "open", given, OWN, 1);
    }
    let document = window::document(s.interpreter, s.mem);
    let to = if text::len(store, s.mem, given) == 0 {
        Value::name(store.name("about:blank").0)
    } else {
        match address::resolve(s.interpreter, s.mem, document, given) {
            Resolved::Is(to) => to,
            Resolved::Bad => {
                let given = text::whole(store, s.mem, given);
                let why = format!("Unable to open a window with invalid URL '{given}'.");
                return exception::next(s, "SyntaxError", &why);
            }
        }
    };
    let [target, features] = [target, features].map(|v| text::whole(store, s.mem, v).to_string());
    let lowered = target.to_ascii_lowercase();
    let frame = match &lowered[..] {
        "" => None,
        _ => frames::chosen(s.interpreter, s.mem, &target),
    };
    if let Some(frame) = frame {
        let is_own = frame == frames::current(s.interpreter, s.mem);
        if text::len(store, s.mem, given) > 0 {
            let aim = Aim {
                replaces: is_own && !tasks::is_loaded(s.interpreter, s.mem),
                window: if is_own { String::new() } else { target },
                ..Aim::default()
            };
            depart_now(s, to, aim);
        }
        return Next::Return(frames::global(s.interpreter, s.mem, frame));
    }
    let word = |word: &str| {
        let mut all = features.split([',', ' ']).map(str::trim);
        all.any(|part| {
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            name.eq_ignore_ascii_case(word) && !matches!(value, "no" | "0" | "false")
        })
    };
    let is_hidden = word("noreferrer");
    let aim = Aim {
        window: match &lowered[..] {
            "" | "_blank" => "_blank".to_owned(),
            _ => target,
        },
        is_alone: is_hidden || word("noopener"),
        policy: if is_hidden { "no-referrer" } else { "" }.to_owned(),
        ..Aim::default()
    };
    navigate(s, to, aim);
    Next::Return(Value::NULL)
}

/// Plans to go to the address in a task of its own.
fn depart_now(s: &mut Step<'_, '_>, to: Value, aim: Aim) {
    let r = request(s.interpreter, s.mem, to, &aim);
    let machine = web(s.interpreter.store).depart;
    tasks::queue(s.interpreter, s.mem, machine, [request::value(r)]);
}

pub const HISTORY: &[Built] = &[
    does("length", |call| {
        let past = past(call.interpreter, call.mem);
        Ok(Value::int(call.mem.get(past).count() as i32))
    }),
    attribute(
        "scrollRestoration",
        |call| {
            let past = past(call.interpreter, call.mem);
            let is_manual = call.mem.get(past).part(call.mem, MANUAL) == Value::TRUE;
            let mode = if is_manual { "manual" } else { "auto" };
            Ok(Value::name(call.store().name(mode).0))
        },
        |call| {
            let past = call.mem.get(past(call.interpreter, call.mem));
            let is_manual = call.given(0) == Value::name(call.store().name("manual").0);
            let (entries, at) = (past.entries, past.index * EACH + MANUAL);
            entries.set(call.mem, at, Value::boolean(is_manual));
            Ok(Value::UNDEFINED)
        },
    ),
    does("state", |call| {
        Ok(call.mem.get(past(call.interpreter, call.mem)).state)
    }),
    does("go", |call| delta(call, call.number(0))),
    does("back", |call| delta(call, -1.0)),
    does("forward", |call| delta(call, 1.0)),
    steps("pushState", 3, |s| update(s, false)),
    steps("replaceState", 3, |s| update(s, true)),
];

/// "Delta traverse".
fn delta(call: &mut Call<'_, '_>, delta: f64) -> Result<Value, Stop> {
    go_on(call.interpreter, call.mem, delta);
    Ok(Value::UNDEFINED)
}

/// Goes so many entries on, or loads the document again where it is none.
pub fn go_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, delta: f64) {
    if delta == 0.0 {
        return tasks::leave(interpreter, mem, 0);
    }
    let traverse = web(interpreter.store).traverse;
    tasks::queue(interpreter, mem, traverse, [Value::number(delta)]);
}

/// The page's address as it is now, parsed.
fn now(s: &Step<'_, '_>) -> Url {
    let address = window::visited(s.interpreter, s.mem, "location.href");
    let url = Url::parse(&address, None);
    url.expect("a document's address is one")
}

/// Whether two addresses are one but for the parts from the path on: "can have its URL rewritten" for http and https.
fn is_near(a: &Url, b: &Url) -> bool {
    let near = |url: &Url| {
        (
            url.scheme().to_owned(),
            url.username().to_owned(),
            url.password().to_owned(),
            url.host_str().map(str::to_owned),
            url.port(),
        )
    };
    near(a) == near(b)
}

/// "Can have its URL rewritten".
fn may_become(from: &Url, to: &Url) -> bool {
    is_near(from, to)
        && match from.scheme() {
            "http" | "https" => true,
            "file" => from.path() == to.path(),
            _ => from.path() == to.path() && from.query() == to.query(),
        }
}

/// The "shared history push/replace state steps".
fn update(s: &mut Step<'_, '_>, replaces: bool) -> Next {
    /// The state as the entry keeps it, and as the script gets it.
    const KEPT: usize = OWN;
    const GIVEN: usize = OWN + 1;
    const URL: usize = OWN + 2;
    const NOTED: i32 = 4;
    let (data, url) = (s.given(0), s.given(2));
    match s.stage() {
        0 => clone::run(s, data, Value::HOLE, KEPT, 1),
        1 => {
            let is_same = url == Value::NULL || text::len(s.interpreter.store, s.mem, url) == 0;
            let mut to = Value::HOLE;
            if !is_same {
                let document = window::document(s.interpreter, s.mem);
                let from = now(s);
                to = match address::resolve(s.interpreter, s.mem, document, url) {
                    Resolved::Is(to) => to,
                    Resolved::Bad => Value::HOLE,
                };
                let given = if to == Value::HOLE { url } else { to };
                let given = text::whole(s.interpreter.store, s.mem, given);
                let found = Url::parse(&given.to_string(), None).filter(|_| to != Value::HOLE);
                if !found.is_some_and(|to| may_become(&from, &to)) {
                    let (origin, from) = (from.origin(), from.as_str());
                    let why = format!(
                        "A history state object with URL '{given}' cannot be created in a document with origin '{origin}' and URL '{from}'."
                    );
                    return exception::next(s, "SecurityError", &why);
                }
            }
            s.set(URL, to);
            let kept = s.at(KEPT);
            clone::run(s, kept, Value::HOLE, GIVEN, 2)
        }
        NOTED => {
            let state = s.row(KEPT);
            entered(s, How::of(replaces), state);
            Next::Return(Value::UNDEFINED)
        }
        _ => {
            let r = past(s.interpreter, s.mem);
            let to = match s.at(URL) {
                Value::HOLE => s.mem.get(r).part(s.mem, ADDRESS),
                to => {
                    window::set_address(s.interpreter, s.mem, to);
                    to
                }
            };
            let (kept, given) = (s.at(KEPT), s.at(GIVEN));
            save(s.interpreter, s.mem);
            Past::enter(s.mem, r, to, kept, replaces);
            s.mem.edit(r).state = given;
            if thread(s.interpreter).notes {
                let keep = web(s.interpreter.store).keep;
                return s.run(keep, [kept], KEPT, NOTED);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Notes that an entry with this state is the active one, laid out as `kept` does.
fn entered(s: &mut Step<'_, '_>, how: How, state: Ref<Row>) {
    let address = window::visited(s.interpreter, s.mem, "location.href");
    let state = kept::bytes(s.interpreter, s.mem, state);
    let entry = Happened::Entry {
        address,
        state,
        how,
    };
    visit::happened(s.interpreter, s.mem, || entry);
}

/// The task that goes as many entries on as the number in `A` says: §7.4.4.3 "apply the traverse history step".
pub fn traverse(s: &mut Step<'_, '_>) -> Next {
    const GIVEN: usize = OWN;
    const BEFORE: usize = OWN + 1;
    const NOTED: usize = OWN + 2;
    let r = past(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let (of, delta) = (s.mem.get(r), s.number(A));
            let to = f64::from(of.index) + delta;
            let (first, end) = (-f64::from(of.before), f64::from(of.count() - of.before));
            if to < first || to >= end {
                return Next::Return(Value::UNDEFINED);
            }
            if to < 0.0 || to >= f64::from(of.entries.len() / EACH) {
                tasks::leave(s.interpreter, s.mem, delta as i32);
                return Next::Return(Value::UNDEFINED);
            }
            save(s.interpreter, s.mem);
            s.mem.edit(r).index = to as u32;
            let of = s.mem.get(r);
            let (address, kept) = (of.part(s.mem, ADDRESS), of.part(s.mem, STATE));
            let before = window::visited_value(s.interpreter, s.mem, "location.href");
            s.set(BEFORE, before);
            window::set_address(s.interpreter, s.mem, address);
            let context = Value::int(0);
            let clone = web(s.interpreter.store).clone;
            s.run(clone, [kept, context, Value::HOLE], GIVEN, 1)
        }
        1 => {
            let state = s.at(GIVEN);
            s.mem.edit(r).state = state;
            if thread(s.interpreter).notes {
                let kept = s.mem.get(r).part(s.mem, STATE);
                let keep = web(s.interpreter.store).keep;
                return s.run(keep, [kept], NOTED, 2);
            }
            s.to(3)
        }
        2 => {
            let (how, state) = (How::Went(s.number(A) as i32), s.row(NOTED));
            entered(s, how, state);
            s.to(3)
        }
        _ => {
            let (state, before) = (s.at(GIVEN), s.at(BEFORE));
            tell(s, state, before, crate::target::OUTSIDE, Why::Traverses)
        }
    }
}

/// Gives the active entry's state to the scripts of a new document: §7.4.6.2 "restore the history object state".
pub fn restore(s: &mut Step<'_, '_>) -> Next {
    let r = past(s.interpreter, s.mem);
    if s.stage() == 0 {
        let kept = s.mem.get(r).part(s.mem, STATE);
        let clone = web(s.interpreter.store).clone;
        return s.run(clone, [kept, Value::int(0), Value::HOLE], OWN, 1);
    }
    let state = s.at(OWN);
    s.mem.edit(r).state = state;
    Next::Return(Value::UNDEFINED)
}

/// "Update document for history step application" behind the change: `popstate` now, and `hashchange` in a task if the fragment is
/// another; and then the place of the document. `outside`: that of `target`, for a task.
fn tell(s: &mut Step<'_, '_>, state: Value, before: Value, outside: i32, why: Why) -> Next {
    let store: &Store = s.interpreter.store;
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let after = window::visited_value(s.interpreter, s.mem, "location.href");
    let [from, to] = [before, after].map(|v| {
        let text = text::whole(store, s.mem, v).to_string();
        let parts = text.split_once('#');
        parts.map_or((text.clone(), None), |parts| {
            (parts.0.to_owned(), Some(parts.1.to_owned()))
        })
    });
    // The standard asks for another fragment alone; Chrome 159 for the same address before it too.
    if from.0 == to.0 && from.1 != to.1 {
        let of = [("oldURL", before), ("newURL", after)];
        let of = event::create(
            s.interpreter,
            s.mem,
            Home::HashChangeEvent,
            "hashchange",
            0,
            &of,
        );
        let given = [
            Value::object(of),
            global,
            Value::int(crate::target::OUTSIDE),
        ];
        let dispatch = web(store).dispatch;
        tasks::queue(s.interpreter, s.mem, dispatch, given);
    }
    let of = [("state", state)];
    let of = event::create(
        s.interpreter,
        s.mem,
        Home::PopStateEvent,
        "popstate",
        0,
        &of,
    );
    let given = [
        Value::object(of),
        Value::int(outside),
        Value::int(why as i32),
    ];
    s.run_last(web(store).applied, given)
}

const fn part(name: &'static str, get: Act, set: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: get,
        sets: Some(Act::Steps(2, set)),
    }
}

pub const LOCATION: &[Built] = &[
    part("href", Act::Steps(1, window::href), |s| go(s, false)),
    part("protocol", Act::Now(window::fixed::<2>), |s| {
        let given = text::whole(s.interpreter.store, s.mem, s.given(0));
        let scheme = given.to_string();
        let scheme = scheme.split(':').next().expect("a first part");
        let is_scheme = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        if !is_scheme {
            let why = format!("'{given}' is an invalid protocol.");
            return exception::next(s, "SyntaxError", &why);
        }
        change(s, Url::set_protocol)
    }),
    part("host", Act::Now(window::fixed::<3>), |s| {
        change(s, Url::set_host)
    }),
    part("hostname", Act::Now(window::fixed::<4>), |s| {
        change(s, Url::set_hostname)
    }),
    part("port", Act::Now(window::fixed::<5>), |s| {
        change(s, Url::set_port)
    }),
    part("pathname", Act::Steps(1, window::read::<6>), |s| {
        change(s, Url::set_pathname)
    }),
    part("search", Act::Steps(1, window::read::<7>), |s| {
        change(s, Url::set_search)
    }),
    part("hash", Act::Steps(1, window::read::<8>), |s| {
        let given = text::whole(s.interpreter.store, s.mem, s.given(0));
        let mut to = now(s);
        let before = to.fragment().unwrap_or("").to_owned();
        to.set_hash(&given.to_string());
        if to.fragment().unwrap_or("") == before {
            return Next::Return(Value::UNDEFINED);
        }
        change(s, |url, value| {
            url.set_hash(value);
            if url.fragment().is_none() {
                // An empty fragment is one here, where URL's own setter takes it away.
                let bare = format!("{}#", url.without_fragment());
                *url = Url::parse(&bare, None).expect("an address and an empty fragment");
            }
        })
    }),
    does("origin", window::fixed::<9>),
    steps("assign", 1, |s| go(s, false)),
    steps("replace", 1, |s| go(s, true)),
    does("reload", |call| {
        tasks::leave(call.interpreter, call.mem, 0);
        Ok(Value::UNDEFINED)
    }),
];

/// The setter of `window.location`, assign(), replace() and the setter of `href`: §7.2.4 "location-object navigate" to what is given.
pub fn go(s: &mut Step<'_, '_>, replaces: bool) -> Next {
    let (given, document) = (s.given(0), window::document(s.interpreter, s.mem));
    if s.stage() == 0 && text::has_parts(s.interpreter.store, s.mem, given) {
        return tell_host(s, "location", given, OWN, 1);
    }
    let Resolved::Is(to) = address::resolve(s.interpreter, s.mem, document, given) else {
        let given = text::whole(s.interpreter.store, s.mem, given);
        let why = format!("'{given}' is not a valid URL.");
        return exception::next(s, "SyntaxError", &why);
    };
    leave(s, to, replaces)
}

/// Follows a link to an address: §7.4.2.2 "navigate".
pub fn follow(s: &mut Step<'_, '_>, to: Value, aim: Aim) -> Next {
    if aim.window.is_empty() && aim.download.is_none() {
        return leave_by(s, to, aim);
    }
    navigate(s, to, aim);
    Next::Return(Value::UNDEFINED)
}

/// Shows the host an address that holds something unknown, and the member that navigates to it, before it is parsed (`asked`).
pub fn tell_host(s: &mut Step<'_, '_>, member: &str, text: Value, into: usize, then: i32) -> Next {
    let cells = List::default().extend(s.mem, [text]);
    let given = Row::value(Row::of(s.mem, cells));
    let member = Value::name(s.store().name(member).0);
    s.run(Machine::Host, [member, given], into, then)
}

/// The address that a `Rest::Host` shows with this value, if it shows one.
pub fn asked(mem: &Mem, value: Value) -> Option<Value> {
    let row = value.as_handle::<{ tag::STATE }, Row>()?;
    let cells = mem.get(row).cells;
    cells.get(mem, 0).filter(|_| cells.len() == 1)
}

/// The setter of a part.
fn change(s: &mut Step<'_, '_>, set: fn(&mut Url, &str)) -> Next {
    const TO: usize = OWN + 1;
    if s.stage() != 0 {
        let to = s.at(TO);
        return leave(s, to, false);
    }
    let (given, store) = (s.given(0), s.interpreter.store);
    let (from, value) = (now(s), text::whole(store, s.mem, given).to_string());
    let mut to = from.clone();
    set(&mut to, &value);

    let to = address::written(s.interpreter, s.mem, to.as_str(), given);
    if text::has_parts(store, s.mem, to) {
        s.set(TO, to);
        return tell_host(s, "location", to, OWN, 1);
    }
    leave(s, to, false)
}

/// §7.4.2.2 "navigate" to an address: to a fragment of this document, or for another document.
fn leave(s: &mut Step<'_, '_>, to: Value, replaces: bool) -> Next {
    // §7.2.4 "location-object navigate": the entry of a document that is still loading is not kept.
    let aim = Aim {
        replaces: replaces || !tasks::is_loaded(s.interpreter, s.mem),
        ..Aim::default()
    };
    leave_by(s, to, aim)
}

/// A request for another document, which nobody was told of yet.
pub fn request(interpreter: &Interpreter<'_>, mem: &mut Mem, to: Value, aim: &Aim) -> Ref<Request> {
    // Fetch §2.2.5 has the modes: "navigate", with credentials, and a redirect that who navigates follows itself.
    let how = request::How {
        mode: 0,
        credentials: 2,
        cache: 0,
        redirect: 2,
    };
    let r = Request::new(interpreter, mem, to, how);
    mem.edit(r).set_purpose(Use::Navigation);
    aim.give(interpreter.store, mem, r);
    r
}

/// Asks who runs the page for another document.
fn navigate(s: &mut Step<'_, '_>, to: Value, aim: Aim) {
    let r = request(s.interpreter, s.mem, to, &aim);
    send(s, r, &aim);
}

/// The request of a navigation goes to who runs the page, or to the frame that it is for.
fn send(s: &mut Step<'_, '_>, r: Ref<Request>, aim: &Aim) {
    let frame = match aim.download {
        None => frames::chosen(s.interpreter, s.mem, &aim.window),
        Some(_) => None,
    };
    let Some(frame) = frame else {
        return request::ask(s.interpreter, s.mem, r);
    };
    if frame != frames::top(s.interpreter, s.mem) {
        return frames::navigate(s.interpreter, s.mem, frame, r);
    }
    let own = Aim {
        window: String::new(),
        ..aim.clone()
    };
    own.give(s.interpreter.store, s.mem, r);
    request::ask(s.interpreter, s.mem, r);
}

/// The task that a form planned: it goes where the request in `A` says.
pub fn depart(s: &mut Step<'_, '_>) -> Next {
    let r = request::request(s.at(A));
    let aim = Aim::of(s.interpreter.store, s.mem, r);
    let to = s.mem.get(r).address;
    if s.mem.get(r).body == Value::NULL {
        return follow(s, to, aim);
    }
    send(s, r, &aim);
    Next::Return(Value::UNDEFINED)
}

fn leave_by(s: &mut Step<'_, '_>, to: Value, mut aim: Aim) -> Next {
    let store: &Store = s.interpreter.store;
    let from = now(s);
    if javascript::queue(s.interpreter, s.mem, to) {
        return Next::Return(Value::UNDEFINED);
    }
    let url =
        Url::parse(&text::whole(store, s.mem, to).to_string(), None).expect("it was resolved");
    let is_here = url.fragment().is_some() && url.without_fragment() == from.without_fragment();
    aim.replaces |= url == from;
    if !is_here {
        navigate(s, to, aim);
        return Next::Return(Value::UNDEFINED);
    }
    let replaces = aim.replaces;
    let before = window::visited_value(s.interpreter, s.mem, "location.href");
    let r = past(s.interpreter, s.mem);
    if !replaces {
        s.mem.edit(r).state = Value::NULL;
    }
    window::set_address(s.interpreter, s.mem, to);
    save(s.interpreter, s.mem);
    Past::enter(s.mem, r, to, Value::NULL, replaces);
    let state = Row::of(s.mem, List::default());
    Row::push(s.mem, state, Value::NULL);
    entered(s, How::of(replaces), state);
    tell(s, Value::NULL, before, 0, Why::Navigates)
}
