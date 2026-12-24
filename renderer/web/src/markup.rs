//! HTML §8.5.5 The innerHTML property, §8.5.6 The outerHTML property and §8.5.7 The insertAdjacentHTML() method: the parser and
//! the serializer as machines that script waits for.
//!
//! Residual: the markup of an XML document. The diff that brings an XML parser and §8.5.9 The XMLSerializer interface builds it;
//! until then a path that asks for it ends by that name.

use crate::convert::given_back;
use crate::element;
use crate::exception;
use crate::given::Given;
use crate::member::{Act, Built, NEW, does, steps, thread, web};
use crate::platform;
use crate::tree::{self, Mode, PIECE};
use crate::window;
use renderer_content::store::Name;
use renderer_dom::custom;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text::{self, Flat};

pub const XML: &str = "the markup of an XML document";

pub const ELEMENT: &[Built] = &[
    Built {
        name: "innerHTML",
        does: Act::Steps(6, |s| serialize(s, false)),
        sets: Some(Act::Steps(1, set_inner)),
    },
    Built {
        name: "outerHTML",
        does: Act::Steps(6, |s| serialize(s, true)),
        sets: Some(Act::Steps(3, set_outer)),
    },
    steps("insertAdjacentHTML", 1, insert_adjacent),
];

/// What a thread needs to parse, for the page's own parser too.
pub fn html<'a>(interpreter: &'a mut Interpreter<'_>) -> &'a mut Html {
    &mut thread(interpreter).html
}

/// The parser that markup from script goes to, and the text, where the host is asked before one reads: `Rest::Host` has the
/// member's name and this value, and none for anything else that a host is asked.
pub fn asked(mem: &Mem, value: Value) -> Option<(Ref<Parser>, Value)> {
    let row = value.as_handle::<{ tag::STATE }, Row>()?;
    let cells = mem.get(row).cells;
    if cells.len() != 2 {
        return None;
    }
    let of = |at| cells.get(mem, at).expect("two values");
    let parser = of(0).as_handle::<{ tag::STATE }, Parser>();
    Some((parser.expect("a parser"), of(1)))
}

/// HTML §13.4 Parsing HTML fragments: the fragment that the text in `C` makes in the context `A`, whose nodes have the document
/// of the node in `B`. `D` is the name of the member that asks. The host sees the parser before it reads.
pub fn parse(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let (context, document) = (s.object(A), s.mem.get(s.object(B)).owner());
        let start = Start {
            document,
            // The standard asks the context's document; of a template Chrome 159 asks that of its contents, where no script runs.
            scripting: document == window::document(s.interpreter, s.mem),
            keeps_mode: true,
            shadow_roots: false,
        };
        let parser = html(s.interpreter).fragment(store, s.mem, context, start);
        let parser = Value::handle::<{ tag::STATE }, _>(parser);
        s.set(PARSER, parser);
        let given = List::default().extend(s.mem, [parser, s.at(C)]);
        let given = Value::handle::<{ tag::STATE }, _>(Row::of(s.mem, given));
        return s.run(Machine::Host, [s.at(D), given], D, 1);
    }
    let parser = s.at(PARSER).as_handle::<{ tag::STATE }, Parser>();
    let parser = parser.expect("made in the first stage");
    if s.stage() == 1 {
        let text = s.at(C);
        Parser::feed(s.mem, parser, text);
        Parser::close(s.mem, parser);
        s.enter(2);
    }
    let rest = html(s.interpreter).parse(store, s.mem, parser, s.work);
    for new in Parser::take_made(s.mem, parser) {
        element::made(s.interpreter, s.mem, new);
    }
    match rest {
        Rest::Done => Next::Return(Value::object(Parser::root(s.mem, parser))),
        // A script of a fragment is "already started", so to prepare it does nothing.
        Rest::Script(_) => {
            Parser::script_ran(s.mem, parser);
            Next::More
        }
        Rest::Quantum | Rest::Full => Next::More,
        Rest::Input => unreachable!("the input is closed"),
        Rest::Custom => unreachable!("the elements of a fragment are upgraded"),
    }
}

/// HTML §8.5.1 The DOMParser interface.
pub const PARSES: &[Built] = &[
    does(NEW, |call| {
        let r = platform::make(call.interpreter, call.mem, Home::DOMParser, Value::HOLE);
        platform::made(call, r)
    }),
    steps("parseFromString", 0, |s| {
        let store: &Store = s.interpreter.store;
        let html = Value::name(store.name("text/html").0);
        if s.given(1) != html {
            return Next::Gap(XML);
        }
        let document = window::document(s.interpreter, s.mem);
        let given = [s.given(0), node::address(s.mem, document)];
        s.run_last(web(store).parse_document, given)
    }),
];

/// The document that the text in `A` makes, whose address is in `B`: HTML §8.5.1 "parse HTML from a string", of which no script runs.
pub fn parse_document(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    const DOCUMENT: usize = OWN + 1;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let document = node::document(s.mem, Home::HTMLDocument, s.interpreter.realm);
        node::set_address(s.mem, document, s.at(B));
        let start = Start {
            document,
            scripting: false,
            keeps_mode: false,
            shadow_roots: false,
        };
        let parser = Parser::new(s.mem, start);
        let text = s.at(A);
        Parser::feed(s.mem, parser, text);
        Parser::close(s.mem, parser);
        s.set(PARSER, Value::handle::<{ tag::STATE }, _>(parser));
        s.set(DOCUMENT, Value::object(document));
        s.enter(1);
    }
    let parser = s.at(PARSER).as_handle::<{ tag::STATE }, Parser>();
    let parser = parser.expect("made in the first stage");
    let rest = html(s.interpreter).parse(store, s.mem, parser, s.work);
    // Its images are asked for by nobody: the document is not shown.
    drop(Parser::take_made(s.mem, parser));
    match rest {
        Rest::Done => Next::Return(s.at(DOCUMENT)),
        Rest::Script(_) => {
            Parser::script_ran(s.mem, parser);
            Next::More
        }
        Rest::Quantum | Rest::Full => Next::More,
        Rest::Input => unreachable!("the input is closed"),
        Rest::Custom => unreachable!("nothing is defined for its document"),
    }
}

/// Runs `parse` on the argument `given` for the member of this name, with the fragment in the cell `into`.
fn fragment(
    s: &mut Step<'_, '_>,
    name: &str,
    [context, target]: [Ref<Node>; 2],
    given: usize,
    into: usize,
) -> Next {
    if !node::is_html_document(s.mem, s.mem.get(context).owner()) {
        return Next::Gap(XML);
    }
    let store: &Store = s.interpreter.store;
    let given = [
        Value::object(context),
        Value::object(target),
        s.given(given),
        Value::name(store.name(name).0),
    ];
    s.run(web(store).parse, given, into, 1)
}

/// The body element that stands for a context that markup cannot have.
fn body(s: &mut Step<'_, '_>) -> Ref<Node> {
    let document = s.mem.get(s.object(B)).owner();
    let name = QName::html(Name::BODY);
    node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0)
}

/// HTML §8.5.4 "target for HTML insertion": the contents of a template, or the node itself.
fn target(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let is_element = mem.get(r).is_a(Kind::Element);
    let contents = if is_element {
        node::contents(mem, r)
    } else {
        Ref::NONE
    };
    contents.some().unwrap_or(r)
}

fn set_inner(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let target = target(s.mem, this);
    if s.stage() == 0 {
        return fragment(s, "innerHTML", [this, target], 0, OWN);
    }
    let new = s.object(OWN);
    tree::replace_all(s, new, target)
}

/// "Replace this with fragment within this's parent". The standard ends there; Chrome 159 then joins the texts that meet: the
/// last new node with what follows it, and what stood before with what follows that.
fn set_outer(s: &mut Step<'_, '_>) -> Next {
    const NEW: usize = OWN;
    const BEFORE: usize = OWN + 1;
    const BEHIND: usize = OWN + 2;
    let this = s.object(B);
    let parent = s.mem.get(this).parent();
    match s.stage() {
        0 => {
            if parent.is_none() {
                return Next::Return(Value::UNDEFINED);
            }
            let context = match s.mem.get(parent).kind() {
                Kind::Document => {
                    let why = "This element's parent is a Document, which may not be modified.";
                    return exception::next(s, "NoModificationAllowedError", why);
                }
                Kind::Element => parent,
                _ => body(s),
            };
            fragment(s, "outerHTML", [context, parent], 0, NEW)
        }
        1 => {
            let node = s.mem.get(this);
            let (before, behind) = (node.previous(), node.next());
            s.set(BEFORE, node::value(before));
            s.set(BEHIND, node::value(behind));
            let new = s.object(NEW);
            tree::insert_then(s, new, parent, this, Mode::Replace, NEW, 2)
        }
        _ => {
            let behind = node::of_value(s.at(BEHIND)).some();
            let last = behind.map_or(Ref::NONE, |behind| s.mem.get(behind).previous());
            for at in [last, node::of_value(s.at(BEFORE))] {
                need!(join_next(s, at));
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Joins a text with the one that follows it.
fn join_next(s: &mut Step<'_, '_>, at: Ref<Node>) -> Result<(), Next> {
    let is_text = |r: Ref<Node>| {
        let kind = r.some().map(|r| s.mem.get(r).kind());
        matches!(kind, Some(Kind::Text | Kind::CDataSection))
    };
    if !is_text(at) || !is_text(s.mem.get(at).next()) {
        return Ok(());
    }
    let next = s.mem.get(at).next();
    let (before, behind) = (s.mem.get(at).data(), s.mem.get(next).data());
    let data = s.join(before, behind)?;
    node::set_data(s.mem, at, data);
    tree::remove(s.mem, next);
    Ok(())
}

fn insert_adjacent(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    let this = s.object(B);
    let given = text::whole(store, s.mem, s.given(0)).to_string();
    let places = ["beforebegin", "afterbegin", "beforeend", "afterend"];
    let place = places
        .iter()
        .position(|place| given.eq_ignore_ascii_case(place));
    let Some(place) = place else {
        let why = format!(
            "The value provided ('{given}') is not one of 'beforeBegin', 'afterBegin', 'beforeEnd', or 'afterEnd'."
        );
        return exception::next(s, "SyntaxError", &why);
    };
    let is_beside = place == 0 || place == 3;
    let parent = if is_beside {
        s.mem.get(this).parent()
    } else {
        this
    };
    if s.stage() == 0 {
        if parent.is_none() || s.mem.get(parent).is_a(Kind::Document) {
            let why = "The element has no parent.";
            return exception::next(s, "NoModificationAllowedError", why);
        }
        let node = s.mem.get(parent);
        let context = if node.is_a(Kind::Element) && node.name() != QName::html(Name::HTML) {
            parent
        } else {
            body(s)
        };
        return fragment(s, "insertAdjacentHTML", [context, parent], 1, OWN);
    }
    let node = s.mem.get(this);
    let before = match place {
        0 => this,
        1 => node.first(),
        2 => Ref::NONE,
        _ => node.next(),
    };
    let new = s.object(OWN);
    tree::insert_last(
        s,
        new,
        parent,
        before,
        Value::UNDEFINED,
        Mode::InsertUnchecked,
    )
}

/// HTML §13.3 "serializes as void".
fn is_void(name: QName) -> bool {
    use Name as N;
    #[rustfmt::skip]
    const VOID: [Name; 18] = [
        N::AREA, N::BASE, N::BASEFONT, N::BGSOUND, N::BR, N::COL, N::EMBED, N::FRAME, N::HR, N::IMG, N::INPUT, N::KEYGEN, N::LINK,
        N::META, N::PARAM, N::SOURCE, N::TRACK, N::WBR,
    ];
    name.is_html() && VOID.contains(&name.local())
}

/// DOM §4.9 "is value" of an element that has no attribute of that name.
fn is_value(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let is = Some(custom::is(mem, r)).filter(|is| *is != Value::HOLE)?;
    let name = QName::plain(store.name("is"));
    let is_written = Attributes::find(mem, node::attributes(mem, r), name).is_some();
    (!is_written).then_some(is)
}

/// Whether a text in this element is written as it is.
fn is_raw(s: &Step<'_, '_>, parent: Ref<Node>) -> bool {
    use Name as N;
    let Some(parent) = parent.some().map(|parent| s.mem.get(parent)) else {
        return false;
    };
    if !parent.is_a(Kind::Element) || !parent.name().is_html() {
        return false;
    }
    match parent.name().local() {
        N::STYLE | N::SCRIPT | N::XMP | N::IFRAME | N::NOEMBED | N::NOFRAMES | N::PLAINTEXT => true,
        N::NOSCRIPT => parent.owner() == window::document(s.interpreter, s.mem),
        _ => false,
    }
}

/// HTML §13.3 "an attribute's serialized name".
fn attribute_name(store: &Store, name: QName) -> Name {
    if name.space() != Space::Other {
        return name.qualified(store);
    }
    // The prefix goes by the namespace, whatever the attribute has.
    let (uri, local) = (name.uri(store), store.text(name.local_name(store)));
    for space in [Space::Xml, Space::Xmlns, Space::XLink] {
        let own = QName::new(space, name.local_name(store));
        if own.uri(store) == uri {
            let prefix = own.prefix(store);
            return QName::written(store, uri.as_ref(), prefix.as_ref(), local).qualified(store);
        }
    }
    name.qualified(store)
}

/// What a unit of an escaped text is written as, if not as itself.
fn escaped(unit: u16, in_attribute: bool) -> Option<&'static str> {
    Some(match unit {
        0x26 => "&amp;",
        0xA0 => "&nbsp;",
        0x3C => "&lt;",
        0x3E => "&gt;",
        0x22 if in_attribute => "&quot;",
        _ => return None,
    })
}

/// How a step of `serialize` goes on, as its stage: with a node, with its attributes, with the text in the cell `TEXT`, behind
/// what is in the node, and behind it.
const ENTER: i32 = 1;
const ATTRIBUTES: i32 = 2;
const WRITE: i32 = 3;
const LEAVE: i32 = 4;
const BEHIND: i32 = 5;

/// The node a step is at, and how many of its attributes are written.
const AT: usize = OWN;
const INDEX: usize = OWN + 1;
/// The text that is being written, and up to where it is.
const TEXT: usize = OWN + 2;
const FROM: usize = OWN + 3;
/// What is written: a text, or a hole, and the `Flat` behind it.
const DONE: usize = OWN + 4;
const FLAT: usize = OWN + 5;

/// Units a step writes, about.
const UNITS: usize = 1024;

/// HTML §13.3 Serializing HTML fragments, of what is in `this`, or with `outer` of `this` itself. No shadow root is written.
pub fn serialize(s: &mut Step<'_, '_>, outer: bool) -> Next {
    let (this, store) = (s.object(B), s.interpreter.store);
    let root = target(s.mem, this);
    if s.stage() == 0 {
        if !node::is_html_document(s.mem, s.mem.get(this).owner()) {
            return Next::Gap(XML);
        }
        let node = s.mem.get(this);
        let first = if outer {
            this
        } else if is_void(node.name()) {
            Ref::NONE
        } else {
            s.mem.get(root).first()
        };
        let Some(first) = first.some() else {
            return Next::Return(Value::name(Name::EMPTY.0));
        };
        let flat = Flat::begin(s.mem);
        s.set(FLAT, Value::handle::<{ tag::STATE }, _>(flat));
        s.set(AT, Value::object(first));
        s.enter(ENTER);
    }
    let mut out: Vec<u16> = Vec::with_capacity(UNITS + 256);
    let mut stage = s.stage();
    let mut at = s.object(AT);
    let say = |out: &mut Vec<u16>, text: &str| out.extend(text.bytes().map(u16::from));
    let name = |out: &mut Vec<u16>, name: Name| out.extend(store.text(name).units());
    for _ in 0..PIECE {
        if out.len() >= UNITS {
            break;
        }
        let node = s.mem.get(at);
        let kind = node.kind();
        match stage {
            ENTER => {
                let mut data = Value::HOLE;
                match kind {
                    Kind::Element => {
                        say(&mut out, "<");
                        // The standard writes the local name of an HTML, SVG or MathML element; Chrome 159 the qualified one.
                        name(&mut out, node.name().qualified(store));
                        s.set_number(INDEX, 0.0);
                        stage = ATTRIBUTES;
                        if let Some(is) = is_value(store, s.mem, at) {
                            say(&mut out, " is=\"");
                            s.set(TEXT, is);
                            s.set_number(FROM, 0.0);
                            s.set_number(INDEX, -1.0);
                            stage = WRITE;
                        }
                        continue;
                    }
                    Kind::Text | Kind::CDataSection => data = node.data(),
                    Kind::Comment => {
                        say(&mut out, "<!--");
                        data = node.data();
                    }
                    Kind::ProcessingInstruction => {
                        say(&mut out, "<?");
                        name(&mut out, node.name().local());
                        say(&mut out, " ");
                        data = node.data();
                    }
                    Kind::Doctype => {
                        say(&mut out, "<!DOCTYPE ");
                        name(&mut out, node.name().local());
                        say(&mut out, ">");
                    }
                    _ => unreachable!("no other node is a child"),
                }
                if data == Value::HOLE {
                    stage = BEHIND;
                    continue;
                }
                s.set(TEXT, data);
                s.set_number(FROM, 0.0);
                stage = WRITE;
            }
            ATTRIBUTES => {
                let (index, all) = (s.number(INDEX) as u32, node::attributes(s.mem, at));
                if let Some((of, value)) = Attributes::get(s.mem, all, index) {
                    say(&mut out, " ");
                    name(&mut out, attribute_name(store, of));
                    say(&mut out, "=\"");
                    s.set(TEXT, value);
                    s.set_number(FROM, 0.0);
                    stage = WRITE;
                    continue;
                }
                say(&mut out, ">");
                if is_void(node.name()) {
                    stage = BEHIND;
                    continue;
                }
                match s.mem.get(target(s.mem, at)).first().some() {
                    Some(first) => (at, stage) = (first, ENTER),
                    None => stage = LEAVE,
                }
            }
            WRITE => {
                if let Some(pieces) = text::in_pieces(store, s.mem, s.at(TEXT)) {
                    need!(settle(s, &out, false));
                    s.set(AT, Value::object(at));
                    return s.run(Machine::LayFlat, [pieces], TEXT, WRITE);
                }
                let is_raw = match kind {
                    Kind::Element => false,
                    Kind::Text | Kind::CDataSection => is_raw(s, node.parent()),
                    _ => true,
                };
                if !need!(write(s, &mut out, is_raw, kind == Kind::Element)) {
                    continue;
                }
                stage = BEHIND;
                match kind {
                    Kind::Element => {
                        say(&mut out, "\"");
                        let index = s.number(INDEX);
                        s.set_number(INDEX, index + 1.0);
                        stage = ATTRIBUTES;
                    }
                    Kind::Comment => say(&mut out, "-->"),
                    Kind::ProcessingInstruction => say(&mut out, "?>"),
                    _ => {}
                }
            }
            LEAVE => {
                say(&mut out, "</");
                name(&mut out, node.name().qualified(store));
                say(&mut out, ">");
                stage = BEHIND;
            }
            _ => {
                let parent = node.parent();
                if outer && at == this || node.next().is_none() && !outer && parent == root {
                    need!(settle(s, &out, true));
                    let whole = s.at(DONE);
                    return Next::Return(given_back(store, s.mem, whole));
                }
                if let Some(next) = node.next().some() {
                    (at, stage) = (next, ENTER);
                    continue;
                }
                let above = s.mem.get(parent);
                // Behind the last node of a template's contents its end tag comes.
                at = if above.is_a(Kind::Fragment) {
                    above.host()
                } else {
                    parent
                };
                stage = LEAVE;
            }
        }
    }
    need!(settle(s, &out, false));
    s.work.charge(1 + (out.len() / 16) as u64);
    s.give(AT, Value::object(at), stage)
}

/// Puts the units into the world; at the end the whole is one text in the cell `DONE`.
fn settle(s: &mut Step<'_, '_>, out: &[u16], is_end: bool) -> Result<(), Next> {
    let flat = s.at(FLAT).as_handle::<{ tag::STATE }, Flat>();
    let flat = flat.expect("made in the first stage");
    Flat::write(s.mem, flat, out);
    if is_end {
        let written = Flat::end(s.mem, flat);
        let whole = match s.at(DONE) {
            Value::HOLE => written,
            before => s.join(before, written)?,
        };
        s.set(DONE, whole);
        let flat = Flat::begin(s.mem);
        s.set(FLAT, Value::handle::<{ tag::STATE }, _>(flat));
    }
    Ok(())
}

/// Writes the next units of the text in `TEXT`. Whether it is done. What an unknown gave of it stays the unknown's.
fn write(
    s: &mut Step<'_, '_>,
    out: &mut Vec<u16>,
    is_raw: bool,
    in_attribute: bool,
) -> Result<bool, Next> {
    let store: &Store = s.interpreter.store;
    let (of, from) = (s.at(TEXT), s.number(FROM) as u32);
    let len = text::len(store, s.mem, of);
    let marked = text::has_parts(store, s.mem, of);
    let mut at = from;
    let mut units = [0; text::PIECE];
    // The end of the units that are written as they are, and what comes in the next one's stead.
    let mut instead = None;
    while at < len && out.len() + ((at - from) as usize) < UNITS && instead.is_none() {
        let units = &mut units[..text::PIECE.min((len - at) as usize)];
        text::read(store, s.mem, of, at, units);
        if marked {
            let escapes = |unit: &u16| !is_raw && escaped(*unit, in_attribute).is_some();
            let found = units.iter().position(escapes);
            at += found.unwrap_or(units.len()) as u32;
            instead = found.and_then(|found| escaped(units[found], in_attribute));
        } else {
            for unit in &*units {
                match escaped(*unit, in_attribute).filter(|_| !is_raw) {
                    Some(text) => out.extend(text.bytes().map(u16::from)),
                    None => out.push(*unit),
                }
            }
            at += units.len() as u32;
        }
    }
    if marked && at > from {
        settle(s, out, true)?;
        out.clear();
        let cut = text::cut(store, s.mem, of, from, at - from);
        let before = s.at(DONE);
        let whole = s.join(before, cut)?;
        s.set(DONE, whole);
    }
    if let Some(text) = instead {
        out.extend(text.bytes().map(u16::from));
        at += 1;
    }
    s.set_number(FROM, f64::from(at));
    Ok(at == len)
}
