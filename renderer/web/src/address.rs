//! HTML §2.4 URLs: the address of a document, what its relative ones are resolved against, and the resolving.

use crate::given::Given;
use crate::member::{Built, does, thread};
use crate::root;
use crate::window;
use encoding::Encoding;
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, Step};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use url::Url;

/// DOM §4.5 "URL" of a document, as text.
pub fn of_document(store: &Store, mem: &Mem, document: Ref<Node>) -> Text {
    match node::address(mem, document) {
        Value::HOLE => Text::from("about:blank"),
        address => text::whole(store, mem, address),
    }
}

/// HTML §2.4.3 "document base URL".
///
/// Residual: the way to the first base element is one step, and it is made again for each address of a document that has or had
/// one. The diff that keeps it with the number of the document's changes ends that; until then a page whose base element stands
/// behind a million nodes takes a long step for each.
///
/// The flag: whether a base element gave it, whose text says then what of the address is unknown.
pub fn base(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
) -> (Value, bool) {
    let own = fallback(interpreter, mem, document);
    base_in(interpreter, mem, document, own)
}

/// §2.4.3 "fallback base URL".
pub fn fallback(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) -> Value {
    let store: &Store = interpreter.store;
    // Of a document that has its origin from the one around it, that one's base URL.
    let creators =
        window::showing(mem, document).map_or(Vec::new(), |of| window::creators(mem, of));
    let mut own = root::base(interpreter, mem).unwrap_or_else(|| {
        let own = match creators.last() {
            // As that one had it: a script may have opened it since.
            Some((_, address)) => text::whole(store, mem, *address),
            None => of_document(store, mem, document),
        };
        Value::name(store.intern(own).0)
    });
    for (around, _) in creators.into_iter().rev() {
        own = base_in(interpreter, mem, around, own).0;
    }
    own
}

/// The same of a document whose fallback base URL is `own`.
fn base_in(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    own: Value,
) -> (Value, bool) {
    let store: &Store = interpreter.store;
    if !node::has_bases(mem, document) {
        return (own, false);
    }
    let mut at = document;
    while let Some((next, _)) = node::after(mem, document, at) {
        at = next;
        let node = mem.get(at);
        if node.is_a(renderer_dom::Kind::Element) && node.name() == QName::html(Name::BASE) {
            let href = attributes::get(mem, at, QName::plain(store.name("href")));
            let Some(href) = href else { continue };
            if node::is_refused(mem, at, store.name("href"), href) {
                return (own, false);
            }
            // "Set the frozen base URL". Of a base that is no address Chrome 159 makes about:blank, the standard the document's own.
            let Resolved::Is(found) = resolve_with(interpreter, mem, (own, Encoding::UTF_8), href)
            else {
                return (Value::name(store.name("about:blank").0), true);
            };
            let is_none = ["data:", "javascript:"].iter().any(|scheme| {
                text::whole(store, mem, found)
                    .to_string()
                    .starts_with(scheme)
            });
            return if is_none { (own, false) } else { (found, true) };
        }
    }
    (own, false)
}

/// The `target` of the first base element that has one: HTML §4.2.3 "get an element's target".
pub fn target_of(store: &Store, mem: &Mem, document: Ref<Node>) -> Option<Value> {
    if !node::has_bases(mem, document) {
        return None;
    }
    let all = std::iter::successors(Some(document), |at| {
        Some(node::after(mem, document, *at)?.0)
    });
    let mut bases = all.filter(|r| mem.get(*r).name() == QName::html(Name::BASE));
    bases.find_map(|r| attributes::get(mem, r, QName::plain(store.name("target"))))
}

/// "Document base URL", serialized.
pub fn base_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) -> Value {
    base(interpreter, mem, document).0
}

/// The host with its port, and the path, of what is behind the scheme of an address.
fn host_of(rest: &str) -> (&str, &str) {
    let (host, path) = match rest.strip_prefix("//") {
        Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
        None => ("", rest),
    };
    (host.rsplit('@').next().expect("one part at least"), path)
}

/// HTML §7.2.4: what the getters of a Location answer for this address, written as URL §4.5 "URL serializing" writes it:
/// a scheme, `//` and a host where it has one, a path, a query and a fragment. The origin of a `blob:` address is that of the one within it: §4.7
/// Origin.
pub fn parts(address: &str) -> [(&'static str, Cow<'_, str>); 9] {
    // One that is there and empty is answered as one that is not.
    let told = |part: &'_ str| part.len() > 1;
    let (rest, hash) = address.split_at(address.find('#').unwrap_or(address.len()));
    let (rest, search) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let (protocol, rest) = rest.split_at(rest.find(':').map_or(0, |at| at + 1));
    let (host, path) = host_of(rest);
    // The colon of a port stands behind the bracket of an IPv6 address.
    let port = host.rfind(':').filter(|at| host[*at..].find(']').is_none());
    let (hostname, port) = host.split_at(port.unwrap_or(host.len()));
    let own = match protocol {
        "blob:" => path.split_at(path.find(':').map_or(0, |at| at + 1)),
        _ => (protocol, rest),
    };
    let origin = match own.0 {
        "http:" | "https:" | "ws:" | "wss:" | "ftp:" => {
            Cow::Owned(format!("{}//{}", own.0, host_of(own.1).0))
        }
        _ => Cow::Borrowed("null"),
    };
    let parts = [
        ("location.href", address),
        ("location.protocol", protocol),
        ("location.host", host),
        ("location.hostname", hostname),
        ("location.port", port.strip_prefix(':').unwrap_or(port)),
        ("location.pathname", path),
        ("location.search", if told(search) { search } else { "" }),
        ("location.hash", if told(hash) { hash } else { "" }),
    ];
    let [href, protocol, host, hostname, port, path, search, hash] =
        parts.map(|(name, part)| (name, Cow::Borrowed(part)));
    let origin = ("location.origin", origin);
    [
        href, protocol, host, hostname, port, path, search, hash, origin,
    ]
}

/// Whether an address is of an origin, or of whoever asks for it.
pub fn is_of_origin(address: &str, origin: &str) -> bool {
    match &parts(address)[8].1[..] {
        "null" => address.starts_with("data:") || address.starts_with("blob:") && origin == "null",
        own => own == origin,
    }
}

/// An address that was given, against the base of a document.
pub enum Resolved {
    Is(Value),
    /// It is none.
    Bad,
}

/// HTML §2.4.2 "encoding-parse-and-serialize a URL": what the document's markup and the functions of old interfaces name.
pub fn resolve(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    given: Value,
) -> Resolved {
    let base = base(interpreter, mem, document).0;
    let encoding = node::encoding(mem, document);
    resolve_with(interpreter, mem, (base, encoding), given)
}

/// URL §4.4 "URL parsing" against the document's base with a query in UTF-8, whatever the document is in: what fetch() and other newer
/// interfaces are given.
pub fn resolve_in_utf_8(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    given: Value,
) -> Resolved {
    let base = base(interpreter, mem, document).0;
    resolve_with(interpreter, mem, (base, Encoding::UTF_8), given)
}

/// Against this address, or none, with a query in this encoding.
pub fn resolve_with(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (base, encoding): (Value, Encoding),
    given: Value,
) -> Resolved {
    let store: &Store = interpreter.store;
    if text::has_parts(store, mem, given) || text::len(store, mem, given) > MOST {
        let text = text::whole(store, mem, given).to_string();
        let from = text::is_text(base).then(|| text::whole(store, mem, base).to_string());
        let from = from.and_then(|from| Url::parse(&from, None));
        let Some(url) = Url::parse_in(&text, from.as_ref(), encoding) else {
            return Resolved::Bad;
        };
        let whole = parsed(store, mem, (&url, encoding), &text, given);
        let taken = from.filter(|_| text::has_parts(store, mem, base));
        let taken = taken.map(|from| taken_of(&from, &url, &text, encoding));
        return Resolved::Is(taking(store, mem, base, whole, taken.unwrap_or(0)));
    }
    let from = text::is_text(base).then(|| interpreter.name_of(mem, base));
    let is_asked = from.is_some() && text::has_parts(store, mem, base);
    let by = (from, interpreter.name_of(mem, given), encoding, is_asked);
    let known = thread(interpreter).addresses.get(&by).copied();
    let found = known.unwrap_or_else(|| {
        let from = from.and_then(|from| Url::parse(&store.text(from).to_string(), None));
        let text = store.text(by.1).to_string();
        let url = Url::parse_in(&text, from.as_ref(), encoding);
        let found = url.map(|url| {
            let from = from.filter(|_| is_asked);
            let taken = from.map_or(0, |from| taken_of(&from, &url, &text, encoding));
            (store.name(url.as_str()), taken)
        });
        let all = &mut thread(interpreter).addresses;
        if all.len() >= KEPT {
            all.clear();
        }
        all.insert(by, found);
        found
    });
    let Some((url, taken)) = found else {
        return Resolved::Bad;
    };
    let whole = if url == by.1 {
        given
    } else {
        Value::name(url.0)
    };
    Resolved::Is(taking(store, mem, base, whole, taken))
}

/// The texts of addresses up to so long, and so many of them, are resolved once for all that ask the same: see `Thread::addresses`.
const MOST: u32 = 2048;
const KEPT: usize = 4096;

/// What is resolved, by the texts of a base and of what was given, the encoding, and whether the place where the two part is asked for: the
/// address, and how much of the base it begins with. None for what is no address.
pub type Addresses = HashMap<(Option<Name>, Name, Encoding, bool), Option<(Name, u32)>, Seeded>;

/// How much of the base this address takes, which it is parsed against. One that is whole by itself takes nothing.
fn taken_of(base: &Url, url: &Url, text: &str, encoding: Encoding) -> u32 {
    let alone = Url::parse_in(text, None, encoding);
    match alone.as_ref().map(Url::as_str) == Some(url.as_str()) {
        true => 0,
        // Both are written, so in ASCII alone.
        false => taken(base.as_str(), url.as_str()) as u32,
    }
}

/// The address, of which so many units say what they came from as those of the base do.
fn taking(store: &Store, mem: &mut Mem, base: Value, whole: Value, taken: u32) -> Value {
    if taken == 0 || text::runs(store, mem, base, 0, taken).is_empty() {
        return whole;
    }
    let start = text::cut(store, mem, base, 0, taken);
    let len = text::len(store, mem, whole);
    let rest = text::cut(store, mem, whole, taken, len - taken);
    text::join(store, mem, start, rest).unwrap_or(whole)
}

/// How much of the base an address that was resolved against it begins with: up to the end of its scheme, its host, a directory of its
/// path, its path, its query or all of it.
fn taken(base: &str, url: &str) -> usize {
    let same = base.bytes().zip(url.bytes()).take_while(|(a, b)| a == b);
    let same = same.count();
    let is_end = |at: usize| {
        let next = base.as_bytes().get(at);
        next.is_none_or(|next| b"?#".contains(next)) || base[..at].ends_with([':', '/'])
    };
    (0..=same)
        .rev()
        .find(|at| *at == 0 || is_end(*at))
        .expect("0 is one")
}

/// An address that was parsed from the text of `given`, with units that say what they came from as those of `given` do.
fn parsed(
    store: &Store,
    mem: &mut Mem,
    (url, encoding): (&Url, Encoding),
    text: &str,
    given: Value,
) -> Value {
    if url.as_str() == text {
        return given;
    }
    let known = |text: &str| Value::name(store.name(text).0);
    if !text::has_parts(store, mem, given) {
        return known(url.as_str());
    }
    let joined = |mem: &mut Mem, a, b| {
        let joined = text::join(store, mem, a, b);
        joined.unwrap_or_else(|_| unreachable!("an address is shorter than a text may be"))
    };
    // A part without units, which an address can say of its end alone, stays there.
    if let Some(before) = url.as_str().strip_suffix(text) {
        return joined(mem, known(before), given);
    }
    let len = text::len(store, mem, given);
    let runs = text::runs(store, mem, given, 0, len).into_iter();
    let empty: Vec<u32> = runs.filter(|run| run.len == 0).map(|run| run.at).collect();
    let units: Vec<u16> = text.encode_utf16().collect();
    // What stands between two places, with the parts without units that lie there: these are where the units beside them are the same.
    let between = |mem: &mut Mem, mut whole: Value, at: Range<usize>, from: Range<u32>, is_last| {
        let own = &url.as_str()[at];
        let is_same = |(i, unit): (usize, u8)| units.get(i) == Some(&u16::from(unit));
        let mut done = 0;
        for part in empty.iter().copied() {
            if part <= from.start && from.start > 0 || part >= from.end && !is_last {
                continue;
            }
            let place = match is_last {
                true => (part - from.start) as usize,
                false => match own.len().checked_sub((from.end - part) as usize) {
                    Some(place) => place,
                    None => continue,
                },
            };
            let beside = match is_last {
                true => (from.start as usize..)
                    .zip(own.bytes().take(place))
                    .all(is_same),
                false => (part as usize..).zip(own.bytes().skip(place)).all(is_same),
            };
            if place < done || place > own.len() || !beside {
                continue;
            }
            whole = joined(mem, whole, known(&own[done..place]));
            let part = text::cut(store, mem, given, part, 0);
            (whole, done) = (joined(mem, whole, part), place);
        }
        joined(mem, whole, known(&own[done..]))
    };
    let (mut whole, mut at, mut behind) = (known(""), 0, 0);
    for of in url::places(text, url, encoding) {
        let (from, to) = (of.at.start as usize, of.at.end as usize);
        whole = between(mem, whole, at..from, behind..of.from.start, false);
        behind = of.from.end;
        let piece = text::cut(
            store,
            mem,
            given,
            of.from.start,
            of.from.end - of.from.start,
        );
        let runs = text::runs(store, mem, piece, 0, text::len(store, mem, piece));
        let piece = match runs.first() {
            _ if of.is_same => piece,
            Some(run) => text::in_place_of(store, mem, run.of, known(&url.as_str()[from..to])),
            None => known(&url.as_str()[from..to]),
        };
        (whole, at) = (joined(mem, whole, piece), to);
    }
    between(mem, whole, at..url.as_str().len(), behind..len, true)
}

/// What the page wrote in the first base element of the document, if a relative address is resolved with that.
pub fn of_base_element(
    store: &Store,
    mem: &Mem,
    document: Ref<Node>,
    given: Value,
) -> Option<Value> {
    if !node::has_bases(mem, document) {
        return None;
    }
    let text = text::whole(store, mem, given).to_string();
    let all = std::iter::successors(Some(document), |at| {
        Some(node::after(mem, document, *at)?.0)
    });
    let mut bases = all.filter(|r| mem.get(*r).name() == QName::html(Name::BASE));
    let href = |r| attributes::get(mem, r, QName::plain(store.name("href")));
    bases
        .find_map(href)
        .filter(|_| Url::parse(&text, None).is_none())
}

/// An address that a setter made of a text that was given, with what is unknown in that.
///
/// Residual: it is known as such where the setter leaves the text as it was given, behind what stood before. A setter that says which of
/// its units came from where ends that, as `url::places` does for the parser; until then who runs the page is told of it.
pub fn written(interpreter: &mut Interpreter<'_>, mem: &mut Mem, url: &str, given: Value) -> Value {
    let store: &Store = interpreter.store;
    let text = text::whole(store, mem, given).to_string();
    if url == text {
        return given;
    }
    if text::has_parts(store, mem, given) {
        // Behind a host alone the parser puts the path.
        let ends = ["", "/"].map(|end| (url.strip_suffix(end), end));
        let found = ends
            .into_iter()
            .find_map(|(rest, end)| Some((rest?.strip_suffix(&text)?, end)));
        if let Some((before, end)) = found {
            let [before, end] = [before, end].map(|text| Value::name(store.name(text).0));
            let whole = text::join(store, mem, before, given);
            if let Ok(whole) = whole.and_then(|whole| text::join(store, mem, whole, end)) {
                return whole;
            }
        }
        thread(interpreter)
            .missed
            .push("an address that an unknown changes the form of");
    }
    Value::name(store.name(url).0)
}

/// HTML §4.2.3 The base element.
pub const BASE: &[Built] = &[does("href", of_base)];

/// The getter of a base element's `href`, which is resolved against the document's own address.
fn of_base(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, name) = (call.this_node(), QName::plain(call.store().name("href")));
    let given = attributes::get(call.mem, this, name).unwrap_or(Value::name(Name::EMPTY.0));
    let own = of_document(call.interpreter.store, call.mem, call.mem.get(this).owner());
    let own = Value::name(call.interpreter.store.intern(own).0);
    let found = resolve_with(call.interpreter, call.mem, (own, Encoding::UTF_8), given);
    Ok(match found {
        Resolved::Is(url) => url,
        Resolved::Bad => given,
    })
}

/// The getter of a document's `URL`: the page's is what `location.href` gives.
pub fn url(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    if this == window::document(s.interpreter, s.mem) {
        return window::href(s);
    }
    let address = of_document(s.interpreter.store, s.mem, this);
    Next::Return(Value::name(s.interpreter.store.intern(address).0))
}

/// The getter of a node's `baseURI`.
pub fn base_uri(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let document = s.mem.get(this).owner();
    let (base, is_given) = base(s.interpreter, s.mem, document);
    let own = window::window(s.interpreter, s.mem);
    let is_own = document == s.mem.get(own).document && window::principal(s.mem, own) == own;
    if !is_given && is_own && root::base(s.interpreter, s.mem).is_none() {
        return window::href(s);
    }
    Next::Return(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_origin_has_no_name_of_a_person() {
        let origin = |address| parts(address)[8].1.to_string();
        assert_eq!(origin("http://b.test%20:x@a.test:8/@y"), "http://a.test:8");
        assert_eq!(origin("https://a.test/@y"), "https://a.test");
        assert_eq!(origin("https://[::1]:8/"), "https://[::1]:8");
        assert_eq!(origin("data:text/html,@"), "null");
        assert!(is_of_origin("http://b.test@a.test/", "http://a.test"));
        assert!(is_of_origin("blob:https://a.test:8/x", "https://a.test:8"));
        assert!(!is_of_origin("blob:null/x", "https://a.test:8"));
    }
}
