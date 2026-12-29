//! Trusted Types: the factory, its policies and what these make, and §3 "Algorithms", by which an injection sink asks for a trusted value.
//! Which policies require it is `security_policy`'s to say.
//!
//! What a function of the platform takes is judged between the conversion of its arguments and its algorithm, so no algorithm sees a trusted
//! object: it is given the text. `Takes` says which argument that is, by the types that Web IDL gives them.
//!
//! Residual. Not covered: `createParserOptions` with its TrustedHTMLParserOptions, and `getTypeMapping`. The next diff builds: the options of
//! `setHTMLUnsafe` with the Sanitizer API, which the first makes. Absence shows as: a policy with `createParserOptions` alone whose
//! `setHTMLUnsafe` of a text throws. Nor is the text of a script that another script changes while the parser reads it, which counts as the
//! parser's.

use crate::attr;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::handler;
use crate::member::{self, Built, does, steps, web};
use crate::platform;
use crate::security_policy::{self, Named};
use crate::svg;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind as NodeKind, QName, Space, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::{Arguments, Given as Asked, Home, TYPES, Type};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step, operands};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The three interfaces of trusted values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Html,
    Script,
    Address,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Html, Kind::Script, Kind::Address];

    fn home(self) -> Home {
        match self {
            Kind::Html => Home::TrustedHTML,
            Kind::Script => Home::TrustedScript,
            Kind::Address => Home::TrustedScriptURL,
        }
    }

    fn name(self) -> &'static str {
        self.home().interface().name
    }

    /// §3.3 "Get Trusted Type policy value": the name of its function of a policy.
    fn function(self) -> &'static str {
        match self {
            Kind::Html => "createHTML",
            Kind::Script => "createScript",
            Kind::Address => "createScriptURL",
        }
    }
}

/// What a trusted object of the kind says.
pub fn data(mem: &Mem, v: Value, kind: Kind) -> Option<Value> {
    let r = v.as_object()?;
    platform::is_made_as(mem, r, kind.home()).then(|| platform::state(mem, r))
}

/// The same of any of the three, and another value as it is.
fn plain(mem: &Mem, v: Value) -> Value {
    let mut found = Kind::ALL.iter().filter_map(|kind| data(mem, v, *kind));
    found.next().unwrap_or(v)
}

/// `Tables::code_of`: HostGetCodeForEval of the proposal Dynamic Code Brand Checks.
pub fn code_of(mem: &Mem, v: Value) -> Value {
    data(mem, v, Kind::Script).unwrap_or(v)
}

fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, kind: Kind, text: Value) -> Value {
    Value::object(platform::make(interpreter, mem, kind.home(), text))
}

/// Which argument of a function goes to an injection sink.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    None,
    /// The argument at this place.
    One(Kind, usize),
    /// Each argument.
    Each(Kind),
    /// All of them as one text: "document write steps".
    Joined,
    /// The value at this place, whose attribute's name stands before it.
    Attribute(usize),
    /// An attribute's node.
    Node,
    /// The value of an attribute's node, which is `this`.
    Value,
    /// The text of an SVGAnimatedString.
    Animated,
}

/// What the function of this name takes, by the types of its first overload.
pub fn takes(home: Home, name: &str, given: &[Arguments]) -> Takes {
    let own = match (home, name) {
        (Home::Document, "write" | "writeln") => Takes::Joined,
        (Home::Element, "setAttribute") => Takes::Attribute(1),
        (Home::Element, "setAttributeNS") => Takes::Attribute(2),
        (Home::Element, "setAttributeNode" | "setAttributeNodeNS")
        | (Home::NamedNodeMap, "setNamedItem" | "setNamedItemNS") => Takes::Node,
        (Home::Attr, "value") | (Home::Node, "nodeValue" | "textContent") => Takes::Value,
        (Home::SVGAnimatedString, "baseVal") => Takes::Animated,
        _ => Takes::None,
    };
    if own != Takes::None {
        return own;
    }
    let kind_of = |(to, _): &renderer_idl::Argument| {
        let Type::Union(members) = TYPES[*to as usize] else {
            return None;
        };
        let has = |kind: &Kind| {
            let is_it =
                |of: &u16| matches!(TYPES[*of as usize], Type::Is(home) if home == kind.home());
            members.iter().any(is_it)
        };
        Kind::ALL.into_iter().find(has)
    };
    let of = given.iter().flat_map(|takes| takes.iter().enumerate());
    let mut found = of.filter_map(|(at, takes)| match (kind_of(takes)?, takes.1) {
        (kind, Asked::Rest) => Some(Takes::Each(kind)),
        (kind, _) => Some(Takes::One(kind, at)),
    });
    found.next().unwrap_or(Takes::None)
}

/// The event handler content attributes that Chrome 159 has and nothing here calls.
const UNBUILT: [&str; 7] = [
    "onbegin",
    "onencrypted",
    "onend",
    "onfullscreenchange",
    "onfullscreenerror",
    "onrepeat",
    "onwaitingforkey",
];

/// §3.10 "Get Trusted Type data for attribute": the kind, and the name of the sink.
fn of_attribute(
    interpreter: &mut Interpreter<'_>,
    element: QName,
    attribute: QName,
) -> Option<(Kind, String)> {
    let store = interpreter.store;
    let local = store.text(attribute.local_name(store)).to_string();
    let is_handler = handler::is_name(interpreter, attribute)
        || attribute.space() == Space::None && UNBUILT.contains(&&local[..]);
    if matches!(element.space(), Space::Html | Space::Svg | Space::MathMl) && is_handler {
        return Some((Kind::Script, format!("Element {local}")));
    }
    let tag = store.text(element.local_name(store)).to_string();
    let is_plain = attribute.space() == Space::None;
    let uri = attribute.uri(store).map(|uri| uri.to_string());
    let is_link = uri.as_deref() == Some("http://www.w3.org/1999/xlink");
    let found = match (element.space(), &tag[..], &local[..]) {
        (Space::Html, "embed", "src") if is_plain => (Kind::Address, "HTMLEmbedElement"),
        (Space::Html, "iframe", "srcdoc") if is_plain => (Kind::Html, "HTMLIFrameElement"),
        (Space::Html, "object", "codebase" | "data") if is_plain => {
            (Kind::Address, "HTMLObjectElement")
        }
        (Space::Html, "script", "src") if is_plain => (Kind::Address, "HTMLScriptElement"),
        (Space::Svg, "script", "href") if is_plain || is_link => {
            (Kind::Address, "SVGScriptElement")
        }
        _ => return None,
    };
    Some((found.0, format!("{} {local}", found.1)))
}

/// One text that goes to a sink.
struct Sink {
    kind: Kind,
    name: String,
    /// The place among the arguments of what it is given.
    at: usize,
}

/// The sink that is the next from the place `from` on, of a function that was given this.
fn next_sink(
    s: &mut Step<'_, '_>,
    number: u16,
    this: Ref<Object>,
    given: &[Value],
    from: usize,
) -> Option<Sink> {
    let store: &Store = s.interpreter.store;
    let web = web(store);
    let of_element = |s: &mut Step<'_, '_>, element: Ref<Node>, attribute: QName| {
        let element = s.mem.get(element).name();
        of_attribute(s.interpreter, element, attribute)
    };
    let (found, at) = match web.sinks[usize::from(number)] {
        Takes::None => return None,
        Takes::One(_, at) if from > at => return None,
        Takes::One(kind, 2) if web.sink_name(number) == "Document execCommand" => {
            // One command of them puts markup in.
            let command = text::whole(store, s.mem, given[0]).to_string();
            let is_sink = command.eq_ignore_ascii_case("inserthtml");
            (is_sink.then(|| (kind, web.sink_name(number))), 2)
        }
        Takes::One(kind, at) => (Some((kind, web.sink_name(number))), at),
        Takes::Each(kind) => (Some((kind, web.sink_name(number))), from),
        Takes::Joined => (Some((Kind::Html, web.sink_name(number))), from),
        _ if from > 0 => return None,
        Takes::Attribute(at) => {
            let name = |v: Value| match v.as_name() {
                Some(name) => Name(name),
                None => store.intern(text::whole(store, s.mem, v)),
            };
            let is_html = s.mem.get(this).name().is_html()
                && node::is_html_document(s.mem, s.mem.get(this).owner());
            let name = match at {
                1 if is_html => QName::plain(crate::element::lowered(store, name(given[0]))),
                1 => QName::plain(name(given[0])),
                _ => {
                    let uri =
                        (given[0] != Value::NULL).then(|| text::whole(store, s.mem, given[0]));
                    let uri = uri.filter(|uri| !uri.is_empty());
                    let local = store.text(name(given[1])).to_string();
                    let local = local.rsplit(':').next().expect("a last part").into();
                    QName::written(store, uri.as_ref(), None, &local)
                }
            };
            (of_element(s, this, name), at)
        }
        Takes::Node => {
            let element = match s.mem.get(this).is_node() {
                true => this,
                false => platform::state(s.mem, this).as_object()?,
            };
            let name = s.mem.get(node::of_value(given[0])).name();
            (of_element(s, element, name), 0)
        }
        Takes::Value => {
            if !s.mem.get(this).is_a(NodeKind::Attribute) {
                return None;
            }
            let element = node::attribute_element(s.mem, this).some()?;
            let name = s.mem.get(this).name();
            (of_element(s, element, name), 0)
        }
        Takes::Animated => {
            let (element, name) = svg::attribute_of(store, s.mem, this);
            (of_element(s, element, QName::plain(name)), 0)
        }
    };
    let (kind, name) = found?;
    (at < given.len()).then_some(Sink { kind, name, at })
}

/// The document whose policies judge what an attribute gets: that of its element. None: those of the window that runs do.
fn judging(mem: &Mem, how: Takes, this: Ref<Object>) -> Option<Ref<Node>> {
    let node = match how {
        Takes::None | Takes::One(..) | Takes::Each(_) | Takes::Joined | Takes::Animated => {
            return None;
        }
        Takes::Node if !mem.get(this).is_node() => platform::state(mem, this).as_object()?,
        Takes::Attribute(_) | Takes::Node | Takes::Value => this,
    };
    Some(mem.get(node).owner()).filter(|document| !document.is_none())
}

/// Runs this in the realm of the window that shows the document, or in the one that runs where none does.
fn within<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Option<Ref<Node>>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    match document {
        Some(document) => frames::within_that_of(interpreter, mem, document, run),
        None => run(interpreter, mem),
    }
}

/// What a function was given, as its algorithm gets it; `Stop::Run` where the page's policies are asked first, and `judged` runs it then.
pub fn judge(call: &mut Call<'_, '_>, given: &[Value]) -> Result<Vec<Value>, Stop> {
    let store = call.interpreter.store;
    let number = web(store).number_of(store, call.mem, call.callee);
    let this = call.this.as_object();
    let document =
        this.and_then(|this| judging(call.mem, web(store).sinks[usize::from(number)], this));
    if within(call.interpreter, call.mem, document, |interpreter, mem| {
        security_policy::requires_types(interpreter, mem)
    }) {
        let row = List::default().extend(call.mem, given.iter().copied());
        let row = Row::value(Row::of(call.mem, row));
        let given = operands([Value::object(call.callee), call.this, row, call.new_target]);
        return Err(Stop::Run(web(call.interpreter.store).judged, given));
    }
    Ok(given.iter().map(|v| plain(call.mem, *v)).collect())
}

/// Asks for each text of a call that goes to a sink, and then does what the function does: its number, `this`, the `Row` of what it was given
/// and new.target.
pub fn judged(s: &mut Step<'_, '_>) -> Next {
    const PLACE: usize = OWN;
    const GOT: usize = OWN + 1;
    const ASKED: i32 = 1;
    let (callee, row) = (s.object(A), s.row(C));
    let number = web(s.interpreter.store).number_of(s.interpreter.store, s.mem, callee);
    let how = web(s.interpreter.store).sinks[usize::from(number)];
    // A constructor has no `this`.
    let this = s.at(B).as_object().unwrap_or(callee);
    let mut given: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
    let from = match s.stage() {
        0 => {
            s.set_number(PLACE, 0.0);
            let is_trusted = |v: &Value| data(s.mem, *v, Kind::Html).is_some();
            if how == Takes::Joined && !given.iter().all(is_trusted) {
                let mut whole = Value::name(Name::EMPTY.0);
                for v in &given {
                    whole = need!(s.join(whole, plain(s.mem, *v)));
                }
                given = vec![whole];
                let cells = List::default().extend(s.mem, [whole]);
                s.mem.edit(row).cells = cells;
            }
            0
        }
        _ => {
            let (at, got) = (s.number(PLACE) as usize, s.at(GOT));
            if !text::is_text(got) {
                let from = if matches!(how, Takes::Each(_)) { at } else { 0 };
                let sink = next_sink(s, number, this, &given, from).expect("it was asked for");
                let why = refusal(sink.kind, got);
                return member::next_type_error(s, &why);
            }
            if how == Takes::Node {
                let node = node::of_value(given[0]);
                // One that is an element's by now is refused by the member, or is there already.
                if node::attribute_element(s.mem, node).is_none() {
                    attr::set_value(s.interpreter, s.mem, node, got);
                }
            } else {
                given[at] = got;
                s.mem.get(row).cells.set(s.mem, at as u32, got);
            }
            at + 1
        }
    };
    let mut from = from;
    while let Some(sink) = next_sink(s, number, this, &given, from) {
        let v = match how {
            Takes::Node => attributes::value_of(s.mem, node::of_value(given[0])),
            _ => given[sink.at],
        };
        from = sink.at + 1;
        // A function that a timer takes is none, and neither is the hole of what was not given.
        if data(s.mem, v, sink.kind).is_some()
            || v.as_object().is_some_and(|r| s.mem.get(r).is_callable())
        {
            continue;
        }
        s.set_number(PLACE, sink.at as f64);
        let v = match plain(s.mem, v) {
            Value::NULL | Value::HOLE => Value::name(Name::EMPTY.0),
            v => v,
        };
        let document = judging(s.mem, how, this).map_or(Value::HOLE, Value::object);
        return ask_by(s, v, sink.kind, (&sink.name, document), GOT, ASKED);
    }
    let given: Vec<Value> = given.iter().map(|v| plain(s.mem, *v)).collect();
    let (this, new_target) = (s.at(B), s.at(D));
    member::perform_judged(s, number, callee, this, &given, new_target)
}

/// What Chrome 159 says of a value that `comply` did not let through.
fn refusal(kind: Kind, came: Value) -> String {
    let end = match came {
        Value::FALSE => " and the 'default' policy failed to execute",
        _ => "",
    };
    format!("This document requires '{}' assignment{end}.", kind.name())
}

/// Runs `comply` on a text for the sink of this name. The cell gets the text that goes there, or what is none where it is refused.
pub fn ask(s: &mut Step<'_, '_>, v: Value, kind: Kind, sink: &str, into: usize, then: i32) -> Next {
    ask_by(s, v, kind, (sink, Value::HOLE), into, then)
}

/// The same by the policies of the window that shows the document, or of the one that runs for a hole.
fn ask_by(
    s: &mut Step<'_, '_>,
    v: Value,
    kind: Kind,
    (sink, document): (&str, Value),
    into: usize,
    then: i32,
) -> Next {
    let store = s.interpreter.store;
    let sink = Value::name(store.name(sink).0);
    let given = [v, Value::int(kind as i32), sink, document];
    s.run(web(store).comply, given, into, then)
}

/// §3.5 "Get Trusted Type compliant string" of a text that is of no trusted object, by the `Kind` in `B` for the sink whose name is in `C`,
/// where a policy requires one, by those of the document in `D`: null where it is refused because no policy could judge it, and false where the default policy gave nothing.
pub fn comply(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const GAVE: i32 = 1;
    const IS_TEXT: i32 = 2;
    let refuses = |s: &mut Step<'_, '_>, why: Value| {
        let (sink, source) = (s.at(C), s.frame[A]);
        let sink = Name(sink.as_name().expect("the name of a sink"));
        let sink = s.interpreter.store.text(sink).to_string();
        let document = s.at(D).as_object();
        let blocks = within(s.interpreter, s.mem, document, |interpreter, mem| {
            security_policy::blocks_sink(interpreter, mem, &sink, source)
        });
        Next::Return(if blocks { why } else { source })
    };
    match s.stage() {
        // §3.7 "Process value with a default policy".
        0 => {
            let document = s.at(D).as_object();
            let policy = within(s.interpreter, s.mem, document, |interpreter, mem| {
                security_policy::default_types(interpreter, mem).as_object()
            });
            let kind = kind_at(s, B);
            let function = policy.map(|policy| function_of(s.mem, policy, kind));
            let Some(function) = function.filter(|v| *v != Value::HOLE) else {
                return refuses(s, Value::NULL);
            };
            let name = Value::name(s.interpreter.store.name(kind.name()).0);
            let given = [s.at(A), name, s.at(C)];
            s.call(function, Value::UNDEFINED, &given, GOT, GAVE)
        }
        GAVE => to_text(s, GOT, IS_TEXT),
        _ => match s.at(GOT) {
            Value::NULL => refuses(s, Value::FALSE),
            text => Next::Return(text),
        },
    }
}

fn kind_at(s: &Step<'_, '_>, cell: usize) -> Kind {
    Kind::ALL[s.at(cell).as_int().expect("a kind") as usize]
}

/// The callback's `DOMString?`, of what it gave.
fn to_text(s: &mut Step<'_, '_>, cell: usize, then: i32) -> Next {
    let web = web(s.interpreter.store);
    let context = web.context_by_name(Home::TrustedTypePolicy, "createHTML");
    let given = [
        s.at(cell),
        Value::int(renderer_idl::TEXT_OR_NULL.into()),
        Value::int(context),
    ];
    s.run(web.convert, given, cell, then)
}

/// The parts of a policy: its name, and the function for each `Kind`, a hole for one that it has not.
const NAME: u32 = 0;

fn function_of(mem: &Mem, policy: Ref<Object>, kind: Kind) -> Value {
    let parts = *mem.get(Row::at(platform::state(mem, policy))).cells;
    let function = parts.get(mem, NAME + 1 + kind as u32);
    function.expect("a policy has a place for each kind")
}

pub const WINDOW: &[Built] = &[does("trustedTypes", |call| {
    platform::same(call, "trustedTypes", Home::TrustedTypePolicyFactory)
})];

pub const FACTORY: &[Built] = &[
    does("createPolicy", create_policy),
    does("isHTML", |call| Ok(is_one(call, Kind::Html))),
    does("isScript", |call| Ok(is_one(call, Kind::Script))),
    does("isScriptURL", |call| Ok(is_one(call, Kind::Address))),
    does("emptyHTML", |call| Ok(empty(call, "emptyHTML", Kind::Html))),
    does("emptyScript", |call| {
        Ok(empty(call, "emptyScript", Kind::Script))
    }),
    does("getAttributeType", attribute_type),
    does("getPropertyType", property_type),
    does("defaultPolicy", |call| {
        Ok(security_policy::default_types(call.interpreter, call.mem))
    }),
];

fn is_one(call: &Call<'_, '_>, kind: Kind) -> Value {
    Value::boolean(data(call.mem, call.given(0), kind).is_some())
}

fn empty(call: &mut Call<'_, '_>, name: &str, kind: Kind) -> Value {
    let (this, key) = (call.this_node(), platform::own_name(call.store(), name));
    if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
        return kept.value;
    }
    let text = Value::name(Name::EMPTY.0);
    let made = make(call.interpreter, call.mem, kind, text);
    platform::keep(call.interpreter, call.mem, this, key, made);
    made
}

/// §3.1 "Create a Trusted Type Policy".
fn create_policy(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    let name = text::whole(call.interpreter.store, call.mem, given).to_string();
    let known = security_policy::type_policies(call.interpreter, call.mem);
    let is_known = known.contains(&name);
    let is_default = name == "default";
    let named = security_policy::blocks_type_policy(call.interpreter, call.mem, &name, is_known);
    let why = match named {
        Named::Refused => format!("Policy \"{name}\" disallowed."),
        Named::Again => format!("Policy with name \"{name}\" already exists."),
        Named::Allowed if is_default && is_known => {
            format!("Policy with name \"{name}\" already exists.")
        }
        Named::Allowed => String::new(),
    };
    if !why.is_empty() {
        return Err(member::type_error(call, &why));
    }
    let functions = [0, 1, 2].map(|i| call.given_field(1, i));
    let mut parts = vec![given];
    parts.extend(functions);
    let parts = List::default().extend(call.mem, parts);
    let parts = Row::value(Row::of(call.mem, parts));
    let home = Home::TrustedTypePolicy;
    let policy = platform::make(call.interpreter, call.mem, home, parts);
    let policy = Value::object(policy);
    security_policy::keep_type_policy(call.interpreter, call.mem, given, policy);
    Ok(policy)
}

fn type_name(call: &Call<'_, '_>, kind: Option<Kind>) -> Value {
    let name = |kind: Kind| Value::name(call.interpreter.store.name(kind.name()).0);
    kind.map_or(Value::NULL, name)
}

/// The element that the `tagName` at the place 0 and the `elementNs` at another say.
fn tag(call: &Call<'_, '_>, uri: usize) -> QName {
    let store = call.interpreter.store;
    let uri = call.text_of(uri).filter(|uri| !uri.is_empty());
    let local = store.text(crate::element::lowered(store, call.name_of(0)));
    match uri {
        None => QName::html(store.intern(local.clone())),
        uri => QName::written(store, uri.as_ref(), None, local),
    }
}

fn attribute_type(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (element, store) = (tag(call, 2), call.interpreter.store);
    let uri = call.text_of(3).filter(|uri| !uri.is_empty());
    let local = store.text(crate::element::lowered(store, call.name_of(1)));
    let attribute = QName::written(store, uri.as_ref(), None, local);
    let found = of_attribute(call.interpreter, element, attribute);
    Ok(type_name(call, found.map(|found| found.0)))
}

fn property_type(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (element, property) = (tag(call, 2), call.text_of(1));
    let store = call.interpreter.store;
    let property = property.expect("a text").to_string();
    let tag = store.text(element.local_name(store)).to_string();
    let found = match (element.space(), &tag[..], &property[..]) {
        (Space::Html, "embed", "src")
        | (Space::Html, "object", "codeBase" | "data")
        | (Space::Html, "script", "src")
        | (Space::Svg, "script", "href") => Some(Kind::Address),
        (Space::Html, "script", "innerText" | "text" | "textContent") => Some(Kind::Script),
        (Space::Html, "iframe", "srcdoc") | (_, _, "innerHTML" | "outerHTML") => Some(Kind::Html),
        _ => None,
    };
    Ok(type_name(call, found))
}

pub const POLICY: &[Built] = &[
    does("name", |call| {
        let parts = platform::state(call.mem, call.this_node());
        let name = call.mem.get(Row::at(parts)).cells.get(call.mem, NAME);
        Ok(name.expect("a policy has a name"))
    }),
    steps("createHTML", 1, |s| create(s, Kind::Html)),
    steps("createScript", 1, |s| create(s, Kind::Script)),
    steps("createScriptURL", 1, |s| create(s, Kind::Address)),
];

/// §3.2 "Create a Trusted Type".
fn create(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    const GOT: usize = OWN;
    const GAVE: i32 = 1;
    const IS_TEXT: i32 = 2;
    match s.stage() {
        0 => {
            let policy = s.object(B);
            let function = function_of(s.mem, policy, kind);
            if function == Value::HOLE {
                let parts = platform::state(s.mem, policy);
                let name = s.mem.get(Row::at(parts)).cells.get(s.mem, NAME);
                let name = name.expect("a policy has a name");
                let name = text::whole(s.interpreter.store, s.mem, name);
                let member = kind.function();
                let why = format!(
                    "Policy {name}'s TrustedTypePolicyOptions did not specify a '{member}' member."
                );
                return member::next_type_error(s, &why);
            }
            let given: Vec<Value> = s.mem.get(s.row(C)).cells.iter(s.mem).collect();
            s.call(function, Value::UNDEFINED, &given, GOT, GAVE)
        }
        GAVE => to_text(s, GOT, IS_TEXT),
        _ => {
            let text = match s.frame[GOT] {
                Value::NULL => Value::name(Name::EMPTY.0),
                text => text,
            };
            Next::Return(make(s.interpreter, s.mem, kind, text))
        }
    }
}

/// The members of each of the three.
pub const VALUE: &[Built] = &[
    does("toString", |call| {
        Ok(platform::state(call.mem, call.this_node()))
    }),
    does("toJSON", |call| {
        Ok(platform::state(call.mem, call.this_node()))
    }),
];
