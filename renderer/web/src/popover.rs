//! HTML §6.12 The popover attribute. One hides those that came over it, which hide theirs, so each step of that is a machine that the next
//! runs behind, and a listener may do anything between two.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, steps, web};
use crate::state::States;
use crate::toggling;
use crate::tree::is_connected;
use crate::window;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::raised::{self, POPOVER, flag};
use renderer_dom::shadow;
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OPERANDS, OWN, Step, operands};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;

/// What `hide` is asked, a bit each: "focusPreviousElement" and "fireEvents"; and of `hide_stack`, that the list is that of the hints.
pub const FOCUSES: i32 = 1;
pub const FIRES: i32 = 2;
const HINTS: i32 = 4;
/// The attribute became another, or went: Chrome 159 hides the popover though it is none any more.
const CHANGED: i32 = 8;

/// The members of an HTML element.
pub const ELEMENT: &[Built] = &[
    steps("showPopover", 0, |s| {
        let source = or_null(s.given_field(0, 0));
        let given = [s.at(B), context(s), source];
        s.run_last(web(s.interpreter.store).raised.show_popover, given)
    }),
    steps("hidePopover", 0, |s| {
        let how = Value::int(FOCUSES | FIRES);
        let given = [s.at(B), how, Value::NULL, context(s)];
        s.run_last(web(s.interpreter.store).raised.hide_popover, given)
    }),
    steps("togglePopover", 1, |s| {
        let this = s.this_node();
        let shows = raised::has(s.mem, this, flag::SHOWS);
        if s.stage() != 0 {
            return Next::Return(Value::boolean(shows));
        }
        let (source, force) = match s.given(0) {
            force @ (Value::TRUE | Value::FALSE) => (Value::NULL, force),
            _ => (or_null(s.given_field(0, 0)), s.given_field(0, 1)),
        };
        let (context, of) = (context(s), web(s.interpreter.store).raised);
        if shows && force != Value::TRUE {
            let how = Value::int(FOCUSES | FIRES);
            let given = [s.at(B), how, Value::NULL, context];
            return s.run(of.hide_popover, given, OWN, 1);
        }
        if !shows && force != Value::FALSE {
            return s.run(of.show_popover, [s.at(B), context, source], OWN, 1);
        }
        match valid(s, this, shows, None, 0) {
            Err(why) => refuse(s, context, why),
            Ok(_) => Next::Return(Value::boolean(shows)),
        }
    }),
];

fn or_null(v: Value) -> Value {
    if v == Value::HOLE { Value::NULL } else { v }
}

/// Of the member that runs, for what it throws.
fn context(s: &Step<'_, '_>) -> Value {
    let store = s.interpreter.store;
    Value::int(web(store).context_of(store, s.mem, s.object(A)))
}

/// The states of the attribute but "no popover".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Auto,
    Hint,
    Manual,
}

impl Sort {
    /// The "opened in popover mode" that it has.
    fn mode(self) -> u16 {
        match self {
            Sort::Auto => flag::AUTO,
            Sort::Hint => flag::HINT,
            Sort::Manual => 0,
        }
    }
}

pub fn sort_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Sort> {
    if !mem.get(r).is_a(Kind::Element) || !mem.get(r).name().is_html() {
        return None;
    }
    let states = States { store, mem };
    states
        .has(r, "popover")
        .then(|| match &states.keyword(r, "popover")[..] {
            "" | "auto" => Sort::Auto,
            "hint" => Sort::Hint,
            _ => Sort::Manual,
        })
}

type Why = (&'static str, String);

/// "Check popover validity", with the exception that it throws. `how`: as of `hide`.
fn valid(
    s: &Step<'_, '_>,
    r: Ref<Node>,
    is_to_show: bool,
    document: Option<Ref<Node>>,
    how: i32,
) -> Result<bool, Why> {
    let page = window::document(s.interpreter, s.mem);
    let owner = s.mem.get(r).owner();
    let is_popover = how & CHANGED != 0 || sort_of(s.interpreter.store, s.mem, r).is_some();
    let why = if !is_popover {
        let why = "Not supported on elements that are not popovers.";
        ("NotSupportedError", why)
    } else if raised::has(s.mem, r, flag::SHOWS) != is_to_show {
        return Ok(false);
    } else if !is_to_show && !is_connected(s.mem, r) {
        let why = "Invalid on disconnected popover elements.";
        ("InvalidStateError", why)
    } else if !is_to_show && owner != page {
        let why = "Invalid for popovers within documents that are not fully active.";
        ("InvalidStateError", why)
    } else if document.is_some_and(|document| document != owner) {
        let why = "Invalid when the document changes while showing or hiding a popover element.";
        ("InvalidStateError", why)
    } else if raised::has(s.mem, r, flag::MODAL) {
        let why =
            "The dialog is already open as a dialog, and therefore cannot be opened as a popover.";
        ("InvalidStateError", why)
    } else {
        return Ok(true);
    };
    // Chrome 159 says so behind an event, and always of one that is to be hidden.
    let more = if document.is_some() || how != 0 {
        " This might have been the result of the \"beforetoggle\" event handler changing the state of this popover."
    } else {
        ""
    };
    Err((why.0, format!("{}{more}", why.1)))
}

/// Whether a button may show it, or hide it.
pub fn is_valid(s: &Step<'_, '_>, r: Ref<Node>, is_to_show: bool) -> bool {
    valid(s, r, is_to_show, None, 0) == Ok(true)
}

/// Throws for the member, or ends where there is none.
fn refuse(s: &mut Step<'_, '_>, context: Value, (name, why): Why) -> Next {
    match context.as_int() {
        Some(context) => exception::next_of(s, context, name, &why),
        None => Next::Return(Value::UNDEFINED),
    }
}

/// "Topmost popover ancestor", with the source as the button that is to show it.
pub fn ancestor(
    store: &Store,
    mem: &Mem,
    r: Ref<Node>,
    source: Option<Ref<Node>>,
) -> Option<Ref<Node>> {
    let document = mem.get(r).owner();
    let mut all = raised::popovers(mem, document, flag::AUTO);
    all.extend(raised::popovers(mem, document, flag::HINT));
    let above = |r: &Ref<Node>| shadow::flat_parent(store, mem, *r);
    // The source counts itself, as in Chrome 159.
    let mut path: Vec<Ref<Node>> = std::iter::successors(above(&r), above).collect();
    path.extend(std::iter::successors(source, above));
    all.into_iter().rev().find(|of| path.contains(of))
}

/// "Show popover" for the element in `A`. `B`: for whom it throws, as `Web::context_of` has it, or null. `C`: the source, an element or
/// null.
pub fn show(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DOCUMENT: usize = OWN + 1;
    /// "originalType", as its mode.
    const SORT: usize = OWN + 2;
    const ANCESTOR: usize = OWN + 3;
    /// "originallyFocusedElement", where "shouldRestoreFocus" is true.
    const BEFORE: usize = OWN + 4;
    /// "effectiveType", as its mode.
    const MODE: usize = OWN + 5;
    const TOLD: i32 = 1;
    const NO_HINTS: i32 = 2;
    const ALONE: i32 = 3;
    const FOCUSED: i32 = 4;
    let (r, context, source) = (s.object(A), s.at(B), s.at(C));
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let document = s.mem.get(r).owner();
        let of = raised::layers(s.mem, document);
        if of.is_some_and(|of| of.is_showing != 0 || of.hides != 0) {
            let why = "Invalid to show a popover during another show operation".to_owned();
            return refuse(s, context, ("InvalidStateError", why));
        }
        match valid(s, r, false, None, 0) {
            Err(why) => return refuse(s, context, why),
            Ok(false) => return Next::Return(Value::UNDEFINED),
            Ok(true) => {}
        }
        raised::edit_layers(s.mem, document).is_showing = 1;
        s.set(DOCUMENT, Value::object(document));
        return toggling::fires(s, r, true, source, GOT, TOLD);
    }
    let document = s.object(DOCUMENT);
    let ends = |s: &mut Step<'_, '_>| {
        raised::edit_layers(s.mem, document).is_showing = 0;
        Next::Return(Value::UNDEFINED)
    };
    let stack = |s: &mut Step<'_, '_>, how, then| {
        let how = Value::int(how | FIRES);
        let given = [s.at(ANCESTOR), how, Value::object(document)];
        s.run(web(store).raised.hide_stack, given, GOT, then)
    };
    let mode = |s: &Step<'_, '_>, cell| s.at(cell).as_int().expect("a mode") as u16;
    let sort = sort_of(store, s.mem, r);
    match s.stage() {
        TOLD | ALONE => {
            if s.stage() == TOLD && s.at(GOT) == Value::FALSE {
                return ends(s);
            }
            if s.stage() == ALONE && sort.map(Sort::mode) != Some(mode(s, SORT)) {
                ends(s);
                let why =
                    "The value of the popover attribute was changed while hiding the popover.";
                return refuse(s, context, ("InvalidStateError", why.to_owned()));
            }
            match valid(s, r, false, Some(document), 0) {
                Err(why) => {
                    ends(s);
                    return refuse(s, context, why);
                }
                Ok(false) => return ends(s),
                Ok(true) => {}
            }
        }
        _ => {}
    }
    match s.stage() {
        TOLD => {
            let own = sort.expect("it was looked at").mode();
            s.set(SORT, Value::int(own.into()));
            s.set(MODE, Value::int(own.into()));
            if own == 0 {
                return s.to(ALONE);
            }
            let found = ancestor(store, s.mem, r, source.as_object());
            // An auto popover in a hint is one of the hints.
            if found.is_some_and(|of| raised::has(s.mem, of, flag::HINT)) {
                s.set(MODE, Value::int(flag::HINT.into()));
            }
            s.set(ANCESTOR, found.map_or(Value::HOLE, Value::object));
            stack(s, HINTS, NO_HINTS)
        }
        NO_HINTS if mode(s, MODE) == flag::AUTO => stack(s, 0, ALONE),
        NO_HINTS => s.to(ALONE),
        ALONE => {
            let mode = mode(s, MODE);
            let focused = kept::focused(s.mem, document);
            let is_first = [flag::AUTO, flag::HINT]
                .iter()
                .all(|mode| raised::popovers(s.mem, document, *mode).is_empty());
            let before = focused.filter(|_| is_first && mode != 0);
            s.set(BEFORE, before.map_or(Value::HOLE, Value::object));
            if mode != 0 {
                raised::set(s.mem, r, mode, true);
                let watcher = raised::watch(s.mem, document, Value::object(r), true);
                raised::edit(s.mem, r).watchers[POPOVER] = watcher;
            }
            raised::add(s.mem, r);
            let around = s.at(ANCESTOR).as_object();
            let around = around.filter(|of| raised::has(s.mem, *of, flag::AUTO));
            if let Some(around) = around.filter(|_| mode == flag::HINT) {
                raised::edit_layers(s.mem, document).hint_parent = around;
            }
            raised::set(s.mem, r, flag::SHOWS, true);
            let of = raised::edit(s.mem, r);
            (of.before[POPOVER], of.trigger) = (Ref::NONE, source.as_object().unwrap_or(Ref::NONE));
            let is_dialog = crate::dialog::is_dialog(s.mem, r);
            let given = [Value::object(r), Value::boolean(is_dialog)];
            s.run(web(store).raised.focuses, given, GOT, FOCUSED)
        }
        _ => {
            if let Some(before) = s.at(BEFORE).as_object().filter(|_| sort.is_some()) {
                raised::edit(s.mem, r).before[POPOVER] = before;
            }
            toggling::queue(s.interpreter, s.mem, r, POPOVER, true, source);
            ends(s)
        }
    }
}

/// "Hide a popover", the element in `A`. `B` has the bits above. `C`: the source, an element or null. `D`: for whom it throws, as
/// `Web::context_of` has it, or null.
pub fn hide(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DOCUMENT: usize = OWN + 1;
    /// "nestedHide".
    const NESTED: usize = OWN + 2;
    /// Who gets the focus back.
    const BEFORE: usize = OWN + 3;
    const NO_HINTS: i32 = 1;
    const NO_CHILDREN: i32 = 2;
    const ALONE: i32 = 3;
    const TOLD: i32 = 4;
    const ENDS: i32 = 5;
    const GIVES: i32 = 6;
    let (r, source, context) = (s.object(A), s.at(C), s.at(D));
    let how = s.at(B).as_int().expect("what `hide` is asked");
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        // Behind the first look nothing is said of a change, which the member that made it answers for.
        match valid(s, r, true, None, how) {
            Err(why) => return refuse(s, context, why),
            Ok(false) => return Next::Return(Value::UNDEFINED),
            Ok(true) => {}
        }
        let document = s.mem.get(r).owner();
        s.set(DOCUMENT, Value::object(document));
        let is_nested = raised::has(s.mem, r, flag::HIDES);
        s.set(NESTED, Value::boolean(is_nested));
        raised::set(s.mem, r, flag::HIDES, true);
        raised::edit_layers(s.mem, document).hides += 1;
    }
    let (document, is_nested) = (s.object(DOCUMENT), s.at(NESTED) == Value::TRUE);
    let fires = how & FIRES != 0 && !is_nested;
    let ends = |s: &mut Step<'_, '_>| {
        if !is_nested {
            raised::set(s.mem, r, flag::HIDES, false);
        }
        raised::edit_layers(s.mem, document).hides -= 1;
        Next::Return(Value::UNDEFINED)
    };
    let passed = how & FOCUSES | if fires { FIRES } else { 0 };
    let stack = |s: &mut Step<'_, '_>, until: Value, list, then| {
        let given = [until, Value::int(passed | list), Value::object(document)];
        s.run(web(store).raised.hide_stack, given, GOT, then)
    };
    let (is_auto, is_hint) = (
        raised::has(s.mem, r, flag::AUTO),
        raised::has(s.mem, r, flag::HINT),
    );
    match s.stage() {
        0 if is_hint => return stack(s, Value::object(r), HINTS, NO_HINTS),
        0 => return s.to(NO_HINTS),
        NO_HINTS => {
            let parent = raised::layers(s.mem, document).map(|of| of.hint_parent);
            if (is_auto || is_hint) && parent == Some(r) {
                return stack(s, Value::HOLE, HINTS, NO_CHILDREN);
            }
            return s.to(NO_CHILDREN);
        }
        NO_CHILDREN if is_auto => return stack(s, Value::object(r), 0, ALONE),
        NO_CHILDREN => return s.to(ALONE),
        ALONE | TOLD => match valid(s, r, true, Some(document), how) {
            Err(why) => {
                ends(s);
                return refuse(s, context, why);
            }
            Ok(false) => return ends(s),
            Ok(true) => {}
        },
        _ => {}
    }
    match s.stage() {
        ALONE if fires => toggling::fires(s, r, false, source, GOT, TOLD),
        ALONE | TOLD => {
            let before = raised::ends_popover(s.mem, r);
            if fires {
                toggling::queue(s.interpreter, s.mem, r, POPOVER, false, source);
            }
            let is_in = |of| shadow::includes(s.mem, r, of);
            let is_in = kept::focused(s.mem, document).is_some_and(is_in);
            if how & FOCUSES == 0 || before.is_none() || !is_in {
                return ends(s);
            }
            s.give(BEFORE, Value::object(before), GIVES)
        }
        GIVES => {
            let before = s.object(BEFORE);
            toggling::gives_back(s, before, GOT, ENDS)
        }
        _ => ends(s),
    }
}

/// "Hide popover stack until": of the list of the document in `C` that `B` says, those over the one in `A`, or all for a hole.
pub fn hide_stack(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// Those that are hidden, a `Row`, and how many of them had their turn.
    const ALL: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    /// "toRemain".
    const STAY: usize = OWN + 3;
    const HIDES: i32 = 1;
    const HIDES_LATER: i32 = 2;
    let (until, document) = (s.at(A).as_object(), s.object(C));
    let how = s.at(B).as_int().expect("what `hide_stack` is asked");
    let mode = if how & HINTS != 0 {
        flag::HINT
    } else {
        flag::AUTO
    };
    let all = |s: &Step<'_, '_>| raised::popovers(s.mem, document, mode);
    let row = |s: &mut Step<'_, '_>, of: &[Ref<Node>]| {
        let cells = List::default().extend(s.mem, of.iter().map(|r| node::value(*r)));
        Row::value(Row::of(s.mem, cells))
    };
    match s.stage() {
        0 => {
            let all = all(s);
            let from = until.and_then(|until| all.iter().position(|r| *r == until));
            let (stay, hide) = all.split_at(from.map_or(0, |at| at + 1));
            let hide: Vec<_> = hide.iter().rev().copied().collect();
            let (stay, hide) = (row(s, stay), row(s, &hide));
            s.set(STAY, stay);
            s.set(ALL, hide);
            s.set_number(DONE, 0.0);
            s.to(HIDES)
        }
        stage => {
            let done = s.number(DONE);
            let next = s.mem.get(s.row(ALL)).cells.get(s.mem, done as u32);
            if let Some(next) = next {
                s.set_number(DONE, done + 1.0);
                let fires = if stage == HIDES { FIRES } else { 0 };
                let how = Value::int(how & (FOCUSES | fires));
                let given = [next, how, Value::NULL, Value::NULL];
                return s.run(
                    web(s.interpreter.store).raised.hide_popover,
                    given,
                    GOT,
                    stage,
                );
            }
            if stage != HIDES {
                return Next::Return(Value::UNDEFINED);
            }
            // Those that a listener showed meanwhile.
            let stay = *s.mem.get(s.row(STAY)).cells;
            let stay: Vec<_> = stay.iter(s.mem).map(node::of_value).collect();
            let more: Vec<_> = all(s)
                .into_iter()
                .rev()
                .filter(|r| !stay.contains(r))
                .collect();
            let more = row(s, &more);
            s.set(ALL, more);
            s.set_number(DONE, 0.0);
            s.to(HIDES_LATER)
        }
    }
}

/// "Hide popovers until" the one in `A`, or all for a hole, of the document in `C`. `B` has the bits of `hide`.
pub fn hide_until(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const IS_HINT: usize = OWN + 1;
    let (until, document) = (s.at(A), s.object(C));
    let how = s.at(B).as_int().expect("what `hide` is asked");
    let machine = web(s.interpreter.store).raised.hide_stack;
    if s.stage() == 0 {
        let is_hint = until
            .as_object()
            .is_some_and(|r| raised::has(s.mem, r, flag::HINT));
        s.set(IS_HINT, Value::boolean(is_hint));
        let given = [until, Value::int(how | HINTS), Value::object(document)];
        return s.run(machine, given, GOT, 1);
    }
    let until = if s.at(IS_HINT) == Value::TRUE {
        let of = raised::layers(s.mem, document);
        let parent = of.and_then(|of| of.hint_parent.some());
        parent.map_or(Value::HOLE, Value::object)
    } else {
        until
    };
    s.run_last(machine, [until, Value::int(how), Value::object(document)])
}

/// The "attribute change steps" where the attribute became `sort` from `was`: one that is shown is hidden, by who made the change: see
/// `behind`.
pub fn changed(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    was: Option<Sort>,
) {
    let is_it = name == QName::plain(interpreter.store.name("popover"));
    if is_it && raised::has(mem, r, flag::SHOWS) && sort_of(interpreter.store, mem, r) != was {
        let document = mem.get(r).owner();
        raised::edit_layers(mem, document).undone = r;
    }
}

/// What the attribute says, if it is this one that changes.
pub fn before(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>, name: QName) -> Option<Sort> {
    let is_it = name == QName::plain(interpreter.store.name("popover"));
    is_it.then(|| sort_of(interpreter.store, mem, r)).flatten()
}

/// Behind a member that changed an attribute: hides the popover that is another by it, and then goes on with what the member gave.
pub fn behind(call: &mut Call<'_, '_>, gave: Result<Value, Stop>) -> Result<Value, Stop> {
    let page = window::document(call.interpreter, call.mem);
    let undone = raised::layers(call.mem, page).and_then(|of| of.undone.some());
    let Some(undone) = undone else {
        return gave;
    };
    raised::edit_layers(call.mem, page).undone = Ref::NONE;
    let given = match gave {
        Ok(v) => [Value::object(undone), v, Value::HOLE, Value::HOLE],
        Err(Stop::Run(machine, given)) => {
            let row = List::default().extend(call.mem, given);
            let row = Row::value(Row::of(call.mem, row));
            let number = Value::int(machine.number());
            [Value::object(undone), Value::HOLE, number, row]
        }
        Err(stop) => return Err(stop),
    };
    let machine = web(call.interpreter.store).raised.undoes_popover;
    Err(Stop::Run(machine, operands(given)))
}

/// Hides the popover in `A`, and gives the value in `B`, or goes on with the machine whose number is in `C` on the operands in `D`.
pub fn undoes(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        let how = Value::int(FOCUSES | FIRES | CHANGED);
        let given = [s.at(A), how, Value::NULL, Value::NULL];
        return s.run(web(s.interpreter.store).raised.hide_popover, given, OWN, 1);
    }
    let r = s.object(A);
    if sort_of(s.interpreter.store, s.mem, r).is_none() {
        // Chrome 159 forgets with the attribute that a `toggle` is to come, so the next has a task of its own.
        raised::edit(s.mem, r).toggles[POPOVER] = Value::HOLE;
    }
    let Some(number) = s.at(C).as_int() else {
        return Next::Return(s.at(B));
    };
    let cells = *s.mem.get(s.row(D)).cells;
    let mut given = [Value::HOLE; OPERANDS];
    for (i, of) in given.iter_mut().enumerate() {
        *of = cells.get(s.mem, i as u32).expect("each operand");
    }
    Next::Become(Machine::of(number), given)
}
