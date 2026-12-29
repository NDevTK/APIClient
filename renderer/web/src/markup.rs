//! HTML §8.5.5 The innerHTML property, §8.5.6 The outerHTML property and §8.5.7 The insertAdjacentHTML() method: the parser and
//! the serializer as machines that script waits for.
//!
//! Residual: what of the markup that script gives the parser of an XML document is an unknown's is known no more once it is read. The diff in
//! which `renderer_xml::Parser` cuts its texts from the source keeps it. Absence shows as an attribute that a path made of an attacker's
//! text by such markup and that no question is asked of.

use crate::convert::given_back;
use crate::custom_elements;
use crate::element;
use crate::exception;
use crate::given::Given;
use crate::loading::Reads;
use crate::member::{Act, Built, NEW, does, steps, thread, web};
use crate::platform;
use crate::script;
use crate::shadow;
use crate::svg_load;
use crate::tree::{self, Mode, PIECE};
use crate::window;
use crate::xml_markup;
use renderer_base::Work;
use renderer_content::store::Name;
use renderer_dom::custom;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text::{self, Flat};
use renderer_xml::Parser as Xml;

/// Residual: HTML §8.6 HTML sanitization. A path that names a sanitizer ends by this name; the diff that builds the Sanitizer interface
/// and setHTML() asks it.
const SANITIZER: &str = "markup with a sanitizer";

/// Whether the options of a member name one: a configuration of which nothing is given is none.
fn has_sanitizer(mem: &Mem, given: Value) -> bool {
    let cells = *mem.get(Row::at(given)).cells;
    (0..cells.len()).any(|i| cells.get(mem, i) != Some(Value::HOLE))
}

/// Of an element and of a shadow root.
pub const INNER: &[Built] = &[
    Built {
        name: "innerHTML",
        does: Act::Steps(6, |s| serialize(s, Of::Inside)),
        sets: Some(Act::Steps(1, |s| set_inner(s, false))),
    },
    steps("setHTMLUnsafe", 1, |s| {
        if s.stage() == 0 && s.given_field(1, 0) == Value::TRUE {
            return Next::Gap("setHTMLUnsafe() that runs scripts");
        }
        if s.stage() == 0 && has_sanitizer(s.mem, s.given_field(1, 1)) {
            return Next::Gap(SANITIZER);
        }
        set_inner(s, true)
    }),
    steps("getHTML", 6, |s| serialize(s, Of::WithRoots)),
];

/// HTML §8.5.3 parseHTMLUnsafe().
pub const DOCUMENT: &[Built] = &[steps("static parseHTMLUnsafe", 1, |s| {
    let store: &Store = s.interpreter.store;
    if has_sanitizer(s.mem, s.given_field(1, 0)) {
        return Next::Gap(SANITIZER);
    }
    let given = [s.given(0), Value::HOLE, Value::TRUE];
    s.run_last(web(store).parse_document, given)
})];

pub const ELEMENT: &[Built] = &[
    Built {
        name: "outerHTML",
        does: Act::Steps(6, |s| serialize(s, Of::Whole)),
        sets: Some(Act::Steps(3, set_outer)),
    },
    steps("insertAdjacentHTML", 1, insert_adjacent),
];

/// What a thread needs to parse, for the page's own parser too.
pub fn html<'a>(interpreter: &'a mut Interpreter<'_>) -> &'a mut Html {
    &mut thread(interpreter).html
}

/// A member by which a script gives a parser its text. Who runs the page is told which, and has an arm for each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gives {
    /// document.write() and writeln(), into the page's own parser.
    Write,
    /// The setter of innerHTML, of an element or of a shadow root.
    Inner,
    Outer,
    Adjacent,
    /// setHTMLUnsafe().
    Unsafe,
    /// createContextualFragment(), whose scripts run once they are in a document.
    Contextual,
    /// The attribute of an `iframe`, whose text is a document of this origin with its scripts.
    Srcdoc,
}

impl Gives {
    const ALL: [Gives; 7] = [
        Gives::Write,
        Gives::Inner,
        Gives::Outer,
        Gives::Adjacent,
        Gives::Unsafe,
        Gives::Contextual,
        Gives::Srcdoc,
    ];

    /// The one that a cell names by its number.
    pub fn of(value: Value) -> Gives {
        Gives::ALL[value.as_int().expect("one of them") as usize]
    }
}

/// The member, the parser that markup from script goes to, and the text, where the host is asked before one reads: `Rest::Host` has this
/// value, and none for anything else that a host is asked.
pub fn asked(mem: &Mem, value: Value) -> Option<(Gives, Reads, Value)> {
    let row = value.as_handle::<{ tag::STATE }, Row>()?;
    let cells = *mem.get(row).cells;
    if cells.len() != 4 {
        return None;
    }
    let of = |at| cells.get(mem, at).expect("four values");
    Some((Gives::of(of(2)), Reads::of_value([of(0), of(3)]), of(1)))
}

/// The host sees the parser before it reads the text that the member gives it, and the step goes on at the stage `then`, with nothing in the
/// cell `into`.
pub fn tell_host(
    s: &mut Step<'_, '_>,
    by: Gives,
    parser: Reads,
    text: Value,
    into: usize,
    then: i32,
) -> Next {
    let [parser, is_xml] = parser.value();
    let given = [parser, text, Value::int(by as i32), is_xml];
    let given = List::default().extend(s.mem, given);
    let given = Value::handle::<{ tag::STATE }, _>(Row::of(s.mem, given));
    let member = Value::name(s.interpreter.store.name("markup").0);
    s.run(Machine::Host, [member, given], into, then)
}

/// HTML §13.4 Parsing HTML fragments: the fragment that the text in `C` makes in the context `A`, whose nodes have the document
/// of the node in `B`. `D` is which of `Gives` asks, and `E` is true where templates in the text may be shadow roots. The
/// host sees the parser before it reads. For what a person pastes `D` is null: nobody is told, and nothing in it runs (`Start::is_inert`).
pub fn parse(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    let store: &Store = s.interpreter.store;
    let is_inert = s.at(D) == Value::NULL;
    if s.stage() == 0 {
        let (context, document) = (s.object(A), s.mem.get(s.object(B)).owner());
        let start = Start {
            document,
            // The standard asks the context's document; of a template Chrome 159 asks that of its contents, where no script runs.
            scripting: is_inert
                || document == window::document(s.interpreter, s.mem)
                    && node::runs_scripts(s.mem, document),
            keeps_mode: true,
            shadow_roots: s.at(E) == Value::TRUE,
            is_inert,
        };
        let parser = html(s.interpreter).fragment(store, s.mem, context, start);
        s.set(PARSER, Value::handle::<{ tag::STATE }, _>(parser));
        if is_inert {
            return s.to(1);
        }
        let (by, text) = (Gives::of(s.at(D)), s.at(C));
        return tell_host(s, by, Reads::Html(parser), text, D, 1);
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
    let ended = svg_load::ended(s.interpreter, s.mem, Reads::Html(parser), rest);
    if ended != Value::HOLE {
        return s.run(web(store).svg_loads, [ended, Value::TRUE], E, 2);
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

/// The same of what the browser itself writes into an element of its own document: a short text without scripts, which nobody else is told of.
pub fn of_browser(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    context: Ref<Node>,
    text: &str,
) -> Ref<Node> {
    let store = interpreter.store;
    let start = Start {
        document: mem.get(context).owner(),
        scripting: false,
        keeps_mode: true,
        shadow_roots: false,
        is_inert: false,
    };
    let parser = html(interpreter).fragment(store, mem, context, start);
    let text = text::of_str(mem, text);
    Parser::feed(mem, parser, text);
    Parser::close(mem, parser);
    let work = &mut Work::new(u32::MAX);
    let rest = html(interpreter).parse(store, mem, parser, work);
    debug_assert!(
        matches!(rest, Rest::Done),
        "the text is short and has no script"
    );
    for new in Parser::take_made(mem, parser) {
        element::made(interpreter, mem, new);
    }
    Parser::root(mem, parser)
}

/// HTML §8.5.1 The DOMParser interface.
pub const PARSES: &[Built] = &[
    does(NEW, |call| {
        // The window that it is of, whose address its documents have.
        let document = Value::object(window::document(call.interpreter, call.mem));
        let r = platform::make(call.interpreter, call.mem, Home::DOMParser, document);
        platform::made(call, r)
    }),
    steps("parseFromString", 0, |s| {
        let store: &Store = s.interpreter.store;
        let html = Value::name(store.name("text/html").0);
        let document = node::of_value(platform::state(s.mem, s.this_node()));
        let (text, address) = (s.given(0), node::address(s.mem, document));
        if s.given(1) != html {
            let given = [text, address, s.given(1), Value::FALSE];
            return s.run_last(web(store).parse_xml, given);
        }
        s.run_last(web(store).parse_document, [text, address])
    }),
];

/// The document that the text in `A` makes, whose address is in `B`: HTML §8.5.1 "parse HTML from a string", of which no script runs.
/// Templates in it may be shadow roots if `C` is true.
pub fn parse_document(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    const DOCUMENT: usize = OWN + 1;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let document = crate::document::unshown(s.interpreter, s.mem, Home::HTMLDocument);
        node::set_address(s.mem, document, s.at(B));
        custom_elements::join(s.interpreter, s.mem, document);
        let start = Start {
            document,
            scripting: false,
            keeps_mode: false,
            shadow_roots: s.at(C) == Value::TRUE,
            is_inert: false,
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
        Rest::Script(r) => {
            script::passes(store, s.mem, r);
            Parser::script_ran(s.mem, parser);
            Next::More
        }
        Rest::Quantum | Rest::Full => Next::More,
        Rest::Input => unreachable!("the input is closed"),
        Rest::Custom => unreachable!("nothing is defined for its document"),
    }
}

/// The document that the text in `A` makes as XML, whose address is in `B` and whose content type in `C`, and in which no script runs. Null
/// for one that is not well formed, if `D` is true.
pub fn parse_xml(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let document = crate::document::unshown(s.interpreter, s.mem, Home::XMLDocument);
        node::set_address(s.mem, document, s.at(B));
        let kind = platform::own_name(store, "type");
        platform::keep(s.interpreter, s.mem, document, kind, s.at(C));
        let (parser, text) = (Xml::new(s.mem, document, false), s.at(A));
        Xml::feed(s.mem, parser, text);
        Xml::close(s.mem, parser);
        s.set(PARSER, Value::handle::<{ tag::STATE }, _>(parser));
        s.enter(1);
    }
    let parser = s.at(PARSER).as_handle::<{ tag::STATE }, Xml>();
    let parser = parser.expect("made in the first stage");
    let rest = Xml::parse(store, s.mem, parser, s.work);
    // Nobody shows the document.
    drop(Xml::take_made(s.mem, parser));
    match rest {
        renderer_xml::Rest::Done if s.at(D) == Value::TRUE && Xml::is_wrong(s.mem, parser) => {
            Next::Return(Value::NULL)
        }
        renderer_xml::Rest::Done => {
            let document = Xml::document(s.mem, parser);
            xml_markup::declares(s.interpreter, s.mem, document, parser);
            Next::Return(Value::object(document))
        }
        renderer_xml::Rest::Quantum | renderer_xml::Rest::Full => Next::More,
        renderer_xml::Rest::Input => unreachable!("the input is closed"),
        renderer_xml::Rest::Script(_) | renderer_xml::Rest::Custom => {
            unreachable!("no script runs in it")
        }
    }
}

/// Runs `parse` on the argument `given` for this member, with the fragment in the cell `into`.
fn fragment(
    s: &mut Step<'_, '_>,
    by: Gives,
    [context, target]: [Ref<Node>; 2],
    given: usize,
    into: usize,
    shadow_roots: bool,
) -> Next {
    let store: &Store = s.interpreter.store;
    if !node::is_html_document(s.mem, s.mem.get(context).owner()) {
        let member = web(store).context_of(store, s.mem, s.object(A));
        let given = [
            Value::object(context),
            Value::object(target),
            s.given(given),
            Value::int(member),
            Value::int(by as i32),
        ];
        return s.run(web(store).parse_xml_fragment, given, into, 1);
    }
    let given = [
        Value::object(context),
        Value::object(target),
        s.given(given),
        Value::int(by as i32),
        Value::boolean(shadow_roots),
    ];
    s.run(web(store).parse, given, into, 1)
}

/// HTML §8.5.7 createContextualFragment(), the steps before its scripts: what the text given makes in the context of an element, or of a body
/// where there is none, for the document of `r`.
pub fn contextual(
    s: &mut Step<'_, '_>,
    element: Option<Ref<Node>>,
    r: Ref<Node>,
    into: usize,
) -> Next {
    let element = element.filter(|r| s.mem.get(*r).name() != QName::html(Name::HTML));
    let context = element.unwrap_or_else(|| {
        let (document, name) = (s.mem.get(r).owner(), QName::html(Name::BODY));
        node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0)
    });
    fragment(s, Gives::Contextual, [context, r], 0, into, false)
}

/// What the argument `given` of `execCommand` makes for `insertHTML`, in the context of a body: CreateFragmentFromMarkup. Its scripts do not run.
pub fn for_edits(s: &mut Step<'_, '_>, given: usize, into: usize) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let name = QName::html(Name::BODY);
    let context = node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0);
    fragment(s, Gives::Inner, [context, document], given, into, false)
}

/// A body element of a document, in the context of which markup is read that has none of its own.
pub fn body_of(s: &mut Step<'_, '_>, document: Ref<Node>) -> Value {
    let name = QName::html(Name::BODY);
    let r = node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0);
    Value::object(r)
}

/// The body element that stands for a context that markup cannot have.
fn body(s: &mut Step<'_, '_>) -> Ref<Node> {
    let document = s.mem.get(s.object(B)).owner();
    let name = QName::html(Name::BODY);
    node::element(s.interpreter.store, s.mem, document, name, Ref::NONE, 0)
}

/// HTML §8.5.4 "target for HTML insertion": the contents of a template, or the node itself.
pub fn target(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let is_element = mem.get(r).is_a(Kind::Element);
    let contents = if is_element {
        node::contents(mem, r)
    } else {
        Ref::NONE
    };
    contents.some().unwrap_or(r)
}

/// Of a shadow root the host is the context. With `is_unsafe` it is setHTMLUnsafe().
fn set_inner(s: &mut Step<'_, '_>, is_unsafe: bool) -> Next {
    let this = s.object(B);
    let target = target(s.mem, this);
    if s.stage() == 0 {
        let is_root = s.mem.get(this).is(Class::ShadowRoot);
        let context = if is_root {
            s.mem.get(this).host()
        } else {
            this
        };
        let by = match is_unsafe {
            true => Gives::Unsafe,
            false => Gives::Inner,
        };
        return fragment(s, by, [context, target], 0, OWN, is_unsafe);
    }
    let new = s.object(OWN);
    tree::replace_all(s, new, target)
}

/// See `keep_around`.
const PREVIOUS: usize = OWN + 1;
const FOLLOWING: usize = OWN + 2;

/// "Replace this with fragment within this's parent". The standard ends there; Chrome 159 then joins the texts that meet: the
/// last new node with what follows it, and what stood before with what follows that.
fn set_outer(s: &mut Step<'_, '_>) -> Next {
    const NEW: usize = OWN;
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
            fragment(s, Gives::Outer, [context, parent], 0, NEW, false)
        }
        1 => {
            keep_around(s, this);
            let new = s.object(NEW);
            tree::insert_then(s, new, parent, this, Mode::Replace, NEW, 2)
        }
        _ => join_around(s),
    }
}

/// Keeps what stands before and behind a node that is replaced, in the second and the third of the machine's cells, for `join_around`.
pub fn keep_around(s: &mut Step<'_, '_>, r: Ref<Node>) {
    let node = s.mem.get(r);
    let (before, behind) = (node.previous(), node.next());
    s.set(PREVIOUS, node::value(before));
    s.set(FOLLOWING, node::value(behind));
}

/// The end of a machine that replaced a node: the texts that meet become one.
pub fn join_around(s: &mut Step<'_, '_>) -> Next {
    let behind = node::of_value(s.at(FOLLOWING)).some();
    let last = behind.map_or(Ref::NONE, |behind| s.mem.get(behind).previous());
    for at in [last, node::of_value(s.at(PREVIOUS))] {
        need!(join_next(s, at));
    }
    Next::Return(Value::UNDEFINED)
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
    tree::remove(s.interpreter.store, s.mem, next);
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
        return fragment(s, Gives::Adjacent, [context, parent], 1, OWN, false);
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
pub fn is_void(name: QName) -> bool {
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
        N::NOSCRIPT => {
            let document = parent.owner();
            document == window::document(s.interpreter, s.mem)
                && node::runs_scripts(s.mem, document)
        }
        _ => false,
    }
}

/// HTML §13.3 "an attribute's serialized name".
pub fn attribute_name(store: &Store, name: QName) -> Name {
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

/// How a text is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Escapes {
    /// As it is.
    Nothing,
    Text,
    Attribute,
    XmlText,
    XmlAttribute,
}

/// What a unit of a text is written as, if not as itself.
fn escaped(unit: u16, by: Escapes) -> Option<&'static str> {
    let is_xml = matches!(by, Escapes::XmlText | Escapes::XmlAttribute);
    let in_attribute = matches!(by, Escapes::Attribute | Escapes::XmlAttribute);
    Some(match unit {
        _ if by == Escapes::Nothing => return None,
        0x26 => "&amp;",
        0xA0 if !is_xml => "&nbsp;",
        0x3C => "&lt;",
        0x3E => "&gt;",
        0x22 if in_attribute => "&quot;",
        // Chrome 159 keeps what the normalization of an attribute's value would lose.
        0x9 if by == Escapes::XmlAttribute => "&#9;",
        0xA if by == Escapes::XmlAttribute => "&#10;",
        0xD if by == Escapes::XmlAttribute => "&#13;",
        _ => return None,
    })
}

/// The units that one is written as.
pub fn written(unit: u16, by: Escapes) -> impl Iterator<Item = u16> {
    let own = escaped(unit, by);
    let itself = own.is_none().then_some(unit);
    let own = own.unwrap_or_default().bytes().map(u16::from);
    own.chain(itself)
}

/// How a step of `serialize` goes on, as its stage: with a node, with its attributes, with the text in the cell `TEXT`, behind
/// what is in the node, and behind it.
const ENTER: i32 = 1;
const ATTRIBUTES: i32 = 2;
const WRITE: i32 = 3;
const LEAVE: i32 = 4;
const BEHIND: i32 = 5;
/// With the children of an element whose start tag and shadow root are written, with nothing any more, and with the shadow root.
const CHILDREN: i32 = 6;
const ENDS: i32 = 7;
const SHADOW: i32 = 8;

/// What `serialize` writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// What is in the node.
    Inside,
    /// The node and what is in it.
    Whole,
    /// What is in it with the shadow roots that the options of getHTML() ask for.
    WithRoots,
}

/// The node a step is at, and how many of its attributes are written.
const AT: usize = OWN;
const INDEX: usize = OWN + 1;
/// The text that is being written, and up to where it is.
pub const TEXT: usize = OWN + 2;
pub const FROM: usize = OWN + 3;
/// What is written: a text, or a hole, and the `Flat` behind it.
pub const DONE: usize = OWN + 4;
pub const FLAT: usize = OWN + 5;

/// Units a step writes, about.
pub const UNITS: usize = 1024;

/// HTML §13.3 Serializing HTML fragments, of the node `this`.
pub fn serialize(s: &mut Step<'_, '_>, what: Of) -> Next {
    let (this, store) = (s.object(B), s.interpreter.store);
    let root = target(s.mem, this);
    let outer = what == Of::Whole;
    let written = |s: &Step<'_, '_>, host: Ref<Node>| {
        let root = node::shadow(s.mem, host).some();
        root.filter(|root| {
            let asked = s.given_field(0, 0) == Value::TRUE;
            shadow::is_serialized(s.mem, *root, asked, s.given_field(0, 1))
        })
    };
    if s.stage() == 0 {
        let is_html = node::is_html_document(s.mem, s.mem.get(this).owner());
        if !is_html && what != Of::WithRoots {
            let given = [Value::object(this), Value::boolean(outer)];
            return s.run_last(web(store).serialize_xml, given);
        }
        let node = s.mem.get(this);
        let has_root =
            what == Of::WithRoots && node.is_a(Kind::Element) && written(s, this).is_some();
        let first = if outer || has_root {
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
        s.enter(if has_root { SHADOW } else { ENTER });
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
                        name(&mut out, node::written(store, s.mem, at).qualified(store));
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
                stage = if what == Of::WithRoots {
                    SHADOW
                } else {
                    CHILDREN
                };
            }
            SHADOW => {
                stage = CHILDREN;
                let Some(root) = written(s, at) else {
                    continue;
                };
                say(&mut out, &shadow::start_tag(s.mem, root));
                match s.mem.get(root).first().some() {
                    Some(first) => (at, stage) = (first, ENTER),
                    None => say(&mut out, "</template>"),
                }
            }
            CHILDREN if is_void(node.name()) => stage = BEHIND,
            CHILDREN => match s.mem.get(target(s.mem, at)).first().some() {
                Some(first) => (at, stage) = (first, ENTER),
                None if at == this && !outer => stage = ENDS,
                None => stage = LEAVE,
            },
            ENDS => {
                need!(settle(s, &out, true));
                let whole = s.at(DONE);
                return Next::Return(given_back(store, s.mem, whole));
            }
            WRITE => {
                if text::in_pieces(store, s.mem, s.at(TEXT)).is_some() {
                    need!(settle(s, &out, false));
                    s.set(AT, Value::object(at));
                    return s.run(Machine::LayFlat, [s.at(TEXT)], TEXT, WRITE);
                }
                let by = match kind {
                    Kind::Element => Escapes::Attribute,
                    Kind::Text | Kind::CDataSection if !is_raw(s, node.parent()) => Escapes::Text,
                    _ => Escapes::Nothing,
                };
                if !need!(write(s, &mut out, by)) {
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
                name(&mut out, node::written(store, s.mem, at).qualified(store));
                say(&mut out, ">");
                stage = BEHIND;
            }
            _ => {
                let parent = node.parent();
                if outer && at == this || node.next().is_none() && !outer && parent == root {
                    stage = ENDS;
                    continue;
                }
                if let Some(next) = node.next().some() {
                    (at, stage) = (next, ENTER);
                    continue;
                }
                let above = s.mem.get(parent);
                if above.is(Class::ShadowRoot) {
                    say(&mut out, "</template>");
                    (at, stage) = (above.host(), CHILDREN);
                    continue;
                }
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
pub fn settle(s: &mut Step<'_, '_>, out: &[u16], is_end: bool) -> Result<(), Next> {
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
pub fn write(s: &mut Step<'_, '_>, out: &mut Vec<u16>, by: Escapes) -> Result<bool, Next> {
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
            let escapes = |unit: &u16| escaped(*unit, by).is_some();
            let found = units.iter().position(escapes);
            at += found.unwrap_or(units.len()) as u32;
            instead = found.and_then(|found| escaped(units[found], by));
        } else {
            for unit in &*units {
                match escaped(*unit, by) {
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
