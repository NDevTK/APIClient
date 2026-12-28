//! SVG 2 §5.6 The use element: the files that those of a page name, as a sprite sheet of icons. Each is asked for as Blink's SVGUseElement and
//! SVGResourceDocumentContent ask, and its elements stand in a document of its own, which no window shows and whose scripts do not run.
//!
//! Residual. Not covered: what a style names in another file, as `filter: url(a.svg#b)`, and a file that one names in turn. The
//! next diffs build: the first as `shown` asks for images, and the other with it. Absence shows as: a shape that has no filter.

use crate::address::{self, Resolved};
use crate::body;
use crate::member::{thread, web};
use crate::request::{self, How, Request, Use};
use crate::tree::is_connected;
use crate::{headers::Headers, platform, script, tasks, window};
use mime_sniff::MimeType;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_html::encoding::Kind as Coded;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, tag};
use renderer_js::property::{self, Key};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

record! {
    /// A file that was asked for.
    pub struct File = 151 {
        gap: u16,
        /// Whether another element that names it later has it without asking again: Fetch §4.6 HTTP-network-or-cache fetch, as far as its headers say.
        is_fresh: u32,
        /// Its document, a hole until the answer is there, and null for none.
        document: Value,
        /// The elements that are to hear of it.
        waits: List<Value>,
    }
}

fn value(file: Ref<File>) -> Value {
    Value::handle::<{ tag::STATE }, _>(file)
}

fn file(v: Value) -> Option<Ref<File>> {
    v.as_handle::<{ tag::STATE }, File>()
}

pub fn is_one(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).is_a(Kind::Element) && mem.get(r).name() == QName::svg(store.name("use"))
}

/// Those that were asked for by their addresses without fragments.
fn listed(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Map> {
    let site = window::site(interpreter, mem);
    if let Some(all) = mem.get(site).drawings.some() {
        return all;
    }
    let new = Map::new(mem);
    mem.edit(site).drawings = new;
    new
}

/// The documents of the files that came, whose own rules their elements go by.
pub fn documents(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Node>> {
    let Some(all) = mem.get(window::site(interpreter, mem)).drawings.some() else {
        return Vec::new();
    };
    let entries = (0..mem.get(all).end()).filter_map(|at| Map::entry(mem, all, at));
    let documents = entries.filter_map(|entry| Some(mem.get(file(entry.value)?).document));
    let documents = documents.filter(|document| document.as_object().is_some());
    documents.map(node::of_value).collect()
}

/// An attribute of the element changed.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let store = interpreter.store;
    let is_named = name == QName::plain(store.name("href")) || name.is_link(store);
    if is_named && is_one(interpreter.store, mem, r) {
        update(interpreter, mem, r);
    }
}

/// The element names something, or something else than before: SVGUseElement::UpdateTargetReference. One that is in no document asks as well.
pub fn update(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let (store, key) = (interpreter.store, thread(interpreter).drawing);
    let document = window::document(interpreter, mem);
    let named = script::source_of(store, mem, r).filter(|_| mem.get(r).owner() == document);
    let is_own = |named: &Value| text::whole(store, mem, *named).to_string().starts_with('#');
    let to = named.filter(|named| !is_own(named));
    let to = match to.map(|to| address::resolve(interpreter, mem, document, to)) {
        Some(Resolved::Is(to)) => Some(body::without_fragment(store, mem, to)),
        _ => None,
    };
    let own = node::address(mem, document);
    let own = body::without_fragment(store, mem, own);
    let whole = |mem: &Mem, v| text::whole(store, mem, v).to_string();
    let to = to.map(|to| whole(mem, to)).filter(|to| !to.is_empty());
    let was = property::kept(store, mem, r, key);
    let new = match to {
        Some(to) if to == whole(mem, own) => Some(Value::object(document)),
        to => to.and_then(|to| named_file(interpreter, mem, r, &to).map(value)),
    };
    if was == new {
        return;
    }
    if let Some(was) = was.and_then(file) {
        let others = mem.get(was).waits.iter(mem);
        let others: Vec<Value> = others.filter(|of| *of != Value::object(r)).collect();
        let others = List::default().extend(mem, others);
        mem.edit(was).waits = others;
    }
    match new {
        Some(new) => platform::keep(interpreter, mem, r, key, new),
        None => {
            interpreter.delete(mem, r, Key::Name(key));
        }
    }
    if let Some(new) = new.and_then(file) {
        let waits = std::mem::take(&mut mem.edit(new).waits).push(mem, Value::object(r));
        mem.edit(new).waits = waits;
        if mem.get(new).document != Value::HOLE {
            tell(interpreter, mem, new);
        }
    }
    Changes::note(mem, r);
}

/// The file of an address, which is asked for unless it is under way, or there and as good as new.
fn named_file(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    to: &str,
) -> Option<Ref<File>> {
    let store: &Store = interpreter.store;
    let all = listed(interpreter, mem);
    let key = Value::name(store.name(to).0);
    let known = Map::get(store, mem, all, key).and_then(|entry| file(entry.value));
    if let Some(known) = known {
        let of = mem.get(known);
        // As in Chrome 159 none is asked for twice before the document is loaded.
        let is_early = of.document != Value::NULL && !tasks::is_loaded(interpreter, mem);
        if of.document == Value::HOLE || of.is_fresh != 0 || is_early {
            return Some(known);
        }
    }
    let (new, of) = mem.make::<File>(0);
    (of.document, of.waits) = (Value::HOLE, List::default());
    match Map::find(store, mem, all, key) {
        Some(at) => Map::set(mem, all, at, value(new), Value::HOLE),
        None => {
            Map::add(store, mem, all, key, value(new), Value::HOLE);
        }
    }
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let own = window::origin(interpreter, mem);
    let own = text::whole(store, mem, own).to_string();
    let is_same = Url::parse(to, None).zip(Url::parse(&own, None));
    let is_same = is_same.is_some_and(|(to, own)| to.origin().is_same(&own.origin()));
    let address = text::of_str(mem, to);
    // Of a file of another origin, and of a `data:` address, there is an error and no request.
    let asked = is_same.then(|| request::ask_for(interpreter, mem, Use::Drawing, r, address, how));
    match asked.flatten() {
        Some(asked) => script::waits(interpreter, mem, Use::Drawing, asked),
        None => mem.edit(new).document = Value::NULL,
    }
    Some(new)
}

/// The request of a file was answered, with a reply or with null.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let drawn = web(interpreter.store).drawn;
    tasks::queue(interpreter, mem, drawn, [request::value(r)]);
}

/// The task of the answer to the request in `A`: its document is made, and those that wait for it hear.
pub fn drawn(s: &mut Step<'_, '_>) -> Next {
    /// The document.
    const MADE: usize = OWN;
    let store: &Store = s.interpreter.store;
    let r = request::request(s.at(A));
    let all = listed(s.interpreter, s.mem);
    let to = text::whole(store, s.mem, s.mem.get(r).address).to_string();
    let entry = Map::get(store, s.mem, all, Value::name(store.name(&to).0));
    let of = entry.and_then(|entry| file(entry.value));
    let of = of.expect("no other takes its place before it is answered");
    if s.stage() == 0 {
        let answer = s.mem.get(r).answer;
        let reply = (answer != Value::NULL).then(|| body::of(answer));
        let reply = reply.filter(|reply| body::is_ok(s.mem, *reply));
        let kind = reply.and_then(|reply| body::kind(store, s.mem, reply));
        let kind = kind.and_then(|kind| MimeType::parse(&kind));
        let kind = kind.map(|kind| kind.essence()).unwrap_or_default();
        const KINDS: [&str; 4] = [
            "image/svg+xml",
            "text/xml",
            "application/xml",
            "application/xhtml+xml",
        ];
        s.set(MADE, Value::NULL);
        if let Some(reply) = reply.filter(|_| KINDS.contains(&&kind[..])) {
            let is_fresh = is_fresh(store, s.mem, reply);
            s.mem.edit(of).is_fresh = u32::from(is_fresh);
            let (text, _) = body::text_of(store, s.mem, reply, Coded::Xml, None);
            if text::len(store, s.mem, text) > 0 {
                let kind = Value::name(store.name(&kind).0);
                let given = [text, s.mem.get(r).address, kind, Value::FALSE];
                return s.run(web(store).parse_xml, given, MADE, 1);
            }
        }
        s.enter(1);
    }
    s.mem.edit(of).document = s.at(MADE);
    let all = tasks::of(s.interpreter, s.mem);
    s.mem.edit(all).images -= 1;
    for r in Vec::from_iter(s.mem.get(of).waits.iter(s.mem)) {
        Changes::note(s.mem, node::of_value(r));
    }
    tell(s.interpreter, s.mem, of);
    Next::Return(Value::UNDEFINED)
}

/// Fetch §4.6 "HTTP-network-or-cache fetch" asks HTTP Caching §4.2 "Freshness": what the headers of a reply say of how long it is good.
fn is_fresh(store: &Store, mem: &mut Mem, reply: Ref<body::Response>) -> bool {
    let headers = body::headers(mem, reply);
    let mut get = |name: &str| {
        let value = Headers::get(store, mem, headers, name)?;
        Some(
            text::whole(store, mem, value)
                .to_string()
                .to_ascii_lowercase(),
        )
    };
    let control = get("cache-control").unwrap_or_default();
    let mut words = control.split(',').map(str::trim);
    if words
        .clone()
        .any(|word| word == "no-store" || word.starts_with("no-cache"))
    {
        return false;
    }
    match words.find_map(|word| word.strip_prefix("max-age=")) {
        Some(age) => age
            .trim_matches('"')
            .parse::<f64>()
            .is_ok_and(|age| age > 0.0),
        // §4.2.2 "Calculating Heuristic Freshness".
        None => get("expires").is_some() || get("last-modified").is_some(),
    }
}

/// Queues the event of each element that waits for a file and is in the document: `load`, or `error` where there is none.
fn tell(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Ref<File>) {
    let store: &Store = interpreter.store;
    let kind = match mem.get(of).document {
        Value::NULL => "error",
        _ => "load",
    };
    let kind = Value::name(store.name(kind).0);
    let waits = std::mem::take(&mut mem.edit(of).waits);
    for r in Vec::from_iter(waits.iter(mem)) {
        if is_connected(mem, node::of_value(r)) {
            tasks::queue(interpreter, mem, web(store).fire, [r, kind]);
        }
    }
}

/// The document of the file that an element names by an address, once it is there: its own where the address is that of the page. `key`:
/// `Thread::drawing`.
pub fn document(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<Ref<Node>> {
    let of = property::kept(store, mem, r, key)?;
    let document = file(of).map_or(of, |of| mem.get(of).document);
    document.as_object().map(|_| node::of_value(document))
}

/// The element that a `use` shows a copy of. `named`: the one with an identifier in the tree of another node.
pub fn target(
    store: &Store,
    mem: &Mem,
    (r, key): (Ref<Node>, Name),
    named: impl Fn(Ref<Node>, &str) -> Option<Ref<Node>>,
) -> Option<Ref<Node>> {
    let address = text::whole(store, mem, script::source_of(store, mem, r)?).to_string();
    match address.split_once('#') {
        Some(("", id)) => named(r, id),
        Some((_, id)) if !id.is_empty() => named(document(store, mem, r, key)?, id),
        _ => crate::node::document_element(mem, document(store, mem, r, key)?).some(),
    }
}
