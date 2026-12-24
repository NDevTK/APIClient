//! HTML §2.4 URLs: the address of a document, what its relative ones are resolved against, and the resolving.

use crate::given::Given;
use crate::member::{Built, does, thread};
use crate::window;
use renderer_base::Text;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, Step};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

/// The place of the page's whole address among the sources of a window.
const HREF: usize = 1;

/// DOM §4.5 "URL" of a document, as text.
fn of_document(store: &Store, mem: &Mem, document: Ref<Node>) -> Text {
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
fn base(store: &Store, mem: &Mem, document: Ref<Node>) -> (Option<Url>, bool) {
    let own = Url::parse(&of_document(store, mem, document).to_string(), None);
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
            // "Set the frozen base URL". Of a base that is no address Chrome 159 makes about:blank, the standard the document's own.
            let found = Url::parse(&text::whole(store, mem, href).to_string(), own.as_ref());
            return match found {
                Some(url) if matches!(url.scheme(), "data" | "javascript") => (own, false),
                Some(url) => (Some(url), true),
                None => (Url::parse("about:blank", None), true),
            };
        }
    }
    (own, false)
}

/// "Document base URL", serialized.
pub fn base_of(store: &Store, mem: &Mem, document: Ref<Node>) -> String {
    let base = base(store, mem, document).0;
    base.map_or("about:blank".to_owned(), |base| base.as_str().to_owned())
}

/// An address that was given, against the base of a document.
pub enum Resolved {
    Is(Value),
    /// It is none.
    Bad,
}

/// HTML §2.4.2 "encoding-parse-and-serialize a URL".
///
/// Residual: what came from an unknown stays known as such where the parser leaves the text as it was given, behind what the base
/// puts before it. Elsewhere, as in `..` before it or a letter that is written with `%`, the address is a plain text, and who
/// runs the page is told of it. A parser that says which of its units came from where ends that. The query is written as in a
/// document in UTF-8; the encoding that a document was decoded from has to come with it before one in another asks as Chrome does.
pub fn resolve(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    given: Value,
) -> Resolved {
    let store: &Store = interpreter.store;
    let base = base(store, mem, document).0;
    resolve_with(interpreter, mem, base.as_ref(), given)
}

pub fn resolve_with(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    base: Option<&Url>,
    given: Value,
) -> Resolved {
    let store: &Store = interpreter.store;
    let text = text::whole(store, mem, given).to_string();
    let Some(url) = Url::parse(&text, base) else {
        return Resolved::Bad;
    };
    let url = url.as_str();
    if url == text {
        return Resolved::Is(given);
    }
    if text::has_parts(store, mem, given) {
        if let Some(before) = url.strip_suffix(&text) {
            let before = Value::name(store.name(before).0);
            if let Ok(whole) = text::join(store, mem, before, given) {
                return Resolved::Is(whole);
            }
        }
        thread(interpreter)
            .missed
            .push("an address that an unknown changes the form of");
    }
    Resolved::Is(Value::name(store.name(url).0))
}

/// HTML §4.2.3 The base element.
pub const BASE: &[Built] = &[does("href", of_base)];

/// The getter of a base element's `href`, which is resolved against the document's own address.
fn of_base(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, name) = (call.this_node(), QName::plain(call.store().name("href")));
    let given = attributes::get(call.mem, this, name).unwrap_or(Value::name(Name::EMPTY.0));
    let own = of_document(call.interpreter.store, call.mem, call.mem.get(this).owner());
    let own = Url::parse(&own.to_string(), None);
    let found = resolve_with(call.interpreter, call.mem, own.as_ref(), given);
    Ok(match found {
        Resolved::Is(url) => url,
        Resolved::Bad => given,
    })
}

/// The getter of a document's `URL`: the page's is what `location.href` gives.
pub fn url(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    if this == window::document(s.interpreter, s.mem) {
        return window::read::<HREF>(s);
    }
    let address = of_document(s.interpreter.store, s.mem, this);
    Next::Return(Value::name(s.interpreter.store.intern(address).0))
}

/// The getter of a node's `baseURI`.
pub fn base_uri(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let document = s.mem.get(this).owner();
    let store: &Store = s.interpreter.store;
    let (base, is_given) = base(store, s.mem, document);
    if !is_given && document == window::document(s.interpreter, s.mem) {
        return window::read::<HREF>(s);
    }
    let base = base.as_ref().map_or("about:blank", Url::as_str);
    Next::Return(Value::name(store.name(base).0))
}
