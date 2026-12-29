//! css-cascade-5 §2 Importing Style Sheets: the sheets that a sheet names, each asked for once by a document as Chrome 159 does it, whatever
//! their media are, and where their rules stand among those of the others.
//!
//! An element whose sheet names others hears `load` once all of these are there, those that they name among them, and `error` where one
//! that its own sheet names did not come. Scripts behind it wait as long, as they do for its own sheet.
//!
//! Residual. Not covered: a text in a style element whose data a script changes, and `styleSheet` of a CSSImportRule. The next diffs
//! build: the steps of the element behind "replace data"; and the sheets of imports as objects. Absence shows as: an import that is
//! written into a text node and is not asked for, and `rule.styleSheet` that is undefined.

use crate::member::thread;
use crate::request::{self, How, Request, Use, request};
use crate::script;
use crate::security_policy;
use crate::{media, sheets, stylesheet, tasks, window};
use renderer_base::Text;
use renderer_css::cascade::Origin;
use renderer_css::media::Machine;
use renderer_css::rules::{InLayer, Used};
use renderer_css::sheet::Sheet;
use renderer_dom::node::{Changes, Node};
use renderer_dom::{Tree, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::map::Map;
use renderer_js::object::{Row, tag};
use renderer_js::text;
use std::sync::Arc;
use url::{Base, Url};

/// A sheet whose imports are followed.
struct Open {
    sheet: Arc<Sheet>,
    base: Option<Arc<Base>>,
    /// The address that it was asked for by: a sheet that would import itself imports nothing.
    address: Option<String>,
    /// The request that it is the answer of, none for one that stands in the document.
    by: Ref<Request>,
    /// Whether the media of those that import it hold.
    holds: bool,
    layers: Arc<[InLayer]>,
    /// The next of its imports.
    next: usize,
}

/// What an element's sheet is with all that it imports.
#[derive(Default)]
pub struct Whole {
    /// In the order of the cascade.
    pub used: Vec<Used>,
    /// Some of them have no answer yet.
    pub waits: bool,
    /// One that the element's own sheet names did not come.
    pub has_failed: bool,
}

/// Where the walk begins: the texts of a sheet, one for each of its rules where a script changed them.
pub struct From<'a> {
    pub texts: &'a [Text],
    pub quirks: bool,
    pub base: Option<Arc<Base>>,
    pub address: Option<String>,
    pub by: Ref<Request>,
}

/// The request that a document has for a sheet of this address, unless it was given up.
fn known(interpreter: &Interpreter<'_>, mem: &Mem, address: &str) -> Option<Ref<Request>> {
    let all = mem.get(tasks::of(interpreter, mem)).imports.some()?;
    let key = Value::name(interpreter.store.name(address).0);
    let found = Map::get(interpreter.store, mem, all, key)?;
    let r = request(found.value);
    (mem.get(r).answer != Value::FALSE).then_some(r)
}

/// Has a request answer for whoever names its address behind it.
pub fn list(interpreter: &Interpreter<'_>, mem: &mut Mem, address: &str, r: Ref<Request>) {
    let loops = tasks::of(interpreter, mem);
    let all = match mem.get(loops).imports.some() {
        Some(all) => all,
        None => {
            let new = Map::new(mem);
            mem.edit(loops).imports = new;
            new
        }
    };
    let key = Value::name(interpreter.store.name(address).0);
    let value = request::value(r);
    match Map::find(interpreter.store, mem, all, key) {
        Some(at) => Map::set(mem, all, at, value, Value::HOLE),
        None => {
            Map::add(interpreter.store, mem, all, key, value, Value::HOLE);
        }
    }
}

fn ask(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: &str,
    (element, by): (Ref<Node>, Ref<Request>),
) -> Ref<Request> {
    let to = text::of_str(mem, address);
    let r = Request::new(interpreter, mem, to, How::of_element(None));
    let new = mem.edit(r);
    new.set_purpose(Use::Import);
    (new.element, new.by) = (element, by);
    request::ask(interpreter, mem, r);
    list(interpreter, mem, address, r);
    r
}

/// Follows a sheet through all that it imports. `asks`: the element for which those are asked for that nobody asked for yet.
pub fn follow(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    from: From<'_>,
    machine: &Machine,
    (asks, alone): (Option<Ref<Node>>, &mut u32),
) -> Whole {
    let mut whole = Whole::default();
    let mut open: Vec<Open> = Vec::new();
    for text in from.texts.iter().rev() {
        open.push(Open {
            sheet: sheets::parsed(interpreter, text, from.quirks),
            base: from.base.clone(),
            address: from.address.clone(),
            by: from.by,
            holds: true,
            layers: Arc::new([]),
            next: 0,
        });
    }
    // Those of the texts stand beside each other, and the others each in the one below it.
    let mut roots = open.len();
    while let Some(top) = open.last_mut() {
        let used = |rules| Used {
            origin: Origin::Author,
            sheet: top.sheet.clone(),
            base: top.base.clone(),
            rules,
            layers: top.layers.clone(),
            from: top.by.some().map_or(0, |by| mem.get(by).id),
        };
        let count = top.sheet.rules.len() as u32;
        let first = top.sheet.imports.first().map_or(0, |import| import.rule);
        let Some(import) = top.sheet.imports.get(top.next) else {
            if top.holds {
                whole.used.push(used(first..count));
            }
            open.pop();
            roots = roots.min(open.len());
            continue;
        };
        if top.next == 0 && first > 0 && top.holds {
            // It names layers ahead of its imports.
            whole.used.push(used(0..first));
        }
        top.next += 1;
        if !import.is_supported {
            continue;
        }
        let is_own = open.len() == roots;
        let top = open.last().expect("just seen");
        let import = &top.sheet.imports[top.next - 1];
        // Chrome 159 writes the query of such an address in UTF-8 whatever the sheet is in.
        let base = top.base.as_deref().map(|base| &base.url);
        let to = Url::parse(&import.address.to_string(), base);
        let Some(address) = to.map(|to| to.as_str().to_owned()) else {
            whole.has_failed |= is_own;
            continue;
        };
        // Beside the one that is on top, those below it but for the other texts of the element's own sheet.
        let around = open[roots - 1..].iter();
        if around
            .clone()
            .any(|of| of.address.as_ref() == Some(&address))
        {
            continue;
        }
        let by = top.by;
        let found = match (known(interpreter, mem, &address), asks) {
            (Some(found), _) => found,
            (None, Some(element)) => ask(interpreter, mem, &address, (element, by)),
            (None, None) => {
                whole.waits = true;
                continue;
            }
        };
        let answer = mem.get(found).answer;
        let Some(answer) = answer.as_handle::<{ tag::STATE }, Row>() else {
            whole.waits |= answer == Value::HOLE;
            whole.has_failed |= is_own && answer == Value::NULL;
            continue;
        };
        let cells = *mem.get(answer).cells;
        let [text, base] = [0, 1].map(|i| {
            let cell = cells.get(mem, i).expect("a text and an address");
            text::whole(interpreter.store, mem, cell)
        });
        let mut layers = top.layers.to_vec();
        layers.extend(import.layer.as_ref().map(|layer| match layer {
            Some(name) => InLayer::Named(name.clone()),
            None => {
                *alone += 1;
                InLayer::Alone(*alone)
            }
        }));
        let holds = top.holds && import.media.matches(machine);
        open.push(Open {
            sheet: sheets::parsed(interpreter, &text, from.quirks),
            base: Base::of(&base.to_string(), sheets::encoding(mem, answer)).map(Arc::new),
            address: Some(address),
            by: found,
            holds,
            layers: layers.into(),
            next: 0,
        });
    }
    whole
}

/// The same for an element that has a sheet. None where it has none, or not yet.
pub fn of_element(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    asks: bool,
) -> Option<Whole> {
    let store = interpreter.store;
    let [text, address, encoding, _] = sheets::own(interpreter, mem, r)?;
    let object = stylesheet::kept(store, mem, r, text);
    let pieces = object.and_then(|object| stylesheet::pieces(store, mem, object));
    let texts = pieces.unwrap_or_else(|| vec![text::whole(store, mem, text)]);
    let from = From {
        texts: &texts,
        quirks: mem.get(mem.get(r).owner()).has(flag::QUIRKS),
        ..sheets::from(interpreter, mem, r, [address, encoding])
    };
    let machine = media::machine(window::sizes(interpreter, mem));
    let asks = asks.then_some(r);
    Some(follow(interpreter, mem, from, &machine, (asks, &mut 0)))
}

/// The element of the request has a sheet from now on: what that imports is asked for, and the event of the element comes once nothing of
/// it is waited for.
pub fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let all = tasks::of(interpreter, mem);
    let importers = std::mem::take(&mut mem.edit(all).importers).push(mem, request::value(r));
    mem.edit(all).importers = importers;
    let element = mem.get(r).element;
    of_element(interpreter, mem, element, true);
    settle(interpreter, mem);
}

/// The request no longer waits. Whether it did.
pub fn leaves(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> bool {
    let all = tasks::of(interpreter, mem);
    let old = *mem.get(all).importers;
    let of = |i| old.get(mem, i).expect("inside the list");
    let rest = (0..old.len()).map(of).filter(|of| request(*of) != r);
    let rest: Vec<Value> = rest.collect();
    let did = rest.len() < old.len() as usize;
    if did {
        let rest = List::default().extend(mem, rest);
        mem.edit(all).importers = rest;
    }
    did
}

/// Has each element hear whose sheet has all that it imports now. A script that waited for the sheet runs before the element hears.
fn settle(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let all = *mem.get(tasks::of(interpreter, mem)).importers;
    for i in 0..all.len() {
        let r = request(all.get(mem, i).expect("inside the list"));
        let element = mem.get(r).element;
        let whole = of_element(interpreter, mem, element, false);
        if whole.is_none_or(|whole| !whole.waits) {
            leaves(interpreter, mem, r);
            sheets::holds_no_script(interpreter, mem, r);
            let loaded = crate::member::web(interpreter.store).loaded;
            tasks::queue(interpreter, mem, loaded, [request::value(r)]);
        }
    }
}

/// One that was imported came, or did not: what it imports itself is asked for.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    sheets::answered(interpreter, mem, r, answer);
    let all = *mem.get(tasks::of(interpreter, mem)).importers;
    for i in 0..all.len() {
        let of = request(all.get(mem, i).expect("inside the list"));
        let element = mem.get(of).element;
        Changes::note(mem, element);
        of_element(interpreter, mem, element, true);
    }
    settle(interpreter, mem);
}

/// Whether an element hears `load` and not `error` of the sheet that it has.
pub fn are_good(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let whole = of_element(interpreter, mem, r, false);
    whole.is_none_or(|whole| !whole.has_failed)
}

/// HTML §4.2.6 "update a style block": the element has another text, or stands somewhere else.
pub fn update(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, by_parser: bool) {
    let key = thread(interpreter).request;
    if let Some(old) = interpreter.own_name(mem, r, key) {
        let old = request(old.value);
        if leaves(interpreter, mem, old) {
            sheets::goes(interpreter, mem, old);
        }
    }
    let is_ours = mem.get(r).owner() == window::document(interpreter, mem);
    let is_there = is_ours && crate::tree::is_connected(mem, r);
    if is_there && security_policy::blocks_style(interpreter, mem, r, by_parser) {
        return script::fail(interpreter, mem, r);
    }
    if is_there && sheets::own(interpreter, mem, r).is_some() {
        let new = loads(interpreter, mem, r, by_parser);
        crate::platform::keep(interpreter, mem, r, key, request::value(new));
    }
}

/// A script put an import into the sheet of the element, which hears of it as of the sheet itself.
pub fn put_in(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    loads(interpreter, mem, r, false);
}

fn loads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    by_parser: bool,
) -> Ref<Request> {
    let empty = Value::name(renderer_js::store::Name::EMPTY.0);
    let new = Request::new(interpreter, mem, empty, How::of_element(None));
    let holds = by_parser && sheets::applies(interpreter, mem, r);
    let purpose = sheets::purpose(interpreter, mem, holds);
    let of = mem.edit(new);
    of.set_purpose(purpose);
    (of.element, of.answer) = (r, Value::TRUE);
    sheets::waits(interpreter, mem, new);
    begins(interpreter, mem, new);
    sheets::halts(interpreter, mem, new);
    new
}
