//! DOM §4.9.1 Interface NamedNodeMap: an element's attribute list, as one record of names and values.

use crate::name::QName;
use crate::node::{self, Changes, Node, Tree};
use crate::observe;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::object::ObjectValue;
use renderer_js::object::Row;
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// Attributes a record holds itself: more are in the list its one cell names.
const DIRECT: usize = 15;

record! {
    /// Names and values by turns, in the order they were added. While `shared` is set, more than the element names this
    /// record, and who writes an attribute copies it first.
    pub struct Attributes = 17 {
        shared: u16,
        count: u32,
        row: [Value],
    }
}

/// Whether an attribute of an element of HTML is an address: Blink's Element::IsURLAttribute.
pub fn is_address(element: &str, attribute: &str) -> bool {
    const ALL: [(&str, &[&str]); 14] = [
        ("href", &["a", "area", "link", "base"]),
        (
            "src",
            &[
                "img", "script", "iframe", "frame", "input", "embed", "video", "audio", "source",
                "track",
            ],
        ),
        ("lowsrc", &["img"]),
        ("longdesc", &["img", "iframe", "frame"]),
        ("action", &["form"]),
        ("formaction", &["input", "button"]),
        (
            "background",
            &["body", "table", "td", "th", "tr", "tbody", "thead", "tfoot"],
        ),
        ("cite", &["blockquote", "q", "del", "ins"]),
        ("data", &["object"]),
        ("classid", &["object"]),
        ("codebase", &["object"]),
        ("poster", &["video"]),
        ("pluginspage", &["embed"]),
        ("manifest", &["html"]),
    ];
    let mut all = ALL.iter();
    all.any(|(name, of)| *name == attribute && of.contains(&element))
}

impl Attributes {
    /// The attributes `pairs`, names and values by turns, and behind them those of `more`; none if there is none. `shared`
    /// says that the record gets another holder than its element.
    pub fn of(mem: &mut Mem, pairs: &[Value], more: Cells, shared: bool) -> Ref<Attributes> {
        debug_assert!(
            pairs.len().is_multiple_of(2) && more.len().is_multiple_of(2),
            "a name without a value"
        );
        if pairs.is_empty() {
            return Ref::NONE;
        }
        let count = pairs.len() as u32 / 2 + more.len() / 2;
        if count as usize <= DIRECT {
            let (r, new) = mem.make::<Attributes>(count as usize * 2);
            (new.count, new.shared) = (count, u16::from(shared));
            new.row[..pairs.len()].copy_from_slice(pairs);
            for i in 0..more.len() {
                let value = more.get(mem, i).expect("inside the list");
                mem.edit(r).row[pairs.len() + i as usize] = value;
            }
            return r;
        }
        Self::many(mem, pairs, more, count, shared)
    }

    /// `of` for more than a record holds itself.
    #[inline(never)]
    fn many(
        mem: &mut Mem,
        pairs: &[Value],
        more: Cells,
        count: u32,
        shared: bool,
    ) -> Ref<Attributes> {
        let mut all = List::with_room(mem, count * 2);
        for value in pairs {
            all = all.push(mem, *value);
        }
        for i in 0..more.len() {
            let value = more.get(mem, i).expect("inside the list");
            all = all.push(mem, value);
        }
        let all = Row::value(Row::of(mem, all));
        let (r, new) = mem.make::<Attributes>(1);
        (new.count, new.shared) = (count, u16::from(shared));
        new.row[0] = all;
        r
    }

    pub fn len(mem: &Mem, r: Ref<Attributes>) -> u32 {
        r.some().map_or(0, |r| mem.get(r).count)
    }

    /// The attribute `index`.
    pub fn get(mem: &Mem, r: Ref<Attributes>, index: u32) -> Option<(QName, Value)> {
        let attributes = mem.get(r.some()?);
        if index >= attributes.count {
            return None;
        }
        let at = index * 2;
        let (name, value) = if attributes.count as usize <= DIRECT {
            (attributes.row[at as usize], attributes.row[at as usize + 1])
        } else {
            let all = *mem.get(Row::at(attributes.row[0])).cells;
            (all.get(mem, at)?, all.get(mem, at + 1)?)
        };
        let name = QName::of_value(name).expect("an attribute's name stands before its value");
        Some((name, value))
    }

    pub fn all(mem: &Mem, r: Ref<Attributes>) -> impl Iterator<Item = (QName, Value)> + '_ {
        (0..Self::len(mem, r)).filter_map(move |i| Self::get(mem, r, i))
    }

    pub fn find(mem: &Mem, r: Ref<Attributes>, name: QName) -> Option<Value> {
        Self::all(mem, r).find(|a| a.0 == name).map(|a| a.1)
    }

    /// The attributes with `name` added at their end.
    pub fn with(mem: &mut Mem, r: Ref<Attributes>, name: QName, value: Value) -> Ref<Attributes> {
        let mut pairs = Self::pairs(mem, r);
        pairs.extend([name.value(), value]);
        Self::of(mem, &pairs, Cells::default(), false)
    }

    /// The place of the attribute `name`.
    pub fn place(mem: &Mem, r: Ref<Attributes>, name: QName) -> Option<u32> {
        (0..Self::len(mem, r)).find(|i| Self::get(mem, r, *i).is_some_and(|a| a.0 == name))
    }

    /// The attributes with the value of the one at `at` replaced: these themselves where no one else holds them.
    pub fn changed(mem: &mut Mem, r: Ref<Attributes>, at: u32, value: Value) -> Ref<Attributes> {
        let of = mem.get(r);
        assert!(at < of.count, "a write past an element's attributes");
        if of.shared != 0 {
            let mut pairs = Self::pairs(mem, r);
            pairs[at as usize * 2 + 1] = value;
            return Self::of(mem, &pairs, Cells::default(), false);
        }
        let at = at * 2 + 1;
        if of.count as usize <= DIRECT {
            mem.edit(r).row[at as usize] = value;
        } else {
            let all = *mem.get(Row::at(of.row[0])).cells;
            all.set(mem, at, value);
        }
        r
    }

    /// The attributes without the one at `at`.
    pub fn without(mem: &mut Mem, r: Ref<Attributes>, at: u32) -> Ref<Attributes> {
        let mut pairs = Self::pairs(mem, r);
        pairs.drain(at as usize * 2..at as usize * 2 + 2);
        Self::of(mem, &pairs, Cells::default(), false)
    }

    fn pairs(mem: &Mem, r: Ref<Attributes>) -> Vec<Value> {
        let all = Self::all(mem, r);
        all.flat_map(|(name, value)| [name.value(), value])
            .collect()
    }
}

/// DOM §4.9 "set an attribute value" of an element, by a name whose prefix follows from its namespace.
///
/// A class and an id are names of the store, as Blink has them in an `AtomicString`: the element is asked for them whenever its style is, and what
/// a page gives them comes again and again.
pub fn set(store: &Store, mem: &mut Mem, element: Ref<Node>, name: QName, value: Value) {
    let is_key = name == QName::plain(Name::CLASS) || name == QName::plain(store.name("id"));
    let value = match is_key && !text::has_parts(store, mem, value) {
        true => Value::name(text::name(store, mem, value).0),
        false => value,
    };
    node::note_name(store, mem, mem.get(element).owner(), name, value);
    let old = node::attributes(mem, element);
    let was = Attributes::find(mem, old, name).unwrap_or(Value::HOLE);
    observe::changes(mem, element, Some(name), was);
    let new = match Attributes::place(mem, old, name) {
        Some(at) => Attributes::changed(mem, old, at, value),
        None => Attributes::with(mem, old, name, value),
    };
    node::set_attributes(mem, element, new, name);
    if name == QName::plain(store.name("style")) {
        Changes::is_of_style(mem, element);
    }
}

/// The attribute `style` where its text has declarations: a policy may have refused them.
pub fn style(store: &Store, mem: &Mem, element: Ref<Node>) -> Option<Value> {
    let name = store.name("style");
    let value = get(mem, element, QName::plain(name))?;
    (!node::is_refused(mem, element, name, value)).then_some(value)
}

/// DOM §4.9 "remove an attribute by namespace and local name": what it was, if the element had it.
pub fn remove(mem: &mut Mem, element: Ref<Node>, name: QName) -> Option<Value> {
    let old = node::attributes(mem, element);
    let at = Attributes::place(mem, old, name)?;
    let value = Attributes::get(mem, old, at).map(|attribute| attribute.1);
    observe::changes(mem, element, Some(name), value.unwrap_or(Value::HOLE));
    let new = Attributes::without(mem, old, at);
    node::set_attributes(mem, element, new, name);
    if let Some(r) = known_node(mem, element, name) {
        node::set_attribute_value(mem, r, value.unwrap_or(Value::HOLE));
        leave(mem, element, r);
    }
    value
}

/// The node that a script was given for an attribute.
fn known_node(mem: &Mem, element: Ref<Node>, name: QName) -> Option<Ref<Node>> {
    let nodes = node::attribute_nodes(mem, element);
    let mut all = (0..nodes.len()).filter_map(|i| nodes.get(mem, i));
    all.find_map(|v| Some(node::of_value(v)).filter(|r| mem.get(*r).name() == name))
}

/// The node of an attribute that the element has.
pub fn node(mem: &mut Mem, element: Ref<Node>, name: QName) -> Ref<Node> {
    known_node(mem, element, name).unwrap_or_else(|| {
        let document = mem.get(element).owner();
        let new = node::attribute(mem, document, name, Value::HOLE);
        attach(mem, element, new);
        new
    })
}

/// Makes a node of no element stand for the element's attribute of its name.
pub fn attach(mem: &mut Mem, element: Ref<Node>, new: Ref<Node>) {
    debug_assert!(
        known_node(mem, element, mem.get(new).name()).is_none(),
        "an attribute has one node"
    );
    node::set_attribute_element(mem, new, element);
    let nodes = std::mem::take(node::attribute_nodes_mut(mem, element));
    let nodes = nodes.push(mem, Value::object(new));
    *node::attribute_nodes_mut(mem, element) = nodes;
}

/// A node stands for no attribute any more, and keeps the value.
pub fn detach(mem: &mut Mem, element: Ref<Node>, r: Ref<Node>) {
    let value = value_of(mem, r);
    node::set_attribute_value(mem, r, value);
    leave(mem, element, r);
}

fn leave(mem: &mut Mem, element: Ref<Node>, r: Ref<Node>) {
    node::set_attribute_element(mem, r, Ref::NONE);
    let nodes = node::attribute_nodes(mem, element);
    let all = (0..nodes.len()).filter_map(|i| nodes.get(mem, i));
    let left: Vec<Value> = all.filter(|v| *v != Value::object(r)).collect();
    let left = List::default().extend(mem, left);
    *node::attribute_nodes_mut(mem, element) = left;
}

/// The value of an attribute's node: that of its element, if it has one.
pub fn value_of(mem: &Mem, r: Ref<Node>) -> Value {
    match node::attribute_element(mem, r).some() {
        Some(element) => {
            let value = get(mem, element, mem.get(r).name());
            value.expect("a node is let go with its attribute")
        }
        None => node::attribute_value(mem, r),
    }
}

pub fn get(mem: &Mem, element: Ref<Node>, name: QName) -> Option<Value> {
    Attributes::find(mem, node::attributes(mem, element), name)
}

/// SVG 2 §16.1.6 "Deprecated XLink URL reference attributes": that of an element with the name it was set by.
pub fn linked(store: &Store, mem: &Mem, element: Ref<Node>) -> Option<(QName, Value)> {
    Attributes::all(mem, node::attributes(mem, element)).find(|(name, _)| name.is_link(store))
}

/// The key under which an element keeps a `Row` of what SMIL animations make of its attributes, names and values by turns.
pub fn animated_key(store: &Store) -> Name {
    property::own_key(store, "animated attributes")
}

/// SMIL Animation 3 §3.5 "presentation value": what an animation has an attribute without a namespace be, if one does.
pub fn animated(store: &Store, mem: &Mem, element: Ref<Node>, name: Name) -> Option<Value> {
    let all = property::kept(store, mem, element, animated_key(store))?;
    let all = *mem.get(Row::at(all)).cells;
    let at = (0..all.len()).step_by(2);
    let mut found = at.filter(|at| all.get(mem, *at) == Some(Value::name(name.0)));
    found.next().and_then(|at| all.get(mem, at + 1))
}
