//! HTML §7.5 Document loading: which document comes of a type, with which parser, and what of it the browser writes itself. The page, its
//! frames and who parses a text ask here and nowhere else.
//!
//! Residual. Not covered: Chrome's tree view of an XML document that nothing styles, its rows of JSON, and a document that a plug-in shows, which
//! is kept as a file. The next diffs build: the two views in a shadow tree of the browser's, and a view of PDF. Absence shows as: the bare
//! texts of a sitemap one behind the other.

use crate::load_timing;
use crate::picture_document;
use crate::platform;
use crate::scan;
use crate::visit::Sizes;
use crate::window;
use renderer_base::{Text, Work};
use renderer_dom::node::{self, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::object::tag;
use renderer_js::property;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_xml::Parser as Xml;

pub use mime_sniff::Comes;

use crate::frames::{self, Frame};

pub const HTML: &str = "text/html";

/// §7.5.1 "create and initialize a Document object" of a type, for the realm that runs.
pub fn document(interpreter: &mut Interpreter<'_>, mem: &mut Mem, kind: &str) -> Ref<Node> {
    let home = match Comes::of(kind) {
        Some(Comes::Xml) => Home::XMLDocument,
        _ => Home::HTMLDocument,
    };
    let document = node::document(mem, home, interpreter.realm);
    if kind != HTML {
        let name = platform::own_name(interpreter.store, "type");
        let kind = Value::name(interpreter.store.name(kind).0);
        platform::keep(interpreter, mem, document, name, kind);
    }
    document
}

/// Whether the document has the type of a picture of its own.
pub fn is_svg(interpreter: &Interpreter<'_>, mem: &Mem, document: Ref<Node>) -> bool {
    let store = interpreter.store;
    let kind = property::kept(store, mem, document, platform::own_name(store, "type"));
    kind == Some(Value::name(store.name("image/svg+xml").0))
}

/// What a frame shows, or is to show next.
fn comes(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> Comes {
    let kind = frames::kind(interpreter.store, mem, frame);
    Comes::of(&kind).expect("only a type that is a document here has a frame show it")
}

/// Gives the document of the frame whose realm runs its parser, which has no input yet.
pub fn begin(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let document = window::document(interpreter, mem);
    let comes = comes(interpreter, mem, frame);
    let (mut html, mut xml) = (Ref::NONE, Ref::NONE);
    if comes == Comes::Xml {
        xml = Xml::new(mem, document, true);
    } else {
        let start = Start {
            document,
            scripting: node::runs_scripts(mem, document),
            // §7.5.4: "Set document's mode to "no-quirks"", and no doctype says so; nor does one of a text in an `iframe`.
            keeps_mode: comes != Comes::Html || frames::is_srcdoc(interpreter, mem),
            shadow_roots: true,
            is_inert: false,
        };
        html = Parser::new(mem, start);
        if comes == Comes::Html {
            scan::begin(interpreter, mem, html, start);
        }
    }
    let of = mem.edit(frame);
    (of.parser, of.xml, of.has_text) = (html, xml, 0);
}

/// That parser gets the next piece of the text of its document. Of a picture it gets what the browser writes for that, and `given` is the
/// reply that brought it.
pub fn feed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, given: Value) {
    let store = interpreter.store;
    let comes = comes(interpreter, mem, frame);
    if comes == Comes::Picture {
        let markup = frames::inside(interpreter, mem, frame, |interpreter, mem| {
            picture_document::begins(interpreter, mem, given)
        });
        let markup = text::of_str(mem, &markup);
        return Reads::of(mem, frame).feed(mem, markup);
    }
    // Half of a pair is no character of the bytes that a document comes in.
    let whole = text::whole(store, mem, given);
    if whole.is_empty() {
        return;
    }
    let sent = Text::from(&whole.to_string()[..]);
    let is_first = std::mem::replace(&mut mem.edit(frame).has_text, 1) == 0;
    let given = match comes {
        Comes::Html | Comes::Xml if sent == whole => given,
        Comes::Html | Comes::Xml => Value::name(store.intern(sent).0),
        Comes::Text | Comes::Json => {
            let ahead = if is_first { ahead(comes) } else { "" };
            let sent = sent.to_string().replace('&', "&amp;").replace('<', "&lt;");
            text::of_str(mem, &format!("{ahead}{sent}"))
        }
        Comes::Picture => unreachable!("it has no text"),
    };
    Reads::of(mem, frame).feed(mem, given);
}

/// The last of the bytes of the document whose realm runs came, of which there were so many.
pub fn is_whole(interpreter: &Interpreter<'_>, mem: &mut Mem, sizes: Sizes) {
    load_timing::ends(interpreter, mem, sizes);
}

/// It had all of it.
pub fn close(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let reads = Reads::of(mem, frame);
    if comes(interpreter, mem, frame) == Comes::Json && mem.get(frame).has_text != 0 {
        let behind = "</pre><div class=\"json-formatter-container\"></div>";
        let behind = text::of_str(mem, behind);
        reads.feed(mem, behind);
    }
    reads.close(mem);
}

/// Both for one whose text is there as a whole.
///
/// Residual. Not covered: a frame's document of a server, whose text comes in pieces to the page's own alone. The next diff builds: the
/// answer to the request of a frame as it comes. Absence shows as: a frame that is empty until the last byte of a slow document.
pub fn takes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, given: Value) {
    feed(interpreter, mem, frame, given);
    close(interpreter, mem, frame);
}

/// §7.5.4 Loading text documents, its "start tag" of a pre element, and what Chrome 159 has around that, ahead of the first of the text. The
/// first line feed is none of the text's.
fn ahead(comes: Comes) -> &'static str {
    match comes {
        Comes::Json => concat!(
            "<meta name=\"color-scheme\" content=\"light dark\"><meta charset=\"utf-8\">",
            "<pre>\n"
        ),
        _ => concat!(
            "<meta name=\"color-scheme\" content=\"light dark\">",
            "<pre style=\"word-wrap: break-word; white-space: pre-wrap;\">\n"
        ),
    }
}

/// The parser of a frame's document, of whichever language that is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reads {
    Nothing,
    Html(Ref<Parser>),
    Xml(Ref<Xml>),
}

impl Reads {
    pub fn of(mem: &Mem, frame: Ref<Frame>) -> Reads {
        let of = mem.get(frame);
        match (of.parser.some(), of.xml.some()) {
            (Some(parser), _) => Reads::Html(parser),
            (None, Some(parser)) => Reads::Xml(parser),
            (None, None) => Reads::Nothing,
        }
    }

    /// The parser as a value, and whether it is one of XML, for a machine that a parser waits for.
    pub fn value(self) -> [Value; 2] {
        let (parser, is_xml) = match self {
            Reads::Nothing => unreachable!("no document reads the text"),
            Reads::Html(parser) => (Value::handle::<{ tag::STATE }, _>(parser), false),
            Reads::Xml(parser) => (Value::handle::<{ tag::STATE }, _>(parser), true),
        };
        [parser, Value::boolean(is_xml)]
    }

    pub fn of_value([parser, is_xml]: [Value; 2]) -> Reads {
        if is_xml == Value::TRUE {
            Reads::Xml(parser.as_handle::<{ tag::STATE }, _>().expect("a parser"))
        } else {
            Reads::Html(parser.as_handle::<{ tag::STATE }, _>().expect("a parser"))
        }
    }

    /// The one of HTML, which alone has an insertion point and another that reads ahead.
    pub fn html(self) -> Option<Ref<Parser>> {
        match self {
            Reads::Html(parser) => Some(parser),
            _ => None,
        }
    }

    pub fn feed(self, mem: &mut Mem, text: Value) {
        match self {
            Reads::Nothing => unreachable!("no document reads the text"),
            Reads::Html(parser) => Parser::feed(mem, parser, text),
            Reads::Xml(parser) => Xml::feed(mem, parser, text),
        }
    }

    pub fn close(self, mem: &mut Mem) {
        match self {
            Reads::Nothing => unreachable!("no document reads the text"),
            Reads::Html(parser) => Parser::close(mem, parser),
            Reads::Xml(parser) => Xml::close(mem, parser),
        }
    }

    /// Reads nothing more: HTML §13.2.7 "abort a parser".
    pub fn stops(self, mem: &mut Mem) {
        match self {
            Reads::Nothing => {}
            Reads::Html(parser) => Parser::stops(mem, parser),
            Reads::Xml(parser) => Xml::stops(mem, parser),
        }
    }

    /// Goes on until it rests.
    pub fn parse(self, store: &Store, mem: &mut Mem, html: &mut Html, work: &mut Work) -> Rest {
        match self {
            Reads::Nothing => unreachable!("no document reads the text"),
            Reads::Html(parser) => html.parse(store, mem, parser, work),
            Reads::Xml(parser) => match Xml::parse(store, mem, parser, work) {
                renderer_xml::Rest::Quantum => Rest::Quantum,
                renderer_xml::Rest::Full => Rest::Full,
                renderer_xml::Rest::Script(node) => Rest::Script(node),
                renderer_xml::Rest::Custom => Rest::Custom,
                renderer_xml::Rest::Input => Rest::Input,
                renderer_xml::Rest::Done => Rest::Done,
            },
        }
    }

    /// The element in whose place the custom one goes that `Rest::Custom` asks for, and that one.
    pub fn held(self, mem: &Mem) -> Ref<Node> {
        match self {
            Reads::Nothing => Ref::NONE,
            Reads::Html(parser) => Parser::held(mem, parser),
            Reads::Xml(parser) => Xml::held(mem, parser),
        }
    }

    pub fn insert_held(self, interpreter: &mut Interpreter<'_>, mem: &mut Mem, new: Ref<Node>) {
        let store = interpreter.store;
        match self {
            Reads::Nothing => unreachable!("no document reads the text"),
            Reads::Html(parser) => {
                crate::markup::html(interpreter).insert_held(store, mem, parser, new);
            }
            Reads::Xml(parser) => Xml::insert_held(mem, parser, new),
        }
    }

    /// See the parsers' own.
    pub fn take_made(self, mem: &mut Mem) -> Vec<Ref<Node>> {
        match self {
            Reads::Nothing => Vec::new(),
            Reads::Html(parser) => Parser::take_made(mem, parser),
            Reads::Xml(parser) => Xml::take_made(mem, parser),
        }
    }

    pub fn take_ended(self, mem: &mut Mem) -> Vec<Ref<Node>> {
        match self {
            Reads::Nothing => Vec::new(),
            Reads::Html(parser) => Parser::take_ended(mem, parser),
            Reads::Xml(parser) => Xml::take_ended(mem, parser),
        }
    }

    /// Whether a script that runs can write into its input: HTML §8.4.3 document.write() throws in an XML document.
    pub fn has_insertion_point(self, mem: &Mem) -> bool {
        let parser = self.html();
        parser.is_some_and(|parser| Parser::has_insertion_point(mem, parser))
    }

    pub fn script_ran(self, mem: &mut Mem) {
        if let Some(parser) = self.html() {
            Parser::script_ran(mem, parser);
        }
    }

    pub fn script_runs(self, mem: &mut Mem) {
        if let Some(parser) = self.html() {
            Parser::script_runs(mem, parser);
        }
    }
}
