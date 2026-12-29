//! A page of the browser's own, such as the panel beside the person's page: it has no server and no script, and the elements of its body hold
//! what the browser writes into them, which says each time what of that is another one.

use crate::markup::Gives;
use crate::member::web;
use crate::state::States;
use crate::tree::Mode;
use crate::{activation, context_menu, document, pace, tasks, tree, view, window};
use renderer_content::store::Name;
use renderer_dom::attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, pointed};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

/// In the first element of the body with the id `of`, or in the body itself where that is empty, so many children go behind the first `at`, and what
/// this markup says comes in their place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edit {
    pub of: String,
    pub at: u32,
    pub drops: u32,
    pub puts: String,
}

/// The cells of an edit.
const OF: u32 = 0;
const AT: u32 = 1;
const DROPS: u32 = 2;
const PUTS: u32 = 3;
const CELLS: u32 = 4;

/// Makes these edits, one after the other and all in a task of their own, and has the element of this id be seen, where it names one.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, edits: &[Edit], seen: &str) {
    let mut cells = Vec::with_capacity(CELLS as usize * edits.len());
    for of in edits {
        cells.push(text::of_str(mem, &of.of));
        cells.extend([of.at, of.drops].map(|count| Value::number(count.into())));
        cells.push(text::of_str(mem, &of.puts));
    }
    let cells = List::default().extend(mem, cells);
    let edits = Row::value(Row::of(mem, cells));
    let seen = text::of_str(mem, seen);
    let site = window::site(interpreter, mem);
    mem.edit(site).fills += 1;
    pace::is_awaited(interpreter, mem);
    tasks::queue(interpreter, mem, web(interpreter.store).fill, [edits, seen]);
}

/// Whether the page is one that was filled.
pub fn is_one(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(window::site(interpreter, mem)).fills > 0
}

/// The first of these elements that has the id.
fn named(
    s: &Step<'_, '_>,
    mut all: impl Iterator<Item = Ref<Node>>,
    id: Value,
) -> Option<Ref<Node>> {
    let store = s.interpreter.store;
    let name = QName::plain(Name::ID);
    let id = text::whole(store, s.mem, id);
    all.find(|r| {
        let is_one = s.mem.get(*r).is_a(Kind::Element);
        let own = is_one.then(|| attributes::get(s.mem, *r, name)).flatten();
        own.is_some_and(|own| text::whole(store, s.mem, own) == id)
    })
}

/// How many of the edits are made.
const DONE: usize = OWN + 1;
/// Where a link leads that the pointer is over, and how far its top is from the window's.
const HELD: usize = OWN + 2;
const TOP: usize = OWN + 3;
/// The stage of `stays`, behind those of `fill`.
const STAYS: i32 = 3;

/// The edits in `A` are made, and then the element whose id is in `B` is brought into what is seen of the page. Where that names none, the link that
/// the pointer is over stays there, whatever came or went above it: what the person is about to press is not another one then.
pub fn fill(s: &mut Step<'_, '_>) -> Next {
    const NEW: usize = OWN;
    const PARSED: i32 = 1;
    const MADE: i32 = 2;
    let store = s.interpreter.store;
    let body = document::body(s.mem, window::document(s.interpreter, s.mem));
    let done = s.at(DONE).as_number().unwrap_or(0.0);
    let cell = |s: &Step<'_, '_>, i: u32| {
        let cells = *s.mem.get(s.row(A)).cells;
        cells.get(s.mem, CELLS * done as u32 + i)
    };
    let count = |s: &Step<'_, '_>, i: u32| {
        let count = cell(s, i).and_then(Value::as_number);
        count.expect("a number of children") as usize
    };
    // The page is made by who writes the edits.
    let element = |s: &Step<'_, '_>, of: Value| match text::len(store, s.mem, of) {
        0 => body,
        _ => {
            let next = |at: &Ref<Node>| node::after(s.mem, body, *at).map(|(next, _)| next);
            let all = std::iter::successors(next(&body), next);
            named(s, all, of).expect("an element of the page")
        }
    };
    match s.stage() {
        0 => {
            if s.at(TOP).as_number().is_none() {
                need!(holds(s));
            }
            let Some(of) = cell(s, OF) else {
                return shows(s, body);
            };
            let (parent, at) = (element(s, of), count(s, AT));
            let old = node::children(s.mem, parent).skip(at);
            let old: Vec<Ref<Node>> = old.take(count(s, DROPS)).collect();
            s.work.charge((at + old.len()) as u64);
            for r in old {
                tree::remove(store, s.mem, r);
            }
            let markup = cell(s, PUTS).expect("each has its markup");
            if text::len(store, s.mem, markup) == 0 {
                return s.to(MADE);
            }
            let by = Value::int(Gives::Inner as i32);
            let given = [
                Value::object(parent),
                Value::object(parent),
                markup,
                by,
                Value::FALSE,
            ];
            s.run(web(store).parse, given, NEW, PARSED)
        }
        PARSED => {
            let parent = element(s, cell(s, OF).expect("it is being made"));
            let before = node::children(s.mem, parent).nth(count(s, AT));
            let given = [
                s.at(NEW),
                Value::object(parent),
                node::value(before.unwrap_or(Ref::NONE)),
                Value::UNDEFINED,
                Value::int(Mode::InsertUnchecked as i32),
            ];
            s.run(web(store).insert, given, NEW, MADE)
        }
        STAYS => stays(s, body),
        _ => {
            s.set_number(DONE, done + 1.0);
            s.to(0)
        }
    }
}

/// Keeps the link under the pointer, and where it is, or that there is none.
fn holds(s: &mut Step<'_, '_>) -> Early<()> {
    let document = window::document(s.interpreter, s.mem);
    let over = pointed::over(s.mem, document).filter(|_| pointed::has_pointer(s.mem, document));
    let to = over.and_then(|at| context_menu::link(s, at));
    let top = match to.and_then(|to| linking(s, document::body(s.mem, document), to)) {
        Some(link) => view::rect_of(s, link)?.map(|[_, top, ..]| top),
        None => None,
    };
    s.set_number(TOP, top.unwrap_or(0.0));
    s.set(HELD, to.filter(|_| top.is_some()).unwrap_or(Value::NULL));
    if top.is_none() {
        let body = document::body(s.mem, document);
        attributes::remove(s.mem, body, style_name(s));
    }
    Ok(())
}

/// The first link in the body that leads there. One that was written anew is another element, and the same link to who reads it.
fn linking(s: &mut Step<'_, '_>, body: Ref<Node>, to: Value) -> Option<Ref<Node>> {
    let store = s.interpreter.store;
    let to = text::whole(store, s.mem, to);
    let mut count = 0;
    let states = States { store, mem: s.mem };
    let found = { states.tree(body).inspect(|_| count += 1) }.find(|r| {
        let own = activation::link(store, s.mem, *r);
        own.is_some_and(|own| text::whole(store, s.mem, own) == to)
    });
    s.work.charge(count);
    found
}

/// How often `stays` may look: once where it scrolls, and again behind the room that it made for that.
const LOOKS: f64 = 3.0;

/// Scrolls the window by as much as the held link went, where it is there yet, `DONE` times by now. A list too short for that has as much room behind
/// it, until the pointer is gone.
fn stays(s: &mut Step<'_, '_>, body: Ref<Node>) -> Next {
    let (to, looks) = (s.at(HELD), s.at(DONE).as_number().unwrap_or(0.0));
    let link = match to == Value::NULL || looks >= LOOKS {
        true => None,
        false => linking(s, body, to),
    };
    let Some(link) = link else {
        return Next::Return(Value::UNDEFINED);
    };
    let was = s.at(TOP).as_number().expect("`holds` has it");
    let is = need!(view::rect_of(s, link)).map_or(was, |[_, top, ..]| top);
    if (is - was).abs() < 0.5 {
        return Next::Return(Value::UNDEFINED);
    }
    let [x, y] = need!(view::window_at(s));
    let wanted = y + is - was;
    need!(view::go_to(s, [x, wanted], "instant"));
    let [_, came] = need!(view::window_at(s));
    if wanted - came >= 0.5 {
        let room = room(s, body) + (wanted - came).ceil();
        let style = text::of_str(s.mem, &format!("{ROOM}{room}px"));
        attributes::set(s.interpreter.store, s.mem, body, style_name(s), style);
    }
    s.set_number(DONE, looks + 1.0);
    s.to(STAYS)
}

/// The style of the body while it has room behind it that nothing stands in.
const ROOM: &str = "padding-bottom:";

fn style_name(s: &Step<'_, '_>) -> QName {
    QName::plain(s.interpreter.store.name("style"))
}

/// How much that is.
fn room(s: &Step<'_, '_>, body: Ref<Node>) -> f64 {
    let style = attributes::get(s.mem, body, style_name(s));
    let style = style.map(|of| text::whole(s.interpreter.store, s.mem, of).to_string());
    let side = style.and_then(|of| of.strip_prefix(ROOM)?.strip_suffix("px")?.parse().ok());
    side.unwrap_or(0.0)
}

fn shows(s: &mut Step<'_, '_>, body: Ref<Node>) -> Next {
    let store = s.interpreter.store;
    let id = s.at(B);
    if text::len(store, s.mem, id) == 0 {
        s.set_number(DONE, 0.0);
        return s.to(STAYS);
    }
    let mut count = 0;
    let states = States { store, mem: s.mem };
    let found = named(s, states.tree(body).inspect(|_| count += 1), id);
    s.work.charge(count);
    match found {
        Some(r) => s.run_last(web(store).nears, [Value::object(r)]),
        None => Next::Return(Value::UNDEFINED),
    }
}

/// The element in `A` is brought into what is seen by as short a way as there is.
pub fn nears(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    view::bring(s, r, "auto", ["nearest"; 2], false)
}
