//! HTML §4.12.1.1 Processing model of the script element, and what a page asks of outside: a request goes to who runs the page and
//! waits for the answer, and what it was for goes on then.

use crate::address::{self, Resolved};
use crate::boxes;
use crate::element;
use crate::given::{Given, GivenText};
use crate::links;
use crate::member::{Act, Built, FACTORY, attribute, does, steps, thread, web};
use crate::module;
use crate::platform;
use crate::request::{self, How, Request, Use, request};
use crate::tasks;
use crate::tree::{PIECE, is_connected};
use crate::{view, window};
use renderer_dom::node::{self, Node, flag as node_flag};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::operate::Fault;
use renderer_js::property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// What "prepare the script element" came to.
pub enum Prepared {
    /// Nothing runs now.
    Nothing,
    /// The text of an inline script or import map, which runs at once, and the third operand of `execute`.
    Runs(Value, Value),
    /// The parser waits for this script.
    Blocks(Ref<Request>),
}

fn is_script(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    let is_named =
        |name: QName| name == QName::html(Name::SCRIPT) || name == QName::svg(Name::SCRIPT);
    node.is_a(Kind::Element) && is_named(node.name())
}

/// Whether the node is a script that a change of what it holds or where it stands may start.
pub fn may_start(mem: &Mem, r: Ref<Node>) -> bool {
    is_script(mem, r) && !mem.get(r).has(node_flag::STARTED)
}

fn attribute_of(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Node>,
    name: &str,
) -> Option<Value> {
    attributes::get(mem, r, QName::plain(interpreter.store.name(name)))
}

pub fn trimmed(store: &Store, mem: &Mem, v: Value) -> String {
    let text = text::whole(store, mem, v).to_string();
    let is_space = |c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
    text.trim_matches(is_space).to_ascii_lowercase()
}

/// MIME Sniffing §4.6 "JavaScript MIME type".
pub fn is_javascript(kind: &str) -> bool {
    const KINDS: [&str; 16] = [
        "application/ecmascript",
        "application/javascript",
        "application/x-ecmascript",
        "application/x-javascript",
        "text/ecmascript",
        "text/javascript",
        "text/javascript1.0",
        "text/javascript1.1",
        "text/javascript1.2",
        "text/javascript1.3",
        "text/javascript1.4",
        "text/javascript1.5",
        "text/jscript",
        "text/livescript",
        "text/x-ecmascript",
        "text/x-javascript",
    ];
    KINDS.contains(&kind)
}

/// DOM §4.11 "child text content", or the fault of one that is longer than a text can be.
pub fn child_text(store: &Store, mem: &mut Mem, r: Ref<Node>) -> Result<Value, Fault> {
    let texts: Vec<Value> = node::children(mem, r)
        .filter(|child| matches!(mem.get(*child).kind(), Kind::Text | Kind::CDataSection))
        .map(|child| mem.get(child).data())
        .collect();
    let empty = Value::name(Name::EMPTY.0);
    let mut texts = texts.into_iter();
    texts.try_fold(empty, |whole, text| text::join(store, mem, whole, text))
}

/// HTML §4.12.1.1 and §4.8.4.3.5, the attribute change steps of script and img: an attribute was set, or taken away.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    is_set: bool,
) {
    const SRC: QName = QName::plain(Name::SRC);
    links::changed(interpreter, mem, r, name);
    let is_image = mem.get(r).name() == QName::html(Name::IMG);
    if name == SRC && is_image {
        update_image(interpreter, mem, r);
    } else if is_set && mem.get(r).name() == QName::html(Name::SCRIPT) {
        if name == SRC && may_start(mem, r) && is_connected(mem, r) {
            let prepared = prepare(interpreter, mem, r, false);
            debug_assert!(
                !matches!(prepared, Prepared::Runs(..) | Prepared::Blocks(_)),
                "a script with an address is no inline one"
            );
        } else if name == QName::plain(Name::ASYNC) {
            mem.edit(r).set_flag(node_flag::NOT_ASYNC, true);
        }
    }
}

/// "Prepare the script element", which is connected. `by_parser`: its parser document is not null.
///
/// Residual: speculation rules, which only say what may be loaded ahead, are passed over. CSP §4.2.3 "should element's inline behavior be blocked" comes with the policies of a document.
pub fn prepare(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    by_parser: bool,
) -> Prepared {
    let store: &Store = interpreter.store;
    let of = |mem: &Mem, name| attribute_of(interpreter, mem, r, name);
    if mem.get(r).has(node_flag::STARTED) {
        return Prepared::Nothing;
    }
    let is_async = of(mem, "async").is_some();
    if by_parser && !is_async {
        mem.edit(r).set_flag(node_flag::NOT_ASYNC, false);
    }
    let src = source_of(store, mem, r);
    let Ok(source) = child_text(store, mem, r) else {
        return Prepared::Nothing;
    };
    if src.is_none() && text::len(store, mem, source) == 0 {
        return Prepared::Nothing;
    }
    let kind = sort_of(store, mem, r);
    let is_classic = kind == Sort::Classic;
    if kind == Sort::None {
        return Prepared::Nothing;
    }
    let no_module = of(mem, "nomodule").is_some();
    let (defers, event, for_) = (of(mem, "defer").is_some(), of(mem, "event"), of(mem, "for"));
    let is_ours = mem.get(r).owner() == window::document(interpreter, mem);
    let node = mem.edit(r);
    if by_parser {
        node.set_flag(node_flag::NOT_ASYNC, true);
    }
    node.set_flag(node_flag::STARTED, true);
    let forces_async = !node.has(node_flag::NOT_ASYNC);
    if !is_ours || no_module && is_classic {
        return Prepared::Nothing;
    }
    let is_module = kind == Sort::Module;
    if kind == Sort::ImportMap {
        // One from outside is not built by anybody: the standard fires `error` for it.
        if src.is_some() {
            fail(interpreter, mem, r);
            return Prepared::Nothing;
        }
        return Prepared::Runs(source, Value::NULL);
    }
    if !is_classic && !is_module {
        return Prepared::Nothing;
    }
    if is_classic && let (Some(event), Some(for_)) = (event, for_) {
        let (event, for_) = (trimmed(store, mem, event), trimmed(store, mem, for_));
        if for_ != "window" || event != "onload" && event != "onload()" {
            return Prepared::Nothing;
        }
    }
    let purpose = if is_async || forces_async {
        Use::Async
    } else if !by_parser {
        Use::Ordered
    } else if defers || is_module {
        Use::Deferred
    } else {
        Use::Blocks
    };
    let Some(src) = src else {
        if is_module {
            let request = stands_for(interpreter, mem, purpose, r, Value::HOLE, How::FETCH);
            module::load_text(interpreter, mem, source, request);
            return Prepared::Nothing;
        }
        return Prepared::Runs(source, Value::HOLE);
    };
    if text::len(store, mem, src) == 0 {
        fail(interpreter, mem, r);
        return Prepared::Nothing;
    }
    if is_module {
        load_module(interpreter, mem, purpose, r, src);
        return Prepared::Nothing;
    }
    match ask(interpreter, mem, purpose, r, src) {
        Some(request) if purpose == Use::Blocks => Prepared::Blocks(request),
        _ => Prepared::Nothing,
    }
}

/// Where the script of an element is, if it is elsewhere. The attribute of an SVG script is `href`, with or without its namespace.
pub fn source_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let of = |name| attributes::get(mem, r, name);
    if mem.get(r).name() != QName::svg(Name::SCRIPT) {
        return of(QName::plain(Name::SRC));
    }
    let href = store.name("href");
    of(QName::plain(href)).or_else(|| of(QName::new(renderer_dom::Space::XLink, href)))
}

/// What a script element's attributes say it is: HTML §4.12.1.1 "prepare the script element", steps 8 to 12.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Classic,
    Module,
    ImportMap,
    SpeculationRules,
    /// Nothing that runs.
    None,
}

pub fn sort_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Sort {
    let of = |name| attributes::get(mem, r, QName::plain(store.name(name)));
    let language = || {
        let language = of("language").map(|v| trimmed(store, mem, v));
        language.filter(|language| !language.is_empty())
    };
    let kind = match of("type").map(|v| (text::len(store, mem, v), trimmed(store, mem, v))) {
        Some((0, _)) => "text/javascript".to_owned(),
        Some((_, kind)) => kind,
        None => match language() {
            Some(language) => format!("text/{language}"),
            None => "text/javascript".to_owned(),
        },
    };
    match &kind[..] {
        kind if is_javascript(kind) => Sort::Classic,
        "module" => Sort::Module,
        "importmap" => Sort::ImportMap,
        "speculationrules" => Sort::SpeculationRules,
        _ => Sort::None,
    }
}

/// The graph of a module script that an element names.
fn load_module(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    element: Ref<Node>,
    src: Value,
) {
    let document = mem.get(element).owner();
    let Resolved::Is(address) = address::resolve(interpreter, mem, document, src) else {
        return fail(interpreter, mem, element);
    };
    // HTML §2.5.4 "CORS settings attribute credentials mode".
    let crossorigin = attribute_of(interpreter, mem, element, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    let how = How::of_element(Some(crossorigin.as_deref().unwrap_or("")));
    let request = stands_for(interpreter, mem, purpose, element, address, how);
    let integrity = attribute_of(interpreter, mem, element, "integrity");
    module::load_for(interpreter, mem, address, how, integrity, request);
}

/// A request that is not sent, for a module script to wait among the others: its answer is what became of the graph. An inline one
/// has no address.
fn stands_for(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    element: Ref<Node>,
    address: Value,
    how: How,
) -> Ref<Request> {
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    new.set_purpose(purpose);
    new.element = element;
    waits(interpreter, mem, purpose, r);
    r
}

/// Queues the task that fires `error` at an element whose attribute is no address.
pub fn fail(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let error = Value::name(interpreter.store.name("error").0);
    let fire = web(interpreter.store).fire;
    tasks::queue(interpreter, mem, fire, [Value::object(r), error]);
}

/// Asks for what an element names, or tells it that the address is none.
fn ask(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    element: Ref<Node>,
    address: Value,
) -> Option<Ref<Request>> {
    let crossorigin = attribute_of(interpreter, mem, element, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    let how = How::of_element(crossorigin.as_deref());
    let Some(r) = request::ask_for(interpreter, mem, purpose, element, address, how) else {
        fail(interpreter, mem, element);
        return None;
    };
    waits(interpreter, mem, purpose, r);
    Some(r)
}

/// Puts a request where the page waits for its kind.
fn waits(interpreter: &Interpreter<'_>, mem: &mut Mem, purpose: Use, r: Ref<Request>) {
    let (all, me) = (tasks::of(interpreter, mem), request::value(r));
    let of = mem.edit(all);
    match purpose {
        Use::Async => of.scripts += 1,
        Use::Ordered => {
            of.scripts += 1;
            let ordered = of.ordered.push(mem, me);
            mem.edit(all).ordered = ordered;
        }
        Use::Deferred => {
            let deferred = of.deferred.push(mem, me);
            mem.edit(all).deferred = deferred;
        }
        Use::Image => of.images += 1,
        _ => {}
    }
}

/// HTML §4.8.4.3.5 "update the image data" of an img element whose attribute `src` was set, or that was made with one.
///
/// Residual: `srcset`, `sizes` and a picture's sources choose among addresses by what layout knows; until layout is joined the
/// attribute `src` is the one. What an image is, its size and its pixels, comes with the images of canvas.
pub fn update_image(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if mem.get(r).owner() != window::document(interpreter, mem) {
        return;
    }
    let key = thread(interpreter).request;
    // "Abort the image request" for what the element asked before.
    if let Some(old) = interpreter.own_name(mem, r, key) {
        let old = request(old.value);
        if mem.get(old).answer == Value::HOLE {
            let (all, purpose) = (tasks::of(interpreter, mem), mem.get(old).purpose());
            request::cancel(interpreter, mem, old);
            let of = mem.edit(all);
            of.images -= u32::from(purpose == Use::Image);
        }
    }
    let Some(src) = attribute_of(interpreter, mem, r, "src") else {
        return;
    };
    let store: &Store = interpreter.store;
    if trimmed(store, mem, src).is_empty() {
        let error = Value::name(store.name("error").0);
        let fire = web(store).fire;
        tasks::queue(interpreter, mem, fire, [Value::object(r), error]);
        return;
    }
    let loading = attribute_of(interpreter, mem, r, "loading");
    let is_lazy = loading.is_some_and(|v| trimmed(store, mem, v) == "lazy");
    let purpose = if is_lazy { Use::LazyImage } else { Use::Image };
    if let Some(new) = ask(interpreter, mem, purpose, r, src) {
        platform::keep(interpreter, mem, r, key, request::value(new));
    }
}

/// An inline script that runs once no style sheet is waited for: a request that was not sent, without an address and with the text
/// for its answer.
pub fn waiting(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    source: Value,
) -> Ref<Request> {
    let r = Request::new(interpreter, mem, Value::HOLE, How::FETCH);
    let new = mem.edit(r);
    new.set_purpose(Use::Blocks);
    (new.element, new.answer) = (element, source);
    r
}

/// The request that an image waits for or has the answer of, if it asked.
fn image_request<'a>(call: &'a mut Call<'_, '_>) -> Option<&'a Request> {
    let key = thread(call.interpreter).request;
    let this = call.this_node();
    let kept = call.interpreter.own_name(call.mem, this, key)?;
    Some(call.mem.get(request(kept.value)))
}

/// The width and the height of the image that came for an element. `key`: `Thread::request`.
pub fn size_of(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<[f64; 2]> {
    let answer = mem.get(request(property::kept(store, mem, r, key)?)).answer;
    let size = mem.get(answer.as_handle::<{ tag::STATE }, Row>()?).cells;
    let side = |i| size.get(mem, i).and_then(Value::as_number);
    Some([side(0)?, side(1)?])
}

/// The width or the height of the image that came, or 0.
fn natural(call: &mut Call<'_, '_>, i: usize) -> f64 {
    let key = thread(call.interpreter).request;
    let size = size_of(call.interpreter.store, call.mem, call.this_node(), key);
    size.map_or(0.0, |size| size[i])
}

/// HTML §4.8.3, the getters of `width` and `height`: those of its box, or of an image without one what the attribute says or its own.
///
/// Residual. Not covered: decode(). The next diff builds: a promise that the image's answer keeps. Absence shows as: an image that a
/// script waits for before it shows it is never shown.
fn side(s: &mut Step<'_, '_>, name: &str, axis: usize) -> Next {
    let r = s.this_node();
    if boxes::has_faces(s.interpreter)
        && let Some(side) = need!(view::image_side(s, axis))
    {
        return Next::Return(Value::number(side));
    }
    let given = attribute_of(s.interpreter, s.mem, r, name);
    let given = given.map(|given| trimmed(s.interpreter.store, s.mem, given));
    let digits = given.map(|given| {
        let end = given.find(|c: char| !c.is_ascii_digit());
        given[..end.unwrap_or(given.len())].to_owned()
    });
    let given = digits.and_then(|digits| digits.parse::<f64>().ok());
    let key = thread(s.interpreter).request;
    let own = || size_of(s.interpreter.store, s.mem, r, key).map_or(0.0, |size| size[axis]);
    Next::Return(Value::number(given.unwrap_or_else(own)))
}

fn set_side(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (this, given) = (call.this_node(), call.given(0));
    let given = given.as_number().filter(|given| *given <= 2147483647.0);
    let text = renderer_js::operate::to_text(call.mem, Value::number(given.unwrap_or(0.0)));
    let name = QName::plain(call.store().name(name));
    element::change(call, this, name, Some(text));
    Ok(Value::UNDEFINED)
}

/// The members of an img element that do not reflect, and `Image`.
pub const IMAGE: &[Built] = &[
    does(FACTORY, |call| {
        let (store, document) = (
            call.interpreter.store,
            window::document(call.interpreter, call.mem),
        );
        let name = QName::html(Name::IMG);
        let r = node::element(store, call.mem, document, name, Ref::NONE, 0);
        for (i, name) in ["width", "height"].into_iter().enumerate() {
            if call.given(i) != Value::HOLE {
                let text = renderer_js::operate::to_text(call.mem, call.given(i));
                let name = QName::plain(call.store().name(name));
                attributes::set(store, call.mem, r, name, text);
            }
        }
        platform::made(call, r)
    }),
    Built {
        name: "width",
        does: Act::Steps(0, |s| side(s, "width", 0)),
        sets: Some(Act::Now(|call| set_side(call, "width"))),
    },
    Built {
        name: "height",
        does: Act::Steps(0, |s| side(s, "height", 1)),
        sets: Some(Act::Now(|call| set_side(call, "height"))),
    },
    steps("x", 0, view::image_at::<0>),
    steps("y", 0, view::image_at::<1>),
    does("naturalWidth", |call| Ok(Value::number(natural(call, 0)))),
    does("naturalHeight", |call| Ok(Value::number(natural(call, 1)))),
    does("complete", |call| {
        let this = call.this_node();
        let src = attribute_of(call.interpreter, call.mem, this, "src");
        let is_empty = src.is_none_or(|src| text::len(call.interpreter.store, call.mem, src) == 0);
        let is_there = image_request(call).is_some_and(|request| request.answer != Value::HOLE);
        Ok(Value::boolean(is_empty || is_there))
    }),
];

/// The request of a script was answered: with its text, or with null.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, me: Value) {
    let (all, of) = (tasks::of(interpreter, mem), mem.get(request(me)));
    let execute = web(interpreter.store).execute;
    match of.purpose() {
        Use::Async => {
            let given = [Value::object(of.element), of.answer, me, Value::TRUE];
            tasks::queue(interpreter, mem, execute, given);
        }
        Use::Ordered => {
            let ordered = mem.get(all).ordered;
            let of = |i| ordered.get(mem, i).expect("inside the list");
            let answered = |i: &u32| mem.get(request(of(*i))).answer != Value::HOLE;
            let count = (0..ordered.len()).take_while(answered).count() as u32;
            let ready: Vec<Value> = (0..count).map(of).collect();
            let rest: Vec<Value> = (count..ordered.len()).map(of).collect();
            for next in ready {
                let of = mem.get(request(next));
                let given = [Value::object(of.element), of.answer, next, Value::TRUE];
                tasks::queue(interpreter, mem, execute, given);
            }
            let rest = List::default().extend(mem, rest);
            mem.edit(all).ordered = rest;
        }
        // The parser and the end of the document look for the answer themselves.
        _ => {}
    }
}

/// The task of an image or a style sheet that was answered: its event, behind which it no longer delays the load event.
pub fn loaded(s: &mut Step<'_, '_>) -> Next {
    let r = request(s.at(A));
    if s.stage() == 0 {
        let of = s.mem.get(r);
        let (is_good, element) = (of.answer != Value::NULL, Value::object(of.element));
        let kind = if is_good { "load" } else { "error" };
        let kind = Value::name(s.interpreter.store.name(kind).0);
        let fire = web(s.interpreter.store).fire;
        return s.run(fire, [element, kind], OWN, 1);
    }
    let (all, purpose) = (tasks::of(s.interpreter, s.mem), s.mem.get(r).purpose());
    let of = s.mem.edit(all);
    of.images -= u32::from(purpose == Use::Image);
    of.sheets -= u32::from(matches!(purpose, Use::Style | Use::BlockingStyle));
    of.blocking -= u32::from(purpose == Use::BlockingStyle);
    Next::Return(Value::UNDEFINED)
}

/// "Execute the script element" in `A`: `B` is its text, or null where it could not be had, and `C` the request of a script from
/// outside, null for an import map, or a hole. `D`: no script waits below, so the jobs run while this one is still the current script.
pub fn execute(s: &mut Step<'_, '_>) -> Next {
    /// Where the walk to the root is; then the number of the script's code, and what running it gave.
    const GOT: usize = OWN;
    /// The current script before this one.
    const BEFORE: usize = OWN + 1;
    const ROOT: i32 = 1;
    const READ: i32 = 2;
    const THREW: i32 = 3;
    const RAN: i32 = 4;
    const CLEANED: i32 = 5;
    const ENDED: i32 = 6;
    let all = tasks::of(s.interpreter, s.mem);
    let is_module = module::parts(s.mem, s.at(B)).is_some();
    let is_map = s.at(C) == Value::NULL;
    let address = match s.at(C) {
        Value::HOLE | Value::NULL => Value::HOLE,
        me => s.mem.get(request(me)).address,
    };
    let is_outside = address != Value::HOLE;
    match s.stage() {
        0 => {
            let element = s.object(A);
            if s.mem.get(element).owner() != window::document(s.interpreter, s.mem) {
                return s.to(ENDED);
            }
            if s.at(B) == Value::NULL {
                let error = Value::name(s.interpreter.store.name("error").0);
                let given = [Value::object(element), error];
                return s.run(web(s.interpreter.store).fire, given, GOT, ENDED);
            }
            let before = s.mem.get(all).script;
            s.set(BEFORE, before);
            s.give(GOT, Value::object(element), ROOT)
        }
        ROOT => {
            let mut at = s.object(GOT);
            for _ in 0..PIECE {
                let Some(above) = s.mem.get(at).parent().some() else {
                    let is_hidden = s.mem.get(at).is(Class::ShadowRoot);
                    let is_told = !is_hidden && !is_module && !is_map;
                    let script = if is_told { s.at(A) } else { Value::NULL };
                    let of = s.mem.edit(all);
                    of.script = script;
                    of.keeps += u32::from(is_outside || is_module);
                    let source = s.at(B);
                    if is_module {
                        s.catch_at(THREW);
                        return s.run(web(s.interpreter.store).run_module, [source], GOT, RAN);
                    }
                    if is_map {
                        s.catch_at(THREW);
                        return s.run(web(s.interpreter.store).import_map, [source], GOT, RAN);
                    }
                    return s.read_script(source, GOT, READ);
                };
                at = above;
            }
            s.work.charge(PIECE as u64);
            s.give(GOT, Value::object(at), ROOT)
        }
        READ => match s.script_read(
            GOT,
            if is_outside {
                address
            } else {
                Value::UNDEFINED
            },
        ) {
            Ok(script) => {
                s.catch_at(THREW);
                let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
                s.call(Value::object(script), Value::object(global), &[], GOT, RAN)
            }
            Err(error) => s.run(web(s.interpreter.store).report, [error], GOT, RAN),
        },
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, RAN)
        }
        RAN => {
            s.catch_no_more();
            if s.at(D) != Value::TRUE {
                return s.to(CLEANED);
            }
            s.run(web(s.interpreter.store).checkpoint, [], GOT, CLEANED)
        }
        CLEANED => {
            let before = s.at(BEFORE);
            let of = s.mem.edit(all);
            of.script = before;
            of.keeps -= u32::from(is_outside || is_module);
            if !is_outside {
                return Next::Return(Value::UNDEFINED);
            }
            let load = Value::name(s.interpreter.store.name("load").0);
            let given = [s.at(A), load];
            s.run(web(s.interpreter.store).fire, given, GOT, ENDED)
        }
        _ => {
            if s.at(C) != Value::HOLE && !is_map {
                let purpose = s.mem.get(request(s.at(C))).purpose();
                let counts = matches!(purpose, Use::Async | Use::Ordered);
                s.mem.edit(all).scripts -= u32::from(counts);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// What was on the stack is gone, and with it what it did for the answer of this request, if for one.
pub fn abandoned(interpreter: &Interpreter<'_>, mem: &mut Mem, running: Ref<Request>) {
    let all = tasks::of(interpreter, mem);
    let purpose = running.some().map(|running| mem.get(running).purpose());
    let of = mem.edit(all);
    of.scripts -= u32::from(matches!(purpose, Some(Use::Async | Use::Ordered)));
    of.images -= u32::from(purpose == Some(Use::Image));
    of.sheets -= u32::from(matches!(purpose, Some(Use::Style | Use::BlockingStyle)));
    of.blocking -= u32::from(purpose == Some(Use::BlockingStyle));
    (of.script, of.keeps) = (Value::NULL, 0);
    let window = window::window(interpreter, mem);
    let window = mem.edit(window);
    (window.reports, window.event) = (0, Value::UNDEFINED);
}

/// The `text` of a script element, and of a title element: HTML §4.2.2.
pub const TEXT: Built = Built {
    name: "text",
    does: Act::Now(|call| {
        let (this, store) = (call.this_node(), call.interpreter.store);
        child_text(store, call.mem, this).map_err(|fault| call.fault(fault))
    }),
    sets: Some(Act::Steps(0, crate::node::set_text_content)),
};

/// The members of a script element that do not reflect.
pub const SCRIPT: &[Built] = &[
    attribute(
        "async",
        |call| {
            let this = call.this_node();
            let is_forced = !call.mem.get(this).has(node_flag::NOT_ASYNC);
            let name = QName::plain(call.store().name("async"));
            let is_async = is_forced || attributes::get(call.mem, this, name).is_some();
            Ok(Value::boolean(is_async))
        },
        |call| {
            let this = call.this_node();
            call.mem.edit(this).set_flag(node_flag::NOT_ASYNC, true);
            let name = QName::plain(call.store().name("async"));
            let value = (call.given(0) == Value::TRUE).then_some(Value::name(Name::EMPTY.0));
            element::change(call, this, name, value);
            Ok(Value::UNDEFINED)
        },
    ),
    TEXT,
    does("supports", |call| {
        let kind = call.text_of(0).map(|kind| kind.to_string());
        let known = ["classic", "importmap", "module", "speculationrules"];
        Ok(Value::boolean(
            kind.is_some_and(|kind| known.contains(&&*kind)),
        ))
    }),
];
