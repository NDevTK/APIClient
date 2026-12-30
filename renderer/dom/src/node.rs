//! DOM §4.4 Interface Node. Every node is one object of script of a class of its own, and its handle is its identity. Its first
//! own cells are its links and its document, which stay where they are whatever properties a script gives it; what few elements
//! have is in the `Extra` that then stands in the place of the attributes.

use crate::attributes::Attributes;
use crate::control::Control;
use crate::custom::{self, Agent, Custom, Registry};
use crate::focus::Focus;
use crate::interface::element_interface;
use crate::iterators;
use crate::keyed::Keyed;
use crate::name::{QName, Space};
use crate::observe::{self, Watch};
use crate::pointed::Pointed;
use crate::raised::{Layers, Raised};
use crate::ranges;
use crate::shadow::{self, Root, Slot};
use encoding::Encoding;
use renderer_content::store::Name;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::map::Map;
use renderer_js::object::{self, Class, ObjectValue, Row, tag};
use renderer_js::realm::{self, Realm};
use renderer_js::store::{ShapeId, Store};
use renderer_js::text;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

/// The object that a node is. [`Tree`] has what one asks of it.
pub type Node = object::Object;

record! {
    /// What few elements have, one word for each feature, which names that feature's own record. A feature keeps nothing else
    /// here, and only this crate declares a word.
    pub struct Extra = 18 {
        /// See [`has_twice`].
        has_twice: u16,
        /// DOM §4.9 Interface Element, the namespace prefix that the element's name does not say, or `Name::EMPTY`: see [`written`].
        prefix: u32,
        attributes: Ref<Attributes>,
        /// HTML §4.12.3 The template element: its template contents.
        contents: Ref<Node>,
        /// DOM §4.9 Interface Element: its shadow root.
        shadow: Ref<Node>,
        /// The markup of the start tag that made the element, where an unknown lies in it: `text::runs` says which units of
        /// which unknown it is.
                origin: Value,
        /// HTML §4.10: what a control has beside its attributes.
                control: Ref<Control>,
                /// The nodes that a script was given for attributes of it.
        nodes: List<Value>,
        /// HTML §4.13: what it is as a custom element.
                custom: Ref<Custom>,
        /// DOM §4.2.2.1: what it is as a slot.
        slot: Ref<Slot>,
        /// See `raised`.
        raised: Ref<Raised>,
        /// HTML §2.6.1 "explicitly set attr-element": by turns the name of an attribute and the element that a script gave for it.
        named: List<Value>,
        /// Content Security Policy §4.2.3: by turns the name of an attribute and the value of it that a policy refused, or a hole for one of
        /// which no policy was asked yet. The empty name stands for what the element holds. See [`refuse`].
        refused: List<Value>,
        /// See [`script_text`] and [`text_place`].
        script_text: Value,
        text_place: [u32; 2],
    }
}

record! {
    /// DOM §4.5 Interface Document: what a document has beside its tree.
    pub struct State = 16 {
        /// Whether a base element was ever made in it or came into it.
        has_bases: u16,
        /// The number of its interface: HTMLDocument is DOM's "HTML document", and the others are XML documents.
        interface: u32,
        /// The realm it was made in, which the nodes made in it have their prototypes from; none without scripts.
        realm: Ref<Realm>,
        /// HTML §4.12.3 "appropriate template contents owner document": its own for a document of template contents.
        inert: Ref<Node>,
        /// See [`Changes::come`].
        styled: u64,
        laid: u64,
        /// Each text that an `id` or a `name` of an element in it ever was, as a name: what is not among them no element goes by,
        /// so who looks for one asks here before it walks.
        names: Ref<Map>,
        /// See `iterators`: none as long as a script made none.
                iterators: Ref<Map>,
        /// See `ranges`: none as long as a script made none.
        ranges: Ref<Map>,
                /// §4.5 "URL", a hole for about:blank.
        address: Value,
        /// HTML §4.13 Custom elements: the registry of the window whose elements it has or had, once a script asked for that.
        customs: Ref<Registry>,
        /// Whether that is the document's own "custom element registry".
                has_registry: u32,
        /// Whether a slot element was ever made in it or came into it, and whether an element with a shadow root.
        has_slots: u32,
                        has_shadows: u32,
        /// §4.5 "encoding", by its number, which is 0 for UTF-8.
        encoding: u32,
        /// Whether a meta element in it ever named its colour schemes.
        has_schemes: u32,
        /// HTML §6.8.2: whether its `designMode` is on.
        is_designed: u32,
        /// HTML §6.6: see `focus`.
        focus: Ref<Focus>,
        /// See `pointed`.
        pointed: Ref<Pointed>,
        /// See `raised`.
        layers: Ref<Layers>,
        /// See `fragment`.
        target: Ref<Node>,
        start: Ref<Node>,
    }
}

record! {
    /// Which nodes of a document changed: their children, attributes, text or state, or what was loaded for them. What is derived from the
    /// tree is not part of a world, so it remembers the number of the change it was derived at, and asks for those since.
    pub struct Changes = 19 {
        gap: u16,
        /// How many nodes the document had, and what `rows` was as they were counted: see `Changes::nodes`.
        nodes: u32,
        counted: u32,
        gap_before_log: u32,
        count: u32,
        /// How many of the changes were of children, attributes or text.
        tree: u32,
        /// The number that the last entry had before it got that of the last change, or 0 where it is new.
        merged: u32,
        /// How long the log is when it is gone through next.
        full: u32,
        /// How many of the changes were of children, and how many of an attribute that a live collection goes by: see `Changes::of_rows`.
        rows: u32,
        named: u32,
        /// The number of the last change when nodes last came from another document, where theirs were noted.
        came: u32,
        /// How many of the changes the parser noted, who adds nodes in pieces: one in what a piece made itself is no change, so their number
        /// goes by where the pieces end.
        parsed: u32,
        /// Two words for each entry, by their numbers: the node, which it does not keep, and four times the number of its change with its
        /// `Change`. A node has its last change of each sort, and may have earlier ones until the log is gone through: it is as long as so
        /// many nodes changed, however often they did.
        log: List<u64>,
        /// Who observes nodes of the document, or none.
        watch: Ref<Watch>,
        /// See `keyed`: the one that was asked for last.
        keyed: Ref<Keyed>,
    }
}

/// What changed of a node.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Change {
    /// Nothing but its `style` attribute: see `is_of_style`.
    Style,
    /// A state of it, or what was loaded for it.
    State,
    /// Its children, its attributes or its text.
    Tree,
    /// Whether the pointer is over it or presses it, which nothing goes by but selectors and what a control is drawn as.
    Pointed,
    /// What its animations make of its style, which no selector sees.
    Animated,
}

impl Change {
    fn of_word(word: u64) -> Change {
        match word & 7 {
            0 => Change::Style,
            1 => Change::State,
            2 => Change::Tree,
            3 => Change::Pointed,
            _ => Change::Animated,
        }
    }

    /// What of these says enough for both.
    fn with(self, other: Change) -> Change {
        match (self, other) {
            (a, b) if a == b => a,
            (Change::Tree, _) | (_, Change::Tree) => Change::Tree,
            (Change::Style, Change::Animated) | (Change::Animated, Change::Style) => Change::Style,
            _ => Change::State,
        }
    }

    /// The word of an entry of the log.
    fn word(self, number: u32) -> u64 {
        u64::from(number) << 3 | self as u64
    }
}

/// The least length of a log that is gone through.
const LOG: u32 = 128;

/// DOM §4.4 Interface Node, nodeType.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Element = 1,
    Attribute = 2,
    Text = 3,
    CDataSection = 4,
    ProcessingInstruction = 7,
    Comment = 8,
    Document = 9,
    Doctype = 10,
    Fragment = 11,
}

/// The own cells of a node.
mod cell {
    pub const PARENT: u32 = 0;
    pub const PREVIOUS: u32 = 1;
    pub const NEXT: u32 = 2;
    pub const DOCUMENT: u32 = 3;
    /// An element, a document and a fragment.
    pub const FIRST: u32 = 4;
    pub const LAST: u32 = 5;
    /// An element, and a fragment that a parser takes for one.
    pub const NAME: u32 = 6;
    /// The `Attributes`, or the `Extra`.
    pub const ATTRIBUTES: u32 = 7;
    /// DOM §4.7 "host" of a shadow root, and of the fragment that a template's contents are.
    pub const HOST: u32 = 7;
    /// An attribute: its element or a hole, and its value where it has none; its name is where an element's is.
    pub const ELEMENT: u32 = 4;
    pub const VALUE: u32 = 5;
    /// A shadow root's `shadow::Root`.
    pub const ROOT: u32 = 6;
    /// A document's `Changes`, and its `State`.
    pub const CHANGES: u32 = 6;
    pub const STATE: u32 = 7;
    /// A text, a comment and a processing instruction.
    pub const DATA: u32 = 4;
    /// The target of a processing instruction.
    pub const TARGET: u32 = 5;
    /// A document type.
    pub const DOCTYPE: u32 = 4;
    pub const PUBLIC: u32 = 5;
    pub const SYSTEM: u32 = 6;
}

/// The value of a cell that names an `Extra` has this tag, and that of one that names other state `tag::STATE`.
const EXTRA: u64 = tag::ENVIRONMENT;

/// A node's flags, in the bits an object leaves to its class.
pub mod flag {
    /// On an element: it is on the stack of open elements of its parser.
    pub const OPEN: u8 = 16;
    /// On a MathML annotation-xml element: HTML §13.2.6 says it is an HTML integration point.
    pub const HTML_INSIDE: u8 = 32;
    /// On an HTML element: HTML §6.5 "click in progress flag".
    pub const CLICKED: u8 = 32;
    /// On a script element: HTML §4.12.1.1 "already started", and "force async" turned round.
    pub const STARTED: u8 = 64;
    pub const NOT_ASYNC: u8 = 128;
    /// On a link element: it asked for a style sheet once.
    pub const ASKED_SHEET: u8 = 128;
    /// On a document: DOM §4.5 Interface Document, its mode.
    pub const QUIRKS: u8 = 16;
    pub const LIMITED_QUIRKS: u8 = 32;
    /// On a document: HTML §8.1.3.4 "scripting is disabled", by a sandbox. Of one that no window shows it is so without this.
    pub const NO_SCRIPTS: u8 = 64;
}

/// Whether no sandbox keeps the scripts of the document from running.
pub fn runs_scripts(mem: &Mem, document: Ref<Node>) -> bool {
    !mem.get(document).has(flag::NO_SCRIPTS)
}

pub fn value(r: Ref<Node>) -> Value {
    r.some().map_or(Value::HOLE, Value::object)
}

/// The node a value of the engine's own names, or none.
pub fn of_value(v: Value) -> Ref<Node> {
    v.as_object().unwrap_or(Ref::NONE)
}

/// A state record of another crate's or this one's, in a cell.
fn state<T: ?Sized>(v: Value) -> Ref<T> {
    v.as_handle::<{ tag::STATE }, _>().unwrap_or(Ref::NONE)
}

/// Makes nodes, for one realm's documents.
fn make(
    mem: &mut Mem,
    class: Class,
    interface: Home,
    document: Ref<Node>,
) -> (Ref<Node>, &mut Node) {
    let prototype = match document.some() {
        Some(document) => prototype(mem, document, interface),
        None => Ref::NONE,
    };
    let own = class.own();
    let (r, new) = Node::make(mem, class, ShapeId(own), prototype, own as usize + 1);
    new.set_own_cell(cell::DOCUMENT, value(document));
    (r, new)
}

/// The prototype that a new node of the interface has in the document: that of the document's realm, by one look into its list.
fn prototype(mem: &Mem, document: Ref<Node>, interface: Home) -> Ref<Node> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    match mem.get(of).realm.some() {
        Some(realm) => Realm::home(mem, realm, prototype_home(interface)),
        None => Ref::NONE,
    }
}

/// What one asks of a node.
pub trait Tree {
    /// Whether an object is a node.
    fn is_node(&self) -> bool;
    fn kind(&self) -> Kind;
    fn is_a(&self, kind: Kind) -> bool;
    /// An element's name; the target of a processing instruction and the name of a doctype, in no namespace.
    fn name(&self) -> QName;
    fn parent(&self) -> Ref<Node>;
    fn previous(&self) -> Ref<Node>;
    fn next(&self) -> Ref<Node>;
    /// DOM §4.4 "node document".
    fn owner(&self) -> Ref<Node>;
    fn has_children(&self) -> bool;
    fn first(&self) -> Ref<Node>;
    fn last(&self) -> Ref<Node>;
    /// The text of a text, a comment or a processing instruction.
    fn data(&self) -> Value;
    /// The public and the system identifier of a doctype.
    fn identifiers(&self) -> (Value, Value);
    /// DOM §4.7 "host", of a fragment that has one.
    fn host(&self) -> Ref<Node>;
    fn set_flag(&mut self, flag: u8, on: bool);
}

/// The kind of a node of each class, or 0 for one that is none.
const KINDS: [u8; Class::COUNT] = {
    let mut kinds = [0; Class::COUNT];
    kinds[Class::Element as usize] = Kind::Element as u8;
    kinds[Class::NamedElement as usize] = Kind::Element as u8;
    kinds[Class::Attr as usize] = Kind::Attribute as u8;
    kinds[Class::TextNode as usize] = Kind::Text as u8;
    kinds[Class::CDataSection as usize] = Kind::CDataSection as u8;
    kinds[Class::ProcessingInstruction as usize] = Kind::ProcessingInstruction as u8;
    kinds[Class::Comment as usize] = Kind::Comment as u8;
    kinds[Class::Document as usize] = Kind::Document as u8;
    kinds[Class::DocumentType as usize] = Kind::Doctype as u8;
    kinds[Class::DocumentFragment as usize] = Kind::Fragment as u8;
    kinds[Class::ShadowRoot as usize] = Kind::Fragment as u8;
    kinds
};

impl Tree for Node {
    #[inline(always)]
    fn is_node(&self) -> bool {
        KINDS[self.class() as usize] != 0
    }

    #[inline(always)]
    fn kind(&self) -> Kind {
        match KINDS[self.class() as usize] {
            1 => Kind::Element,
            2 => Kind::Attribute,
            3 => Kind::Text,
            4 => Kind::CDataSection,
            7 => Kind::ProcessingInstruction,
            8 => Kind::Comment,
            9 => Kind::Document,
            10 => Kind::Doctype,
            11 => Kind::Fragment,
            _ => panic!("an object of the class {:?} is no node", self.class()),
        }
    }

    #[inline(always)]
    fn is_a(&self, kind: Kind) -> bool {
        KINDS[self.class() as usize] == kind as u8
    }

    #[inline(always)]
    fn name(&self) -> QName {
        let cell = match self.class() {
            Class::Element | Class::NamedElement | Class::DocumentFragment | Class::Attr => {
                cell::NAME
            }
            Class::ProcessingInstruction => cell::TARGET,
            Class::DocumentType => cell::DOCTYPE,
            _ => return QName::plain(Name::EMPTY),
        };
        QName::of_value(self.own_cell(cell)).unwrap_or(QName::plain(Name::EMPTY))
    }

    #[inline(always)]
    fn parent(&self) -> Ref<Node> {
        of_value(self.own_cell(cell::PARENT))
    }

    #[inline(always)]
    fn previous(&self) -> Ref<Node> {
        of_value(self.own_cell(cell::PREVIOUS))
    }

    #[inline(always)]
    fn next(&self) -> Ref<Node> {
        of_value(self.own_cell(cell::NEXT))
    }

    #[inline(always)]
    fn owner(&self) -> Ref<Node> {
        of_value(self.own_cell(cell::DOCUMENT))
    }

    #[inline(always)]
    fn has_children(&self) -> bool {
        self.is_a(Kind::Element) || self.is_a(Kind::Document) || self.is_a(Kind::Fragment)
    }

    #[inline(always)]
    fn first(&self) -> Ref<Node> {
        if self.has_children() {
            of_value(self.own_cell(cell::FIRST))
        } else {
            Ref::NONE
        }
    }

    #[inline(always)]
    fn last(&self) -> Ref<Node> {
        if self.has_children() {
            of_value(self.own_cell(cell::LAST))
        } else {
            Ref::NONE
        }
    }

    fn data(&self) -> Value {
        debug_assert!(
            has_data(self),
            "a node of type {:?} has no data",
            self.kind()
        );
        self.own_cell(cell::DATA)
    }

    fn identifiers(&self) -> (Value, Value) {
        debug_assert!(self.is_a(Kind::Doctype), "only a doctype has identifiers");
        (self.own_cell(cell::PUBLIC), self.own_cell(cell::SYSTEM))
    }

    fn host(&self) -> Ref<Node> {
        debug_assert!(self.is_a(Kind::Fragment), "only a fragment has a host");
        of_value(self.own_cell(cell::HOST))
    }

    fn set_flag(&mut self, flag: u8, on: bool) {
        if on {
            self.raise(flag)
        } else {
            self.lower(flag)
        }
    }
}

/// DOM §4.10 Interface CharacterData.
pub fn has_data(node: &Node) -> bool {
    matches!(
        node.kind(),
        Kind::Text | Kind::CDataSection | Kind::Comment | Kind::ProcessingInstruction
    )
}

/// An element of a tree that the browser makes for its own use, which no page sees.
pub(crate) fn browser_element(
    store: &Store,
    mem: &mut Mem,
    document: Ref<Node>,
    name: Name,
) -> Ref<Node> {
    let name = QName::html(name);
    let (r, new) = make(
        mem,
        Class::Element,
        element_interface(store, name),
        document,
    );
    new.set_own_cell(cell::NAME, name.value());
    r
}

/// DOM §4.9 "create an element internal", of an element whose creation runs no script.
pub fn element(
    store: &Store,
    mem: &mut Mem,
    document: Ref<Node>,
    name: QName,
    attributes: Ref<Attributes>,
    flags: u8,
) -> Ref<Node> {
    let (name, prefix) = name.apart(store);
    let interface = element_interface(store, name);
    let class = match interface {
        Home::HTMLFormElement | Home::HTMLSelectElement => Class::NamedElement,
        _ => Class::Element,
    };
    let (r, new) = make(mem, class, interface, document);
    new.raise(flags);
    new.set_own_cell(cell::NAME, name.value());
    if !attributes.is_none() {
        let attributes = Value::handle::<{ tag::STATE }, _>(attributes);
        new.set_own_cell(cell::ATTRIBUTES, attributes);
    }
    set_prefix(mem, r, prefix);
    note_names(store, mem, document, attributes);
    if name == QName::html(Name::BASE) {
        note_base(mem, document);
    }
    if name == QName::html(Name::SLOT) {
        note_shadows(mem, document, true, false);
    }
    if name == QName::html(Name::TEMPLATE) {
        let inert = inert_document(mem, document);
        let contents = fragment(mem, inert, QName::plain(Name::EMPTY));
        set_contents(mem, r, contents);
    }
    if name == QName::html(Name::DETAILS) {
        shadow::fold(store, mem, r);
    }
    r
}

/// DOM §4.9.2 "create an attribute", of no element.
pub fn attribute(mem: &mut Mem, document: Ref<Node>, name: QName, value: Value) -> Ref<Node> {
    let (r, new) = make(mem, Class::Attr, Home::Attr, document);
    new.set_own_cell(cell::NAME, name.value());
    new.set_own_cell(cell::VALUE, value);
    r
}

/// The element that an attribute is of, or none.
pub fn attribute_element(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let of = mem.get(r);
    debug_assert!(of.is_a(Kind::Attribute), "only an attribute is asked");
    of_value(of.own_cell(cell::ELEMENT))
}

pub(crate) fn set_attribute_element(mem: &mut Mem, r: Ref<Node>, element: Ref<Node>) {
    mem.edit(r)
        .set_own_cell(cell::ELEMENT, self::value(element));
}

/// The value of an attribute without an element.
pub(crate) fn attribute_value(mem: &Mem, r: Ref<Node>) -> Value {
    mem.get(r).own_cell(cell::VALUE)
}

pub fn set_attribute_value(mem: &mut Mem, r: Ref<Node>, value: Value) {
    mem.edit(r).set_own_cell(cell::VALUE, value);
}

/// Blink's SVGSVGElement::IsOutermostSVGSVGElement, of an svg element: whether no other is around it as SVG.
pub fn is_outer_svg(mem: &Mem, r: Ref<Node>) -> bool {
    let parent = mem.get(r).parent();
    if parent.is_none() || !mem.get(parent).is_a(Kind::Element) {
        return true;
    }
    let name = mem.get(parent).name();
    name.space() != Space::Svg || name == QName::svg(Name::FOREIGN_OBJECT)
}

/// The nodes that stand for attributes of an element.
pub(crate) fn attribute_nodes(mem: &Mem, r: Ref<Node>) -> Cells<Value> {
    extra(mem, r).map_or(Cells::default(), |extra| *extra.nodes)
}

pub(crate) fn attribute_nodes_mut(mem: &mut Mem, r: Ref<Node>) -> &mut List<Value> {
    &mut extra_mut(mem, r).nodes
}

pub fn text(mem: &mut Mem, document: Ref<Node>, data: Value) -> Ref<Node> {
    let (r, new) = make(mem, Class::TextNode, Home::Text, document);
    new.set_own_cell(cell::DATA, data);
    r
}

pub fn cdata_section(mem: &mut Mem, document: Ref<Node>, data: Value) -> Ref<Node> {
    let (r, new) = make(mem, Class::CDataSection, Home::CDATASection, document);
    new.set_own_cell(cell::DATA, data);
    r
}

pub fn comment(mem: &mut Mem, document: Ref<Node>, data: Value) -> Ref<Node> {
    let (r, new) = make(mem, Class::Comment, Home::Comment, document);
    new.set_own_cell(cell::DATA, data);
    r
}

pub fn instruction(mem: &mut Mem, document: Ref<Node>, target: Name, data: Value) -> Ref<Node> {
    let of = Home::ProcessingInstruction;
    let (r, new) = make(mem, Class::ProcessingInstruction, of, document);
    new.set_own_cell(cell::DATA, data);
    new.set_own_cell(cell::TARGET, QName::plain(target).value());
    r
}

pub fn doctype(
    mem: &mut Mem,
    document: Ref<Node>,
    name: Name,
    public: Value,
    system: Value,
) -> Ref<Node> {
    let (r, new) = make(mem, Class::DocumentType, Home::DocumentType, document);
    new.set_own_cell(cell::DOCTYPE, QName::plain(name).value());
    new.set_own_cell(cell::PUBLIC, public);
    new.set_own_cell(cell::SYSTEM, system);
    r
}

/// A fragment, which goes by `name` where a parser takes it for an element.
pub fn fragment(mem: &mut Mem, document: Ref<Node>, name: QName) -> Ref<Node> {
    let of = Home::DocumentFragment;
    let (r, new) = make(mem, Class::DocumentFragment, of, document);
    new.set_own_cell(cell::NAME, name.value());
    r
}

/// DOM §4.9 "attach a shadow root" to an element that has none: the bits are those of `shadow::flag`. Styles and boxes hear of it by
/// the change of the host.
pub fn shadow_root(mem: &mut Mem, host: Ref<Node>, flags: u16) -> Ref<Node> {
    let document = mem.get(host).owner();
    let state = Root::make(mem, flags);
    let (r, new) = make(mem, Class::ShadowRoot, Home::ShadowRoot, document);
    new.set_own_cell(cell::HOST, Value::object(host));
    new.set_own_cell(cell::ROOT, Value::handle::<{ tag::STATE }, _>(state));
    note_shadows(mem, document, false, true);
    if let Some(agent) = custom::agent(mem, document) {
        Agent::begins(mem, agent);
    }
    set_shadow(mem, host, r);
    r
}

/// The numbers that a realm has the prototype and the constructor of an interface under.
pub const fn prototype_home(of: Home) -> u16 {
    realm::HOMES + of as u16 * 2
}

pub const fn constructor_home(of: Home) -> u16 {
    prototype_home(of) + 1
}

/// The realm of a document, or none of one that no script runs for.
pub fn realm_of(mem: &Mem, document: Ref<Node>) -> Option<Ref<Realm>> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).realm.some()
}

/// A document, which is its own node document, of a realm, or of none where no script runs.
pub fn document(mem: &mut Mem, interface: Home, realm: Ref<Realm>) -> Ref<Node> {
    let changes = mem.make::<Changes>(0).0;
    let (of, new) = mem.make::<State>(0);
    (new.interface, new.realm) = (interface as u32, realm);
    let (r, _) = make(mem, Class::Document, Home::Document, Ref::NONE);
    if let Some(realm) = realm.some() {
        let prototype = Realm::home(mem, realm, prototype_home(interface));
        mem.edit(r).prototype = prototype;
    }
    let names = Map::new(mem);
    mem.edit(of).names = names;
    let new = mem.edit(r);
    new.set_own_cell(cell::DOCUMENT, Value::object(r));
    new.set_own_cell(cell::CHANGES, Value::handle::<{ tag::STATE }, _>(changes));
    new.set_own_cell(cell::STATE, Value::handle::<{ tag::STATE }, _>(of));
    r
}

fn iterators(mem: &Mem, document: Ref<Node>) -> Ref<Map> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).iterators
}

/// The document's iterators by their roots.
pub fn iterators_mut(mem: &mut Mem, document: Ref<Node>) -> Ref<Map> {
    if let Some(known) = iterators(mem, document).some() {
        return known;
    }
    let new = Map::new(mem);
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).iterators = new;
    new
}

/// The document's live ranges by the nodes that they begin and end in, or none.
pub(crate) fn ranges(mem: &Mem, document: Ref<Node>) -> Ref<Map> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).ranges
}

pub(crate) fn ranges_mut(mem: &mut Mem, document: Ref<Node>) -> Ref<Map> {
    if let Some(known) = ranges(mem, document).some() {
        return known;
    }
    let new = Map::new(mem);
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).ranges = new;
    new
}

/// §4.5 "URL" of a document: a hole for about:blank.
pub fn address(mem: &Mem, document: Ref<Node>) -> Value {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).address
}

/// §4.5 "encoding" of a document: that of its bytes.
pub fn encoding(mem: &Mem, document: Ref<Node>) -> Encoding {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    Encoding::of_number(mem.get(of).encoding as u8)
}

pub fn set_encoding(mem: &mut Mem, document: Ref<Node>, encoding: Encoding) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).encoding = encoding.number().into();
}

pub fn set_address(mem: &mut Mem, document: Ref<Node>, address: Value) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).address = address;
}

/// HTML §6.8.2 "design mode enabled".
pub fn is_designed(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).is_designed != 0
}

pub fn set_designed(mem: &mut Mem, document: Ref<Node>, is_on: bool) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).is_designed = is_on.into();
}

/// Whether the document may have a meta element that names its colour schemes: HTML §4.2.5.1.
pub fn has_schemes(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).has_schemes != 0
}

pub fn note_schemes(mem: &mut Mem, document: Ref<Node>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).has_schemes = 1;
}

/// Whether the document may have a base element: HTML §4.2.3.
pub fn has_bases(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).has_bases != 0
}

/// The registry of the window that the document's elements are of, or none: see `custom`.
pub fn customs(mem: &Mem, document: Ref<Node>) -> Ref<Registry> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).customs
}

/// Whether a definition of that registry is for elements of this document.
pub fn has_registry(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).has_registry != 0
}

/// Gives the document the registry of the window it is of, with `is_own` as its own.
pub fn set_registry(mem: &mut Mem, document: Ref<Node>, registry: Ref<Registry>, is_own: bool) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    let of = mem.edit(of);
    (of.customs, of.has_registry) = (registry, is_own.into());
}

/// Whether the document may have slots, and shadow roots.
pub fn has_slots(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).has_slots != 0
}

pub fn has_shadows(mem: &Mem, document: Ref<Node>) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).has_shadows != 0
}

fn note_shadows(mem: &mut Mem, document: Ref<Node>, slots: bool, shadows: bool) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    let known = mem.get(of);
    if slots && known.has_slots == 0 || shadows && known.has_shadows == 0 {
        let of = mem.edit(of);
        of.has_slots |= u32::from(slots);
        of.has_shadows |= u32::from(shadows);
    }
}

/// What the document has for `focus`, or none.
pub(crate) fn focus(mem: &Mem, document: Ref<Node>) -> Ref<Focus> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).focus
}

pub(crate) fn set_focus(mem: &mut Mem, document: Ref<Node>, focus: Ref<Focus>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).focus = focus;
}

/// What the document has for `pointed`, or none.
pub(crate) fn pointed(mem: &Mem, document: Ref<Node>) -> Ref<Pointed> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).pointed
}

pub(crate) fn set_pointed(mem: &mut Mem, document: Ref<Node>, pointed: Ref<Pointed>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).pointed = pointed;
}

/// What the document has for `raised`, or none.
pub(crate) fn layers(mem: &Mem, document: Ref<Node>) -> Ref<Layers> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).layers
}

pub(crate) fn set_layers(mem: &mut Mem, document: Ref<Node>, layers: Ref<Layers>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).layers = layers;
}

/// What the element has for `raised`, or none.
pub(crate) fn raised(mem: &Mem, r: Ref<Node>) -> Ref<Raised> {
    extra(mem, r).map_or(Ref::NONE, |extra| extra.raised)
}

pub(crate) fn set_raised(mem: &mut Mem, r: Ref<Node>, raised: Ref<Raised>) {
    extra_mut(mem, r).raised = raised;
}

/// The element that a script gave for an attribute, as `popoverTargetElement` does.
pub fn named(mem: &Mem, r: Ref<Node>, name: Name) -> Option<Ref<Node>> {
    let all = *extra(mem, r)?.named;
    let place = (0..all.len())
        .step_by(2)
        .find(|i| all.get(mem, *i) == Some(Value::name(name.0)))?;
    all.get(mem, place + 1).map(of_value)
}

/// Has it give the element, or none.
pub fn set_named(mem: &mut Mem, r: Ref<Node>, name: Name, to: Ref<Node>) {
    let all = extra(mem, r).map_or(Cells::default(), |extra| *extra.named);
    let cells: Vec<Value> = all.iter(mem).collect();
    let others = cells
        .chunks(2)
        .filter(|pair| pair[0] != Value::name(name.0));
    let mut rest: Vec<Value> = others.flatten().copied().collect();
    if !to.is_none() {
        rest.extend([Value::name(name.0), value(to)]);
    }
    if rest.len() != cells.len() || !to.is_none() {
        let rest = List::default().extend(mem, rest);
        extra_mut(mem, r).named = rest;
    }
}

/// What the document has for `fragment`: the node, wherever it is now, or none.
pub(crate) fn target(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).target
}

pub(crate) fn set_target(mem: &mut Mem, document: Ref<Node>, target: Ref<Node>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).target = target;
}

pub(crate) fn start(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.get(of).start
}

pub(crate) fn set_start(mem: &mut Mem, document: Ref<Node>, start: Ref<Node>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).start = start;
}

/// What a shadow root has beside its tree.
pub fn root_state(mem: &Mem, r: Ref<Node>) -> Ref<Root> {
    debug_assert!(
        mem.get(r).is(Class::ShadowRoot),
        "only a shadow root is one"
    );
    state(mem.get(r).own_cell(cell::ROOT))
}

fn note_base(mem: &mut Mem, document: Ref<Node>) {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    mem.edit(of).has_bases = 1;
}

/// Whether an element of the document may go by the name: see `State`.
pub fn has_name(store: &Store, mem: &Mem, document: Ref<Node>, name: Name) -> bool {
    let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
    Map::find(store, mem, mem.get(of).names, Value::name(name.0)).is_some()
}

/// Notes the value that an attribute gets, if it is one that elements go by.
pub fn note_name(store: &Store, mem: &mut Mem, document: Ref<Node>, name: QName, value: Value) {
    if name != QName::plain(Name::ID) && name != QName::plain(Name::NAME) {
        return;
    }
    let value = match value.as_name() {
        Some(name) => Name(name),
        None => text::name(store, mem, value),
    };
    if !has_name(store, mem, document, value) {
        let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
        let names = mem.get(of).names;
        Map::add(
            store,
            mem,
            names,
            Value::name(value.0),
            Value::HOLE,
            Value::HOLE,
        );
    }
}

fn note_names(store: &Store, mem: &mut Mem, document: Ref<Node>, attributes: Ref<Attributes>) {
    for i in 0..Attributes::len(mem, attributes) {
        let (name, value) = Attributes::get(mem, attributes, i).expect("inside the list");
        note_name(store, mem, document, name, value);
    }
}

/// The document that the contents of a document's templates are in: HTML §4.12.3 "appropriate template contents owner document".
pub fn inert_document(mem: &mut Mem, r: Ref<Node>) -> Ref<Node> {
    let of: Ref<State> = state(mem.get(r).own_cell(cell::STATE));
    if let Some(inert) = mem.get(of).inert.some() {
        return inert;
    }
    let (interface, realm) = (document_interface(mem, r), mem.get(of).realm);
    let inert = document(mem, interface, realm);
    if let Some(customs) = customs(mem, r).some() {
        set_registry(mem, inert, customs, false);
    }
    mem.edit(of).inert = inert;
    let of: Ref<State> = state(mem.get(inert).own_cell(cell::STATE));
    mem.edit(of).inert = inert;
    inert
}

/// A document that implements the same interfaces as this one.
pub fn document_like(mem: &mut Mem, r: Ref<Node>) -> Ref<Node> {
    let of: Ref<State> = state(mem.get(r).own_cell(cell::STATE));
    let (interface, realm) = (document_interface(mem, r), mem.get(of).realm);
    let new = document(mem, interface, realm);
    set_address(mem, new, address(mem, r));
    set_encoding(mem, new, encoding(mem, r));
    for flag in [flag::QUIRKS, flag::LIMITED_QUIRKS] {
        let is_set = mem.get(r).has(flag);
        mem.edit(new).set_flag(flag, is_set);
    }
    new
}

/// DOM §4.5 "HTML document".
#[inline]
pub fn is_html_document(mem: &Mem, r: Ref<Node>) -> bool {
    document_interface(mem, r) == Home::HTMLDocument
}

pub fn document_interface(mem: &Mem, r: Ref<Node>) -> Home {
    let of: Ref<State> = state(mem.get(r).own_cell(cell::STATE));
    Home::number(mem.get(of).interface as usize)
}

fn extra(mem: &Mem, r: Ref<Node>) -> Option<&Extra> {
    let node = mem.get(r);
    if !node.is_a(Kind::Element) {
        return None;
    }
    let extra = node.own_cell(cell::ATTRIBUTES).as_handle::<EXTRA, Extra>();
    extra.map(|extra| mem.get(extra))
}

/// The element's `Extra`, made if it has none.
fn extra_mut(mem: &mut Mem, r: Ref<Node>) -> &mut Extra {
    let node = mem.get(r);
    debug_assert!(node.is_a(Kind::Element), "only an element has more");
    let held = node.own_cell(cell::ATTRIBUTES);
    let extra = held.as_handle::<EXTRA, Extra>().unwrap_or_else(|| {
        let (extra, new) = mem.make::<Extra>(0);
        new.attributes = state(held);
        let value = Value::handle::<EXTRA, _>(extra);
        mem.edit(r).set_own_cell(cell::ATTRIBUTES, value);
        extra
    });
    mem.edit(extra)
}

pub fn attributes(mem: &Mem, r: Ref<Node>) -> Ref<Attributes> {
    let node = mem.get(r);
    debug_assert!(node.is_a(Kind::Element), "only an element has attributes");
    let held = node.own_cell(cell::ATTRIBUTES);
    match held.as_handle::<EXTRA, Extra>() {
        Some(extra) => mem.get(extra).attributes,
        None => state(held),
    }
}

/// DOM §4.9 Interface Element: the name of an element with its prefix, which `Node::name` leaves out for one of HTML, SVG or MathML.
pub fn written(store: &Store, mem: &Mem, r: Ref<Node>) -> QName {
    let name = mem.get(r).name();
    match extra(mem, r).map(|extra| Name(extra.prefix)) {
        None | Some(Name::EMPTY) => name,
        Some(prefix) => {
            let (uri, local) = (name.uri(store), store.text(name.local()));
            QName::written(store, uri.as_ref(), Some(store.text(prefix)), local)
        }
    }
}

/// Gives an element that nothing knows yet the prefix.
pub fn set_prefix(mem: &mut Mem, r: Ref<Node>, prefix: Name) {
    if prefix != Name::EMPTY || extra(mem, r).is_some_and(|extra| extra.prefix != 0) {
        extra_mut(mem, r).prefix = prefix.0;
    }
}

/// These are the element's attributes from now on, of which this one is another than before.
pub fn set_attributes(mem: &mut Mem, r: Ref<Node>, attributes: Ref<Attributes>, name: QName) {
    if extra(mem, r).is_some() {
        extra_mut(mem, r).attributes = attributes;
    } else {
        let held = match attributes.some() {
            Some(attributes) => Value::handle::<{ tag::STATE }, _>(attributes),
            None => Value::HOLE,
        };
        mem.edit(r).set_own_cell(cell::ATTRIBUTES, held);
    }
    Changes::note_tree(mem, r);
    if name.space() == Space::None && Changes::NAMES.contains(&name.local()) {
        let changes = mem.edit(Changes::of(mem, mem.get(r).owner()));
        changes.named = changes.named.wrapping_add(1);
    }
}

/// HTML §4.12.3 "template contents", none for another element.
pub fn contents(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    extra(mem, r).map_or(Ref::NONE, |extra| extra.contents)
}

pub fn set_contents(mem: &mut Mem, r: Ref<Node>, contents: Ref<Node>) {
    if mem.get(contents).is(Class::DocumentFragment) {
        mem.edit(contents)
            .set_own_cell(cell::HOST, Value::object(r));
    }
    extra_mut(mem, r).contents = contents;
}

/// What the element has as a control, or none as long as its attributes say all.
pub fn control(mem: &Mem, r: Ref<Node>) -> Option<&Control> {
    let control = extra(mem, r)?.control.some();
    control.map(|control| mem.get(control))
}

/// The same to be written: a change that selectors may see is noted by who makes it (`Changes::note`).
pub fn control_mut(mem: &mut Mem, r: Ref<Node>) -> &mut Control {
    let held = extra(mem, r).and_then(|extra| extra.control.some());
    let control = held.unwrap_or_else(|| {
        let control = Control::new(mem);
        extra_mut(mem, r).control = control;
        control
    });
    mem.edit(control)
}

/// Gives a clone what the element has as a control.
pub fn copy_control(mem: &mut Mem, from: Ref<Node>, to: Ref<Node>) {
    let held = extra(mem, from).and_then(|extra| extra.control.some());
    if let Some(held) = held {
        let copy = Control::copy(mem, held);
        extra_mut(mem, to).control = copy;
    }
}

/// What the element is as a custom one, or none for one that never was near it.
pub fn custom(mem: &Mem, r: Ref<Node>) -> Option<&Custom> {
    let custom = extra(mem, r)?.custom.some();
    custom.map(|custom| mem.get(custom))
}

pub fn custom_mut(mem: &mut Mem, r: Ref<Node>) -> &mut Custom {
    let held = extra(mem, r).and_then(|extra| extra.custom.some());
    let custom = held.unwrap_or_else(|| {
        let custom = mem.make::<Custom>(0).0;
        extra_mut(mem, r).custom = custom;
        custom
    });
    mem.edit(custom)
}

/// Trusted Types §4.1.2.1 "Slots with trusted values": the script text of a script element, or a hole for the empty one. It is that of a
/// script whose text a sink or a parser gave it and that did not run yet.
pub fn script_text(mem: &Mem, r: Ref<Node>) -> Value {
    extra(mem, r).map_or(Value::HOLE, |extra| extra.script_text)
}

/// Whether the start tag of a script had an attribute twice: Content Security Policy §6.7.3.1 "Is element nonceable?"
pub fn has_twice(mem: &Mem, r: Ref<Node>) -> bool {
    extra(mem, r).is_some_and(|extra| extra.has_twice != 0)
}

pub fn set_has_twice(mem: &mut Mem, r: Ref<Node>) {
    extra_mut(mem, r).has_twice = 1;
}

/// The line and the column of the document's text that the text of a script or a style begins at, none for one that no parser made.
pub fn text_place(mem: &Mem, r: Ref<Node>) -> Option<[u32; 2]> {
    let place = extra(mem, r)?.text_place;
    (place[0] != 0).then_some(place)
}

pub fn set_text_place(mem: &mut Mem, r: Ref<Node>, place: [u32; 2]) {
    extra_mut(mem, r).text_place = place;
}

pub fn set_script_text(mem: &mut Mem, r: Ref<Node>, text: Value) {
    extra_mut(mem, r).script_text = text;
}

/// What a policy says of an attribute of the element, or under the empty name of what it holds, as long as that is this value: a hole for
/// what no policy was asked about. None: it is allowed.
pub fn refuse(mem: &mut Mem, r: Ref<Node>, name: Name, value: Option<Value>) {
    let all = extra(mem, r).map_or(Cells::default(), |extra| *extra.refused);
    if all.is_empty() && value.is_none() {
        return;
    }
    let cells: Vec<Value> = all.iter(mem).collect();
    let others = cells
        .chunks(2)
        .filter(|pair| pair[0] != Value::name(name.0));
    let mut rest: Vec<Value> = others.flatten().copied().collect();
    rest.extend(value.into_iter().flat_map(|v| [Value::name(name.0), v]));
    let rest = List::default().extend(mem, rest);
    extra_mut(mem, r).refused = rest;
}

/// What [`refuse`] was told of this name.
pub fn refused(mem: &Mem, r: Ref<Node>, name: Name) -> Option<Value> {
    let cells: Vec<Value> = extra(mem, r)?.refused.iter(mem).collect();
    let found = cells
        .chunks(2)
        .find(|pair| pair[0] == Value::name(name.0))?;
    Some(found[1])
}

pub fn is_refused(mem: &Mem, r: Ref<Node>, name: Name, value: Value) -> bool {
    refused(mem, r, name) == Some(value)
}

/// A clone has what its attributes say, and no policy is asked again.
pub fn copy_refused(mem: &mut Mem, from: Ref<Node>, to: Ref<Node>) {
    let refused = extra(mem, from).map_or(Cells::default(), |extra| *extra.refused);
    if !refused.is_empty() {
        let cells: Vec<Value> = refused.iter(mem).collect();
        let copy = List::default().extend(mem, cells);
        extra_mut(mem, to).refused = copy;
    }
}

/// What the element has as a slot, once something of it was asked for.
pub fn slot(mem: &Mem, r: Ref<Node>) -> Option<&Slot> {
    let slot = extra(mem, r)?.slot.some();
    slot.map(|slot| mem.get(slot))
}

pub fn slot_mut(mem: &mut Mem, r: Ref<Node>) -> &mut Slot {
    let held = extra(mem, r).and_then(|extra| extra.slot.some());
    let slot = held.unwrap_or_else(|| {
        let slot = mem.make::<Slot>(0).0;
        extra_mut(mem, r).slot = slot;
        slot
    });
    mem.edit(slot)
}

/// DOM §4.9 "shadow root", none for an element that is no host.
pub fn shadow(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    extra(mem, r).map_or(Ref::NONE, |extra| extra.shadow)
}

fn set_shadow(mem: &mut Mem, r: Ref<Node>, shadow: Ref<Node>) {
    extra_mut(mem, r).shadow = shadow;
    Changes::note(mem, r);
}

/// The start tag an element was made of, where an unknown lies in it, else a hole.
pub fn origin(mem: &Mem, r: Ref<Node>) -> Value {
    extra(mem, r).map_or(Value::HOLE, |extra| extra.origin)
}

pub fn set_origin(mem: &mut Mem, r: Ref<Node>, origin: Value) {
    extra_mut(mem, r).origin = origin;
}

/// Gives a node another document, which "adopt" does to all of a tree. Who observes it goes with it.
pub fn set_owner(store: &Store, mem: &mut Mem, r: Ref<Node>, document: Ref<Node>) {
    if mem.get(r).is_a(Kind::Element) {
        note_names(store, mem, document, attributes(mem, r));
    }
    if let Some(watch) = observe::watch(mem, r).some() {
        Changes::set_watch(mem, document, watch);
    }
    if let Some(from) = iterators(mem, mem.get(r).owner()).some() {
        iterators::moves(mem, r, from, document);
    }
    if let Some(from) = ranges(mem, mem.get(r).owner()).some() {
        ranges::moves(mem, r, from, document);
    }
    if has_bases(mem, mem.get(r).owner()) {
        note_base(mem, document);
    }
    let old = mem.get(r).owner();
    if old != document {
        Changes::moves(mem, old, document);
    }
    if has_slots(mem, old) || has_shadows(mem, old) {
        note_shadows(mem, document, has_slots(mem, old), has_shadows(mem, old));
    }
    if let Some(customs) = customs(mem, mem.get(r).owner()).some()
        && self::customs(mem, document).is_none()
    {
        let of: Ref<State> = state(mem.get(document).own_cell(cell::STATE));
        mem.edit(of).customs = customs;
    }
    mem.edit(r)
        .set_own_cell(cell::DOCUMENT, Value::object(document));
    if mem.get(r).is_a(Kind::Element) {
        let nodes = attribute_nodes(mem, r);
        for i in 0..nodes.len() {
            let of = of_value(nodes.get(mem, i).expect("inside the list"));
            mem.edit(of)
                .set_own_cell(cell::DOCUMENT, Value::object(document));
        }
    }
}

/// §4.8 "connected".
pub fn is_connected(mem: &Mem, r: Ref<Node>) -> bool {
    let mut at = r;
    loop {
        let node = mem.get(at);
        at = match node.parent().some() {
            Some(parent) => parent,
            None if node.is(Class::ShadowRoot) => node.host(),
            None => return node.is_a(Kind::Document),
        };
    }
}

/// The children of a node, in order.
pub fn children(mem: &Mem, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + '_ {
    std::iter::successors(mem.get(r).first().some(), |child| {
        mem.get(*child).next().some()
    })
}

/// DOM §4.10 "replace data" of all of the node's data, which the caller made of the old.
pub fn set_data(mem: &mut Mem, r: Ref<Node>, data: Value) {
    let old = mem.get(r).data();
    observe::changes(mem, r, None, old);
    mem.edit(r).set_own_cell(cell::DATA, data);
    Changes::note_tree(mem, r);
}

/// DOM §4.2.3 "insert", of a node without a parent, before `before`, a child of `parent`, or behind the last.
pub fn insert(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>, before: Ref<Node>) {
    link(mem, parent, node, before);
    observe::added(mem, parent, node);
    Changes::note_children(mem, parent);
}

/// `insert` for who notes the change and tells it: a step that inserts many nodes into one parent does it once.
#[inline]
pub fn link(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>, before: Ref<Node>) {
    debug_assert!(
        before.is_none() || mem.get(before).parent() == parent,
        "a node is inserted before one that is no child of the parent"
    );
    debug_assert!(
        mem.get(parent).has_children(),
        "a parent has a list of children"
    );
    let previous = match before.some() {
        Some(before) => {
            let before = mem.edit(before);
            let previous = before.own_cell(cell::PREVIOUS);
            before.set_own_cell(cell::PREVIOUS, value(node));
            previous
        }
        None => {
            let to = mem.edit(parent);
            let previous = to.own_cell(cell::LAST);
            to.set_own_cell(cell::LAST, value(node));
            if previous == Value::HOLE {
                to.set_own_cell(cell::FIRST, value(node));
            }
            previous
        }
    };
    let new = mem.edit(node);
    debug_assert!(new.parent().is_none(), "an inserted node has no parent");
    new.set_own_cell(cell::PARENT, value(parent));
    new.set_own_cell(cell::PREVIOUS, previous);
    new.set_own_cell(cell::NEXT, value(before));
    match of_value(previous).some() {
        Some(previous) => mem.edit(previous).set_own_cell(cell::NEXT, value(node)),
        None if before.is_none() => {}
        None => mem.edit(parent).set_own_cell(cell::FIRST, value(node)),
    }
    if !ranges(mem, mem.get(parent).owner()).is_none() {
        ranges::inserted(mem, parent, node, before);
    }
}

pub fn append(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>) {
    insert(mem, parent, node, Ref::NONE);
}

/// DOM §4.2.3 "remove": takes the node from its parent.
pub fn remove(mem: &mut Mem, r: Ref<Node>) {
    let of = mem.get(r);
    let (parent, around) = (of.parent(), [of.previous(), of.next()]);
    unlink(mem, r);
    if observe::is_on(mem, parent) {
        let removed = List::default().extend(mem, [Value::object(r)]);
        let removed = Row::of(mem, removed);
        observe::tree(mem, parent, [Ref::NONE, removed], around);
    }
}

/// The iterators that stand in a child of the node that is going to leave it.
fn iterators_leave(mem: &mut Mem, child: Ref<Node>) {
    if let Some(all) = iterators(mem, mem.get(child).owner()).some() {
        iterators::leaves(mem, child, all);
    }
}

/// `iterators_leave` for all children that go at once. The standard takes each out before it looks at the next; Chrome 159 looks at
/// all while they stand, so an iterator may be left with one of them.
pub fn children_leave(mem: &mut Mem, parent: Ref<Node>) {
    if let Some(all) = ranges(mem, mem.get(parent).owner()).some() {
        ranges::children_leave(mem, parent, all);
    }
    if iterators(mem, mem.get(parent).owner()).is_none() {
        return;
    }
    let mut next = mem.get(parent).first();
    while let Some(child) = next.some() {
        iterators_leave(mem, child);
        next = mem.get(child).next();
    }
}

/// `remove` with "suppressObservers", for who tells the change.
pub fn unlink(mem: &mut Mem, r: Ref<Node>) {
    if let Some(all) = ranges(mem, mem.get(r).owner()).some() {
        ranges::leaves(mem, r, all);
    }
    iterators_leave(mem, r);
    unlink_told(mem, r);
}

/// `unlink` of one that `children_leave` was told of.
pub fn unlink_told(mem: &mut Mem, r: Ref<Node>) {
    let parent = mem.get(r).parent();
    observe::leaves(mem, r, parent);
    let old = mem.edit(r);
    let (parent, previous, next) = (old.parent(), old.previous(), old.next());
    for link in [cell::PARENT, cell::PREVIOUS, cell::NEXT] {
        old.set_own_cell(link, Value::HOLE);
    }
    assert!(!parent.is_none(), "a removed node has a parent");
    match previous.some() {
        Some(previous) => mem.edit(previous).set_own_cell(cell::NEXT, value(next)),
        None => mem.edit(parent).set_own_cell(cell::FIRST, value(next)),
    }
    match next.some() {
        Some(next) => mem.edit(next).set_own_cell(cell::PREVIOUS, value(previous)),
        None => mem.edit(parent).set_own_cell(cell::LAST, value(previous)),
    }
    Changes::note_children(mem, parent);
}

/// The node behind `at` in the order of a walk over `root` and what is in it, children before siblings, and how many levels it
/// lies deeper (at most one) or higher.
pub fn after(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<(Ref<Node>, i32)> {
    let node = mem.get(at);
    if let Some(first) = node.first().some() {
        return Some((first, 1));
    }
    match node.next().some().filter(|_| at != root) {
        Some(next) => Some((next, 0)),
        None => behind(mem, root, at),
    }
}

/// The same behind all that is in `at`.
pub fn behind(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<(Ref<Node>, i32)> {
    let (mut at, mut up) = (at, 0);
    while at != root {
        let node = mem.get(at);
        if let Some(next) = node.next().some() {
            return Some((next, up));
        }
        // A node that left the root's tree has nothing behind it.
        (at, up) = (node.parent().some()?, up - 1);
    }
    None
}

/// The node before `at` in the order of a walk over `root`.
pub fn before(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<Ref<Node>> {
    if at == root {
        return None;
    }
    let Some(mut before) = mem.get(at).previous().some() else {
        return mem.get(at).parent().some();
    };
    while let Some(last) = mem.get(before).last().some() {
        before = last;
    }
    Some(before)
}

/// The node behind `at` in a walk over `root` and all that belongs to it: of an element first the fragment of a template's
/// contents, then its shadow root, then its children.
pub fn inclusive_after(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<Ref<Node>> {
    belonging_after(mem, root, at, |extra| [extra.contents, extra.shadow])
}

/// The node behind `at` in DOM §4.8 "shadow-including tree order" over `root`.
pub fn composed_after(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<Ref<Node>> {
    belonging_after(mem, root, at, |extra| [Ref::NONE, extra.shadow])
}

fn belonging_after(
    mem: &Mem,
    root: Ref<Node>,
    at: Ref<Node>,
    belongs: impl Fn(&Extra) -> [Ref<Node>; 2],
) -> Option<Ref<Node>> {
    let parts = |r: Ref<Node>| {
        let parts = extra(mem, r).map_or([Ref::NONE; 2], &belongs);
        [parts[0], parts[1], mem.get(r).first()]
    };
    let first = |of: &[Ref<Node>]| of.iter().find_map(|r| r.some());
    if let Some(inside) = first(&parts(at)) {
        return Some(inside);
    }
    let mut at = at;
    while at != root {
        let node = mem.get(at);
        let (parent, next) = (node.parent(), node.next());
        let (above, next) = if parent.is_none() {
            let host = node.host();
            let parts = parts(host);
            let place = parts.iter().position(|part| *part == at);
            let place = place.expect("a node without a parent is its host's");
            (host, first(&parts[place + 1..]))
        } else {
            (parent, next.some())
        };
        if next.is_some() {
            return next;
        }
        at = above;
    }
    None
}

impl Changes {
    fn of(mem: &Mem, document: Ref<Node>) -> Ref<Changes> {
        state(mem.get(document).own_cell(cell::CHANGES))
    }

    /// How many nodes the document has, with those of its shadow trees, which `count` goes over where children changed since that was asked last.
    pub fn nodes(
        mem: &mut Mem,
        document: Ref<Node>,
        count: impl FnOnce(&Mem, Ref<Node>) -> u32,
    ) -> u32 {
        let r = Changes::of(mem, document);
        let own = mem.get(r);
        if own.nodes != 0 && own.counted == own.rows {
            return own.nodes;
        }
        let nodes = count(mem, document);
        let own = mem.edit(r);
        (own.nodes, own.counted) = (nodes, own.rows);
        nodes
    }

    /// See [`observe::watch`].
    pub fn watch(mem: &Mem, document: Ref<Node>) -> Ref<Watch> {
        mem.get(Changes::of(mem, document)).watch
    }

    pub fn set_watch(mem: &mut Mem, document: Ref<Node>, watch: Ref<Watch>) {
        let changes = Changes::of(mem, document);
        mem.edit(changes).watch = watch;
    }

    pub(crate) fn keyed(mem: &Mem, document: Ref<Node>) -> Ref<Keyed> {
        mem.get(Changes::of(mem, document)).keyed
    }

    pub(crate) fn set_keyed(mem: &mut Mem, document: Ref<Node>, keyed: Ref<Keyed>) {
        let changes = Changes::of(mem, document);
        mem.edit(changes).keyed = keyed;
    }

    /// Notes that a state of `r` changed, or that what it shows was loaded.
    pub fn note(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_as(mem, r, Change::State);
    }

    /// Notes that the pointer came over `r` or left it, or that it is pressed there or no more.
    pub fn note_pointed(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_as(mem, r, Change::Pointed);
    }

    fn note_as(mem: &mut Mem, r: Ref<Node>, what: Change) {
        let changes = Changes::of(mem, mem.get(r).owner());
        let new = mem.edit(changes);
        new.count = new.count.wrapping_add(1);
        let (count, log) = (new.count, *new.log);
        let merged = match Changes::entry(mem, log, 0) {
            Some((last, number, before)) if (last, before) == (r, what) => {
                log.set(mem, log.len() - 1, what.word(count));
                number
            }
            _ => {
                Changes::put(mem, changes, (r, count, what));
                0
            }
        };
        mem.edit(changes).merged = merged;
    }

    /// Notes that the animations of `r` make another style of it.
    pub fn note_animated(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_as(mem, r, Change::Animated);
    }

    /// The last change, which was of `r`, was of its `style` attribute alone: no selector may see it but by the name of that attribute.
    pub fn is_of_style(mem: &mut Mem, r: Ref<Node>) {
        let changes = Changes::of(mem, mem.get(r).owner());
        let of = mem.edit(changes);
        let (count, merged, log) = (of.count, of.merged, std::mem::take(&mut of.log));
        let last = Changes::entry(mem, *log, 0);
        let (last, number, what) = last.expect("a change was noted");
        debug_assert_eq!((last, number), (r, count), "it was the last");
        // It is taken back as it was noted.
        let log = match merged {
            0 => {
                let len = log.len() - 2;
                log.cut(mem, len)
            }
            merged => {
                log.set(mem, log.len() - 1, what.word(merged));
                log
            }
        };
        let all = *log;
        mem.edit(changes).log = log;
        match Changes::entry(mem, all, 0) {
            Some((last, _, Change::Style)) if last == r => {
                all.set(mem, all.len() - 1, Change::Style.word(count));
            }
            _ => Changes::put(mem, changes, (r, count, Change::Style)),
        }
    }

    /// The entry of the log that so many stand behind: its node, the number of the change, and what changed.
    fn entry(mem: &Mem, log: Cells<u64>, behind: u32) -> Option<(Ref<Node>, u32, Change)> {
        let at = log.len().checked_sub(2 * (behind + 1))?;
        let [node, number] = [at, at + 1].map(|at| log.get(mem, at).expect("inside the log"));
        let what = Change::of_word(number);
        Some((Ref::of_number(node), (number >> 3) as u32, what))
    }

    fn put(mem: &mut Mem, changes: Ref<Changes>, (r, number, what): (Ref<Node>, u32, Change)) {
        let of = mem.edit(changes);
        let (full, mut log) = (of.full, std::mem::take(&mut of.log));
        if log.len() >= full.max(LOG) {
            log = Changes::last_ones(mem, *log);
            mem.edit(changes).full = 2 * log.len();
        }
        let entry = [r.number(), what.word(number)];
        let log = log.extend(mem, entry);
        mem.edit(changes).log = log;
    }

    /// The last entry of each sort for each node that there still is.
    fn last_ones(mem: &mut Mem, log: Cells<u64>) -> List<u64> {
        let mut seen = HashSet::new();
        let entries = (0..log.len() / 2).filter_map(|behind| Changes::entry(mem, log, behind));
        let entries = entries.filter(|(r, _, what)| seen.insert((*r, *what)) && mem.stands(*r));
        let entries: Vec<_> = entries.collect();
        let words = entries
            .into_iter()
            .rev()
            .flat_map(|(r, number, what)| [r.number(), what.word(number)]);
        List::default().extend(mem, words)
    }

    /// Notes that the children of `r` changed.
    pub fn note_children(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_tree(mem, r);
        let changes = mem.edit(Changes::of(mem, mem.get(r).owner()));
        changes.rows = changes.rows.wrapping_add(1);
    }

    /// The same by the parser.
    pub fn note_parsed(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_children(mem, r);
        let changes = mem.edit(Changes::of(mem, mem.get(r).owner()));
        changes.parsed = changes.parsed.wrapping_add(1);
    }

    /// Whether the document changed since the path last asked this for a style, or with `is_laid` for a place or a size, and how many of the
    /// changes it is charged for: those of the parser are not among them, so the number goes by the path and not by its turns.
    pub fn come(mem: &mut Mem, document: Ref<Node>, is_laid: bool) -> Option<u32> {
        let changes = mem.get(Changes::of(mem, document));
        let now = u64::from(changes.count) << 32 | u64::from(changes.parsed);
        let of = state::<State>(mem.get(document).own_cell(cell::STATE));
        let of = mem.edit(of);
        let seen = if is_laid {
            &mut of.laid
        } else {
            &mut of.styled
        };
        let was = std::mem::replace(seen, now);
        let since = |now: u64, was: u64| (now as u32).wrapping_sub(was as u32);
        (was != now).then(|| since(now >> 32, was >> 32).wrapping_sub(since(now, was)))
    }

    /// The attributes by which a live collection has an element, but for those of forms, which go by states too.
    const NAMES: [Name; 4] = [Name::CLASS, Name::HREF, Name::ID, Name::NAME];

    /// A number that is another once the children of a node of the document are, and with `by_names` one of `NAMES` of an element: what a live
    /// collection counted holds while it is the same.
    pub fn of_rows(mem: &Mem, document: Ref<Node>, by_names: bool) -> u32 {
        let of = mem.get(Changes::of(mem, document));
        match by_names {
            true => of.rows.wrapping_add(of.named),
            false => of.rows,
        }
    }

    /// Nodes of one document go to another: none of its numbers is one that they had there.
    fn moves(mem: &mut Mem, from: Ref<Node>, to: Ref<Node>) {
        let was = mem.get(Changes::of(mem, from));
        let was = [was.rows, was.named];
        let to = mem.edit(Changes::of(mem, to));
        to.rows = to.rows.max(was[0]).wrapping_add(1);
        to.named = to.named.max(was[1]).wrapping_add(1);
        to.came = to.count;
    }

    /// Whether something in the tree of `root` changed since the change number `seen` of its document, or may have: more changes than a few are
    /// not looked at, nor nodes that lie deep.
    pub fn is_touched(mem: &Mem, root: Ref<Node>, seen: u32) -> bool {
        const MOST: u32 = 64;
        const CLIMBS: u32 = 512;
        let changes = mem.get(Changes::of(mem, mem.get(root).owner()));
        let is_new = |number: u32| (number.wrapping_sub(seen) as i32) > 0;
        if changes.came == seen || is_new(changes.came) {
            return true;
        }
        let mut climbs = 0;
        for behind in 0..=MOST {
            let entry = Changes::entry(mem, *changes.log, behind);
            let Some((r, ..)) = entry.filter(|(_, number, _)| is_new(*number)) else {
                return false;
            };
            // One that is no more left the tree by a change of the one that it was in.
            let mut at = r.some().filter(|r| mem.stands(*r));
            while let Some(r) = at {
                climbs += 1;
                if r == root || climbs > CLIMBS {
                    return true;
                }
                at = mem.get(r).parent().some();
            }
        }
        true
    }

    /// Notes that the attributes or the text of `r` changed, or its children.
    fn note_tree(mem: &mut Mem, r: Ref<Node>) {
        Changes::note_as(mem, r, Change::Tree);
        let changes = mem.edit(Changes::of(mem, mem.get(r).owner()));
        changes.tree = changes.tree.wrapping_add(1);
    }

    /// The number of the last change that `note_tree` noted.
    pub fn of_tree(mem: &Mem, document: Ref<Node>) -> u32 {
        mem.get(Changes::of(mem, document)).tree
    }

    /// The number of the document's last change.
    pub fn count(mem: &Mem, document: Ref<Node>) -> u32 {
        mem.get(Changes::of(mem, document)).count
    }

    /// The nodes changed since the change number `seen`, each once, the one that changed last first.
    pub fn since(mem: &Mem, document: Ref<Node>, seen: u32) -> Vec<Ref<Node>> {
        let told = Changes::told(mem, document, seen).into_iter();
        told.map(|(r, _)| r).collect()
    }

    /// The same, each with what changed.
    pub fn told(mem: &Mem, document: Ref<Node>, seen: u32) -> Vec<(Ref<Node>, Change)> {
        let changes = mem.get(Changes::of(mem, document));
        let behind = changes.count.wrapping_sub(seen);
        let is_new = |number: u32| changes.count.wrapping_sub(number) < behind;
        let entries = (0..).map_while(|behind| Changes::entry(mem, *changes.log, behind));
        let entries = entries.take_while(|(_, number, _)| is_new(*number));
        let mut all: Vec<(Ref<Node>, Change)> = Vec::new();
        let mut at: HashMap<Ref<Node>, usize> = HashMap::new();
        for (r, _, what) in entries.filter(|(r, ..)| mem.stands(*r)) {
            match at.entry(r) {
                Entry::Occupied(at) => {
                    let known = &mut all[*at.get()].1;
                    *known = what.with(*known);
                }
                Entry::Vacant(new) => {
                    new.insert(all.len());
                    all.push((r, what));
                }
            }
        }
        all
    }
}
