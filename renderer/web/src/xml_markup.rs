//! HTML §14.4 Parsing XML fragments and §8.5.9 The XMLSerializer interface, with DOM Parsing §5.2.1 "XML Serialization" as Blink's
//! MarkupAccumulator has it, as machines that script waits for.

use crate::element;
use crate::exception;
use crate::given::Given;
use crate::loading::Reads;
use crate::markup::{self, DONE, Escapes, FLAT, FROM, Gives, TEXT, UNITS};
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::svg_load;
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::property;
use renderer_js::store::Store;
use renderer_js::text::{self, Flat};
use renderer_xml::{Parser, Rest};

/// Under which a document that has an XML declaration keeps it.
const DECLARATION: &str = "declaration";

/// The empty name, which stands for no namespace and for no prefix.
const NONE: Name = Name::EMPTY;

pub const SERIALIZES: &[Built] = &[
    does(NEW, |call| {
        let of = Home::XMLSerializer;
        let r = platform::make(call.interpreter, call.mem, of, Value::HOLE);
        platform::made(call, r)
    }),
    steps("serializeToString", 0, |s| {
        let store: &Store = s.interpreter.store;
        let given = [s.given(0), Value::TRUE];
        s.run_last(web(store).serialize_xml, given)
    }),
];

/// Has the document keep the XML declaration that its parser read since this was asked last.
pub fn declares(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    parser: Ref<Parser>,
) {
    if let Some(declaration) = Parser::take_declaration(mem, parser) {
        let key = platform::own_name(interpreter.store, DECLARATION);
        platform::keep(interpreter, mem, document, key, declaration);
    }
}

fn name_in(value: Value) -> Option<Name> {
    value.as_name().map(Name)
}

fn name_of(store: &Store, text: Option<Text>) -> Name {
    text.map_or(NONE, |text| store.intern(text))
}

/// The namespace that an attribute declares and the prefix it is for. One of an HTML document that is written like it counts.
fn declared(store: &Store, mem: &Mem, name: QName, value: Value) -> Option<[Name; 2]> {
    let local = name.local_name(store);
    let xmlns = store.name("xmlns");
    let prefix = match name_of(store, name.prefix(store)) {
        NONE if local == xmlns => NONE,
        prefix if prefix == xmlns => local,
        _ => return None,
    };
    let uri = match value.as_name() {
        Some(uri) => Name(uri),
        None => store.intern(text::whole(store, mem, value)),
    };
    Some([prefix, uri])
}

/// HTML §14.4: the prefixes and the namespaces that hold in an element, the innermost last.
fn in_scope(store: &Store, mem: &Mem, context: Ref<Node>) -> Vec<Value> {
    let above = |r: &Ref<Node>| mem.get(*r).parent().some();
    let elements = std::iter::successors(Some(context), above);
    let elements: Vec<Ref<Node>> = elements
        .take_while(|r| mem.get(*r).is_a(Kind::Element))
        .collect();
    let mut found = Vec::new();
    for r in elements.into_iter().rev() {
        let (name, all) = (node::written(store, mem, r), node::attributes(mem, r));
        for at in 0..Attributes::len(mem, all) {
            let (of, value) = Attributes::get(mem, all, at).expect("inside the list");
            found.extend(declared(store, mem, of, value));
        }
        // DOM §4.4 "locate a namespace": an element's own comes before what it declares.
        if let Some(uri) = name.uri(store) {
            found.push([name_of(store, name.prefix(store)), store.intern(uri)]);
        }
    }
    found.concat().iter().map(|of| Value::name(of.0)).collect()
}

/// The fragment that the text in `C` makes in the context `A`, whose nodes have the document of the node in `B`. A text that is none
/// throws for the member that `D` numbers. `E` is which of `Gives` asks, and the host sees the parser before it reads.
pub fn parse(s: &mut Step<'_, '_>) -> Next {
    const PARSER: usize = OWN;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let (context, document) = (s.object(A), s.mem.get(s.object(B)).owner());
        let spaces = in_scope(store, s.mem, context);
        s.work.charge(spaces.len() as u64);
        let into = node::fragment(s.mem, document, s.mem.get(context).name());
        let parser = Parser::fragment(s.mem, into, &spaces);
        s.set(PARSER, Value::handle::<{ tag::STATE }, _>(parser));
        s.set(A, Value::object(into));
        let (by, text) = (Gives::of(s.at(E)), s.at(C));
        return markup::tell_host(s, by, Reads::Xml(parser), text, E, 1);
    }
    let parser = s.at(PARSER).as_handle::<{ tag::STATE }, Parser>();
    let parser = parser.expect("made in the first stage");
    if s.stage() == 1 {
        let text = s.at(C);
        Parser::feed(s.mem, parser, text);
        Parser::close(s.mem, parser);
        s.enter(2);
    }
    let rest = Parser::parse(store, s.mem, parser, s.work);
    for new in Parser::take_made(s.mem, parser) {
        element::made(s.interpreter, s.mem, new);
    }
    if matches!(rest, Rest::Quantum | Rest::Done) {
        let all = Parser::take_ended(s.mem, parser);
        let ended = svg_load::heard(s.interpreter, s.mem, all);
        if ended != Value::HOLE {
            return s.run(web(store).svg_loads, [ended, Value::TRUE], B, 2);
        }
    }
    match rest {
        Rest::Quantum | Rest::Full => Next::More,
        Rest::Done if Parser::is_wrong(s.mem, parser) => {
            let member = s.at(D).as_int().expect("a member's number");
            if let Some(said) = Parser::unbound(s.mem, parser) {
                let said = text::whole(store, s.mem, said).to_string();
                return exception::next_of(s, member, "NamespaceError", &said);
            }
            let why = "The provided markup is invalid XML, and therefore cannot be inserted into an XML document.";
            exception::next_of(s, member, "SyntaxError", why)
        }
        Rest::Done => Next::Return(s.at(A)),
        Rest::Input => unreachable!("the input is closed"),
        Rest::Script(_) | Rest::Custom => unreachable!("no script runs in a fragment"),
    }
}

/// How a step of `serialize` goes on, as its stage: with a node, with its attributes, with the text in the cell `TEXT`, with what is in
/// the node, behind it, and with nothing any more.
const ENTER: i32 = 1;
const ATTRIBUTES: i32 = 2;
const WRITE: i32 = 3;
const CHILDREN: i32 = 4;
const BEHIND: i32 = 5;
const ENDS: i32 = 6;

/// The node a step is at, and how many of its attributes are written. `markup::serialize` has the next four.
const AT: usize = OWN;
const INDEX: usize = OWN + 1;
/// "Namespace prefix map": rows of a prefix and the namespace it stands for, the innermost last.
const SPACES: usize = OWN + 6;
/// The elements that are open: rows of how many `SPACES` are not theirs, the inherited namespace around, and the prefix written.
const OPEN: usize = OWN + 7;
/// "Inherited ns", and "prefix index".
const INHERITED: usize = OWN + 8;
const COUNT: usize = OWN + 9;
/// "Ignore namespace definition attribute".
const IGNORES: usize = OWN + 10;
pub const CELLS: u8 = 11;

const PER_SPACE: u32 = 2;
const PER_OPEN: u32 = 3;

/// The names that a step of `serialize` works on.
struct Names<'s, 'a, 'b, 'c> {
    s: &'s mut Step<'a, 'b>,
    out: &'c mut Vec<u16>,
}

impl Names<'_, '_, '_, '_> {
    fn list(&self, cell: usize) -> Cells<Value> {
        *self.s.mem.get(Row::at(self.s.at(cell))).cells
    }

    fn take_list(&mut self, cell: usize) -> List<Value> {
        let row = Row::at(self.s.at(cell));
        std::mem::take(&mut self.s.mem.edit(row).cells)
    }

    fn set_list(&mut self, cell: usize, list: List<Value>) {
        let row = Row::at(self.s.at(cell));
        self.s.mem.edit(row).cells = list;
    }

    fn says(&mut self, text: &str) {
        self.out.extend(text.bytes().map(u16::from));
    }

    fn name(&mut self, name: Name) {
        self.out.extend(self.s.interpreter.store.text(name).units());
    }

    /// A name with a prefix, if it has one.
    fn qualified(&mut self, prefix: Name, local: Name) {
        if prefix != NONE {
            self.name(prefix);
            self.says(":");
        }
        self.name(local);
    }

    /// Writes that `prefix` stands for `uri`, the empty one for the default.
    fn declares(&mut self, prefix: Name, uri: Name) {
        self.says(if prefix == NONE { " xmlns" } else { " xmlns:" });
        self.name(prefix);
        self.says("=\"");
        let text = self.s.interpreter.store.text(uri);
        let written = text.units();
        let written = written.flat_map(|unit| markup::written(unit, Escapes::XmlAttribute));
        self.out.extend(written);
        self.says("\"");
    }

    /// "Add" a prefix to the map.
    fn adds(&mut self, prefix: Name, uri: Name) {
        let new = [prefix, uri].map(|of| Value::name(of.0));
        let list = self.take_list(SPACES).extend(self.s.mem, new);
        self.set_list(SPACES, list);
    }

    /// The namespace that a prefix stands for here.
    fn space(&mut self, prefix: Name) -> Option<Name> {
        let all = self.list(SPACES);
        let count = all.len() / PER_SPACE;
        for back in 1..=count {
            let at = (count - back) * PER_SPACE;
            self.s.work.charge(1);
            if all.get(self.s.mem, at) == Some(Value::name(prefix.0)) {
                return all.get(self.s.mem, at + 1).and_then(name_in);
            }
        }
        None
    }

    /// "Retrieving a preferred prefix string". One that stands for nothing yet is given back where no other stands for the namespace.
    fn prefix(&mut self, uri: Name, preferred: Name) -> Option<Name> {
        let own = (preferred != NONE).then(|| self.space(preferred)).flatten();
        if own == Some(uri) {
            return Some(preferred);
        }
        let all = self.list(SPACES);
        for back in 1..=all.len() / PER_SPACE {
            let at = all.len() - back * PER_SPACE;
            self.s.work.charge(1);
            if all.get(self.s.mem, at + 1) != Some(Value::name(uri.0)) {
                continue;
            }
            let prefix = all.get(self.s.mem, at).and_then(name_in);
            let prefix = prefix.expect("a prefix");
            if self.space(prefix) == Some(uri) {
                return Some(prefix);
            }
        }
        (preferred != NONE && own.is_none()).then_some(preferred)
    }

    /// "Generating a prefix".
    fn generated(&mut self, uri: Name) -> Name {
        loop {
            let count = self.s.number(COUNT) + 1.0;
            self.s.set_number(COUNT, count);
            let prefix = self.s.interpreter.store.name(&format!("ns{count}"));
            if self.space(prefix).is_none() {
                self.adds(prefix, uri);
                return prefix;
            }
        }
    }

    /// DOM Parsing §5.2.1.1 "XML serializing an Element node": the tag up to its attributes.
    fn opens(&mut self, at: Ref<Node>) {
        let store = self.s.interpreter.store;
        let name = node::written(store, self.s.mem, at);
        let all = node::attributes(self.s.mem, at);
        let inherited = self.s.at(INHERITED);
        let around = Value::number(self.list(SPACES).len().into());
        // "Recording the namespace information".
        let (mut default, mut own) = (None, Vec::new());
        for i in 0..Attributes::len(self.s.mem, all) {
            let (of, value) = Attributes::get(self.s.mem, all, i).expect("inside the list");
            match declared(store, self.s.mem, of, value) {
                Some([NONE, uri]) => default = Some(uri),
                Some([prefix, uri]) => {
                    own.push(prefix);
                    self.adds(prefix, uri);
                }
                None => {}
            }
        }
        let (uri, local) = (name_of(store, name.uri(store)), name.local_name(store));
        let mut prefix = name_of(store, name.prefix(store));
        let mut ignores = false;
        let mut declares = None;
        if inherited == Value::name(uri.0) {
            ignores = default.is_some();
            prefix = NONE;
        } else {
            let mut candidate = None;
            if uri != NONE && (prefix != NONE || default != Some(uri)) {
                candidate = self.prefix(uri, prefix);
            }
            if let Some(candidate) = candidate
                && self.space(candidate).is_some()
            {
                prefix = candidate;
                if let Some(default) = default {
                    self.s.set(INHERITED, Value::name(default.0));
                }
            } else if prefix != NONE {
                if own.contains(&prefix) {
                    prefix = self.generated(uri);
                } else {
                    self.adds(prefix, uri);
                }
                declares = Some(prefix);
                if let Some(default) = default {
                    self.s.set(INHERITED, Value::name(default.0));
                }
            } else {
                if default != Some(uri) {
                    ignores = true;
                    declares = Some(NONE);
                }
                self.s.set(INHERITED, Value::name(uri.0));
            }
        }
        self.says("<");
        self.qualified(prefix, local);
        if let Some(prefix) = declares {
            self.declares(prefix, uri);
        }
        self.s.set(IGNORES, Value::boolean(ignores));
        self.s.set_number(INDEX, 0.0);
        let row = [around, inherited, Value::name(prefix.0)];
        let open = self.take_list(OPEN).extend(self.s.mem, row);
        self.set_list(OPEN, open);
    }

    /// DOM Parsing §5.2.1.1.3 "Serializing an Element's attributes": the name of one, and the namespace it needs. Whether it is written.
    fn attribute(&mut self, at: Ref<Node>, name: QName, value: Value) -> bool {
        let store = self.s.interpreter.store;
        let (space, own) = (name.uri(store), name_of(store, name.prefix(store)));
        let local = name.local_name(store);
        let Some(uri) = space.map(|uri| store.intern(uri)) else {
            self.says(" ");
            self.name(local);
            return true;
        };
        let mut prefix = own;
        if name.space() == Space::Xmlns {
            if own == NONE && self.s.at(IGNORES) == Value::TRUE {
                // Blink drops one only where it says another namespace than the element has.
                let element = self.s.mem.get(at).name();
                let element = name_of(store, element.uri(store));
                let said = declared(store, self.s.mem, name, value).map(|of| of[1]);
                if said != Some(element) {
                    return false;
                }
            }
        } else {
            let candidate = self.prefix(uri, own);
            prefix = match candidate {
                Some(prefix) => match self.space(prefix) {
                    Some(_) => prefix,
                    None => {
                        self.adds(prefix, uri);
                        self.declares(prefix, uri);
                        prefix
                    }
                },
                None => {
                    let prefix = self.generated(uri);
                    self.declares(prefix, uri);
                    prefix
                }
            };
        }
        self.says(" ");
        self.qualified(prefix, local);
        true
    }

    /// An element ends: its end tag, unless `is_empty` says that its start tag was one.
    fn closes(&mut self, at: Ref<Node>, is_empty: bool) {
        let open = self.list(OPEN);
        let last = open.len() - PER_OPEN;
        let of = |i| open.get(self.s.mem, last + i).expect("inside the list");
        let (around, inherited, prefix) = (of(0), of(1), of(2));
        if !is_empty {
            let local = self.s.mem.get(at).name();
            let local = local.local_name(self.s.interpreter.store);
            self.says("</");
            self.qualified(name_in(prefix).expect("a prefix"), local);
            self.says(">");
        }
        self.s.set(INHERITED, inherited);
        let around = around.as_number().expect("a count") as u32;
        let (spaces, open) = (
            self.take_list(SPACES).cut(self.s.mem, around),
            self.take_list(OPEN).cut(self.s.mem, last),
        );
        self.set_list(SPACES, spaces);
        self.set_list(OPEN, open);
    }

    /// The document type, with the identifiers that it has.
    fn doctype(&mut self, at: Ref<Node>) {
        let store = self.s.interpreter.store;
        let of = self.s.mem.get(at);
        let (public, system) = of.identifiers();
        let name = of.name().local();
        let [public, system] = [public, system].map(|of| text::whole(store, self.s.mem, of));
        self.says("<!DOCTYPE ");
        self.name(name);
        let mut quotes = |words: &str, of: &Text| {
            self.says(words);
            self.says(" \"");
            self.out.extend(of.units());
            self.says("\"");
        };
        match (public.is_empty(), system.is_empty()) {
            (true, true) => {}
            (true, false) => quotes(" SYSTEM", &system),
            (false, is_alone) => {
                quotes(" PUBLIC", &public);
                if !is_alone {
                    quotes("", &system);
                }
            }
        }
        self.says(">");
    }
}

/// Blink's MarkupAccumulator::ShouldSelfClose of an element that has nothing in it.
fn is_alone(name: QName) -> bool {
    !name.is_html() || markup::is_void(name)
}

/// DOM Parsing §5.2.1 "XML Serialization" of the node in `A`: with the node if `B` is true, else of what is in it.
pub fn serialize(s: &mut Step<'_, '_>) -> Next {
    let (this, outer) = (s.object(A), s.at(B) == Value::TRUE);
    let store: &Store = s.interpreter.store;
    let root = markup::target(s.mem, this);
    if s.stage() == 0 {
        let node = s.mem.get(this);
        let kind = node.kind();
        let first = match kind {
            // What is written of these is what is in them.
            Kind::Document | Kind::Fragment => node.first(),
            _ if outer => this,
            _ => s.mem.get(root).first(),
        };
        let flat = Flat::begin(s.mem);
        s.set(FLAT, Value::handle::<{ tag::STATE }, _>(flat));
        for cell in [SPACES, OPEN] {
            let row = Row::of(s.mem, List::default());
            s.set(cell, Value::handle::<{ tag::STATE }, _>(row));
        }
        s.set(INHERITED, Value::name(NONE.0));
        s.set_number(COUNT, 0.0);
        let mut out = Vec::new();
        let xml = [
            Some(Text::from("xml")),
            QName::new(Space::Xml, NONE).uri(store),
        ];
        let [prefix, uri] = xml.map(|of| name_of(store, of));
        Names { s, out: &mut out }.adds(prefix, uri);
        if kind == Kind::Document {
            let key = platform::own_name(store, DECLARATION);
            if let Some(declaration) = property::kept(store, s.mem, this, key) {
                out.extend(text::whole(store, s.mem, declaration).units());
                need!(markup::settle(s, &out, false));
            }
        }
        match first.some() {
            Some(first) => {
                s.set(AT, Value::object(first));
                s.enter(ENTER);
            }
            None => {
                s.set(AT, Value::object(this));
                s.enter(ENDS);
            }
        }
    }
    let is_inside = !outer || matches!(s.mem.get(this).kind(), Kind::Document | Kind::Fragment);
    let mut out: Vec<u16> = Vec::with_capacity(UNITS + 256);
    let mut stage = s.stage();
    let mut at = s.object(AT);
    while out.len() < UNITS && !s.work.is_done() {
        s.work.charge(1);
        let node = s.mem.get(at);
        let kind = node.kind();
        let data = node::has_data(node).then(|| node.data());
        let (next, parent) = (node.next(), node.parent());
        let mut names = Names { s, out: &mut out };
        match stage {
            ENTER => {
                stage = WRITE;
                match kind {
                    Kind::Element => {
                        names.opens(at);
                        stage = ATTRIBUTES;
                        continue;
                    }
                    Kind::Doctype => {
                        names.doctype(at);
                        stage = BEHIND;
                        continue;
                    }
                    Kind::Comment => names.says("<!--"),
                    Kind::CDataSection => names.says("<![CDATA["),
                    Kind::ProcessingInstruction => {
                        names.says("<?");
                        names.name(names.s.mem.get(at).name().local());
                        names.says(" ");
                    }
                    _ => {}
                }
                let data = match kind {
                    Kind::Attribute => renderer_dom::attributes::value_of(names.s.mem, at),
                    _ => data.expect("a node with a text"),
                };
                s.set(TEXT, data);
                s.set_number(FROM, 0.0);
            }
            ATTRIBUTES => {
                let (index, all) = (names.s.number(INDEX), node::attributes(names.s.mem, at));
                if let Some((of, value)) = Attributes::get(names.s.mem, all, index as u32) {
                    if !names.attribute(at, of, value) {
                        s.set_number(INDEX, index + 1.0);
                        continue;
                    }
                    names.says("=\"");
                    s.set(TEXT, value);
                    s.set_number(FROM, 0.0);
                    stage = WRITE;
                    continue;
                }
                let first = names.s.mem.get(markup::target(names.s.mem, at)).first();
                if first.is_none() && is_alone(names.s.mem.get(at).name()) {
                    let is_html = names.s.mem.get(at).name().is_html();
                    names.says(if is_html { " />" } else { "/>" });
                    names.closes(at, true);
                    stage = BEHIND;
                    continue;
                }
                names.says(">");
                stage = CHILDREN;
            }
            CHILDREN => match names
                .s
                .mem
                .get(markup::target(names.s.mem, at))
                .first()
                .some()
            {
                Some(first) => (at, stage) = (first, ENTER),
                None => {
                    names.closes(at, false);
                    stage = BEHIND;
                }
            },
            WRITE => {
                if text::in_pieces(store, s.mem, s.at(TEXT)).is_some() {
                    need!(markup::settle(s, &out, false));
                    s.set(AT, Value::object(at));
                    return s.run(Machine::LayFlat, [s.at(TEXT)], TEXT, WRITE);
                }
                let by = match kind {
                    Kind::Element => Escapes::XmlAttribute,
                    Kind::Text | Kind::Attribute => Escapes::XmlText,
                    _ => Escapes::Nothing,
                };
                if !need!(markup::write(s, &mut out, by)) {
                    continue;
                }
                let mut names = Names { s, out: &mut out };
                stage = BEHIND;
                match kind {
                    Kind::Element => {
                        names.says("\"");
                        let index = names.s.number(INDEX) + 1.0;
                        s.set_number(INDEX, index);
                        stage = ATTRIBUTES;
                    }
                    Kind::Comment => names.says("-->"),
                    Kind::CDataSection => names.says("]]>"),
                    Kind::ProcessingInstruction => names.says("?>"),
                    _ => {}
                }
            }
            BEHIND => {
                if !is_inside && at == this {
                    stage = ENDS;
                    continue;
                }
                if let Some(next) = next.some() {
                    (at, stage) = (next, ENTER);
                    continue;
                }
                if is_inside && parent == root {
                    stage = ENDS;
                    continue;
                }
                let above = names.s.mem.get(parent);
                // Behind the last node of a template's contents its end tag comes.
                at = if above.is_a(Kind::Fragment) {
                    above.host()
                } else {
                    parent
                };
                names.closes(at, false);
            }
            _ => {
                need!(markup::settle(s, &out, true));
                return Next::Return(crate::convert::given_back(store, s.mem, s.at(DONE)));
            }
        }
    }
    need!(markup::settle(s, &out, false));
    s.work.charge((out.len() / 16) as u64);
    s.give(AT, Value::object(at), stage)
}
