//! HTML §4.12.1.1 Processing model of the script element, and what a page asks of outside: a request goes to who runs the page and
//! waits for the answer, and what it was for goes on then.

use crate::address::{self, Resolved};
use crate::canvas;
use crate::element;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::history;
use crate::image;
use crate::imports;
use crate::inner_text;
use crate::links;
use crate::member::{Act, Built, attribute, does, web};
use crate::module;
use crate::node as nodes;
use crate::player;
use crate::request::{self, How, Request, Use, request};
use crate::security_policy;
use crate::svg_files;
use crate::tasks;
use crate::tree::{PIECE, is_connected};
use crate::trusted_types;
use crate::window;
use crate::{sheets, stylesheet};
use csp::Inline;
use renderer_dom::node::{self, Node, flag as node_flag};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::operate::Fault;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// What "prepare the script element" came to.
pub enum Prepared {
    /// Nothing runs now.
    Nothing,
    /// The text of an inline script or import map, which runs at once, and the third operand of `execute`. That is false for one that has
    /// to be judged first, whereupon `execute` prepares it again.
    Runs(Value, Value),
    /// The parser waits for this script.
    Blocks(Ref<Request>),
}

pub fn is_script(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    let is_named =
        |name: QName| name == QName::html(Name::SCRIPT) || name == QName::svg(Name::SCRIPT);
    node.is_a(Kind::Element) && is_named(node.name())
}

/// Whether the node is a script that a change of what it holds or where it stands may start.
pub fn may_start(mem: &Mem, r: Ref<Node>) -> bool {
    is_script(mem, r) && !mem.get(r).has(node_flag::STARTED)
}

pub fn attribute_of(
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
    if name == QName::plain(Name::TYPE) && sheets::is_style(mem, r) {
        stylesheet::forget(interpreter.store, mem, r);
    }
    links::changed(interpreter, mem, r, name);
    image::changed(interpreter, mem, r, name);
    svg_files::changed(interpreter, mem, r, name);
    frames::changed(interpreter, mem, r, name);
    player::changed(interpreter, mem, r, name, is_set);
    canvas::changed(interpreter, mem, r, name);
    if is_set && mem.get(r).name() == QName::html(Name::SCRIPT) {
        if name == SRC && may_start(mem, r) && is_connected(mem, r) {
            match prepare(interpreter, mem, r, Prepares::Page) {
                Prepared::Nothing => {}
                // One with a text beside the address, which the default policy sees in a task of its own.
                Prepared::Runs(text, Value::FALSE) => {
                    let given = [Value::object(r), text, Value::FALSE];
                    tasks::queue(interpreter, mem, web(interpreter.store).execute, given);
                }
                Prepared::Runs(..) | Prepared::Blocks(_) => {
                    unreachable!("a script with an address is no inline one")
                }
            }
        } else if name == QName::plain(Name::ASYNC) {
            mem.edit(r).set_flag(node_flag::NOT_ASYNC, true);
        }
    }
}

/// Who has a script prepared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prepares {
    /// The parser that made it, whose "parser document" is not null then.
    Parser,
    /// What a script changed.
    Page,
    /// The same, behind `Prepared::Runs` with false: this is its text.
    Judged(Value),
}

/// An unknown address in the `src` of the script that is empty at hand. Nothing is asked for there, and a driver is told of it.
fn empty_address(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let is_empty = |of: &Value| text::len(store, mem, *of) == 0 && text::has_parts(store, mem, *of);
    source_of(store, mem, r).filter(is_empty)
}

/// Trusted Types §3.8 "Prepare the script text", as far as no code of the page runs for it: whether `execute` has to ask what the text is.
/// So it has for an unknown one of which the path does not know whether it is empty.
fn is_open(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, source: Value) -> bool {
    let store = interpreter.store;
    if text::len(store, mem, source) == 0 && nodes::emptiness(store, mem, source).is_some() {
        return true;
    }
    if !security_policy::requires_types(interpreter, mem) {
        return false;
    }
    let trusted = match node::script_text(mem, r) {
        Value::HOLE => Value::name(Name::EMPTY.0),
        trusted => trusted,
    };
    text::whole(store, mem, trusted) != text::whole(store, mem, source)
}

/// HTML §4.12.1.1 "prepare the script element" in a document that runs none: it is "already started" all the same, so that it
/// runs nowhere that a page puts it later.
pub fn passes(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let has_text = child_text(store, mem, r).is_ok_and(|text| text::len(store, mem, text) > 0);
    if (has_text || source_of(store, mem, r).is_some()) && sort_of(store, mem, r) != Sort::None {
        mem.edit(r).set_flag(node_flag::STARTED, true);
    }
}

/// "Prepare the script element", which is connected.
///
/// Residual: speculation rules, which only say what may be loaded ahead, are passed over.
pub fn prepare(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    by: Prepares,
) -> Prepared {
    let by_parser = by == Prepares::Parser;
    let store: &Store = interpreter.store;
    let of = |mem: &Mem, name| attribute_of(interpreter, mem, r, name);
    if mem.get(r).has(node_flag::STARTED) {
        return Prepared::Nothing;
    }
    if !node::runs_scripts(mem, mem.get(r).owner()) {
        passes(store, mem, r);
        return Prepared::Nothing;
    }
    let is_async = of(mem, "async").is_some();
    if by_parser && !is_async {
        mem.edit(r).set_flag(node_flag::NOT_ASYNC, false);
    }
    let src = source_of(store, mem, r);
    let Ok(mut source) = child_text(store, mem, r) else {
        return Prepared::Nothing;
    };
    match by {
        Prepares::Page
            if is_open(interpreter, mem, r, source) || empty_address(store, mem, r).is_some() =>
        {
            return Prepared::Runs(source, Value::FALSE);
        }
        Prepares::Judged(text) => source = text,
        Prepares::Page | Prepares::Parser => {}
    }
    if src.is_none() && text::len(store, mem, source) == 0 {
        return Prepared::Nothing;
    }
    let kind = sort_of(store, mem, r);
    let is_classic = kind == Sort::Classic;
    if kind == Sort::None {
        if by_parser {
            node::set_script_text(mem, r, source);
        }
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
    let is_told = is_classic || is_module || kind == Sort::ImportMap;
    if src.is_none() && is_told {
        let of = (r, by_parser);
        if security_policy::blocks_inline(interpreter, mem, of, Inline::Script, source) {
            return Prepared::Nothing;
        }
    }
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
    } else if !node::is_html_document(mem, mem.get(r).owner()) {
        // Blink's XMLDocumentParserRs has no list for the end of the document: Chrome 159 runs a classic script with `defer` in its place,
        // and a module that is not async never.
        match is_module {
            true => return Prepared::Nothing,
            false => Use::Blocks,
        }
    } else if defers || is_module {
        Use::Deferred
    } else {
        Use::Blocks
    };
    let Some(src) = src else {
        if by_parser {
            store.put_inline(&text::whole(store, mem, source).to_string());
        }
        if is_module {
            let how = how_of_module(interpreter, mem, r);
            let request = stands_for(interpreter, mem, (purpose, by_parser), r, Value::HOLE, how);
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
        load_module(interpreter, mem, (purpose, by_parser), r, src);
        return Prepared::Nothing;
    }
    match ask(interpreter, mem, (purpose, by_parser), r, src) {
        Some(request) if purpose == Use::Blocks => Prepared::Blocks(request),
        _ => Prepared::Nothing,
    }
}

/// Where the script of an element is, if it is elsewhere. The attribute of an SVG script is `href`, with or without its namespace.
pub fn source_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let of = |name| attributes::get(mem, r, name);
    if mem.get(r).name().space() != renderer_dom::Space::Svg {
        return of(QName::plain(Name::SRC));
    }
    let href = store.name("href");
    let old = || Some(attributes::linked(store, mem, r)?.1);
    of(QName::plain(href)).or_else(old)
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
    // An SVG script has no such attribute, and nothing is stripped from it as from a `type`.
    let language = || {
        let is_html = mem.get(r).name().space() == renderer_dom::Space::Html;
        let language = of("language").filter(|_| is_html);
        let language = language.map(|v| text::whole(store, mem, v).to_string());
        let language = language.filter(|language| !language.is_empty());
        language.map(|language| language.to_ascii_lowercase())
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
        kind if mime_sniff::javascript_essence(kind) => Sort::Classic,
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
    purpose: (Use, bool),
    element: Ref<Node>,
    src: Value,
) {
    let document = mem.get(element).owner();
    let Resolved::Is(address) = address::resolve(interpreter, mem, document, src) else {
        return fail(interpreter, mem, element);
    };
    let how = how_of_module(interpreter, mem, element);
    let request = stands_for(interpreter, mem, purpose, element, address, how);
    let integrity = attribute_of(interpreter, mem, element, "integrity");
    module::load_for(interpreter, mem, address, how, integrity, request);
}

/// The attribute `referrerpolicy` of an element, or an empty text. The document of a picture asks for that itself.
pub fn policy_attribute(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> Value {
    let given = element.some().filter(|of| mem.get(*of).is_a(Kind::Element));
    let given = given.and_then(|of| attribute_of(interpreter, mem, of, "referrerpolicy"));
    given.unwrap_or(Value::name(Name::EMPTY.0))
}

/// How a module script of the element is asked for: HTML §2.5.4 "CORS settings attribute credentials mode".
fn how_of_module(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> How {
    let crossorigin = attribute_of(interpreter, mem, element, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    How::of_element(Some(crossorigin.as_deref().unwrap_or("")))
}

/// A request that is not sent, for a module script to wait among the others: its answer is what became of the graph. An inline one
/// has no address.
fn stands_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (purpose, by_parser): (Use, bool),
    element: Ref<Node>,
    address: Value,
    how: How,
) -> Ref<Request> {
    let r = Request::new(interpreter, mem, address, how);
    let nonce = security_policy::nonce_of(interpreter, mem, element);
    let new = mem.edit(r);
    new.set_purpose(purpose);
    (new.nonce, new.is_parsers) = (nonce.unwrap_or(Value::HOLE), by_parser.into());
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

/// Asks for what an element names, or tells it that the address is none. `by_parser`: its parser asks for its script.
pub fn ask(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (purpose, by_parser): (Use, bool),
    element: Ref<Node>,
    address: Value,
) -> Option<Ref<Request>> {
    let crossorigin = attribute_of(interpreter, mem, element, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    let how = How::of_element(crossorigin.as_deref());
    let Some(r) = request::of_element(interpreter, mem, purpose, element, address, how) else {
        fail(interpreter, mem, element);
        return None;
    };
    mem.edit(r).is_parsers = by_parser.into();
    request::ask(interpreter, mem, r);
    waits(interpreter, mem, purpose, r);
    Some(r)
}

/// Puts a request where the page waits for its kind.
pub fn waits(interpreter: &Interpreter<'_>, mem: &mut Mem, purpose: Use, r: Ref<Request>) {
    let (all, me) = (tasks::of(interpreter, mem), request::value(r));
    let of = mem.edit(all);
    match purpose {
        Use::Async => of.scripts += 1,
        Use::Ordered => {
            of.scripts += 1;
            let ordered = std::mem::take(&mut of.ordered).push(mem, me);
            mem.edit(all).ordered = ordered;
        }
        Use::Deferred => {
            let deferred = std::mem::take(&mut of.deferred).push(mem, me);
            mem.edit(all).deferred = deferred;
        }
        Use::Image | Use::Backdrop | Use::Drawing => of.images += 1,
        _ => {}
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
            let ordered = *mem.get(all).ordered;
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
    let is_sheet = s.mem.get(r).purpose().is_style();
    // Of its sheet an element hears where it stands in a document alone, as Chrome 159 has it.
    let hears = !is_sheet || crate::tree::is_connected(s.mem, s.mem.get(r).element);
    if s.stage() == 0 && hears && image::is_content(s.interpreter, s.mem, r) {
        let of = s.mem.get(r);
        let (is_there, node) = (of.answer != Value::NULL, of.element);
        let is_good = is_there && (!is_sheet || imports::are_good(s.interpreter, s.mem, node));
        let element = Value::object(node);
        let kind = if is_good { "load" } else { "error" };
        let kind = Value::name(s.interpreter.store.name(kind).0);
        let fire = web(s.interpreter.store).fire;
        return s.run(fire, [element, kind], OWN, 1);
    }
    let (all, purpose) = (tasks::of(s.interpreter, s.mem), s.mem.get(r).purpose());
    let of = s.mem.edit(all);
    of.images -= u32::from(purpose == Use::Image);
    if purpose.is_style() {
        of.sheet_ends(purpose);
    }
    Next::Return(Value::UNDEFINED)
}

/// What the stack of an error says that an inline script's text was loaded as, as `Interpreter::root` takes it: the document's address and the
/// place there where its parser read the script, and nothing where a script wrote or made it.
///
/// Residual: an address that a path has as unknown is said as the visit has it. The next diff builds: `stack` as a text with the units of
/// that. Absence shows as: a page that writes its own stack, of which no attack by the address is sought.
pub fn shown(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Value {
    let place = node::text_place(mem, r);
    let is_written = place.is_none() && node::is_html_document(mem, mem.get(r).owner());
    if !mem.get(r).has(node_flag::NOT_ASYNC) || is_written {
        return Value::UNDEFINED;
    }
    let address = window::shown(interpreter, mem);
    let Some(place) = place else {
        return address;
    };
    let [line, column] = place.map(|of| Value::int(of as i32));
    let cells = List::default().extend(mem, [address, line, column]);
    Row::value(Row::of(mem, cells))
}

/// Trusted Types §3.8 "Prepare the script text" of the script in `A` with the text in `B`; then it is prepared again and does what comes of
/// that.
fn judges(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const JUDGED: i32 = 1;
    const TOLD: i32 = 2;
    let (r, store) = (s.object(A), s.interpreter.store);
    if s.stage() == 0
        && let Some(address) = empty_address(store, s.mem, r)
    {
        return history::tell_host(s, "script", address, GOT, TOLD);
    }
    if s.stage() != JUDGED {
        let source = s.frame[B];
        if text::len(store, s.mem, source) == 0
            && let Some(question) = nodes::emptiness(store, s.mem, source)
        {
            return Next::Ask(question);
        }
        if !is_open(s.interpreter, s.mem, r, source) {
            return s.give(GOT, source, JUDGED);
        }
        let sink = match s.mem.get(r).name().is_html() {
            true => "HTMLScriptElement text",
            false => "SVGScriptElement text",
        };
        return trusted_types::ask(s, source, trusted_types::Kind::Script, sink, GOT, JUDGED);
    }
    // The page's own code ran, which may have done more than judge it.
    if !may_start(s.mem, r) || !is_connected(s.mem, r) {
        return Next::Return(Value::UNDEFINED);
    }
    // In Chrome 159 one that is refused has no text, and what stands at its address runs all the same.
    let text = Some(s.frame[GOT]).filter(|v| text::is_text(*v));
    let text = text.unwrap_or(Value::name(Name::EMPTY.0));
    match prepare(s.interpreter, s.mem, r, Prepares::Judged(text)) {
        Prepared::Nothing => Next::Return(Value::UNDEFINED),
        Prepared::Runs(source, of) => {
            let given = [Value::object(r), source, of];
            s.run_last(web(store).execute, given)
        }
        Prepared::Blocks(_) => unreachable!("only a parser waits for a script"),
    }
}

/// "Execute the script element" in `A`: `B` is its text, or null where it could not be had, and `C` the request of a script from
/// outside, null for an import map, false for what `prepare` could not judge, or a hole. `D`: no script waits below, so the jobs run while
/// this one is still the current script.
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
    if s.at(C) == Value::FALSE {
        return judges(s);
    }
    let all = tasks::of(s.interpreter, s.mem);
    let is_module = module::parts(s.mem, s.at(B)).is_some();
    let is_map = s.at(C) == Value::NULL;
    let asked = Some(s.at(C)).filter(|me| !matches!(*me, Value::HOLE | Value::NULL));
    let asked = asked.map(|me| s.mem.get(request(me)));
    let outside = asked.filter(|asked| asked.address != Value::HOLE);
    let outside = outside.map(|asked| (asked.module, asked.address));
    let is_outside = outside.is_some();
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
        READ => {
            let (host, shown) = match outside {
                Some(outside) => outside,
                None => {
                    let element = s.object(A);
                    let host = module::inline(s.interpreter, s.mem, element);
                    (host, shown(s.interpreter, s.mem, element))
                }
            };
            match s.script_read(GOT, host, shown) {
                Ok(script) => {
                    s.catch_at(THREW);
                    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
                    s.call(Value::object(script), Value::object(global), &[], GOT, RAN)
                }
                Err(error) => s.run(web(s.interpreter.store).report, [error], GOT, RAN),
            }
        }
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
                return s.to(ENDED);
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
    if let Some(purpose) = purpose.filter(|purpose| purpose.is_style()) {
        of.sheet_ends(purpose);
    }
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

/// Trusted Types §4.1.2.2 "Update script trustedness algorithm" with what a member of a script element is given, whose new text it is.
fn set_text(s: &mut Step<'_, '_>) -> Next {
    let (r, given) = (s.object(B), s.given(0));
    node::set_script_text(s.mem, r, given);
    crate::node::set_text_content(s)
}

/// The members of a script element that do not reflect.
pub const SCRIPT: &[Built] = &[
    Built {
        name: "textContent",
        does: Act::Steps(2, crate::node::text_content),
        sets: Some(Act::Steps(0, set_text)),
    },
    Built {
        name: "innerText",
        does: Act::Steps(0, inner_text::read),
        sets: Some(Act::Steps(0, set_text)),
    },
    Built {
        name: "text",
        does: TEXT.does,
        sets: Some(Act::Steps(0, set_text)),
    },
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
    does("supports", |call| {
        let kind = call.text_of(0).map(|kind| kind.to_string());
        let known = ["classic", "importmap", "module", "speculationrules"];
        Ok(Value::boolean(
            kind.is_some_and(|kind| known.contains(&&*kind)),
        ))
    }),
];
