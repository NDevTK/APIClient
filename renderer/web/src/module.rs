//! HTML §8.1.4.2 Fetching scripts, of module scripts and what they import, and §8.1.6.7 JavaScript specification host hooks for
//! modules.
//!
//! Residual: a module of CSS or of another type is refused by its type. The diff that gives scripts a CSSStyleSheet makes one of it;
//! until then a page that imports a style sheet fails there.

use crate::address;
use crate::body;
use crate::headers::Headers;
use crate::import_map;
use crate::links;
use crate::member::web;
use crate::request::{self, How, Request, Use, request};
use crate::script;
use crate::security_policy;
use crate::stylesheet;
use crate::tasks;
use crate::url_record;
use crate::window;
use crate::worker;
use mime_sniff::MimeType;
use renderer_dom::node::{self, Node};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::builtins::promise::Reaction;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step, operands};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;

record! {
    /// §8.1.4.1 "module script", and of a "classic script" from outside what its `import()`s go by.
    pub struct Script = 65 {
        /// A `State`.
        state: u16,
        /// Whether its module was told which modules its requests came to.
        is_answered: u16,
        /// Of its "fetch options" the place of its "credentials mode", which the scripts have that it imports.
        credentials: u16,
        /// The request that brought it, or none for an inline one.
        request: Ref<Request>,
        /// Its "base URL", which for one from outside is the address it came from. Null for the `about:blank` of a classic script whose
        /// "muted errors" are true.
        address: Value,
        /// Its "referrer policy" as a text, and its "cryptographic nonce" or a hole.
        policy: Value,
        nonce: Value,
        /// 1 where its "parser metadata" is "parser-inserted".
        is_parsers: u32,
        /// The `Kind` that it was asked for as.
        kind: u32,
        /// The module of js, or a hole while there is none.
        module: Value,
        /// "Parse error", or a hole.
        error: Value,
        /// The scripts that it imports, by the places of its requests.
        requests: List<Value>,
        /// The graphs that wait for it.
        waits: List<Value>,
        /// The link elements that do: `modulepreload`.
        links: List<Value>,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum State {
    Fetching = 0,
    Ready,
    /// It did not come. The standard keeps the module map's null for good; Chrome 159 asks again for the next graph that has it.
    Failed,
}

record! {
    /// A module script with all that it imports, which somebody waits for.
    pub struct Graph = 64 {
        /// 1 once one of them did not come.
        has_failed: u16,
        /// Scripts of it that are being fetched.
        open: u32,
        root: Ref<Script>,
        /// The `Request` of a script element, or the promise of an `import()`.
        to: Value,
        /// The scripts that were reached, in that order.
        seen: Ref<Map>,
    }
}

fn value<T: ?Sized>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn script(v: Value) -> Ref<Script> {
    v.as_handle::<{ tag::STATE }, _>().expect("a module script")
}

fn is(mem: &Mem, r: Ref<Script>, state: State) -> bool {
    mem.get(r).state == state as u16
}

/// What a module is imported as: `import x from "x" with { type: "json" }`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Script,
    Json,
    Text,
    Css,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Script, Kind::Json, Kind::Text, Kind::Css];

    fn of(number: Value) -> Kind {
        Kind::ALL[number.as_int().expect("a kind's number") as usize]
    }
}

fn make(mem: &mut Mem, address: Value, options: Options) -> Ref<Script> {
    let (r, new) = mem.make::<Script>(0);
    (new.address, new.module, new.error) = (address, Value::HOLE, Value::HOLE);
    new.credentials = options.how.credentials.into();
    (new.policy, new.nonce) = (options.policy, options.nonce);
    new.is_parsers = options.is_parsers.into();
    r
}

/// §8.1.4.1 "script fetch options", and the request of the script that names the one that is fetched, or none.
#[derive(Clone, Copy)]
pub struct Options {
    pub how: How,
    pub policy: Value,
    pub by: Ref<Request>,
    /// Whether what names it has no referrer to say.
    pub is_unnamed: bool,
    /// A hole for none.
    pub nonce: Value,
    pub is_parsers: bool,
}

impl Options {
    /// Those of a script that no other one names.
    pub fn of(how: How, policy: Value) -> Options {
        Options {
            how,
            policy,
            by: Ref::NONE,
            is_unnamed: false,
            nonce: Value::HOLE,
            is_parsers: false,
        }
    }

    /// The same with what the request of the script element says for a policy.
    fn with(self, mem: &Mem, r: Ref<Request>) -> Options {
        let of = mem.get(r);
        Options {
            nonce: of.nonce,
            is_parsers: of.is_parsers != 0,
            ..self
        }
    }

    /// §8.1.4.2 "descendant script fetch options" of what a script imports.
    fn below(mem: &Mem, r: Ref<Script>) -> Options {
        let of = mem.get(r);
        let how = How {
            credentials: of.credentials as u8,
            ..How::FETCH
        };
        Options {
            how,
            policy: of.policy,
            by: match of.address {
                Value::NULL => Ref::NONE,
                _ => of.request,
            },
            is_unnamed: of.address == Value::NULL,
            nonce: of.nonce,
            is_parsers: of.is_parsers != 0,
        }
    }
}

/// "Create a classic script" for the reply to `r`, as far as its `import()`s go by it: its [[HostDefined]].
///
/// Residual. Not covered: Chrome 159 lets the `Referrer-Policy` of a classic script's reply have no part in this, and here one that has the
/// attribute `crossorigin` is none that the zone can tell from a module script, whose reply does state that. The next diff builds: which of both
/// `Asked::by` names. Absence shows as: a `Referer` cut by such a header on what a classic script with `crossorigin` imports.
pub fn classic(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    reply: Ref<body::Response>,
) -> Value {
    let of = mem.get(r);
    let (mut how, element, policy, asked) = (of.how(), of.element, of.policy, of.address);
    if how.mode == How::NO_CORS {
        how.credentials = How::SAME_ORIGIN;
    }
    let policy = match policy {
        Value::HOLE => script::policy_attribute(interpreter, mem, element),
        stated => stated,
    };
    let address = match body::is_opaque(mem, reply) {
        true => Value::NULL,
        false => body::shown_address(interpreter.store, mem, reply, asked),
    };
    let options = Options {
        nonce: mem.get(r).nonce,
        ..Options::of(how, policy)
    };
    let made = make(mem, address, options);
    let new = mem.edit(made);
    (new.state, new.request) = (State::Ready as u16, r);
    value(made)
}

/// The "module map" of the document or the worker that runs.
fn map_of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Map> {
    let all = tasks::of(interpreter, mem);
    if let Some(map) = mem.get(all).modules.some() {
        return map;
    }
    let map = Map::new(mem);
    mem.edit(all).modules = map;
    map
}

/// The script of an address in the module map, which asks for it if nobody did. `integrity`: what an element says of it; else the
/// import map does.
fn load(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Value,
    kind: Kind,
    options: Options,
    integrity: Option<Value>,
) -> Ref<Script> {
    let store: &Store = interpreter.store;
    let map = map_of(interpreter, mem);
    let name = text::whole(store, mem, address);
    let key = match kind {
        Kind::Script => store.intern(name),
        Kind::Json => store.name(&format!("json {name}")),
        Kind::Text => store.name(&format!("text {name}")),
        Kind::Css => store.name(&format!("css {name}")),
    };
    let key = Value::name(key.0);
    if let Some(known) = Map::get(store, mem, map, key) {
        return script(known.value);
    }
    let r = make(mem, address, options);
    Map::add(store, mem, map, key, value(r), Value::HOLE);
    mem.edit(r).kind = kind as u32;
    let integrity = integrity.unwrap_or_else(|| import_map::integrity(interpreter, mem, address));
    fetch(interpreter, mem, r, options, integrity);
    r
}

/// Asks for a script.
fn fetch(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Script>,
    options: Options,
    integrity: Value,
) {
    let address = mem.get(r).address;
    let purpose = match Kind::ALL[mem.get(r).kind as usize] {
        Kind::Script => Use::Module,
        Kind::Json => Use::JsonModule,
        Kind::Text => Use::TextModule,
        Kind::Css => Use::StyleModule,
    };
    let request = Request::new(interpreter, mem, address, options.how);
    let of = mem.edit(request);
    of.set_purpose(purpose);
    of.module = value(r);
    of.integrity = integrity;
    (of.by, of.policy) = (options.by, options.policy);
    if options.is_unnamed {
        of.referrer = Value::name(Name::EMPTY.0);
    }
    (of.nonce, of.is_parsers) = (options.nonce, options.is_parsers.into());
    mem.edit(r).request = request;
    worker::asks_for(interpreter, mem, request);
    request::ask(interpreter, mem, request);
}

/// Asks once more for one that did not come, as it was asked for then.
fn fetch_again(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Script>) {
    let of = mem.get(r);
    let before = mem.get(of.request);
    let options = Options {
        how: before.how(),
        by: before.by,
        is_unnamed: before.referrer == Value::name(Name::EMPTY.0),
        ..Options::below(mem, r)
    };
    let integrity = before.integrity;
    mem.edit(r).state = State::Fetching as u16;
    fetch(interpreter, mem, r, options, integrity);
}

/// HTML §8.1.4.2 "fetch a modulepreload module script graph", of the script alone, for a link element.
pub fn preload(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Value,
    wanted: links::Wanted,
    [integrity, nonce]: [Option<Value>; 2],
    link: Ref<Node>,
) {
    let kind = match wanted.purpose {
        Use::JsonModule => Kind::Json,
        Use::StyleModule => Kind::Css,
        _ => Kind::Script,
    };
    let policy = script::policy_attribute(interpreter, mem, link);
    let nonce = nonce.unwrap_or(Value::HOLE);
    let options = Options {
        nonce,
        ..Options::of(wanted.how, policy)
    };
    let r = load(interpreter, mem, address, kind, options, integrity);
    if is(mem, r, State::Ready) {
        return links::tell(interpreter, mem, link, true);
    }
    if is(mem, r, State::Failed) {
        fetch_again(interpreter, mem, r);
    }
    let links = std::mem::take(&mut mem.edit(r).links).push(mem, Value::object(link));
    mem.edit(r).links = links;
}

/// The request of a module was answered.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    let of = mem.get(r);
    let kind = match of.purpose() {
        Use::JsonModule => Kind::Json,
        Use::TextModule => Kind::Text,
        Use::StyleModule => Kind::Css,
        _ => Kind::Script,
    };
    let (module, asked) = (of.module, of.address);
    let what = match answer {
        Value::NULL => Value::NULL,
        reply => {
            let address = body::shown_address(interpreter.store, mem, body::of(reply), asked);
            mem.edit(script(module)).address = address;
            text_of(interpreter, mem, reply, kind)
        }
    };
    let arrived = web(interpreter.store).arrived;
    let given = [module, what, Value::int(kind as i32)];
    tasks::queue(interpreter, mem, arrived, given);
}

/// "Fetch a single module script", steps 13.1 to 13.7: the text of what came, or null for what is no such module.
pub fn text_of(interpreter: &Interpreter<'_>, mem: &mut Mem, reply: Value, wanted: Kind) -> Value {
    let (store, reply) = (interpreter.store, body::of(reply));
    let kind = Headers::get(store, mem, body::headers(mem, reply), "content-type");
    let kind = kind.map_or(String::new(), |kind| {
        text::whole(store, mem, kind).to_string()
    });
    // MIME Sniffing §4.6 MIME type groups, "JSON MIME type".
    let is_json = MimeType::parse(&kind).is_some_and(|kind| {
        kind.subtype.ends_with("+json")
            || matches!(&kind.essence()[..], "application/json" | "text/json")
    });
    let kind = kind.to_ascii_lowercase();
    let kind = kind
        .split(';')
        .next()
        .expect("a first part")
        .trim()
        .to_owned();
    let fits = match wanted {
        Kind::Script => mime_sniff::javascript_essence(&kind),
        Kind::Json => is_json,
        Kind::Text => true,
        Kind::Css => kind == "text/css",
    };
    if fits && body::is_taken(mem, reply) {
        // "UTF-8 decode", whatever its type says.
        body::decoded(store, mem, body::parts(mem, reply).2)
    } else {
        Value::NULL
    }
}

/// What a script element is given in the place of a text: the module and a hole, or a hole and the error of a graph that has one.
pub fn parts(mem: &Mem, given: Value) -> Option<[Value; 2]> {
    let row = given.as_handle::<{ tag::STATE }, Row>()?;
    let cells = *mem.get(row).cells;
    Some([0, 1].map(|i| cells.get(mem, i).expect("both parts")))
}

/// "Fetch an external module script graph", for the script element whose request `to` is.
pub fn load_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Value,
    how: How,
    integrity: Option<Value>,
    to: Ref<Request>,
) {
    let policy = script::policy_attribute(interpreter, mem, mem.get(to).element);
    let options = Options::of(how, policy).with(mem, to);
    let root = load(interpreter, mem, address, Kind::Script, options, integrity);
    let graph = begin(interpreter, mem, root, request::value(to));
    if let Some(done) = done(interpreter, mem, graph) {
        deliver(interpreter, mem, graph, done);
    }
}

/// "Fetch a module worker script graph" behind the fetch of its first script, whose text this is, in the realm of the worker: `worker::loaded`
/// has what comes of it. `to`: the worker's request.
pub fn load_worker(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Value,
    source: Value,
    to: Ref<Request>,
) {
    let store: &Store = interpreter.store;
    let empty = Value::name(Name::EMPTY.0);
    let root = make(mem, address, Options::of(mem.get(to).how(), empty));
    mem.edit(root).request = to;
    let key = store.intern(text::whole(store, mem, mem.get(to).address));
    let map = map_of(interpreter, mem);
    Map::add(
        store,
        mem,
        map,
        Value::name(key.0),
        value(root),
        Value::HOLE,
    );
    begin(interpreter, mem, root, request::value(to));
    let given = [value(root), source, Value::int(Kind::Script as i32)];
    tasks::queue(interpreter, mem, web(store).arrived, given);
}

/// "Fetch an inline module script graph".
pub fn load_text(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    source: Value,
    to: Ref<Request>,
) {
    let document = window::document(interpreter, mem);
    let base = address::base_of(interpreter, mem, document);
    let policy = script::policy_attribute(interpreter, mem, mem.get(to).element);
    let options = Options::of(mem.get(to).how(), policy).with(mem, to);
    let root = make(mem, base, options);
    begin(interpreter, mem, root, request::value(to));
    let arrived = web(interpreter.store).arrived;
    let element = mem.get(to).element;
    let shown = match node::text_place(mem, element) {
        Some(_) => script::shown(interpreter, mem, element),
        None => Value::HOLE,
    };
    tasks::queue(
        interpreter,
        mem,
        arrived,
        [value(root), source, Value::int(Kind::Script as i32), shown],
    );
}

fn begin(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    root: Ref<Script>,
    to: Value,
) -> Ref<Graph> {
    let seen = Map::new(mem);
    let (r, new) = mem.make::<Graph>(0);
    (new.root, new.to, new.seen) = (root, to, seen);
    visit(interpreter, mem, r, root);
    r
}

/// Reaches a script and what it imports, as far as that is there.
fn visit(interpreter: &mut Interpreter<'_>, mem: &mut Mem, graph: Ref<Graph>, from: Ref<Script>) {
    let mut left = vec![from];
    while let Some(at) = left.pop() {
        let seen = mem.get(graph).seen;
        if Map::find(None, mem, seen, value(at)).is_some() {
            continue;
        }
        Map::add(None, mem, seen, value(at), Value::HOLE, Value::HOLE);
        if is(mem, at, State::Failed) {
            fetch_again(interpreter, mem, at);
        }
        if is(mem, at, State::Fetching) {
            let waits = std::mem::take(&mut mem.edit(at).waits).push(mem, value(graph));
            mem.edit(at).waits = waits;
            mem.edit(graph).open += 1;
        }
        let requests = *mem.get(at).requests;
        let requests = (0..requests.len())
            .rev()
            .filter_map(|i| requests.get(mem, i));
        left.extend(requests.map(script));
    }
}

/// What came of a graph.
enum Done {
    Module(Value),
    Error(Value),
    Failed,
}

/// What came of the graph, or none as long as it waits.
fn done(interpreter: &Interpreter<'_>, mem: &mut Mem, graph: Ref<Graph>) -> Option<Done> {
    let of = mem.get(graph);
    if of.open > 0 {
        return None;
    }
    if of.has_failed != 0 {
        return Some(Done::Failed);
    }
    let (root, seen) = (of.root, of.seen);
    let all: Vec<_> = (0..mem.get(seen).end())
        .filter_map(|i| Map::entry(mem, seen, i))
        .map(|entry| script(entry.key))
        .collect();
    // Service Workers §"Update", "perform the fetch hook": a worker that is an async module is none.
    let waits = |of: &Ref<Script>| interpreter.awaits(mem, mem.get(*of).module);
    if worker::is_service(mem, interpreter.realm) && all.iter().any(waits) {
        return Some(Done::Failed);
    }
    let errors = all.iter().map(|of| mem.get(*of).error);
    if let Some(error) = errors.into_iter().find(|error| *error != Value::HOLE) {
        return Some(Done::Error(error));
    }
    for at in all {
        if mem.get(at).is_answered != 0 {
            continue;
        }
        let of = mem.edit(at);
        of.is_answered = 1;
        let (module, requests) = (of.module, *of.requests);
        for i in 0..requests.len() {
            let with = script(requests.get(mem, i).expect("inside the list"));
            let with = mem.get(with).module;
            interpreter.answer_request(mem, module, i, with);
        }
    }
    Some(Done::Module(mem.get(root).module))
}

/// Gives who waits for the graph what came of it: a script element at its turn, an `import()` in a task.
fn deliver(interpreter: &mut Interpreter<'_>, mem: &mut Mem, graph: Ref<Graph>, done: Done) {
    let to = mem.get(graph).to;
    if to.as_object().is_some() {
        let given = import_ends(interpreter, mem, graph, done);
        tasks::queue(interpreter, mem, Machine::EndImport, given);
        return;
    }
    let answer = match done {
        Done::Failed => Value::NULL,
        Done::Module(module) => row(mem, [module, Value::HOLE]),
        Done::Error(error) => row(mem, [Value::HOLE, error]),
    };
    let to = request(to);
    mem.edit(to).answer = answer;
    match mem.get(to).purpose() {
        Use::Worker => worker::loaded(interpreter, mem, to),
        _ => script::answered(interpreter, mem, request::value(to)),
    }
}

fn row(mem: &mut Mem, cells: [Value; 2]) -> Value {
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// The operands of `Machine::EndImport`.
fn import_ends(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    graph: Ref<Graph>,
    done: Done,
) -> [Value; 3] {
    let of = mem.get(graph);
    let (promise, root) = (of.to, of.root);
    match done {
        Done::Module(module) => [promise, module, Value::HOLE],
        Done::Error(error) => [promise, Value::HOLE, error],
        Done::Failed => {
            let address = text::whole(interpreter.store, mem, mem.get(root).address);
            let why = format!("Failed to fetch dynamically imported module: {address}");
            [promise, Value::HOLE, interpreter.type_error(mem, &why)]
        }
    }
}

/// "Module type from module request", or the message for one that is not loaded.
fn kind_of(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    attributes: &[(Value, Value)],
) -> Result<Kind, String> {
    let store = interpreter.store;
    let is_of_a_worker = worker::of_realm(mem, interpreter.realm).is_some();
    let mut kind = Kind::Script;
    for (key, said) in attributes {
        let [key, said] = [key, said].map(|v| text::whole(store, mem, *v).to_string());
        if key != "type" {
            return Err(format!("Invalid attribute key \"{key}\"."));
        }
        kind = match &said[..] {
            "json" => Kind::Json,
            "text" => Kind::Text,
            "css" if !is_of_a_worker => Kind::Css,
            _ => return Err(format!("\"{said}\" is not a valid module type.")),
        };
    }
    Ok(kind)
}

/// The task of a module script whose text is in `B`, or null where it did not come; `C`: its `Kind`. "Create a JavaScript
/// module script" or "create a JSON module script", and the scripts that it imports are fetched.
pub fn arrived(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const READ: i32 = 1;
    const PARSED: i32 = 2;
    const THREW: i32 = 3;
    const MADE: i32 = 4;
    let me = script(s.at(A));
    match s.stage() {
        0 if s.at(B) == Value::NULL => {
            s.mem.edit(me).state = State::Failed as u16;
            s.to(MADE)
        }
        0 if Kind::of(s.at(C)) == Kind::Text => s.give(GOT, s.at(B), PARSED),
        // §8.1.4.4 "create a CSS module script", whose sheet Chrome 159 has the addresses of its own file for.
        0 if Kind::of(s.at(C)) == Kind::Css => {
            let address = s.mem.get(me).address;
            let shown = Some(s.at(D)).filter(|shown| *shown != Value::HOLE);
            let sheet =
                stylesheet::of_module(s.interpreter, s.mem, s.at(B), shown.unwrap_or(address));
            s.give(GOT, Value::object(sheet), PARSED)
        }
        0 if Kind::of(s.at(C)) == Kind::Json => {
            s.catch_at(THREW);
            s.run(Machine::ReadJson, [s.at(B)], GOT, PARSED)
        }
        0 => s.read_module(s.at(B), GOT, READ),
        READ => {
            let address = s.mem.get(me).address;
            let shown = match s.at(D) {
                Value::HOLE => address,
                shown => shown,
            };
            match s.module_read(GOT, value(me), shown) {
                Err(error) => s.mem.edit(me).error = error,
                Ok(code) => {
                    let module = s.interpreter.new_module(s.mem, code, address, value(me));
                    s.interpreter.show_module(s.mem, module, shown);
                    s.mem.edit(me).module = module;
                    if let Err(why) = imports(s.interpreter, s.mem, me) {
                        let error = s.interpreter.type_error(s.mem, &why);
                        let of = s.mem.edit(me);
                        (of.error, of.requests) = (error, List::default());
                    }
                }
            }
            s.to(MADE)
        }
        PARSED => {
            s.catch_no_more();
            let module = s.interpreter.new_value_module(s.mem, s.at(GOT));
            let of = s.mem.edit(me);
            (of.module, of.is_answered) = (module, 1);
            s.to(MADE)
        }
        THREW => {
            let error = s.caught();
            s.catch_no_more();
            s.mem.edit(me).error = error;
            s.to(MADE)
        }
        _ => {
            let of = s.mem.edit(me);
            if of.state == State::Fetching as u16 {
                of.state = State::Ready as u16;
            }
            let (waits, requests) = (std::mem::take(&mut of.waits), *of.requests);
            let (hear, is_there) = (
                std::mem::take(&mut of.links),
                of.state == State::Ready as u16,
            );
            links::tell_all(s.interpreter, s.mem, hear, is_there);
            for graph in (0..waits.len())
                .filter_map(|i| waits.get(s.mem, i))
                .collect::<Vec<_>>()
            {
                let graph = graph.as_handle::<{ tag::STATE }, Graph>().expect("a graph");
                let of = s.mem.edit(graph);
                of.open -= 1;
                of.has_failed |= u16::from(!is_there);
                for i in 0..requests.len() {
                    let next = script(requests.get(s.mem, i).expect("inside the list"));
                    visit(s.interpreter, s.mem, graph, next);
                }
                if let Some(done) = done(s.interpreter, s.mem, graph) {
                    deliver(s.interpreter, s.mem, graph, done);
                }
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Whether the [[HostDefined]] of a text is that of a classic script whose "muted errors" are true.
pub fn is_muted(mem: &Mem, host: Value) -> bool {
    host.tag() == tag::STATE && mem.get(script(host)).address == Value::NULL
}

/// Loads what a module asks for, or gives the message of the first request that names nothing.
fn imports(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    me: Ref<Script>,
) -> Result<(), String> {
    let (base, module) = (mem.get(me).address, mem.get(me).module);
    let mut all = Vec::new();
    for request in interpreter.requests_of(mem, module) {
        let attributes = request.attributes.iter();
        let attributes: Vec<_> = attributes
            .map(|(key, said)| (Value::name(key.0), Value::name(said.0)))
            .collect();
        let kind = kind_of(interpreter, mem, &attributes)?;
        let specifier = Value::name(request.specifier.0);
        let address = import_map::resolve(interpreter, mem, base, specifier);
        let refused =
            |why: String| import_map::not_resolved(interpreter.store, mem, specifier, &why);
        all.push((address.map_err(refused)?, kind));
    }
    let options = Options::below(mem, me);
    for (address, kind) in all {
        let next = load(interpreter, mem, address, kind, options, None);
        let requests = std::mem::take(&mut mem.edit(me).requests).push(mem, value(next));
        mem.edit(me).requests = requests;
    }
    Ok(())
}

/// The [[HostDefined]] of an inline classic script: its nonce and its referrer policy are those of its `import()`s. Undefined where it has none.
pub fn inline(interpreter: &mut Interpreter<'_>, mem: &mut Mem, element: Ref<Node>) -> Value {
    let nonce = security_policy::nonce_of(interpreter, mem, element);
    let policy = script::policy_attribute(interpreter, mem, element);
    if nonce.is_none() && text::len(interpreter.store, mem, policy) == 0 {
        return Value::UNDEFINED;
    }
    let document = window::document(interpreter, mem);
    let base = address::base_of(interpreter, mem, document);
    let options = Options {
        nonce: nonce.unwrap_or(Value::HOLE),
        ..Options::of(How::FETCH, policy)
    };
    let made = make(mem, base, options);
    mem.edit(made).state = State::Ready as u16;
    value(made)
}

/// Begins the next `import()` of the path. What ends it at once, the operands of `Machine::EndImport`, where nothing is to be
/// fetched for it, or nothing where it waits.
pub fn next_import(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Option<Option<[Value; 3]>> {
    let wanted = interpreter.take_import(mem, interpreter.path)?;
    let store: &Store = interpreter.store;
    if worker::is_service(mem, interpreter.realm) {
        let why = "import() is disallowed on ServiceWorkerGlobalScope by the HTML specification. See https://github.com/w3c/ServiceWorker/issues/1356.";
        let error = interpreter.type_error(mem, why);
        return Some(Some([wanted.promise, Value::HOLE, error]));
    }
    let attributes = wanted.attributes.as_chunks::<2>().0;
    let attributes: Vec<_> = attributes.iter().map(|pair| (pair[0], pair[1])).collect();
    let empty = Value::name(Name::EMPTY.0);
    let mut options = Options::of(How::FETCH, empty);
    let base = match wanted.host {
        Value::UNDEFINED | Value::NULL => {
            // Chrome 159 says no referrer for the text of a timer, which no script evaluates.
            options.is_unnamed = wanted.host == Value::NULL;
            let document = window::document(interpreter, mem);
            address::base_of(interpreter, mem, document)
        }
        host => {
            let by = script(host);
            options = Options {
                is_parsers: false,
                ..Options::below(mem, by)
            };
            mem.get(by).address
        }
    };
    let is_muted = base == Value::NULL;
    let base = match is_muted {
        true => Value::name(store.name("about:blank").0),
        false => base,
    };
    // Chrome 159 says less of a specifier here than where a module names it.
    let kind = kind_of(interpreter, mem, &attributes);
    let specifier = url_record::text_of(store, mem, wanted.specifier);
    let said = text::whole(store, mem, specifier).to_string();
    let short = |_| {
        let why = match is_muted {
            true => {
                ". The base URL is about:blank because import() is called from a CORS-cross-origin script."
            }
            false => "",
        };
        format!("Failed to resolve module specifier '{said}'{why}")
    };
    let found = kind.and_then(|kind| {
        let address = import_map::resolve(interpreter, mem, base, specifier);
        Ok((address.map_err(short)?, kind))
    });
    let (address, kind) = match found {
        Ok(found) => found,
        Err(why) => {
            let error = interpreter.type_error(mem, &why);
            return Some(Some([wanted.promise, Value::HOLE, error]));
        }
    };
    let root = load(interpreter, mem, address, kind, options, None);
    let graph = begin(interpreter, mem, root, wanted.promise);
    let done = done(interpreter, mem, graph);
    Some(done.map(|done| import_ends(interpreter, mem, graph, done)))
}

/// §8.1.4.4 "run a module script": what `load_for` gave a script element, in `A`. The rejection of its evaluation is reported.
pub fn run(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const RAN: i32 = 1;
    let [module, error] = parts(s.mem, s.at(A)).expect("what a graph came to");
    match s.stage() {
        0 if module == Value::HOLE => Next::Throw(error),
        0 => s.run(Machine::RunModule, [module], GOT, RAN),
        _ => {
            let rejects = web(s.interpreter.store).rejects;
            let rejected = s.interpreter.native(s.mem, rejects, Value::HOLE);
            let then = Value::int(Reaction::Then as i32);
            let reaction = [then, Value::UNDEFINED, Value::HOLE, Value::object(rejected)];
            s.interpreter.react(s.mem, s.at(GOT), &reaction);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// The function that reports what a module's evaluation came to.
pub fn rejects(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    worker::is_thrown(call.interpreter, call.mem);
    let report = web(call.interpreter.store).report;
    Err(Stop::Run(report, operands([call.argument(0)])))
}
