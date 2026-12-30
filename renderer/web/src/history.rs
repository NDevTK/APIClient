//! HTML §7.2.5 The History interface, the setters of §7.2.4 The Location interface, and what of §7.4 Navigation and session history
//! stays in one document.
//!
//! A document that a navigation brings is for who runs the page (`Aim`, `tasks::leave`): until that one ends this one, the page
//! goes on behind `location.href = ...`.

use crate::address::{self, Resolved};
use crate::auxiliary;
use crate::boxes;
use crate::clone;
use crate::crypto::uuid;
use crate::event;
use crate::exception;
use crate::fragment::Why;
use crate::frames;
use crate::given::Given;
use crate::indexed_db::members;
use crate::javascript;
use crate::kept;
use crate::member::{Act, Built, attribute, does, steps, thread, web};
use crate::navigation::{self, Api, By, Going, Kind};
use crate::platform;
use crate::request::{self, Aim, Disposition, Request, Use};
use crate::root;
use crate::saving;
use crate::security_policy;
use crate::tasks;
use crate::visit::{self, Happened, How};
use crate::window;
use crate::window_features::Features;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OWN, Step, operands};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;
use url::Url;

record! {
    /// The entries of the session history that are of this document. `History` and `Navigation` are two interfaces over them.
    pub struct Past = 63 {
        /// Whether the document had the place of an entry given back: see `fragment`.
        has_restored: u16,
        /// How many entries of other documents were before the first of this one, of the outermost window.
        pub before: u32,
        /// The active one.
        index: u32,
        gap: u32,
        /// A `Stay` each.
        entries: List<Value>,
        /// History's "state".
        state: Value,
        /// What the navigation API keeps, once a script asked for it.
        pub api: Ref<Api>,
    }
}

record! {
    /// HTML §7.4.1.1 "session history entry".
    pub struct Stay = 137 {
        /// Its "scroll restoration mode" is `manual`.
        is_manual: u16,
        /// Which of all entries of the page it is, and one, where who runs the page said so as it had the document go there.
        at: u32,
        pub address: Value,
        /// Its "classic history API state", a copy that no script sees.
        state: Value,
        /// Its "scroll position data", a row of how far the window was scrolled once it was left, or null.
        place: Value,
        /// Its "navigation API key" and "navigation API ID", or holes until somebody asks for them.
        key: Value,
        id: Value,
        /// Its "navigation API state", another such copy, or undefined.
        pub kept: Value,
        /// Its NavigationHistoryEntry, or a hole until somebody asks for it.
        pub object: Value,
    }
}

fn stay(v: Value) -> Ref<Stay> {
    let stay = v.as_handle::<{ tag::STATE }, _>();
    stay.expect("an entry")
}

impl Stay {
    fn new(mem: &mut Mem, address: Value, state: Value) -> Ref<Stay> {
        let (r, new) = mem.make::<Stay>(0);
        (new.address, new.state, new.place) = (address, state, Value::NULL);
        (new.key, new.id) = (Value::HOLE, Value::HOLE);
        (new.kept, new.object) = (Value::UNDEFINED, Value::HOLE);
        r
    }

    /// The key or, with `is_id`, the ID. Who shows the page is told of them once they are made, so that they come back with the entry.
    pub fn name(
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        r: Ref<Stay>,
        is_id: bool,
    ) -> Value {
        let own = |of: &Stay| if is_id { of.id } else { of.key };
        if own(mem.get(r)) != Value::HOLE {
            return own(mem.get(r));
        }
        let made = [(); 2].map(|()| uuid(interpreter, mem));
        let made = made.map(|text| text::of_str(mem, &text));
        let of = mem.edit(r);
        for (own, new) in [&mut of.key, &mut of.id].into_iter().zip(made) {
            if *own == Value::HOLE {
                *own = new;
            }
        }
        let is_active = current(interpreter, mem) == r;
        if is_active && thread(interpreter).notes {
            let machine = web(interpreter.store).entered;
            tasks::queue(interpreter, mem, machine, [how_as(How::Replaced)]);
        }
        own(mem.get(r))
    }
}

/// Makes the entry that a new window is at the one that the visit brings: its state as it is kept and as scripts get it.
pub fn stands(interpreter: &mut Interpreter<'_>, mem: &mut Mem, state: [Value; 2]) {
    let [kept, given] = state;
    let given = told(interpreter, mem, given);
    let r = past(interpreter, mem);
    mem.edit(r).state = given.map_or(Value::NULL, |parts| parts[0]);
    let r = current(interpreter, mem);
    gets(interpreter, mem, r, kept);
}

/// What `tells` laid out of an entry, but for something that it did not.
fn told(interpreter: &mut Interpreter<'_>, mem: &mut Mem, state: Value) -> Option<[Value; 4]> {
    let array = state.as_object()?;
    let mut parts = [Value::NULL; 4];
    for (i, part) in parts.iter_mut().enumerate() {
        *part = interpreter.own(mem, array, Key::Index(i as u32))?.value;
    }
    Some(parts)
}

/// The history of a window that opens at the address.
pub fn new(mem: &mut Mem, address: Value) -> Ref<Past> {
    let first = Stay::new(mem, address, Value::NULL);
    let entries = List::default().extend(mem, [Value::handle::<{ tag::STATE }, _>(first)]);
    let (r, new) = mem.make::<Past>(0);
    (new.entries, new.state) = (entries, Value::NULL);
    r
}

pub fn past(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Past> {
    mem.get(window::window(interpreter, mem)).past
}

/// The "classic history API state" of an entry.
pub fn classic(mem: &Mem, r: Ref<Stay>) -> Value {
    mem.get(r).state
}

/// History's "state" of the window.
pub fn state(interpreter: &Interpreter<'_>, mem: &Mem) -> Value {
    mem.get(past(interpreter, mem)).state
}

/// The active entry.
pub fn current(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Stay> {
    let of = mem.get(past(interpreter, mem));
    stay(
        of.entries
            .get(mem, of.index)
            .expect("the active one is there"),
    )
}

/// Those of this document, in their order.
pub fn entries(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Stay>> {
    let of = mem.get(past(interpreter, mem));
    of.entries.iter(mem).map(stay).collect()
}

/// The place of the active one among them.
pub fn index(interpreter: &Interpreter<'_>, mem: &Mem) -> usize {
    mem.get(past(interpreter, mem)).index as usize
}

/// "Save persisted state" to the active entry, which another takes the place of.
fn save(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let zoom = window::sizes(interpreter, mem).zoom;
    let at = boxes::window_at(interpreter, mem);
    let at = at.map(|side| Value::number(side.pixels() / zoom));
    let at = List::default().extend(mem, at);
    let place = Row::value(Row::of(mem, at));
    let r = current(interpreter, mem);
    mem.edit(r).place = place;
}

/// "Restore scroll position data": how far the window was scrolled at the active entry, unless the page sees to that.
pub fn place(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[f64; 2]> {
    let of = mem.get(current(interpreter, mem));
    // One that nobody has left yet has no place, as where the document goes from one to another before the first was seen.
    if of.is_manual != 0 || of.place == Value::NULL {
        return None;
    }
    let cells = *mem.get(Row::at(of.place)).cells;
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

/// Whether the page has no session history entry but the active one.
pub fn is_only(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    used(interpreter, mem).count == 1
}

/// How many entries a page has at the most: blink::kMaxSessionHistoryEntries.
pub const MOST: u32 = 50;

/// §7.4.1.4 "used history steps" of the page that the documents are in: they are of all its documents together, and lie in the record of the
/// outermost window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steps {
    /// The place of the current one.
    pub at: u32,
    pub count: u32,
}

impl Steps {
    /// Behind a new one, where those that were ahead go.
    pub fn pushed(self) -> Steps {
        let count = (self.at + 2).min(MOST);
        Steps {
            at: count - 1,
            count,
        }
    }

    /// The place so many from the current one, if there is one.
    fn to(self, delta: f64) -> Option<u32> {
        let to = f64::from(self.at) + delta;
        (0.0 <= to && to < f64::from(self.count)).then_some(to as u32)
    }
}

pub fn used(interpreter: &Interpreter<'_>, mem: &Mem) -> Steps {
    let [at, count] = mem.get(frames::outermost(interpreter, mem)).steps;
    // A window that a script opened has none said of it, and one that it is at.
    let count = count.max(1);
    Steps { at, count }
}

pub fn set_used(interpreter: &Interpreter<'_>, mem: &mut Mem, steps: Steps) {
    let outermost = frames::outermost(interpreter, mem);
    mem.edit(outermost).steps = [steps.at, steps.count];
}

/// Whether who runs the page alone knows what is between the entries of this document: some are of other documents, by [`Changed::History`], or it
/// is one in a frame.
///
/// Residual. Not covered: a path that nobody has before them, on which a frame keeps none of the documents that it had. The next diff builds:
/// the places of each frame in the world of its path, as the zone has them. Absence shows as: `history.back()` in such a frame that does nothing.
///
/// [`Changed::History`]: visit::Changed::History
fn is_joint(interpreter: &mut Interpreter<'_>, mem: &Mem) -> bool {
    let outermost = frames::outermost(interpreter, mem);
    thread(interpreter).notes
        && (mem.get(outermost).is_joint != 0 || frames::current(interpreter, mem) != outermost)
}

/// Makes an entry the active one: in the place of the one that is, or behind it, where those that were go. Returns those that went.
pub fn enter(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Value,
    states: [Value; 2],
    replaces: bool,
) -> Vec<Ref<Stay>> {
    save(interpreter, mem);
    let (r, old) = (past(interpreter, mem), current(interpreter, mem));
    let key = match replaces && mem.get(old).object != Value::HOLE {
        true => Stay::name(interpreter, mem, old, false),
        false if replaces => mem.get(old).key,
        false => Value::HOLE,
    };
    let is_manual = mem.get(old).is_manual;
    let new = Stay::new(mem, address, states[0]);
    let of = mem.edit(new);
    (of.is_manual, of.key) = (is_manual, key);
    let new = Value::handle::<{ tag::STATE }, _>(new);
    let of = mem.get(r);
    let (at, entries) = (of.index as usize, of.entries.iter(mem));
    let mut entries: Vec<Value> = entries.collect();
    let gone = match replaces {
        true => vec![std::mem::replace(&mut entries[at], new)],
        false => {
            let gone = entries.split_off(at + 1);
            entries.push(new);
            gone
        }
    };
    let entries = List::default().extend(mem, entries);
    let of = mem.edit(r);
    (of.entries, of.state) = (entries, states[1]);
    if !replaces {
        of.index += 1;
        let steps = used(interpreter, mem).pushed();
        set_used(interpreter, mem, steps);
    }
    window::set_address(interpreter, mem, address);
    if !replaces && is_told(interpreter, mem) {
        let outermost = frames::outermost(interpreter, mem);
        mem.edit(outermost).pushed += 1;
    }
    gone.into_iter().map(stay).collect()
}

/// Makes another entry of this document the active one, with its state as scripts get it.
pub fn goes_to(interpreter: &mut Interpreter<'_>, mem: &mut Mem, to: Ref<Stay>, state: Value) {
    save(interpreter, mem);
    let index = entries(interpreter, mem).iter().position(|of| *of == to);
    let index = index.expect("one of the document's");
    let r = past(interpreter, mem);
    let of = mem.edit(r);
    let by = index as f64 - f64::from(of.index);
    (of.index, of.state) = (index as u32, state);
    // Where some are of other documents, who runs the page says it.
    let said = std::mem::take(&mut mem.edit(to).at).checked_sub(1);
    let is_joint = is_joint(interpreter, mem);
    let own = || (!is_joint).then(|| used(interpreter, mem).to(by)).flatten();
    if let Some(at) = said.or_else(own) {
        let count = used(interpreter, mem).count.max(at + 1);
        set_used(interpreter, mem, Steps { at, count });
    }
    let address = mem.get(to).address;
    window::set_address(interpreter, mem, address);
}

/// How a `How` stands in a cell, and what one says.
pub fn how_as(how: How) -> Value {
    match how {
        How::Pushed => Value::TRUE,
        How::Replaced => Value::FALSE,
        How::Went(delta) => Value::int(delta),
    }
}

fn how_of(v: Value) -> How {
    match v {
        Value::TRUE => How::Pushed,
        Value::FALSE => How::Replaced,
        v => How::Went(v.as_int().expect("how an entry was entered")),
    }
}

/// Whether who runs the page hears of the entries of this document: one that no server sent is in a frame, and that one has no record of its own
/// for it (`frames::number`).
fn is_told(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    window::visited(interpreter, mem, "location.href").starts_with("http")
}

/// Tells who shows the page that the active entry has this address and state now, and came to be so as `A` says. What of the state goes there
/// is an array of the classic state, the key, the ID and the navigation API state: see `told`.
pub fn tells(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        if !thread(s.interpreter).notes {
            return Next::Return(Value::UNDEFINED);
        }
        if !is_told(s.interpreter, s.mem) {
            return Next::Return(Value::UNDEFINED);
        }
        let of = s.mem.get(current(s.interpreter, s.mem));
        let or_null = |v: Value| if v == Value::HOLE { Value::NULL } else { v };
        let parts = [of.state, or_null(of.key), or_null(of.id), of.kept];
        let parts = List::default().extend(s.mem, parts);
        let parts = s.interpreter.array(s.mem, parts);
        let keep = web(s.interpreter.store).keep;
        return s.run(keep, [parts], OWN, 1);
    }
    let address = window::visited(s.interpreter, s.mem, "location.href");
    let entry = Happened::Entry {
        address,
        state: kept::bytes(s.interpreter, s.mem, s.row(OWN)),
        how: how_of(s.at(A)),
    };
    visit::happened(s.interpreter, s.mem, || entry);
    Next::Return(Value::UNDEFINED)
}

pub const WINDOW: &[Built] = &[
    does("history", |call| {
        platform::same(call, "history", Home::History)
    }),
    steps("open", 1, open),
    steps("close", 0, |s| {
        let (own, caller) = (frames::current(s.interpreter, s.mem), s.interpreter.caller);
        frames::within(s.interpreter, s.mem, caller, |interpreter, mem| {
            auxiliary::closes(interpreter, mem, own);
        });
        Next::Return(Value::UNDEFINED)
    }),
];

/// §7.2.2.1 "window open steps".
pub fn open(s: &mut Step<'_, '_>) -> Next {
    let (given, target, features) = (s.given(0), s.given(1), s.given(2));
    let store: &Store = s.interpreter.store;
    // Step 1, the "termination nesting level".
    let site = window::site(s.interpreter, s.mem);
    if s.mem.get(site).leaving != 0 {
        return Next::Return(Value::NULL);
    }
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
    if !frames::flags(s.interpreter, s.mem).may_open() {
        return Next::Return(Value::NULL);
    }
    let features = Features::of(&features);
    let popup = features.popup(&window::sizes(s.interpreter, s.mem));
    let is_hidden = features.has("noreferrer");
    let opens_alone = root::opens_alone(s.interpreter, s.mem);
    let name = match &lowered[..] {
        "" | "_blank" => "",
        _ if opens_alone => "",
        _ => &target,
    };
    let is_alone = is_hidden || opens_alone || features.has("noopener");
    let whole = text::whole(store, s.mem, to).to_string();
    let goes = whole.split(['?', '#']).next() != Some("about:blank");
    let opened = (!is_alone).then(|| {
        let of = (name, goes);
        auxiliary::opens(s.interpreter, s.mem, of, popup)
    });
    let is_paths = is_alone && goes && thread(s.interpreter).has_tabs;
    let is_paths = is_paths && frames::flags(s.interpreter, s.mem).may_open_free();
    let apart = (is_paths && window::may_open(s.interpreter, s.mem)).then(|| {
        window::spends(s.interpreter, s.mem);
        auxiliary::alone(s.interpreter, s.mem, popup)
    });
    let aim = Aim {
        window: if name.is_empty() { "_blank" } else { name }.to_owned(),
        is_alone,
        popup,
        policy: if is_hidden { "no-referrer" } else { "" }.to_owned(),
        ..Aim::default()
    };
    let r = request(s.interpreter, s.mem, to, &aim);
    if let Some(frame) = apart {
        frames::navigate(s.interpreter, s.mem, frame, r);
        return Next::Return(Value::NULL);
    }
    let Some(frame) = opened.flatten() else {
        // Nothing comes of one without an act of the person, but for what the page would ask for there.
        request::ask(s.interpreter, s.mem, r);
        return Next::Return(Value::NULL);
    };
    if goes {
        frames::navigate(s.interpreter, s.mem, frame, r);
    }
    Next::Return(frames::global(s.interpreter, s.mem, frame))
}

/// Plans to go to the address in a task of its own.
fn depart_now(s: &mut Step<'_, '_>, to: Value, aim: Aim) {
    let r = request(s.interpreter, s.mem, to, &aim);
    let machine = web(s.interpreter.store).depart;
    let given = departure(s.mem, r, [Value::NULL; 2]);
    tasks::queue(s.interpreter, s.mem, machine, given);
}

pub const HISTORY: &[Built] = &[
    does("length", |call| {
        Ok(Value::int(used(call.interpreter, call.mem).count as i32))
    }),
    attribute(
        "scrollRestoration",
        |call| {
            let is_manual = call.mem.get(current(call.interpreter, call.mem)).is_manual != 0;
            let mode = if is_manual { "manual" } else { "auto" };
            Ok(Value::name(call.store().name(mode).0))
        },
        |call| {
            let is_manual = call.given(0) == Value::name(call.store().name("manual").0);
            let r = current(call.interpreter, call.mem);
            call.mem.edit(r).is_manual = is_manual.into();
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
    if delta == 0.0 {
        return Err(reloads(call.interpreter, call.mem));
    }
    let given = [Value::number(delta), Value::FALSE];
    let machine = web(call.interpreter.store).traverse;
    tasks::queue(call.interpreter, call.mem, machine, given);
    Ok(Value::UNDEFINED)
}

/// §7.4.3 "reload" by a script.
fn reloads(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Stop {
    let going = Going::to_here(interpreter, mem);
    Stop::Run(web(interpreter.store).goes, operands([going]))
}

/// Who runs the page has the document whose realm runs go so many of its own entries on, to the one with this address and these states and names,
/// once it is through with those that it was told of before.
pub fn goes_within(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (delta, at): (i32, u32),
    address: &str,
    state: &[u8],
) {
    let state = kept::read(interpreter, mem, state).unwrap_or(Value::NULL);
    let given = [
        Value::int(delta),
        Value::TRUE,
        text::of_str(mem, address),
        state,
        Value::number(at.into()),
    ];
    let machine = web(interpreter.store).traverse;
    tasks::queue(interpreter, mem, machine, given);
}

/// The entry so many from the active one, made with this address and state where the document does not have it.
fn lands(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    delta: i32,
    [address, state]: [Value; 2],
) -> Ref<Stay> {
    let index = index(interpreter, mem) as i64 + i64::from(delta);
    let own = entries(interpreter, mem);
    let own = usize::try_from(index).ok().and_then(|at| own.get(at));
    if let Some(own) = own {
        return *own;
    }
    let new = Stay::new(mem, address, Value::NULL);
    gets(interpreter, mem, new, state);
    let r = past(interpreter, mem);
    let mut all: Vec<Value> = mem.get(r).entries.iter(mem).collect();
    let at = if delta < 0 { 0 } else { all.len() };
    all.insert(at, Value::handle::<{ tag::STATE }, _>(new));
    let all = List::default().extend(mem, all);
    let of = mem.edit(r);
    of.entries = all;
    of.index += u32::from(delta < 0);
    new
}

/// The entry has what `tells` laid out of one, which is in this value.
fn gets(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Stay>, state: Value) {
    let Some([state, key, id, kept]) = told(interpreter, mem, state) else {
        return;
    };
    let of = mem.edit(r);
    (of.state, of.kept) = (state, kept);
    let name = |v: Value| if text::is_text(v) { v } else { Value::HOLE };
    (of.key, of.id) = (name(key), name(id));
}

/// The document stays where a traversal of who runs the page has it go.
pub fn stays(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    if thread(interpreter).notes {
        let machine = web(interpreter.store).entered;
        tasks::queue(interpreter, mem, machine, [how_as(How::Went(0))]);
    }
}

/// The page's address as it is now, parsed.
pub fn now(s: &Step<'_, '_>) -> Url {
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
pub fn may_become(from: &Url, to: &Url) -> bool {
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
    let (data, url) = (s.given(0), s.given(2));
    match s.stage() {
        0 => clone::run(s, data, Value::HOLE, KEPT, 1),
        1 => {
            let is_same = url == Value::NULL || text::len(s.interpreter.store, s.mem, url) == 0;
            let mut to = Value::HOLE;
            if !is_same {
                let document = window::document(s.interpreter, s.mem);
                let from = now(s);
                to = match address::resolve_in_utf_8(s.interpreter, s.mem, document, url) {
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
        _ => {
            let to = match s.at(URL) {
                Value::HOLE => s.mem.get(current(s.interpreter, s.mem)).address,
                to => to,
            };
            // §7.4.4 "URL and history update steps": an "initial about:blank" has no entry behind it.
            let own = frames::current(s.interpreter, s.mem);
            let kind = Kind::of(replaces || frames::is_first(s.mem, own));
            let going = Going {
                states: [s.at(KEPT), s.at(GIVEN)],
                ..Going::new(kind, to, By::History)
            };
            let given = [going.kept(s.mem)];
            s.run_last(web(s.interpreter.store).goes, given)
        }
    }
}

/// The task that goes as many entries on as the number in `A` says, or to the one that the row in `A` stands for: §7.4.4.3 "apply the
/// traverse history step". `B`: whether a person did that by what the browser shows around the page, or who runs it: then `C` and `D` have the
/// address and the state of the entry, and `E` which of all it is.
pub fn traverse(s: &mut Step<'_, '_>) -> Next {
    if s.at(C) != Value::HOLE {
        let delta = s.at(A).as_int().expect("how far it goes");
        let to = lands(s.interpreter, s.mem, delta, [s.at(C), s.at(D)]);
        s.mem.edit(to).at = s.number(E) as u32 + 1;
        s.set(A, Value::handle::<{ tag::STATE }, _>(to));
        s.set(C, Value::HOLE);
    }
    let all = entries(s.interpreter, s.mem);
    let index = index(s.interpreter, s.mem);
    let to = match s.at(A).as_number() {
        Some(delta) => {
            let is_joint = is_joint(s.interpreter, s.mem);
            if used(s.interpreter, s.mem).to(delta).is_none() {
                return Next::Return(Value::UNDEFINED);
            }
            let to = index as f64 + delta;
            let is_own = 0.0 <= to && to < all.len() as f64;
            if !is_own || is_joint {
                tasks::leave(s.interpreter, s.mem, delta as i32);
                return Next::Return(Value::UNDEFINED);
            }
            to as usize
        }
        // One that is no longer there, or that another traversal went to.
        None => match all.iter().position(|of| *of == stay(s.at(A))) {
            Some(to) if to != index => to,
            _ => return navigation::refuses(s, stay(s.at(A))),
        },
    };
    let how = How::Went(to as i32 - index as i32);
    let going = Going {
        is_browsers: s.at(B) == Value::TRUE,
        entry: Value::handle::<{ tag::STATE }, _>(all[to]),
        how: how_as(how),
        ..Going::new(Kind::Traverse, s.mem.get(all[to]).address, By::Traversal)
    };
    let given = [going.kept(s.mem), Value::TRUE];
    s.run_last(web(s.interpreter.store).goes, given)
}

/// Gives the active entry's state to the scripts of a new document: §7.4.6.2 "restore the history object state".
pub fn restore(s: &mut Step<'_, '_>) -> Next {
    let r = past(s.interpreter, s.mem);
    if s.stage() == 0 {
        let kept = s.mem.get(current(s.interpreter, s.mem)).state;
        let clone = web(s.interpreter.store).clone;
        return s.run(clone, [kept, Value::int(0), Value::HOLE], OWN, 1);
    }
    let state = s.at(OWN);
    s.mem.edit(r).state = state;
    Next::Return(Value::UNDEFINED)
}

/// "Update document for history step application" behind the change: `popstate` now, and `hashchange` in a task if the fragment is
/// another; and then the place of the document. `outside`: that of `target`, for a task.
pub fn tell(s: &mut Step<'_, '_>, state: Value, before: Value, outside: i32, why: Why) -> Next {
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
    does("ancestorOrigins", |call| {
        let own = frames::current(call.interpreter, call.mem);
        let origins = frames::ancestors(call.interpreter, call.mem, own);
        let origins = List::default().extend(call.mem, origins);
        let origins = Row::value(Row::of(call.mem, origins));
        members::string_list(call, origins)
    }),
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
    does("reload", |call| Err(reloads(call.interpreter, call.mem))),
];

/// The setter of `window.location`, assign(), replace() and the setter of `href`: §7.2.4 "location-object navigate" to what is given, by the document
/// whose script says it.
pub fn go(s: &mut Step<'_, '_>, replaces: bool) -> Next {
    let source = window::of_realm(s.mem, s.interpreter.caller);
    let (given, document) = (s.given(0), s.mem.get(source).document);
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

/// Follows a link to an address: §7.4.2.2 "navigate". `by`: the element whose link it is and whether a person clicked it.
pub fn follow(s: &mut Step<'_, '_>, to: Value, aim: Aim, by: (Value, bool)) -> Next {
    let source = s.interpreter.realm;
    follow_by(s, to, aim, by, source)
}

/// The same for the document of this realm, which may be another than the one that goes.
fn follow_by(
    s: &mut Step<'_, '_>,
    to: Value,
    aim: Aim,
    by: (Value, bool),
    source: Ref<Realm>,
) -> Next {
    if aim.window.is_empty() {
        return leave_by(s, to, aim, by, source);
    }
    let r = request(s.interpreter, s.mem, to, &aim);
    send(s, r);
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
    let cells = *mem.get(row).cells;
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
    let (own, source) = (frames::current(s.interpreter, s.mem), s.interpreter.caller);
    let may = frames::within(s.interpreter, s.mem, source, |interpreter, mem| {
        frames::may_go(interpreter, mem, own, to)
    });
    if !may {
        let to = text::whole(s.interpreter.store, s.mem, to);
        let why = format!(
            "The current window does not have permission to navigate the target frame to '{to}'."
        );
        return exception::next(s, "SecurityError", &why);
    }
    // §7.2.4 "location-object navigate": the entry of a document that is still loading is not kept.
    let aim = Aim {
        replaces: replaces || !tasks::is_loaded(s.interpreter, s.mem),
        ..Aim::default()
    };
    leave_by(s, to, aim, (Value::NULL, false), source)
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

/// The request of a navigation goes to the frame that it is for, or to who runs the page where that is a new window or a file.
pub fn send(s: &mut Step<'_, '_>, r: Ref<Request>) {
    let mut aim = Aim::of(s.interpreter.store, s.mem, r);
    let to = s.mem.get(r).address;
    let frame = match aim.download {
        None => frames::chosen(s.interpreter, s.mem, &aim.window),
        Some(_) => None,
    };
    let is_new = frame.is_none() && aim.download.is_none() && !aim.window.is_empty();
    if is_new && root::opens_alone(s.interpreter, s.mem) {
        (aim.window, aim.is_alone) = ("_blank".to_owned(), true);
        aim.give(s.interpreter.store, s.mem, r);
    }
    let is_apart = aim.download.is_some() || aim.is_alone || aim.stands != Disposition::Front;
    let Some(frame) = frame.or_else(|| {
        let name = match aim.window.eq_ignore_ascii_case("_blank") {
            true => "",
            false => &aim.window,
        };
        if !is_apart {
            return auxiliary::opens(s.interpreter, s.mem, (name, true), None);
        }
        let is_paths = aim.is_alone && aim.download.is_none() && thread(s.interpreter).has_tabs;
        let may = is_paths && frames::flags(s.interpreter, s.mem).may_open_free();
        may.then(|| auxiliary::alone(s.interpreter, s.mem, None))
    }) else {
        let flags = frames::flags(s.interpreter, s.mem);
        let may = match aim.download {
            Some(_) => flags.may_download(),
            None => aim.window.is_empty() || flags.may_open(),
        };
        if !may {
            return;
        }
        if let Some(name) = &aim.download
            && saving::keeps(s.interpreter, s.mem, to, name)
        {
            return;
        }
        return request::ask(s.interpreter, s.mem, r);
    };
    // Chrome 159 says so on the console, and to no script.
    if frames::may_go(s.interpreter, s.mem, frame, to) {
        frames::navigate(s.interpreter, s.mem, frame, r);
    }
}

/// What `depart` is given for the request. `by`: the button or the form, and the entries of what is posted, or nulls.
pub fn departure(mem: &mut Mem, r: Ref<Request>, by: [Value; 2]) -> [Value; 2] {
    let by = List::default().extend(mem, by);
    [request::value(r), Row::value(Row::of(mem, by))]
}

/// The task that a form planned: it goes where the request in `A` says. `B`: see `departure`.
pub fn depart(s: &mut Step<'_, '_>) -> Next {
    let r = request::request(s.at(A));
    let aim = Aim::of(s.interpreter.store, s.mem, r);
    let to = s.mem.get(r).address;
    let cells = *s.mem.get(s.row(B)).cells;
    let [source, form] = [0, 1].map(|i| cells.get(s.mem, i).expect("both"));
    let is_forms = source != Value::NULL && s.stage() == 0;
    if is_forms && security_policy::blocks_address(s.interpreter, s.mem, "form-action", to) {
        return Next::Return(Value::UNDEFINED);
    }
    if s.mem.get(r).body == Value::NULL {
        let by = s.mem.get(r).realm;
        return follow_by(s, to, aim, (source, false), by);
    }
    let current = frames::current(s.interpreter, s.mem);
    let frame = frames::chosen(s.interpreter, s.mem, &aim.window);
    if !aim.window.is_empty() && frame != Some(current) {
        send(s, r);
        return Next::Return(Value::UNDEFINED);
    }
    let going = Going {
        request: request::value(r),
        source,
        form,
        ..Going::new(Kind::of(aim.replaces), to, By::Request)
    };
    let given = [going.kept(s.mem)];
    s.run_last(web(s.interpreter.store).goes, given)
}

/// `source`: the realm of the document that navigates it.
fn leave_by(
    s: &mut Step<'_, '_>,
    to: Value,
    aim: Aim,
    by: (Value, bool),
    source: Ref<Realm>,
) -> Next {
    let runs = aim.download.is_none() && javascript::is_one(s.interpreter, s.mem, to);
    if runs && security_policy::blocks_navigation(s.interpreter, s.mem, Ref::NONE, to) {
        return Next::Return(Value::UNDEFINED);
    }
    if runs && javascript::queue(s.interpreter, s.mem, to) {
        return Next::Return(Value::UNDEFINED);
    }
    let going = Going {
        source: by.0,
        is_persons: by.1,
        ..Going::by(s, to, aim, source)
    };
    let given = [going.kept(s.mem)];
    s.run_last(web(s.interpreter.store).goes, given)
}

impl Going {
    /// §7.4.2.2 "navigate" to an address: to a fragment of this document, or for another document.
    pub fn by(s: &mut Step<'_, '_>, to: Value, mut aim: Aim, source: Ref<Realm>) -> Going {
        let from = now(s);
        let url = text::whole(s.interpreter.store, s.mem, to).to_string();
        let url = Url::parse(&url, None).expect("it was resolved");
        let is_here = url.fragment().is_some() && url.without_fragment() == from.without_fragment();
        let own = frames::current(s.interpreter, s.mem);
        aim.replaces |= url == from || frames::is_first(s.mem, own);
        let kind = Kind::of(aim.replaces);
        if let Some(name) = &aim.download {
            let name = Value::name(s.interpreter.store.name(name).0);
            let r = request(s.interpreter, s.mem, to, &aim);
            return Going {
                request: request::value(r),
                download: name,
                ..Going::new(Kind::Push, to, By::Request)
            };
        }
        if is_here {
            return Going::new(kind, to, By::Fragment);
        }
        let r = frames::within(s.interpreter, s.mem, source, |interpreter, mem| {
            request(interpreter, mem, to, &aim)
        });
        Going {
            request: request::value(r),
            ..Going::new(kind, to, By::Request)
        }
    }

    /// §7.4.3 "reload".
    pub fn to_here(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
        let to = mem.get(current(interpreter, mem)).address;
        Going::new(Kind::Reload, to, By::Reload).kept(mem)
    }
}
