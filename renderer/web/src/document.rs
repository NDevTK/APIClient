//! DOM §4.5 Interface Document and §4.5.1 Interface DOMImplementation, and what HTML §3.1 adds to a document's tree.

use crate::address;
use crate::collection::{self, Filter, of_document};
use crate::custom_elements;
use crate::element::{
    by_class_name, by_tag_name, by_tag_name_ns, extract, is_element_name, lowered,
};
use crate::event;
use crate::exception;
use crate::focus;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::loading;
use crate::member::{Act, Built, NEW, attribute, does, steps};
use crate::node::{clone, document_element, name_of};
use crate::platform;
use crate::reopen;
use crate::script::child_text;
use crate::tasks::{self, Ready};
use crate::tree::{self, Mode, PIECE, or_null};
use crate::window;
use renderer_content::store::Name;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Space, Tree, flag};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::date;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue};
use renderer_js::property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

/// A document that no window shows, of the interface.
pub fn unshown(interpreter: &mut Interpreter<'_>, mem: &mut Mem, home: Home) -> Ref<Node> {
    let r = node::document(mem, home, interpreter.realm);
    platform::unforgeable(interpreter, mem, r, Home::Document);
    r
}

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let r = unshown(call.interpreter, call.mem, Home::Document);
        platform::made(call, r)
    }),
    does("implementation", |call| {
        let (this, key) = (
            call.this_node(),
            platform::own_name(call.store(), "implementation"),
        );
        if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
            return Ok(kept.value);
        }
        let r = platform::make(
            call.interpreter,
            call.mem,
            Home::DOMImplementation,
            Value::object(this),
        );
        let r = Value::object(r);
        platform::keep(call.interpreter, call.mem, this, key, r);
        Ok(r)
    }),
    steps("URL", 1, address::url),
    steps("documentURI", 1, address::url),
    does("compatMode", |call| {
        let quirks = call.mem.get(call.this_node()).has(flag::QUIRKS);
        Ok(name(call, if quirks { "BackCompat" } else { "CSS1Compat" }))
    }),
    // Residual: every document is given as text, so its "encoding" is UTF-8. The bytes of one, with what its reply and its markup say
    // of them, bring another; until then a page of a legacy encoding is told the wrong name here and in the queries it sends.
    does("characterSet", |call| Ok(encoding(call))),
    does("charset", |call| Ok(encoding(call))),
    does("inputEncoding", |call| Ok(encoding(call))),
    does("contentType", |call| {
        let this = call.this_node();
        let otherwise = match node::is_html_document(call.mem, this) {
            true => loading::HTML,
            false => "application/xml",
        };
        let key = platform::own_name(call.store(), "type");
        let kept = call.interpreter.own_name(call.mem, this, key);
        Ok(kept.map_or_else(|| name(call, otherwise), |kept| kept.value))
    }),
    // Residual: the time that the reply says the page was changed at. The visit's messages bring it; until then every page is as old as its
    // visit, as one without that header is.
    does("lastModified", |call| {
        let interpreter = &*call.interpreter;
        let of = tasks::origin(interpreter, call.mem);
        let of = date::parts(of + interpreter.person.offset(of));
        let text = format!(
            "{:02}/{:02}/{:04} {:02}:{:02}:{:02}",
            of.month + 1,
            of.date,
            of.year,
            of.hour,
            of.minute,
            of.second
        );
        Ok(text::of_str(call.mem, &text))
    }),
    attribute(
        "designMode",
        |call| {
            let is_on = node::is_designed(call.mem, call.this_node());
            Ok(name(call, if is_on { "on" } else { "off" }))
        },
        |call| {
            let given = call.text_of(0).expect("a DOMString").to_string();
            let is_on = match &given.to_ascii_lowercase()[..] {
                "on" => true,
                "off" => false,
                _ => return Ok(Value::UNDEFINED),
            };
            let this = call.this_node();
            node::set_designed(call.mem, this, is_on);
            Changes::note(call.mem, this);
            Ok(Value::UNDEFINED)
        },
    ),
    does("rootElement", |call| {
        let root = document_element(call.mem, call.this_node());
        let is_svg = |root: &Ref<Node>| {
            call.mem.get(*root).name() == QName::svg(call.interpreter.store.name("svg"))
        };
        Ok(root
            .some()
            .filter(is_svg)
            .map_or(Value::NULL, Value::object))
    }),
    does("doctype", |call| {
        let mut children = node::children(call.mem, call.this_node());
        let found = children.find(|child| call.mem.get(*child).is_a(Kind::Doctype));
        Ok(or_null(found.unwrap_or(Ref::NONE)))
    }),
    does("documentElement", |call| {
        Ok(or_null(document_element(call.mem, call.this_node())))
    }),
    // HTML §3.1.5 DOM tree accessors.
    does("head", |call| Ok(or_null(head(call.mem, call.this_node())))),
    Built {
        name: "body",
        does: Act::Now(|call| Ok(or_null(body(call.mem, call.this_node())))),
        sets: Some(Act::Steps(0, set_body)),
    },
    Built {
        name: "title",
        does: Act::Steps(1, title),
        sets: Some(Act::Steps(2, set_title)),
    },
    does("getElementsByTagName", by_tag_name),
    does("getElementsByTagNameNS", by_tag_name_ns),
    does("getElementsByClassName", by_class_name),
    does("getElementsByName", |call| {
        let name = call.given(0);
        collection::live(call, Filter::ByName, [name, Value::HOLE], &[])
    }),
    does("createElement", |call| {
        let units = text::units(call.store(), call.mem, call.given(0));
        if !is_element_name(&units) {
            let why = format!(
                "The tag name provided ('{}') is not a valid name.",
                String::from_utf16_lossy(&units)
            );
            return Err(exception::throw(call, "InvalidCharacterError", &why));
        }
        let (this, store, name) = (call.this_node(), call.interpreter.store, call.name_of(0));
        // The namespace is HTML's in an HTML document, and in one whose content type is that of XHTML.
        let name = if node::is_html_document(call.mem, this) {
            QName::html(lowered(store, name))
        } else {
            let key = platform::own_name(store, "type");
            let kind = property::kept(store, call.mem, this, key);
            let xhtml = Value::name(store.name("application/xhtml+xml").0);
            match kind == Some(xhtml) {
                true => QName::html(name),
                false => QName::plain(name),
            }
        };
        custom_elements::created(call, name, 1)
    }),
    does("createElementNS", |call| {
        let (uri, prefix, local) = extract(call, 0, 1, false)?;
        let store = call.interpreter.store;
        let name = QName::written(store, uri.as_ref(), prefix.as_ref(), &local);
        custom_elements::created(call, name, 2)
    }),
    does("createEvent", |call| {
        let given = call
            .text_of(0)
            .map_or(String::new(), |name| name.to_string());
        match event::create_bare(call, &given.to_ascii_lowercase()) {
            Some(event) => Ok(Value::object(event)),
            None => {
                let why = format!("The provided event type ('{given}') is invalid.");
                Err(exception::throw(call, "NotSupportedError", &why))
            }
        }
    }),
    does("createDocumentFragment", |call| {
        let this = call.this_node();
        Ok(Value::object(node::fragment(
            call.mem,
            this,
            QName::plain(Name::EMPTY),
        )))
    }),
    does("createTextNode", |call| {
        let (this, data) = (call.this_node(), call.given(0));
        Ok(Value::object(node::text(call.mem, this, data)))
    }),
    does("createCDATASection", |call| {
        let (this, data) = (call.this_node(), call.given(0));
        if node::is_html_document(call.mem, this) {
            let why = "This operation is not supported for HTML documents.";
            return Err(exception::throw(call, "NotSupportedError", why));
        }
        if has(call, 0, "]]>") {
            let why =
                "String cannot contain ']]>' since that is the end delimiter of a CData section.";
            return Err(exception::throw(call, "InvalidCharacterError", why));
        }
        Ok(Value::object(node::cdata_section(call.mem, this, data)))
    }),
    does("createComment", |call| {
        let (this, data) = (call.this_node(), call.given(0));
        Ok(Value::object(node::comment(call.mem, this, data)))
    }),
    does("createProcessingInstruction", |call| {
        let target = text::units(call.store(), call.mem, call.given(0));
        if !is_xml_name(&target) || has(call, 1, "?>") {
            let why = "The target or the data is not one of a processing instruction.";
            return Err(exception::throw(call, "InvalidCharacterError", why));
        }
        let (this, target, data) = (call.this_node(), call.name_of(0), call.given(1));
        Ok(Value::object(node::instruction(
            call.mem, this, target, data,
        )))
    }),
    steps("importNode", 4, |s| clone(s, true)),
    steps("adoptNode", 1, adopt),
];

/// HTML §3.1.5 DOM tree accessors, the collections.
pub const COLLECTIONS: &[Built] = &[
    does("all", collection::all),
    does("images", |call| {
        of_document(call, "images", [Name::IMG; 2], None)
    }),
    does("embeds", |call| {
        of_document(call, "embeds", [Name::EMBED; 2], None)
    }),
    does("links", |call| {
        let href = Name::HREF;
        of_document(call, "links", [Name::A, Name::AREA], Some(href))
    }),
    does("forms", |call| {
        of_document(call, "forms", [Name::FORM; 2], None)
    }),
    does("scripts", |call| {
        of_document(call, "scripts", [Name::SCRIPT; 2], None)
    }),
    // §16.3.3: there are none any more.
    does("applets", |call| {
        of_document(call, "applets", [Name::APPLET; 2], Some(Name::EMPTY))
    }),
    does("anchors", |call| {
        of_document(call, "anchors", [Name::A; 2], Some(Name::NAME))
    }),
];

/// HTML §3.1.3 and §3.1.5, what a document says of its loading.
pub const LOADING: &[Built] = &[
    does("readyState", |call| {
        let is_ours = call.this_node() == window::document(call.interpreter, call.mem);
        let all = tasks::of(call.interpreter, call.mem);
        let r = call.this_node();
        let ready = if is_ours {
            call.mem.get(all).ready.into()
        } else {
            reopen::apart(call.interpreter, call.mem, r).0 as u32
        };
        Ok(name(call, Ready::text(ready)))
    }),
    does("currentScript", |call| {
        let is_ours = call.this_node() == window::document(call.interpreter, call.mem);
        let all = tasks::of(call.interpreter, call.mem);
        Ok(if is_ours {
            call.mem.get(all).script
        } else {
            Value::NULL
        })
    }),
    does("defaultView", |call| {
        let is_ours = call.this_node() == window::document(call.interpreter, call.mem);
        let own = frames::current(call.interpreter, call.mem);
        Ok(if is_ours && frames::is_alive(call.mem, own) {
            Value::object(call.interpreter.intrinsic(call.mem, Intrinsic::Global))
        } else {
            Value::NULL
        })
    }),
];

pub const IMPLEMENTATION: &[Built] = &[
    does("createDocumentType", |call| {
        let units = text::units(call.store(), call.mem, call.given(0));
        if units
            .iter()
            .any(|unit| crate::reflect::is_space(*unit) || matches!(unit, 0 | 0x3E))
        {
            let why = "The qualified name is not a valid name of a doctype.";
            return Err(exception::throw(call, "InvalidCharacterError", why));
        }
        let (document, name) = (implementation_of(call), call.name_of(0));
        let (public, system) = (call.given(1), call.given(2));
        Ok(Value::object(node::doctype(
            call.mem, document, name, public, system,
        )))
    }),
    does("createDocument", |call| {
        let store = call.interpreter.store;
        let is_empty = text::len(store, call.mem, call.given(1)) == 0;
        let name = if is_empty {
            None
        } else {
            let (uri, prefix, local) = extract(call, 0, 1, false)?;
            Some(QName::written(store, uri.as_ref(), prefix.as_ref(), &local))
        };
        let document = unshown(call.interpreter, call.mem, Home::XMLDocument);
        if let Some(doctype) = call.given_node(2).some() {
            if !call.mem.get(doctype).parent().is_none() {
                tree::remove(call.interpreter.store, call.mem, doctype);
            }
            node::set_owner(call.interpreter.store, call.mem, doctype, document);
            node::append(call.mem, document, doctype);
        }
        if let Some(name) = name {
            let element = node::element(store, call.mem, document, name, Ref::NONE, 0);
            node::append(call.mem, document, element);
            let kind = match call.mem.get(element).name().space() {
                Space::Svg => Some("image/svg+xml"),
                Space::Html => Some("application/xhtml+xml"),
                _ => None,
            };
            if let Some(kind) = kind {
                let (key, kind) = (platform::own_name(store, "type"), self::name(call, kind));
                platform::keep(call.interpreter, call.mem, document, key, kind);
            }
        }
        Ok(Value::object(document))
    }),
    does("createHTMLDocument", |call| {
        let store = call.interpreter.store;
        let (title, empty) = (call.given(0), Value::name(Name::EMPTY.0));
        let document = unshown(call.interpreter, call.mem, Home::HTMLDocument);
        let mem = &mut *call.mem;
        let element = |mem: &mut Mem, name: Name, parent: Ref<Node>| {
            let r = node::element(store, mem, document, QName::html(name), Ref::NONE, 0);
            node::append(mem, parent, r);
            r
        };
        let doctype = node::doctype(mem, document, Name::HTML, empty, empty);
        node::append(mem, document, doctype);
        let html = element(mem, Name::HTML, document);
        let head = element(mem, Name::HEAD, html);
        if title != Value::HOLE {
            let of = element(mem, Name::TITLE, head);
            let data = node::text(mem, document, title);
            node::append(mem, of, data);
        }
        element(mem, Name::BODY, html);
        Ok(Value::object(document))
    }),
    does("hasFeature", |_| Ok(Value::TRUE)),
];

fn name(call: &Call<'_, '_>, text: &str) -> Value {
    Value::name(call.store().name(text).0)
}

fn implementation_of(call: &Call<'_, '_>) -> Ref<Node> {
    node::of_value(platform::state(call.mem, call.this_node()))
}

/// Whether argument `i` has this text in it.
fn has(call: &Call<'_, '_>, i: usize, part: &str) -> bool {
    let units = text::units(call.store(), call.mem, call.given(i));
    let part: Vec<u16> = part.encode_utf16().collect();
    units.windows(part.len()).any(|at| at == part)
}

/// XML §2.3 Common Syntactic Constructs, `Name`.
fn is_xml_name(units: &[u16]) -> bool {
    let starts = |c: char| {
        matches!(c, ':' | '_' | 'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
            | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}' | '\u{2070}'..='\u{218F}'
            | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}' | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}'
            | '\u{10000}'..='\u{EFFFF}')
    };
    let goes_on = |c: char| {
        starts(c)
            || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
    };
    let all: Result<Vec<char>, _> = char::decode_utf16(units.iter().copied()).collect();
    all.is_ok_and(|all| all.first().is_some_and(|c| starts(*c)) && all.iter().all(|c| goes_on(*c)))
}

fn child_of(mem: &Mem, parent: Ref<Node>, names: &[Name]) -> Ref<Node> {
    let is_one = |r: &Ref<Node>| {
        let node = mem.get(*r);
        node.is_a(Kind::Element) && names.iter().any(|name| node.name() == QName::html(*name))
    };
    node::children(mem, parent)
        .find(is_one)
        .unwrap_or(Ref::NONE)
}

/// DOM §4.5: the name of the document's encoding.
fn encoding(call: &Call<'_, '_>) -> Value {
    let of = node::encoding(call.mem, call.this_node());
    Value::name(call.interpreter.store.name(of.name()).0)
}

/// HTML §3.1.5 "the html element", if the document element is one.
fn html(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    let root = document_element(mem, document).some()?;
    (mem.get(root).name() == QName::html(Name::HTML)).then_some(root)
}

/// HTML §3.1.5 "the head element".
pub fn head(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    html(mem, document).map_or(Ref::NONE, |html| child_of(mem, html, &[Name::HEAD]))
}

/// HTML §3.1.5 "the body element", which may be a frameset.
pub fn body(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    let names = [Name::BODY, Name::FRAMESET];
    html(mem, document).map_or(Ref::NONE, |html| child_of(mem, html, &names))
}

/// HTML §3.1.5 "the title element" of the document from the node `at` on: found, or none, or how far the search came.
fn title_element(
    mem: &Mem,
    document: Ref<Node>,
    at: Ref<Node>,
) -> Result<Option<Ref<Node>>, Ref<Node>> {
    let root = document_element(mem, document);
    let svg = QName::svg(Name::SVG);
    if root.some().is_some_and(|root| mem.get(root).name() == svg) {
        let is_title = |r: &Ref<Node>| mem.get(*r).name() == QName::svg(Name::TITLE);
        return Ok(node::children(mem, root).find(is_title));
    }
    let mut next = at;
    for _ in 0..PIECE {
        let Some((after, _)) = node::after(mem, document, next) else {
            return Ok(None);
        };
        next = after;
        if mem.get(next).name() == QName::html(Name::TITLE) {
            return Ok(Some(next));
        }
    }
    Err(next)
}

/// The document's title at once, for who shows it.
pub fn title_of(store: &Store, mem: &mut Mem, document: Ref<Node>) -> Value {
    let mut found = Err(document);
    while let Err(at) = found {
        found = title_element(mem, document, at);
    }
    let found = found.unwrap_or(None);
    let whole = found.and_then(|found| child_text(store, mem, found).ok());
    whole.map_or(Value::name(Name::EMPTY.0), |whole| {
        collapsed(store, mem, whole)
    })
}

/// Infra §4.7 "strip and collapse ASCII whitespace".
fn collapsed(store: &Store, mem: &mut Mem, whole: Value) -> Value {
    let units = text::units(store, mem, whole);
    let is_space = |unit: &u16| matches!(*unit, 0x09 | 0x0A | 0x0C | 0x0D | 0x20);
    let words = units.split(is_space).filter(|word| !word.is_empty());
    let words = words.collect::<Vec<_>>().join(&0x20);
    if words[..] == units[..] {
        whole
    } else {
        text::of_units(mem, &words)
    }
}

/// The getter steps of `title`.
fn title(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    if s.stage() == 0 {
        let document = s.object(B);
        return s.give(AT, Value::object(document), 1);
    }
    let (document, at) = (s.object(B), s.object(AT));
    let found = match title_element(s.mem, document, at) {
        Ok(found) => found,
        Err(at) => {
            s.work.charge(PIECE as u64);
            return s.give(AT, Value::object(at), 1);
        }
    };
    let Some(found) = found else {
        return Next::Return(Value::name(Name::EMPTY.0));
    };
    let store = s.interpreter.store;
    let whole = match child_text(store, s.mem, found) {
        Ok(whole) => whole,
        Err(fault) => return s.fault(fault),
    };
    Next::Return(collapsed(store, s.mem, whole))
}

/// The setter steps of `title`.
fn set_title(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const FOUND: i32 = 2;
    let document = s.object(B);
    if s.stage() == 0 {
        return s.give(AT, Value::object(document), 1);
    }
    if s.stage() != FOUND {
        let at = s.object(AT);
        let found = match title_element(s.mem, document, at) {
            Ok(found) => found.unwrap_or(Ref::NONE),
            Err(at) => {
                s.work.charge(PIECE as u64);
                return s.give(AT, Value::object(at), 1);
            }
        };
        let root = document_element(s.mem, document);
        let is_of = |space: Space| {
            root.some()
                .is_some_and(|r| s.mem.get(r).name().space() == space)
        };
        let (is_svg, is_html) = (is_of(Space::Svg), is_of(Space::Html));
        let parent = if is_svg { root } else { head(s.mem, document) };
        if found.is_none() && parent.is_none() || !is_svg && !is_html {
            return Next::Return(Value::UNDEFINED);
        }
        if found.is_none() {
            let name = if is_svg {
                QName::svg(Name::TITLE)
            } else {
                QName::html(Name::TITLE)
            };
            let new = node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0);
            s.set(AT, Value::object(new));
            let before = if is_svg {
                s.mem.get(root).first()
            } else {
                Ref::NONE
            };
            return tree::insert_then(s, new, parent, before, Mode::Insert, OWN + 1, FOUND);
        }
        return s.give(AT, Value::object(found), FOUND);
    }
    let (at, given) = (s.object(AT), s.given(0));
    let new = if text::len(s.interpreter.store, s.mem, given) == 0 {
        Ref::NONE
    } else {
        node::text(s.mem, document, given)
    };
    tree::replace_all(s, new, at)
}

/// The setter steps of `body`.
fn set_body(s: &mut Step<'_, '_>) -> Next {
    let (document, new) = (s.object(B), s.given_node(0));
    let is_body = new.some().is_some_and(|new| {
        let name = s.mem.get(new).name();
        name == QName::html(Name::BODY) || name == QName::html(Name::FRAMESET)
    });
    if !is_body {
        let why = match new.some() {
            None => "The 1st argument provided is either null, or an invalid HTMLElement object."
                .to_owned(),
            Some(new) => {
                let store = s.interpreter.store;
                let name = store.text(name_of(store, s.mem, new));
                format!(
                    "The new body element is of type '{name}'. It must be either a 'BODY' or 'FRAMESET' element."
                )
            }
        };
        return exception::next(s, "HierarchyRequestError", &why);
    }
    let old = body(s.mem, document);
    if old == new {
        return Next::Return(Value::UNDEFINED);
    }
    if let Some(old) = old.some() {
        let parent = s.mem.get(old).parent();
        return tree::insert_last(s, new, parent, old, Value::UNDEFINED, Mode::Replace);
    }
    let Some(root) = document_element(s.mem, document).some() else {
        return exception::next(s, "HierarchyRequestError", "No document element exists.");
    };
    tree::insert_last(s, new, root, Ref::NONE, Value::UNDEFINED, Mode::Insert)
}

/// adoptNode().
fn adopt(s: &mut Step<'_, '_>) -> Next {
    let (document, root) = (s.object(B), s.given_node(0));
    if s.stage() == 0 {
        let node = s.mem.get(root);
        if node.is_a(Kind::Document) {
            let why = "The node provided is of type '#document', which may not be adopted.";
            return exception::next(s, "NotSupportedError", why);
        }
        if node.is(Class::ShadowRoot) {
            let why = "The node provided is a shadow root, which may not be adopted.";
            return exception::next(s, "HierarchyRequestError", why);
        }
        if node.is_a(Kind::Attribute) {
            // One of an element leaves it.
            if let Some(element) = node::attribute_element(s.mem, root).some() {
                let name = s.mem.get(root).name();
                crate::element::change_of(s.interpreter, s.mem, element, name, None);
            }
        } else if !node.parent().is_none() {
            need!(focus::lose(s, root, OWN, 0));
            tree::remove(s.interpreter.store, s.mem, root);
        }
        if s.mem.get(root).owner() == document {
            return Next::Return(Value::object(root));
        }
        return s.give(OWN, Value::object(root), 1);
    }
    let at = s.object(OWN);
    match tree::adopt(s, root, at, document) {
        Some(at) => s.give(OWN, Value::object(at), 1),
        None => {
            Changes::note(s.mem, document);
            Next::Return(Value::object(root))
        }
    }
}
