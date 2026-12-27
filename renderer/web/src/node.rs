//! DOM §4.4 Interface Node.

use crate::address;
use crate::attr;
use crate::character_data::set_whole;
use crate::collection::{self, Filter};
use crate::convert::given_back;
use crate::element;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::html_element;
use crate::image;
use crate::member::{Built, attribute, does, steps};
use crate::shadow;
use crate::tree::{self, Mode, PIECE, or_null};
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_dom::custom;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree, attributes, flag, observe, ranges};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue};
use renderer_js::operate;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::{self, Question};

/// The root of `this`, whose walk goes on in the first own cell; with `composed` the shadow-including one.
macro_rules! need_root {
    ($s:ident, $composed:expr) => {{
        let composed = $composed;
        let mut at = if $s.stage() == 0 {
            $s.object(B)
        } else {
            $s.object(OWN)
        };
        let mut left = PIECE;
        loop {
            let node = $s.mem.get(at);
            let above = match node.parent().some() {
                None if composed && node.is(Class::ShadowRoot) => node.host(),
                above => above.unwrap_or(Ref::NONE),
            };
            if above.is_none() {
                break at;
            }
            at = above;
            left -= 1;
            if left == 0 {
                $s.work.charge(PIECE as u64);
                return $s.give(OWN, Value::object(at), 1);
            }
        }
    }};
}

pub const MEMBERS: &[Built] = &[
    does("nodeType", |call| {
        Ok(Value::int(call.mem.get(call.this_node()).kind() as i32))
    }),
    does("nodeName", |call| {
        let this = call.this_node();
        Ok(Value::name(name_of(call.store(), call.mem, this).0))
    }),
    steps("baseURI", 1, address::base_uri),
    steps("isConnected", 1, |s| {
        let root = need_root!(s, true);
        s.return_boolean(s.mem.get(root).is_a(Kind::Document))
    }),
    does("ownerDocument", |call| {
        let this = call.this_node();
        let node = call.mem.get(this);
        Ok(if node.is_a(Kind::Document) {
            Value::NULL
        } else {
            Value::object(node.owner())
        })
    }),
    steps("getRootNode", 1, |s| {
        let composed = s.given_field(0, 0) == Value::TRUE;
        let root = need_root!(s, composed);
        Next::Return(Value::object(root))
    }),
    does("parentNode", |call| {
        Ok(or_null(call.mem.get(call.this_node()).parent()))
    }),
    does("parentElement", |call| {
        Ok(or_null(parent_element(call.mem, call.this_node())))
    }),
    does("hasChildNodes", |call| {
        let first = call.mem.get(call.this_node()).first();
        Ok(Value::boolean(!first.is_none()))
    }),
    does("childNodes", |call| {
        collection::kept(call, "childNodes", Filter::Children)
    }),
    does("firstChild", |call| {
        Ok(or_null(call.mem.get(call.this_node()).first()))
    }),
    does("lastChild", |call| {
        Ok(or_null(call.mem.get(call.this_node()).last()))
    }),
    does("previousSibling", |call| {
        Ok(or_null(call.mem.get(call.this_node()).previous()))
    }),
    does("nextSibling", |call| {
        Ok(or_null(call.mem.get(call.this_node()).next()))
    }),
    attribute("nodeValue", node_value, |call| {
        let this = call.this_node();
        let value = call.text_or_empty(0);
        if node::has_data(call.mem.get(this)) {
            set_whole(call.interpreter.store, call.mem, this, value);
        } else if call.mem.get(this).is_a(Kind::Attribute) {
            attr::set_value(call.interpreter, call.mem, this, value);
        }
        Ok(Value::UNDEFINED)
    }),
    Built {
        name: "textContent",
        does: crate::member::Act::Steps(2, text_content),
        sets: Some(crate::member::Act::Steps(0, set_text_content)),
    },
    steps("normalize", 2, normalize),
    steps("cloneNode", 3, |s| clone(s, false)),
    steps("isEqualNode", 2, is_equal),
    does("isSameNode", |call| {
        Ok(Value::boolean(call.argument(0) == call.this))
    }),
    steps("compareDocumentPosition", 4, compare_position),
    steps("contains", 1, |s| {
        let this = s.object(B);
        if s.stage() == 0 {
            let other = s.given(0);
            return s.give(OWN, other, 1);
        }
        let mut at = node::of_value(s.at(OWN));
        for _ in 0..PIECE {
            if at.is_none() || at == this {
                return s.return_boolean(!at.is_none());
            }
            at = s.mem.get(at).parent();
        }
        s.work.charge(PIECE as u64);
        s.give(OWN, node::value(at), 1)
    }),
    does("lookupPrefix", |call| {
        let uri = call.text_of(0).filter(|uri| !uri.is_empty());
        let element = names_element(call.mem, call.this_node());
        Ok(
            match uri.and_then(|uri| prefix_for(call.store(), call.mem, element, &uri)) {
                Some(prefix) => Value::name(call.store().intern(prefix).0),
                None => Value::NULL,
            },
        )
    }),
    does("lookupNamespaceURI", |call| {
        let prefix = call.text_of(0).filter(|prefix| !prefix.is_empty());
        let element = names_element(call.mem, call.this_node());
        Ok(
            match namespace_for(call.store(), call.mem, element, prefix.as_ref()) {
                Some(uri) => Value::name(call.store().intern(uri).0),
                None => Value::NULL,
            },
        )
    }),
    does("isDefaultNamespace", |call| {
        let uri = call.text_of(0).filter(|uri| !uri.is_empty());
        let element = names_element(call.mem, call.this_node());
        let found = namespace_for(call.store(), call.mem, element, None);
        Ok(Value::boolean(found == uri))
    }),
    steps("insertBefore", 0, |s| {
        let (new, before) = (s.given_node(0), s.given_node(1));
        let parent = s.object(B);
        tree::insert_last(s, new, parent, before, Value::object(new), Mode::Insert)
    }),
    steps("appendChild", 0, |s| {
        let (new, parent) = (s.given_node(0), s.object(B));
        tree::insert_last(s, new, parent, Ref::NONE, Value::object(new), Mode::Insert)
    }),
    steps("replaceChild", 0, |s| {
        let (new, child) = (s.given_node(0), s.given_node(1));
        let parent = s.object(B);
        tree::insert_last(s, new, parent, child, Value::object(child), Mode::Replace)
    }),
    does("removeChild", |call| {
        let (this, child) = (call.this_node(), call.given_node(0));
        if call.mem.get(child).parent() != this {
            let why = "The node to be removed is not a child of this node.";
            return Err(exception::throw(call, "NotFoundError", why));
        }
        tree::remove_for(call, child, Value::object(child))
    }),
];

/// DOM §4.4 nodeName, of an element its "HTML-uppercased qualified name".
pub fn name_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Name {
    let node = mem.get(r);
    match node.kind() {
        Kind::Element => tag_name(store, mem, r),
        Kind::Attribute => node.name().qualified(store),
        Kind::Text => store.name("#text"),
        Kind::CDataSection => store.name("#cdata-section"),
        Kind::Comment => store.name("#comment"),
        Kind::Document => store.name("#document"),
        Kind::Fragment => store.name("#document-fragment"),
        Kind::ProcessingInstruction | Kind::Doctype => node.name().local(),
    }
}

/// DOM §4.9 "HTML-uppercased qualified name".
pub fn tag_name(store: &Store, mem: &Mem, r: Ref<Node>) -> Name {
    let node = mem.get(r);
    let name = node::written(store, mem, r).qualified(store);
    let is_html = node::is_html_document(mem, node.owner());
    if !is_html || !node.name().is_html() {
        return name;
    }
    let lower = |unit: &u16| (0x61..=0x7A).contains(unit);
    let upper = |unit: u16| if lower(&unit) { unit - 0x20 } else { unit };
    let units: Vec<u16> = store.text(name).units().map(upper).collect();
    store.intern(Text::from_units(&units))
}

pub fn parent_element(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let parent = mem.get(r).parent();
    match parent.some() {
        Some(parent) if mem.get(parent).is_a(Kind::Element) => parent,
        _ => Ref::NONE,
    }
}

fn node_value(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let node = call.mem.get(call.this_node());
    if node.is_a(Kind::Attribute) {
        return Ok(attributes::value_of(call.mem, call.this_node()));
    }
    Ok(if node::has_data(node) {
        node.data()
    } else {
        Value::NULL
    })
}

/// The textContent getter: "descendant text content".
pub fn text_content(s: &mut Step<'_, '_>) -> Next {
    const TEXT: usize = OWN;
    const AT: usize = OWN + 1;
    let this = s.object(B);
    if s.stage() == 0 {
        let node = s.mem.get(this);
        return match node.kind() {
            Kind::Element | Kind::Fragment => {
                s.set(TEXT, Value::name(Name::EMPTY.0));
                s.give(AT, Value::object(this), 1)
            }
            Kind::Document | Kind::Doctype => Next::Return(Value::NULL),
            Kind::Attribute => {
                let value = attributes::value_of(s.mem, this);
                Next::Return(given_back(s.interpreter.store, s.mem, value))
            }
            _ => {
                let data = node.data();
                Next::Return(given_back(s.interpreter.store, s.mem, data))
            }
        };
    }
    let mut at = s.object(AT);
    let store = s.interpreter.store;
    for _ in 0..PIECE {
        let Some((next, _)) = node::after(s.mem, this, at) else {
            let text = s.at(TEXT);
            return Next::Return(given_back(store, s.mem, text));
        };
        at = next;
        let node = s.mem.get(at);
        if node.is_a(Kind::Text) || node.is_a(Kind::CDataSection) {
            let (before, data) = (s.frame[TEXT], node.data());
            s.frame[TEXT] = need!(s.join(before, data));
        }
    }
    s.work.charge(PIECE as u64);
    s.give(AT, Value::object(at), 1)
}

/// Whether nothing but this text is in the node, and nobody would hear that it is put there again.
fn is_text(s: &Step<'_, '_>, r: Ref<Node>, value: Value) -> bool {
    let (store, mem) = (s.interpreter.store, &*s.mem);
    let child = mem.get(r).first();
    if child.is_none() || !mem.get(child).next().is_none() || observe::is_on(mem, r) {
        return false;
    }
    let child = mem.get(child);
    matches!(child.kind(), Kind::Text | Kind::CDataSection)
        && operate::same_value(store, mem, child.data(), value)
}

/// What the path is asked of a text that is empty at hand and may be another.
pub fn emptiness(store: &Store, mem: &mut Mem, source: Value) -> Option<Question> {
    if !text::has_parts(store, mem, source) {
        return None;
    }
    let question = Question::Truth(given_back(store, mem, source));
    unknown::fixed(store, mem, question)
        .is_none()
        .then_some(question)
}

/// The textContent setter: "string replace all".
pub fn set_text_content(s: &mut Step<'_, '_>) -> Next {
    let (this, given) = (s.object(B), s.given(0));
    let value = if given == Value::NULL {
        Value::name(Name::EMPTY.0)
    } else {
        given
    };
    match s.mem.get(this).kind() {
        // As in Chrome 159 nothing changes where the text is what it was, unless somebody observes the document.
        Kind::Element | Kind::Fragment if is_text(s, this, value) => Next::Return(Value::UNDEFINED),
        Kind::Element | Kind::Fragment
            if text::len(s.interpreter.store, s.mem, value) == 0
                && let Some(question) = emptiness(s.interpreter.store, s.mem, value) =>
        {
            Next::Ask(question)
        }
        Kind::Element | Kind::Fragment => {
            let new = if text::len(s.interpreter.store, s.mem, value) == 0 {
                Ref::NONE
            } else {
                node::text(s.mem, s.mem.get(this).owner(), value)
            };
            tree::replace_all(s, new, this)
        }
        Kind::Document | Kind::Doctype => Next::Return(Value::UNDEFINED),
        Kind::Attribute => {
            attr::set_value(s.interpreter, s.mem, this, value);
            Next::Return(Value::UNDEFINED)
        }
        _ => {
            set_whole(s.interpreter.store, s.mem, this, value);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// normalize(): each run of texts becomes its first, and empty ones go.
fn normalize(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    let this = s.object(B);
    if s.stage() == 0 {
        return s.give(AT, Value::object(this), 1);
    }
    let mut at = s.object(AT);
    let store = s.interpreter.store;
    for _ in 0..PIECE {
        let Some((next, _)) = node::after(s.mem, this, at) else {
            return Next::Return(Value::UNDEFINED);
        };
        if !s.mem.get(next).is_a(Kind::Text) {
            at = next;
            continue;
        }
        let node = s.mem.get(next);
        let (data, before) = (node.data(), node.previous());
        if text::len(store, s.mem, data) == 0 {
            tree::remove(s.interpreter.store, s.mem, next);
            continue;
        }
        match before.some() {
            Some(before) if s.mem.get(before).is_a(Kind::Text) => {
                let old = s.mem.get(before).data();
                let joined = need!(s.join(old, data));
                node::set_data(s.mem, before, joined);
                ranges::joined(s.mem, next, before, text::len(store, s.mem, old));
                tree::remove(s.interpreter.store, s.mem, next);
            }
            _ => at = next,
        }
    }
    s.work.charge(PIECE as u64);
    s.give(AT, Value::object(at), 1)
}

/// "Clone a single node" that is no document, into the document.
fn clone_one(store: &Store, mem: &mut Mem, r: Ref<Node>, document: Ref<Node>) -> Ref<Node> {
    let node = mem.get(r);
    let name = node.name();
    match node.kind() {
        Kind::Element => {
            let flags = if node.has(flag::STARTED) {
                flag::STARTED
            } else {
                0
            };
            let old = node::attributes(mem, r);
            let pairs: Vec<Value> = Attributes::all(mem, old)
                .flat_map(|(name, value)| [name.value(), value])
                .collect();
            let copy = Attributes::of(mem, &pairs, renderer_heap::Cells::default(), false);
            let written = node::written(store, mem, r);
            let copy = node::element(store, mem, document, written, copy, flags);
            if name != QName::html(Name::OPTION) {
                node::copy_control(mem, r, copy);
            }
            let is = custom::is(mem, r);
            if is != Value::HOLE {
                custom::set_is(mem, copy, is);
            }
            if let Some(found) = custom::definition(store, mem, document, name, is) {
                let registry = custom::of(mem, copy).expect("the definition's");
                custom::upgrades(mem, registry, copy, found);
            }
            copy
        }
        Kind::Text => node::text(mem, document, node.data()),
        Kind::CDataSection => node::cdata_section(mem, document, node.data()),
        Kind::Comment => node::comment(mem, document, node.data()),
        Kind::ProcessingInstruction => node::instruction(mem, document, name.local(), node.data()),
        Kind::Doctype => {
            let (public, system) = node.identifiers();
            node::doctype(mem, document, name.local(), public, system)
        }
        Kind::Fragment => node::fragment(mem, document, name),
        Kind::Document => node::document_like(mem, r),
        Kind::Attribute => {
            let value = attributes::value_of(mem, r);
            node::attribute(mem, document, name, value)
        }
    }
}

/// "Clone a node" with what is in it, which cloneNode() and importNode() say in different ways: `B` is what is cloned.
///
/// A clonable shadow root is cloned with its host, and the contents of a template with it, as HTML §4.12.3 The template element has it.
pub fn clone(s: &mut Step<'_, '_>, imports: bool) -> Next {
    const AT: usize = OWN;
    const COPY_AT: usize = OWN + 1;
    /// Whether what is in the node is asked for.
    const DEEP: usize = OWN + 2;
    /// How the walk goes on: with the contents of a template or a shadow root, with the children, or behind the node.
    const WITH_CONTENTS: i32 = 1;
    const WITH_CHILDREN: i32 = 2;
    const BEHIND: i32 = 3;
    let this = if imports {
        s.given_node(0)
    } else {
        s.object(B)
    };
    let document = if imports {
        s.object(B)
    } else {
        s.mem.get(this).owner()
    };
    if s.stage() == 0 {
        let why = match s.mem.get(this) {
            node if node.is(Class::ShadowRoot) && !imports => "ShadowRoot nodes are not clonable.",
            node if node.is(Class::ShadowRoot) => {
                "The node provided is a shadow root, which may not be imported."
            }
            node if imports && node.is_a(Kind::Document) => {
                "The node provided is a document, which may not be imported."
            }
            _ => "",
        };
        if !why.is_empty() {
            return exception::next(s, "NotSupportedError", why);
        }

        let copy = Value::object(cloned(s, this, document));
        let deep = if imports {
            is_deep(s, 1)
        } else {
            s.given(0) == Value::TRUE
        };
        s.set(DEEP, Value::boolean(deep));
        s.set(COPY_AT, copy);
        return s.give(AT, Value::object(this), WITH_CONTENTS);
    }
    // The node that was copied last, or whose contents are; and its copy.
    let (mut at, mut copy) = (s.object(AT), s.object(COPY_AT));
    let mut stage = s.stage();
    for _ in 0..PIECE {
        let into = match stage {
            WITH_CONTENTS => {
                stage = WITH_CHILDREN;
                match shadow::cloned(s.interpreter, s.mem, at, copy) {
                    Some(roots) => roots,
                    None if s.at(DEEP) == Value::TRUE => {
                        [node::contents(s.mem, at), node::contents(s.mem, copy)]
                    }
                    None => continue,
                }
            }
            // Of a node whose children are not asked for only its shadow root is walked.
            WITH_CHILDREN if at == this && s.at(DEEP) != Value::TRUE => {
                return Next::Return(Value::object(copy));
            }
            WITH_CHILDREN => {
                stage = BEHIND;
                [at, copy]
            }
            _ if at == this => return Next::Return(Value::object(copy)),
            _ => {
                let node = s.mem.get(at);
                let (above, next) = (node.parent(), node.next());
                let copy_above = s.mem.get(copy).parent();
                if let Some(next) = next.some() {
                    (at, copy) = (next, copy_one(s, next, copy_above));
                    stage = WITH_CONTENTS;
                } else if above != this && s.mem.get(above).is_a(Kind::Fragment) {
                    let hosts = [above, copy_above].map(|r| s.mem.get(r).host());
                    ([at, copy], stage) = (hosts, WITH_CHILDREN);
                } else {
                    (at, copy) = (above, copy_above);
                }
                continue;
            }
        };
        let first = into[0].some().and_then(|r| s.mem.get(r).first().some());
        if let Some(first) = first {
            (at, copy) = (first, copy_one(s, first, into[1]));
            stage = WITH_CONTENTS;
        }
    }
    s.work.charge(PIECE as u64);
    s.set(COPY_AT, Value::object(copy));
    s.give(AT, Value::object(at), stage)
}

/// `clone_one`, and what the new element does for its attributes.
pub fn cloned(s: &mut Step<'_, '_>, of: Ref<Node>, document: Ref<Node>) -> Ref<Node> {
    let new = clone_one(s.interpreter.store, s.mem, of, document);
    if s.mem.get(new).is_a(Kind::Document) {
        crate::platform::unforgeable(s.interpreter, s.mem, new, crate::Home::Document);
    }
    if s.mem.get(of).is_a(Kind::Element) {
        node::copy_refused(s.mem, of, new);
    }
    element::begins(s.interpreter, s.mem, new);
    if s.mem.get(of).is_a(Kind::Element) {
        html_element::clone_nonce(s.interpreter, s.mem, of, new);
    }
    new
}

/// Puts the copy of one node at the end of `into`.
fn copy_one(s: &mut Step<'_, '_>, of: Ref<Node>, into: Ref<Node>) -> Ref<Node> {
    let document = s.mem.get(into).owner();
    let new = cloned(s, of, document);
    node::link(s.mem, into, new, Ref::NONE);
    renderer_dom::shadow::enters(s.interpreter.store, s.mem, new);
    image::moved(s.interpreter, s.mem, into, new);
    new
}

/// "A node A equals a node B" but for what is in them.
fn are_alike(store: &Store, mem: &Mem, a: Ref<Node>, b: Ref<Node>) -> bool {
    let (x, y) = (mem.get(a), mem.get(b));
    let same = |a: Value, b: Value| renderer_js::operate::strictly_equal(store, mem, a, b);
    if x.class() != y.class() || x.name() != y.name() {
        return false;
    }
    match x.kind() {
        Kind::Element => {
            let is_named_alike = node::written(store, mem, a) == node::written(store, mem, b);
            let (a, b) = (node::attributes(mem, a), node::attributes(mem, b));
            is_named_alike
                && Attributes::len(mem, a) == Attributes::len(mem, b)
                && Attributes::all(mem, a).all(|(name, value)| {
                    Attributes::find(mem, b, name).is_some_and(|other| same(value, other))
                })
        }
        Kind::Doctype => {
            let (a, b) = (x.identifiers(), y.identifiers());
            same(a.0, b.0) && same(a.1, b.1)
        }
        Kind::Document | Kind::Fragment => true,
        Kind::Attribute => same(attributes::value_of(mem, a), attributes::value_of(mem, b)),
        _ => same(x.data(), y.data()),
    }
}

fn is_equal(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const OTHER: usize = OWN + 1;
    let (this, other) = (s.object(B), node::of_value(s.given(0)));
    if s.stage() == 0 {
        if other.is_none() || this == other {
            return s.return_boolean(this == other);
        }
        s.set(OTHER, Value::object(other));
        return s.give(AT, Value::object(this), 1);
    }
    let (mut a, mut b) = (s.object(AT), s.object(OTHER));
    for _ in 0..PIECE {
        if !are_alike(s.interpreter.store, s.mem, a, b) {
            return s.return_boolean(false);
        }
        match (node::after(s.mem, this, a), node::after(s.mem, other, b)) {
            (None, None) => return s.return_boolean(true),
            (Some(x), Some(y)) if x.1 == y.1 => (a, b) = (x.0, y.0),
            _ => return s.return_boolean(false),
        }
    }
    s.work.charge(PIECE as u64);
    s.set(OTHER, Value::object(b));
    s.give(AT, Value::object(a), 1)
}

/// compareDocumentPosition(): how deep each lies, then the two on one level, then the children of one parent.
fn compare_position(s: &mut Step<'_, '_>) -> Next {
    const ONE: usize = OWN;
    const TWO: usize = OWN + 1;
    const DEPTH: usize = OWN + 2;
    const DEPTHS: usize = OWN + 3;
    const DISCONNECTED: i32 = 1;
    const PRECEDING: i32 = 2;
    const FOLLOWING: i32 = 4;
    const CONTAINS: i32 = 8;
    const CONTAINED_BY: i32 = 16;
    const SPECIFIC: i32 = 32;
    // `one` is the other node and `two` is this one; of an attribute that has an element the element stands for it.
    let given = [s.given_node(0), s.object(B)];
    let of = given.map(|r| {
        let is_one = s.mem.get(r).is_a(Kind::Attribute);
        is_one
            .then(|| node::attribute_element(s.mem, r).some())
            .flatten()
    });
    let [one, two] = [0, 1].map(|i| of[i].unwrap_or(given[i]));
    s.work.charge(1);
    let up = |s: &Step<'_, '_>, cell: usize| s.mem.get(s.object(cell)).parent().some();
    match s.stage() {
        0 => {
            if given[0] == given[1] {
                return Next::Return(Value::int(0));
            }
            if one == two {
                let mask = match of {
                    [Some(_), Some(_)] if attr::precedes(s.mem, given[0], given[1]) => {
                        SPECIFIC | PRECEDING
                    }
                    [Some(_), Some(_)] => SPECIFIC | FOLLOWING,
                    [None, _] => CONTAINS | PRECEDING,
                    _ => CONTAINED_BY | FOLLOWING,
                };
                return Next::Return(Value::int(mask));
            }
            s.set(ONE, Value::object(one));
            s.set(TWO, Value::object(two));
            s.set_number(DEPTH, 0.0);
            s.set_number(DEPTHS, 0.0);
            s.to(1)
        }
        stage @ (1 | 2) => {
            let (cell, sign) = if stage == 1 { (ONE, 1.0) } else { (TWO, -1.0) };
            for _ in 0..PIECE {
                let Some(parent) = up(s, cell) else {
                    return s.to(stage + 1);
                };
                s.set(cell, Value::object(parent));
                s.set_number(DEPTH, s.number(DEPTH) + sign);
            }
            Next::More
        }
        3 => {
            if s.at(ONE) != s.at(TWO) {
                // A fixed order: that of the places the two trees were made at.
                let first = s.object(ONE).is_older(s.object(TWO));
                let side = if first { PRECEDING } else { FOLLOWING };
                return Next::Return(Value::int(DISCONNECTED | SPECIFIC | side));
            }
            s.set(ONE, Value::object(one));
            s.set(TWO, Value::object(two));
            s.to(4)
        }
        4 => {
            for _ in 0..PIECE {
                let depth = s.number(DEPTH);
                if depth == 0.0 {
                    if s.at(ONE) == s.at(TWO) {
                        // One of them was led up to the other.
                        let is_above = s.object(ONE) == one;
                        let mask = match of {
                            [Some(_), _] if is_above => PRECEDING,
                            [_, Some(_)] if !is_above => FOLLOWING,
                            _ if is_above => CONTAINS | PRECEDING,
                            _ => CONTAINED_BY | FOLLOWING,
                        };
                        return Next::Return(Value::int(mask));
                    }
                    return s.to(5);
                }
                let (cell, by) = if depth > 0.0 { (ONE, -1.0) } else { (TWO, 1.0) };
                let parent = up(s, cell).expect("as many as were counted");
                s.set(cell, Value::object(parent));
                s.set_number(DEPTH, depth + by);
            }
            Next::More
        }
        5 => {
            for _ in 0..PIECE {
                let (a, b) = (up(s, ONE), up(s, TWO));
                if a == b {
                    return s.to(6);
                }
                s.set(ONE, Value::object(a.expect("in one tree")));
                s.set(TWO, Value::object(b.expect("in one tree")));
            }
            Next::More
        }
        _ => {
            let mut at = s.object(ONE);
            for _ in 0..PIECE {
                match s.mem.get(at).next().some() {
                    Some(next) if Value::object(next) == s.at(TWO) => {
                        return Next::Return(Value::int(PRECEDING));
                    }
                    Some(next) => at = next,
                    None => return Next::Return(Value::int(FOLLOWING)),
                }
            }
            s.give(ONE, Value::object(at), 6)
        }
    }
}

/// The element whose names a node goes by: "locate a namespace" and lookupPrefix() switch on the interface this way.
fn names_element(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    match mem.get(r).kind() {
        Kind::Element => r,
        Kind::Document => document_element(mem, r),
        Kind::Doctype | Kind::Fragment => Ref::NONE,
        _ => parent_element(mem, r),
    }
}

pub fn document_element(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    let mut children = node::children(mem, document);
    let found = children.find(|child| mem.get(*child).is_a(Kind::Element));
    found.unwrap_or(Ref::NONE)
}

/// "Locate a namespace" for an element, or none.
fn namespace_for(
    store: &Store,
    mem: &Mem,
    element: Ref<Node>,
    prefix: Option<&Text>,
) -> Option<Text> {
    match prefix.map(Text::to_string).as_deref() {
        Some("xml") if !element.is_none() => return QName::new(Space::Xml, Name::EMPTY).uri(store),
        Some("xmlns") if !element.is_none() => {
            return QName::new(Space::Xmlns, Name::EMPTY).uri(store);
        }
        _ => {}
    }
    let mut at = element;
    while let Some(r) = at.some() {
        let name = node::written(store, mem, r);
        let uri = name.uri(store);
        if uri.is_some() && name.prefix(store).as_ref() == prefix {
            return uri;
        }
        let declared = Attributes::all(mem, node::attributes(mem, r)).find(|(name, _)| {
            name.space() == Space::Xmlns
                && match prefix {
                    Some(prefix) => {
                        name.local() != Name::XMLNS && store.text(name.local()) == prefix
                    }
                    None => name.local() == Name::XMLNS,
                }
        });
        if let Some((_, value)) = declared {
            let uri = text::whole(store, mem, value);
            return (!uri.is_empty()).then_some(uri);
        }
        at = parent_element(mem, r);
    }
    None
}

/// "Locate a namespace prefix" for an element, or none.
fn prefix_for(store: &Store, mem: &Mem, element: Ref<Node>, uri: &Text) -> Option<Text> {
    let mut at = element;
    while let Some(r) = at.some() {
        let name = node::written(store, mem, r);
        if let Some(prefix) = name.prefix(store)
            && name.uri(store).as_ref() == Some(uri)
        {
            return Some(prefix);
        }
        let declared = Attributes::all(mem, node::attributes(mem, r)).find(|(name, value)| {
            name.space() == Space::Xmlns
                && name.local() != Name::XMLNS
                && text::whole(store, mem, *value) == *uri
        });
        if let Some((name, _)) = declared {
            return Some(store.text(name.local()).clone());
        }
        at = parent_element(mem, r);
    }
    None
}

/// Whether importNode()'s options, a boolean or an ImportNodeOptions, ask for what is in the node too.
fn is_deep(s: &Step<'_, '_>, i: usize) -> bool {
    match s.given(i) {
        Value::TRUE => true,
        Value::FALSE => false,
        _ => s.given_field(i, 1) == Value::FALSE,
    }
}
