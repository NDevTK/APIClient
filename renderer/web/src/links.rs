//! HTML §4.6.7 Link types: what a link element has fetched, by the words of its `rel`: a style sheet (`sheets`), and what `preload`,
//! `modulepreload` and `prefetch` name. The link hears of its answer; what a preload brought is for who asks for the same later
//! (`request::ask`).

use crate::address::{self, Resolved};
use crate::member::web;
use crate::referrer;
use crate::request::{self, Ahead, How, Request, Use};
use crate::security_policy;
use crate::tree::is_connected;
use crate::{document, module, script, sheets, source_set, tasks, window};
use renderer_dom::attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

/// The types of images, behind `image/`, that Chrome 159 knows.
pub const IMAGES: &str = "apng avif bmp gif jpeg jpg jxl pjpeg png svg+xml vnd.microsoft.icon webp x-icon x-png x-xbitmap";

/// What a link names, to be asked for.
pub struct Wanted {
    pub purpose: Use,
    pub href: Value,
    pub how: How,
}

/// Whether a change of what is around the node, or of one of its attributes, may have something fetched.
pub fn may_load(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    node.is_a(Kind::Element) && node.name() == QName::html(Name::LINK)
}

fn get(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let value = attributes::get(mem, r, QName::plain(store.name(name)))?;
    Some(text::whole(store, mem, value).to_string())
}

fn has(store: &Store, mem: &Mem, r: Ref<Node>, kind: &str) -> bool {
    let rel = get(store, mem, r, "rel").unwrap_or_default();
    rel.split_ascii_whitespace()
        .any(|word| word.eq_ignore_ascii_case(kind))
}

/// The address that is not empty.
fn href(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let href = attributes::get(mem, r, QName::plain(store.name("href")))?;
    (!text::whole(store, mem, href)
        .to_string()
        .trim_ascii()
        .is_empty())
    .then_some(href)
}

/// Whether a link of the document that a person can follow leads to this address, whatever the query and the fragment of either are: HTML §4.6.1.
pub fn lead_to(store: &Store, mem: &Mem, document: Ref<Node>, to: &Url) -> bool {
    let own = Some(node::address(mem, document)).filter(|own| text::is_text(*own));
    let own = own.and_then(|own| Url::parse(&text::whole(store, mem, own).to_string(), None));
    let last = to.path().rsplit('/').next().unwrap_or_default();
    let leads = |r: &Ref<Node>| {
        let node = mem.get(*r);
        let names = [Name::A, Name::AREA].map(QName::html);
        if !node.is_a(Kind::Element) || !names.contains(&node.name()) {
            return false;
        }
        let href = href(store, mem, *r).map(|href| text::whole(store, mem, href).to_string());
        let href = href.filter(|href| href.contains(last));
        let link = href.and_then(|href| Url::parse(&href, own.as_ref()));
        link.is_some_and(|link| link.path() == to.path() && link.origin().is_same(&to.origin()))
    };
    let next = |r: &Ref<Node>| node::after(mem, document, *r).map(|(r, _)| r);
    std::iter::successors(Some(document), next).any(|r| leads(&r))
}

/// HTML §4.6.7.20 Link type "preload": what is asked for, if the link says what it is and that is of a type that may be used.
/// Chrome 159 knows these words of `as`, and no others.
fn preload(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Wanted> {
    let store = interpreter.store;
    if !has(store, mem, r, "preload") || !sheets::applies(interpreter, mem, r) {
        return None;
    }
    let kind = get(store, mem, r, "type").unwrap_or_default();
    let kind = kind.trim_ascii().to_ascii_lowercase();
    let word = get(store, mem, r, "as")?.to_ascii_lowercase();
    let fonts = "collection opentype otf sfnt truetype ttf woff woff2";
    let is_of = |of: &str, all: &str| {
        kind.strip_prefix(of)
            .is_some_and(|kind| all.split(' ').any(|one| one == kind))
    };
    let (purpose, is_used) = match &word[..] {
        "fetch" => (Use::Fetch, true),
        "script" => (Use::Async, mime_sniff::javascript_essence(&kind)),
        "style" => (Use::Style, kind == "text/css"),
        "image" => (Use::Image, source_set::is_supported(&kind)),
        "font" => (
            Use::Font,
            is_of("font/", fonts) || is_of("application/", "font-woff"),
        ),
        "track" => (Use::Track, kind == "text/vtt"),
        _ => return None,
    };
    if !is_used && !kind.is_empty() {
        return None;
    }
    let how = How::of_element(get(store, mem, r, "crossorigin").as_deref());
    let href = href(store, mem, r);
    let href = match purpose {
        Use::Image => source_set::of_link(interpreter, mem, r, href),
        _ => href,
    }?;
    Some(Wanted { purpose, href, how })
}

/// HTML §4.6.7.15 Link type "modulepreload", without the modules that the script imports, for which Chrome 159 does not ask here.
/// `None`: nothing is to be done. An error: `as` names what is none, as there also the scripts of workers are.
fn module_preload(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Node>,
) -> Option<Result<Wanted, ()>> {
    let store = interpreter.store;
    let is_one = has(store, mem, r, "modulepreload") && sheets::applies(interpreter, mem, r);
    let href = href(store, mem, r).filter(|_| is_one)?;
    let word = get(store, mem, r, "as")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let purpose = match &word[..] {
        "" | "script" => Use::Module,
        "json" => Use::JsonModule,
        "style" => Use::StyleModule,
        _ => return Some(Err(())),
    };
    let crossorigin = get(store, mem, r, "crossorigin").unwrap_or_default();
    let how = How::of_element(Some(&crossorigin));
    Some(Ok(Wanted { purpose, href, how }))
}

/// What the link asks for that is read ahead: see `scan`.
pub fn ahead(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Wanted> {
    let sheet = sheets::ahead(interpreter, mem, r).map(|(href, how)| Wanted {
        purpose: Use::Style,
        href,
        how,
    });
    if sheet.is_some() {
        return sheet;
    }
    let preload = preload(interpreter, mem, r);
    preload.or_else(|| module_preload(interpreter, mem, r).and_then(Result::ok))
}

/// HTML §4.6.7.9 Link type "icon": the address of the icon for who shows the page, where the head is asked alone, as in Chrome 159. Of
/// several the one is it that is nearest to 32 pixels and not smaller, and of such the last. A page without one has that of its server.
pub fn icon(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) -> String {
    const SIDE: u32 = 32;
    let store = interpreter.store;
    let head = document::head(mem, document);
    let links: Vec<Ref<Node>> = match head.some() {
        Some(head) => node::children(mem, head)
            .filter(|r| may_load(mem, *r))
            .collect(),
        None => Vec::new(),
    };
    let mut best = None;
    for r in links {
        let kind = get(store, mem, r, "type").unwrap_or_default();
        let may = has(store, mem, r, "icon") && sheets::applies(interpreter, mem, r);
        if !may || !kind.is_empty() && !source_set::is_supported(&kind) {
            continue;
        }
        let Some(address) = href(store, mem, r) else {
            continue;
        };
        let Resolved::Is(address) = address::resolve(interpreter, mem, document, address) else {
            continue;
        };
        // How far it is from the size, where one that is too small comes behind all that are not.
        let sizes = get(store, mem, r, "sizes")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let far = |word: &str| match word.split_once('x') {
            _ if word == "any" => Some(0),
            Some((width, _)) => match width.parse::<u32>().ok()? {
                width if width < SIDE => Some(u32::MAX / 2 - width),
                width => Some(width - SIDE),
            },
            None => None,
        };
        let far = sizes.split_ascii_whitespace().filter_map(far).min();
        let far = far.unwrap_or(u32::MAX);
        if best.is_none_or(|(least, _)| far <= least) {
            best = Some((far, address));
        }
    }
    if let Some((_, address)) = best {
        return text::whole(store, mem, address).to_string();
    }
    let own = window::visited(interpreter, mem, "location.href");
    let own = Url::parse(&own, None).filter(|own| ["http", "https"].contains(&own.scheme()));
    let root = own.and_then(|own| Url::parse("/favicon.ico", Some(&own)));
    root.map_or_else(String::new, |root| root.to_string())
}

/// The attributes whose change has a link fetch again what it names.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    sheets::changed(interpreter, mem, r, name);
    let names = [
        "rel",
        "href",
        "type",
        "as",
        "crossorigin",
        "imagesrcset",
        "imagesizes",
    ];
    let is = |of: &&str| QName::plain(interpreter.store.name(of)) == name;
    if may_load(mem, r) && names.iter().any(is) && is_connected(mem, r) {
        fetch(interpreter, mem, r);
    }
}

/// "Fetch and process the linked resource" of each type of a link element that is connected. `by_parser`: the parser made it.
pub fn load(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, by_parser: bool) {
    sheets::load(interpreter, mem, r, by_parser);
    fetch(interpreter, mem, r);
}

fn fetch(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let store: &Store = interpreter.store;
    let document = window::document(interpreter, mem);
    // What it asked for before is no longer its own.
    let ahead = *mem.get(tasks::of(interpreter, mem)).ahead;
    for i in 0..ahead.len() {
        let out = request::request(ahead.get(mem, i).expect("inside the list"));
        let links = *mem.get(out).links;
        let rest = (0..links.len()).filter_map(|i| links.get(mem, i));
        let rest: Vec<Value> = rest.filter(|link| *link != Value::object(r)).collect();
        if rest.len() < links.len() as usize {
            let rest = List::default().extend(mem, rest);
            mem.edit(out).links = rest;
        }
    }
    if mem.get(r).owner() != document || get(store, mem, r, "rel").is_none() {
        return;
    }
    let address = |interpreter: &mut Interpreter<'_>, mem: &mut Mem, href| match address::resolve(
        interpreter,
        mem,
        document,
        href,
    ) {
        Resolved::Is(address) => Some(address),
        Resolved::Bad => None,
    };
    let integrity = attributes::get(mem, r, QName::plain(store.name("integrity")));
    if let Some(wanted) = preload(interpreter, mem, r)
        && let Some(address) = address(interpreter, mem, wanted.href)
    {
        let integrity = integrity.unwrap_or(Value::name(Name::EMPTY.0));
        let nonce = security_policy::nonce_of(interpreter, mem, r);
        let out = request::ask_ahead(
            interpreter,
            mem,
            wanted.purpose,
            address,
            wanted.how,
            (
                [
                    integrity,
                    nonce.unwrap_or(Value::HOLE),
                    referrer::ahead(interpreter, mem, r, 0),
                ],
                false,
            ),
        );
        if let Some(out) = out {
            request::is_ahead_for(mem, out, Ahead::Link);
            hear(interpreter, mem, r, out);
        }
    }
    match module_preload(interpreter, mem, r) {
        None => {}
        Some(Err(())) => script::fail(interpreter, mem, r),
        Some(Ok(wanted)) => {
            if let Some(address) = address(interpreter, mem, wanted.href) {
                let nonce = security_policy::nonce_of(interpreter, mem, r);
                module::preload(interpreter, mem, address, wanted, [integrity, nonce], r);
            }
        }
    }
    // HTML §4.6.7.17 Link type "prefetch": what the next page may ask for. Chrome 159 does not look at `media`.
    let next = href(store, mem, r).filter(|_| has(store, mem, r, "prefetch"));
    if let Some(next) = next
        && let Some(address) = address(interpreter, mem, next)
    {
        let how = How::of_element(get(store, mem, r, "crossorigin").as_deref());
        let out = Request::new(interpreter, mem, address, how);
        mem.edit(out).set_purpose(Use::Prefetch);
        request::ask(interpreter, mem, out);
        hear(interpreter, mem, r, out);
    }
}

/// The link hears of the answer once, now if it is there.
fn hear(interpreter: &Interpreter<'_>, mem: &mut Mem, link: Ref<Node>, out: Ref<Request>) {
    let (links, answer) = (*mem.get(out).links, mem.get(out).answer);
    if answer != Value::HOLE {
        return tell(interpreter, mem, link, request::is_good(mem, out, answer));
    }
    let me = Value::object(link);
    if !(0..links.len()).any(|i| links.get(mem, i) == Some(me)) {
        let links = std::mem::take(&mut mem.edit(out).links).push(mem, me);
        mem.edit(out).links = links;
    }
}

/// The links that wait for something hear what became of it, but for those that were taken out of the document since.
pub fn tell_all(interpreter: &Interpreter<'_>, mem: &mut Mem, links: List<Value>, is_good: bool) {
    for i in 0..links.len() {
        let link = links.get(mem, i).and_then(ObjectValue::as_object);
        tell(interpreter, mem, link.expect("a link element"), is_good);
    }
}

pub fn tell(interpreter: &Interpreter<'_>, mem: &mut Mem, link: Ref<Node>, is_good: bool) {
    if !is_connected(mem, link) {
        return;
    }
    let kind = interpreter
        .store
        .name(if is_good { "load" } else { "error" });
    let fire = web(interpreter.store).fire;
    tasks::queue(
        interpreter,
        mem,
        fire,
        [Value::object(link), Value::name(kind.0)],
    );
}
