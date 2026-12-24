//! DOM §4.4 Interface Node. Every node is one record, which is itself the object script holds: its handle is its identity.
//! What follows from its type and name is not stored, and what few nodes have is in the `Extra` its last cell names.

use crate::attributes::Attributes;
use crate::name::QName;
use renderer_content::store::Name;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::object::tag;

record! {
    /// A node: its links, and a row that its type gives a meaning (`cell`).
    pub struct Node = 16 {
        kind: u8,
        flags: u8,
        name: u32,
        parent: Ref<Node>,
        previous: Ref<Node>,
        next: Ref<Node>,
        document: Ref<Node>,
        row: [Value],
    }
}

record! {
    /// What few nodes have, one word for each feature, which names that feature's own record. A feature keeps nothing else
    /// here, and only this crate declares a word.
    pub struct Extra = 18 {
        gap: u16,
        gap2: u32,
        /// HTML §4.12.3 The template element: its template contents.
        contents: Ref<Node>,
        /// DOM §4.9 Interface Element: its shadow root.
        shadow: Ref<Node>,
        /// The markup of the start tag that made the element, where an unknown lies in it: `text::runs` says which units of
        /// which unknown it is.
        origin: Value,
    }
}

record! {
    /// Which nodes of a document changed last: `row[n % row.len()]` is the node whose children, attributes or text the change
    /// number `n` changed. What is derived from the tree is not part of a world, so it remembers the number it was derived
    /// at. A reader behind by more than the row takes the whole document as changed.
    pub struct Changes = 19 {
        gap: u16,
        count: u32,
        row: [Value],
    }
}

/// Changes a document remembers: the record fills its block, so a world copies one block for them however many it makes.
const REMEMBERED: usize = 31;

/// DOM §4.4 Interface Node, nodeType.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Element = 1,
    Text = 3,
    ProcessingInstruction = 7,
    Comment = 8,
    Document = 9,
    Doctype = 10,
    Fragment = 11,
}

/// The cells of a node's row. The last one of every node names its `Extra`.
mod cell {
    /// An element, a document and a fragment.
    pub const FIRST: usize = 0;
    pub const LAST: usize = 1;
    pub const ATTRIBUTES: usize = 2;
    /// A document's `Changes`.
    pub const CHANGES: usize = 2;
    /// A text, a comment and a processing instruction.
    pub const DATA: usize = 0;
    pub const PUBLIC: usize = 0;
    pub const SYSTEM: usize = 1;
}

/// A node's flags.
pub mod flag {
    /// On an element: it is on the stack of open elements of its parser.
    pub const OPEN: u8 = 1;
    /// On a MathML annotation-xml element: HTML §13.2.6 says it is an HTML integration point.
    pub const HTML_INSIDE: u8 = 2;
    /// On a document: DOM §4.5 Interface Document, its mode.
    pub const QUIRKS: u8 = 4;
    pub const LIMITED_QUIRKS: u8 = 8;
}

fn value(r: Ref<Node>) -> Value {
    match r.some() {
        Some(r) => Value::handle::<{ tag::OBJECT }, _>(r),
        None => Value::HOLE,
    }
}

fn node(v: Value) -> Ref<Node> {
    v.as_handle::<{ tag::OBJECT }, _>().unwrap_or(Ref::NONE)
}

/// A state record of another crate's or this one's, in a row.
fn state<T: ?Sized>(v: Value) -> Ref<T> {
    v.as_handle::<{ tag::STATE }, _>().unwrap_or(Ref::NONE)
}

impl Node {
    /// The node as script holds it, and back.
    pub fn value(r: Ref<Node>) -> Value {
        value(r)
    }

    pub fn of_value(v: Value) -> Ref<Node> {
        node(v)
    }

    fn make(
        mem: &mut Mem,
        kind: Kind,
        document: Ref<Node>,
        name: QName,
        cells: usize,
    ) -> (Ref<Node>, &mut Node) {
        let (r, new) = mem.make::<Node>(cells + 1);
        new.kind = kind as u8;
        new.name = name.number();
        new.document = document;
        (r, new)
    }

    /// DOM §4.9 "create an element internal", of an element whose creation runs no script.
    pub fn element(
        mem: &mut Mem,
        document: Ref<Node>,
        name: QName,
        attributes: Ref<Attributes>,
        flags: u8,
    ) -> Ref<Node> {
        let (r, new) = Node::make(mem, Kind::Element, document, name, 3);
        new.flags = flags;
        if !attributes.is_none() {
            new.row[cell::ATTRIBUTES] = Value::handle::<{ tag::STATE }, _>(attributes);
        }
        r
    }

    pub fn text(mem: &mut Mem, document: Ref<Node>, data: Value) -> Ref<Node> {
        Node::data_node(mem, Kind::Text, document, Name::EMPTY, data)
    }

    pub fn comment(mem: &mut Mem, document: Ref<Node>, data: Value) -> Ref<Node> {
        Node::data_node(mem, Kind::Comment, document, Name::EMPTY, data)
    }

    pub fn instruction(mem: &mut Mem, document: Ref<Node>, target: Name, data: Value) -> Ref<Node> {
        Node::data_node(mem, Kind::ProcessingInstruction, document, target, data)
    }

    fn data_node(
        mem: &mut Mem,
        kind: Kind,
        document: Ref<Node>,
        name: Name,
        data: Value,
    ) -> Ref<Node> {
        let (r, new) = Node::make(mem, kind, document, QName::plain(name), 1);
        new.row[cell::DATA] = data;
        r
    }

    pub fn doctype(
        mem: &mut Mem,
        document: Ref<Node>,
        name: Name,
        public: Value,
        system: Value,
    ) -> Ref<Node> {
        let (r, new) = Node::make(mem, Kind::Doctype, document, QName::plain(name), 2);
        (new.row[cell::PUBLIC], new.row[cell::SYSTEM]) = (public, system);
        r
    }

    /// A fragment, which goes by `name` where a parser takes it for an element.
    pub fn fragment(mem: &mut Mem, document: Ref<Node>, name: QName) -> Ref<Node> {
        Node::make(mem, Kind::Fragment, document, name, 2).0
    }

    /// A document, which is its own node document.
    pub fn document(mem: &mut Mem) -> Ref<Node> {
        let (r, new) = Node::make(mem, Kind::Document, Ref::NONE, QName::plain(Name::EMPTY), 3);
        new.document = r;
        let changes = mem.make::<Changes>(REMEMBERED).0;
        mem.edit(r).row[cell::CHANGES] = Value::handle::<{ tag::STATE }, _>(changes);
        r
    }

    #[inline(always)]
    pub fn kind(&self) -> Kind {
        match self.kind {
            1 => Kind::Element,
            3 => Kind::Text,
            7 => Kind::ProcessingInstruction,
            8 => Kind::Comment,
            9 => Kind::Document,
            10 => Kind::Doctype,
            11 => Kind::Fragment,
            kind => panic!("a node of type {kind}"),
        }
    }

    #[inline(always)]
    pub fn is(&self, kind: Kind) -> bool {
        self.kind == kind as u8
    }

    /// An element's name; the target of a processing instruction and the name of a doctype, in no namespace.
    #[inline(always)]
    pub fn name(&self) -> QName {
        QName::of(self.name)
    }

    #[inline(always)]
    pub fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }

    pub fn set(&mut self, flag: u8, on: bool) {
        self.flags = if on {
            self.flags | flag
        } else {
            self.flags & !flag
        };
    }

    #[inline(always)]
    pub fn parent(&self) -> Ref<Node> {
        self.parent
    }

    #[inline(always)]
    pub fn previous(&self) -> Ref<Node> {
        self.previous
    }

    #[inline(always)]
    pub fn next(&self) -> Ref<Node> {
        self.next
    }

    /// DOM §4.4 "node document".
    #[inline(always)]
    pub fn owner(&self) -> Ref<Node> {
        self.document
    }

    fn has_children(&self) -> bool {
        self.is(Kind::Element) || self.is(Kind::Document) || self.is(Kind::Fragment)
    }

    pub fn first(&self) -> Ref<Node> {
        if self.has_children() {
            node(self.row[cell::FIRST])
        } else {
            Ref::NONE
        }
    }

    pub fn last(&self) -> Ref<Node> {
        if self.has_children() {
            node(self.row[cell::LAST])
        } else {
            Ref::NONE
        }
    }

    /// The text of a text, a comment or a processing instruction.
    pub fn data(&self) -> Value {
        debug_assert!(
            self.is(Kind::Text) || self.is(Kind::Comment) || self.is(Kind::ProcessingInstruction),
            "a node of type {} has no data",
            self.kind
        );
        self.row[cell::DATA]
    }

    /// The public and the system identifier of a doctype.
    pub fn identifiers(&self) -> (Value, Value) {
        debug_assert!(self.is(Kind::Doctype), "only a doctype has identifiers");
        (self.row[cell::PUBLIC], self.row[cell::SYSTEM])
    }

    pub fn attributes(&self) -> Ref<Attributes> {
        debug_assert!(self.is(Kind::Element), "only an element has attributes");
        state(self.row[cell::ATTRIBUTES])
    }

    pub fn set_attributes(mem: &mut Mem, r: Ref<Node>, attributes: Ref<Attributes>) {
        let new = mem.edit(r);
        debug_assert!(new.is(Kind::Element), "only an element has attributes");
        new.row[cell::ATTRIBUTES] = Value::handle::<{ tag::STATE }, _>(attributes);
        Changes::note(mem, r);
    }

    fn extra(&self) -> Ref<Extra> {
        state(self.row[self.row.len() - 1])
    }

    /// The node's `Extra`, made if it has none.
    fn extra_mut(mem: &mut Mem, r: Ref<Node>) -> &mut Extra {
        let extra = match mem.get(r).extra().some() {
            Some(extra) => extra,
            None => {
                let extra = mem.make::<Extra>(0).0;
                let row = &mut mem.edit(r).row;
                row[row.len() - 1] = Value::handle::<{ tag::STATE }, _>(extra);
                extra
            }
        };
        mem.edit(extra)
    }

    /// HTML §4.12.3 "template contents", none for another element.
    pub fn contents(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
        let extra = mem.get(r).extra();
        extra.some().map_or(Ref::NONE, |e| mem.get(e).contents)
    }

    pub fn set_contents(mem: &mut Mem, r: Ref<Node>, contents: Ref<Node>) {
        Node::extra_mut(mem, r).contents = contents;
    }

    /// DOM §4.9 "shadow root", none for an element that is no host.
    pub fn shadow(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
        let extra = mem.get(r).extra();
        extra.some().map_or(Ref::NONE, |e| mem.get(e).shadow)
    }

    pub fn set_shadow(mem: &mut Mem, r: Ref<Node>, shadow: Ref<Node>) {
        Node::extra_mut(mem, r).shadow = shadow;
    }

    /// The start tag an element was made of, where an unknown lies in it, else a hole.
    pub fn origin(mem: &Mem, r: Ref<Node>) -> Value {
        let extra = mem.get(r).extra();
        extra.some().map_or(Value::HOLE, |e| mem.get(e).origin)
    }

    pub fn set_origin(mem: &mut Mem, r: Ref<Node>, origin: Value) {
        Node::extra_mut(mem, r).origin = origin;
    }

    /// DOM §4.10 "replace data" of all of the node's data, which the caller made of the old.
    pub fn set_data(mem: &mut Mem, r: Ref<Node>, data: Value) {
        mem.edit(r).row[cell::DATA] = data;
        Changes::note(mem, r);
    }

    /// DOM §4.2.3 "insert", of a node without a parent, before `before`, a child of `parent`, or behind the last.
    pub fn insert(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>, before: Ref<Node>) {
        Node::link(mem, parent, node, before);
        Changes::note(mem, parent);
    }

    /// `insert` for who notes the change: a step that inserts many nodes into one parent notes it once.
    #[inline]
    pub fn link(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>, before: Ref<Node>) {
        debug_assert!(
            before.is_none() || mem.get(before).parent == parent,
            "a node is inserted before one that is no child of the parent"
        );
        let previous = match before.some() {
            Some(before) => std::mem::replace(&mut mem.edit(before).previous, node),
            None => {
                let to = mem.edit(parent);
                debug_assert!(to.has_children(), "a parent of type {}", to.kind);
                let [first, last, ..] = &mut to.row else {
                    unreachable!("a parent's row begins with its children");
                };
                let previous = std::mem::replace(last, value(node));
                if previous == Value::HOLE {
                    *first = value(node);
                }
                self::node(previous)
            }
        };
        let new = mem.edit(node);
        debug_assert!(new.parent.is_none(), "an inserted node has no parent");
        (new.parent, new.previous, new.next) = (parent, previous, before);
        match previous.some() {
            Some(previous) => mem.edit(previous).next = node,
            None if before.is_none() => {}
            None => mem.edit(parent).row[cell::FIRST] = value(node),
        }
    }

    pub fn append(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>) {
        Node::insert(mem, parent, node, Ref::NONE);
    }

    /// DOM §4.2.3 "remove": takes the node from its parent.
    pub fn remove(mem: &mut Mem, r: Ref<Node>) {
        let old = mem.edit(r);
        let parent = std::mem::take(&mut old.parent);
        let previous = std::mem::take(&mut old.previous);
        let next = std::mem::take(&mut old.next);
        assert!(!parent.is_none(), "a removed node has a parent");
        match previous.some() {
            Some(previous) => mem.edit(previous).next = next,
            None => mem.edit(parent).row[cell::FIRST] = value(next),
        }
        match next.some() {
            Some(next) => mem.edit(next).previous = previous,
            None => mem.edit(parent).row[cell::LAST] = value(previous),
        }
        Changes::note(mem, parent);
    }

    /// The node behind `at` in the order of a walk over `root` and what is in it, children before siblings, and how many
    /// levels it lies deeper (at most one) or higher.
    pub fn after(mem: &Mem, root: Ref<Node>, at: Ref<Node>) -> Option<(Ref<Node>, i32)> {
        if let Some(first) = mem.get(at).first().some() {
            return Some((first, 1));
        }
        let (mut at, mut up) = (at, 0);
        while at != root {
            let node = mem.get(at);
            if let Some(next) = node.next.some() {
                return Some((next, up));
            }
            (at, up) = (node.parent, up - 1);
        }
        None
    }
}

impl Changes {
    /// Notes that the children, the attributes or the text of `r` changed.
    pub fn note(mem: &mut Mem, r: Ref<Node>) {
        let document = mem.get(r).document;
        let changes: Ref<Changes> = state(mem.get(document).row[cell::CHANGES]);
        let changes = mem.edit(changes);
        changes.count = changes.count.wrapping_add(1);
        let at = changes.count as usize % changes.row.len();
        changes.row[at] = value(r);
    }

    /// The number of the document's last change.
    pub fn count(mem: &Mem, document: Ref<Node>) -> u32 {
        mem.get(state::<Changes>(mem.get(document).row[cell::CHANGES]))
            .count
    }

    /// The nodes changed since the change number `seen`, the last one first, or none where more changed than are remembered.
    pub fn since(mem: &Mem, document: Ref<Node>, seen: u32) -> Option<Vec<Ref<Node>>> {
        let changes = mem.get(state::<Changes>(mem.get(document).row[cell::CHANGES]));
        let behind = changes.count.wrapping_sub(seen);
        (behind as usize <= changes.row.len()).then(|| {
            (0..behind)
                .map(|i| changes.count.wrapping_sub(i) as usize % changes.row.len())
                .map(|at| node(changes.row[at]))
                .collect()
        })
    }
}
