//! DOM §4.2.10 Old-style collections: NodeList and HTMLCollection. A live one is a root and what it matches; what it counted
//! holds while the document has not changed.
//!
//! Residual: the walk that finds an item or counts them does not rest, since reading `list[i]` is one step of the interpreter. The
//! diff that lets the [[Get]] of an exotic object be a machine cuts it into pieces; until then one read of a list over a million
//! nodes takes one step.

use crate::attr;
use crate::blob;
use crate::data_transfer;
use crate::given::{Given, GivenText};
use crate::member::{Built, does};
use crate::platform;
use crate::state::States;
use crate::{forms, frames, plugins, style, stylesheet, svg, tables, tokens, window};
use renderer_content::store::Name;
use renderer_dom::node::{self, Changes, Node, prototype_home};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Class, Object, ObjectValue, flag, tag};
use renderer_js::operate;
use renderer_js::property::{Got, Key, Place, Property};
use renderer_js::realm::Realm;
use renderer_js::store::{CONFIGURABLE, ENUMERABLE, Store, WRITABLE};
use renderer_js::text;
use renderer_js::unknown::as_unknown;

record! {
    pub struct Collection = 21 {
        filter: u16,
        /// The document's number of changes that count when it was counted, see `changes`, and that of its last change then.
        seen: u32,
        root: Ref<Node>,
        /// The document that these are of.
        document: Ref<Node>,
        /// What the filter compares with.
        names: [Value; 2],
        /// The nodes of a static one.
        list: List,
        /// All of a live one if `is_counted`, by their numbers: it keeps none of them, and they stand as long as nothing in its tree changed.
        found: List<u64>,
        /// The one found last without them, with its index.
        at: Ref<Node>,
        at_index: u32,
        is_counted: u32,
        noted: u32,
        gap: u32,
    }
}

/// Which nodes below its root a collection has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Filter {
    /// All those of its list.
    Static,
    /// The children, and the children that are elements.
    Children,
    ChildElements,
    /// Every element, and those of a name: DOM §4.4 "list of elements with qualified name".
    All,
    Qualified,
    /// "List of elements with namespace and local name": a hole for any.
    Named,
    /// "List of elements with class names", each a name of the list.
    Classes,
    /// HTML §3.1.7 getElementsByName().
    ByName,
    /// HTML's elements of either of two local names, that have the attribute of the list if there is one.
    Html,
    /// The children that are HTML's elements of either of two local names, and HTML §4.9.1 the rows of a table.
    HtmlChildren,
    Rows,
    /// HTML §7.2.2.3 "named objects" of a window, by their name.
    Global,
    /// HTML §4.10.7 the options of a select, and those that are selected.
    Options,
    Selected,
    /// HTML §4.10.3 the listed elements of a form, those that go by a name, and §4.10.15 those in a fieldset.
    Controls,
    Radios,
    Fields,
    /// HTML §4.10.4 the labels of a control.
    Labels,
    /// HTML §2.6.4.1 all elements of a document, and those of them that go by a name.
    Document,
    DocumentNamed,
}

const FILTERS: [Filter; 20] = [
    Filter::Static,
    Filter::Children,
    Filter::ChildElements,
    Filter::All,
    Filter::Qualified,
    Filter::Named,
    Filter::Classes,
    Filter::ByName,
    Filter::Html,
    Filter::HtmlChildren,
    Filter::Rows,
    Filter::Global,
    Filter::Options,
    Filter::Selected,
    Filter::Controls,
    Filter::Radios,
    Filter::Fields,
    Filter::Labels,
    Filter::Document,
    Filter::DocumentNamed,
];

pub const NODE_LIST: &[Built] = &[
    does("length", count),
    does("item", |call| {
        let index = call.number(0) as u32;
        let (store, this) = (call.interpreter.store, call.this_node());
        Ok(crate::tree::or_null(item(store, call.mem, this, index)))
    }),
];

pub const HTML_COLLECTION: &[Built] = &[
    does("length", count),
    does("item", |call| {
        let index = call.number(0) as u32;
        let (store, this) = (call.interpreter.store, call.this_node());
        Ok(crate::tree::or_null(item(store, call.mem, this, index)))
    }),
    does("namedItem", |call| {
        let (store, this, name) = (call.interpreter.store, call.this_node(), call.name_of(0));
        Ok(crate::tree::or_null(named(store, call.mem, this, name)))
    }),
];

/// HTML §2.6.4.1 The HTMLAllCollection interface.
pub const HTML_ALL_COLLECTION: &[Built] = &[
    does("length", count),
    does("item", |call| {
        let v = call.given(0);
        if v == Value::HOLE {
            return Ok(Value::NULL);
        }
        let key = Key::of(call.store(), call.name_of(0));
        let found = of_all(call.interpreter, call.mem, call.this_node(), key);
        Ok(found.unwrap_or(Value::NULL))
    }),
    does("namedItem", |call| {
        let key = Key::Name(call.name_of(0));
        let found = of_all(call.interpreter, call.mem, call.this_node(), key);
        Ok(found.unwrap_or(Value::NULL))
    }),
];

/// "Get the all-indexed element" or "get the all-named elements": one, or a collection of those that go by the name.
fn of_all(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let store = interpreter.store;
    let name = match key {
        Key::Index(index) => return item(store, mem, r, index).some().map(Value::object),
        Key::Name(Name::EMPTY) | Key::Open(_) => return None,
        Key::Name(name) if name.is_symbol() => return None,
        Key::Name(name) => name,
    };
    let (root, names) = (root_of(mem, r), [Value::name(name.0), Value::HOLE]);
    if !node::has_name(store, mem, mem.get(root).owner(), name) {
        return None;
    }
    let all = make_of(
        interpreter,
        mem,
        root,
        Filter::DocumentNamed,
        names,
        List::default(),
    );
    let of = all.as_object().expect("made as one");
    let first = item(store, mem, of, 0).some()?;
    let is_only = item(store, mem, of, 1).is_none();
    Some(if is_only { Value::object(first) } else { all })
}

/// `document.all`.
pub fn all(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let made = kept(call, "all", Filter::Document)?;
    let r = made.as_object().expect("made as one");
    call.mem.edit(r).raise(flag::UNDETECTABLE);
    Ok(made)
}

/// What a call of `document.all` runs.
pub fn calls(interpreter: &mut Interpreter<'_>, mem: &mut Mem, _: Ref<Object>) -> Value {
    let above = Realm::home(
        mem,
        interpreter.realm,
        prototype_home(Home::HTMLAllCollection),
    );
    interpreter.get_now(mem, above, Key::Name(interpreter.store.name("item")))
}

/// The names that a collection's elements go by, each once.
pub fn names(store: &Store, mem: &Mem, r: Ref<Object>) -> Vec<Name> {
    let of = mem.get(state_of(mem, r));
    let filter = FILTERS[usize::from(of.filter)];
    let is_all = filter == Filter::Document;
    let (mut names, mut next) = (Vec::new(), step(mem, of, filter, Ref::NONE));
    while let Some(at) = next.some() {
        next = step(mem, of, filter, at);
        if !matches(store, mem, of, filter, at) {
            continue;
        }
        let of = node::attributes(mem, at);
        let has_name = mem.get(at).name().is_html() && (!is_all || is_all_named(mem, at));
        for (attribute, counts) in [(store.name("id"), true), (Name::NAME, has_name)] {
            let value = Attributes::find(mem, of, QName::plain(attribute)).filter(|_| counts);
            let name = value.map(|value| text::name(store, mem, value));
            names.extend(name.filter(|name| *name != Name::EMPTY && !names.contains(name)));
        }
    }
    names
}

/// "All"-named elements.
fn is_all_named(mem: &Mem, r: Ref<Node>) -> bool {
    let kinds = [
        Name::A,
        Name::BUTTON,
        Name::EMBED,
        Name::FORM,
        Name::FRAME,
        Name::FRAMESET,
        Name::IFRAME,
        Name::IMG,
        Name::INPUT,
        Name::MAP,
        Name::META,
        Name::OBJECT,
        Name::SELECT,
        Name::TEXTAREA,
    ];
    let name = mem.get(r).name();
    name.is_html() && kinds.contains(&name.local())
}

fn count(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (store, this) = (call.interpreter.store, call.this_node());
    Ok(Value::int(length(store, call.mem, this) as i32))
}

fn make(call: &mut Call<'_, '_>, filter: Filter, names: [Value; 2], list: List) -> Value {
    let root = call.this_node();
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    make_of(interpreter, mem, root, filter, names, list)
}

/// A static NodeList of these nodes, found from `root`.
pub fn of_nodes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    root: Ref<Node>,
    list: List,
) -> Value {
    make_of(
        interpreter,
        mem,
        root,
        Filter::Static,
        [Value::HOLE; 2],
        list,
    )
}

fn make_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    root: Ref<Node>,
    filter: Filter,
    names: [Value; 2],
    list: List,
) -> Value {
    let (r, new) = mem.make::<Collection>(0);
    (new.filter, new.root, new.names, new.list) = (filter as u16, root, names, list);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let home = match filter {
        Filter::Static | Filter::Children | Filter::ByName | Filter::Labels => Home::NodeList,
        Filter::Options => Home::HTMLOptionsCollection,
        Filter::Controls => Home::HTMLFormControlsCollection,
        Filter::Radios => Home::RadioNodeList,
        Filter::Document => Home::HTMLAllCollection,
        _ => Home::HTMLCollection,
    };
    Value::object(platform::make(interpreter, mem, home, state))
}

/// The live collection over `this` that a member gives for these arguments: the same for the same ones, which DOM §4.5 and §4.9 leave open and
/// Chrome 159 does. `list`: the names that a class list has.
///
/// Residual. Not covered: one that nobody holds stays as long as the node that it is of. The next diff builds: keys of a node that are held
/// weakly. Absence shows as: a page that asks one node for names without end, which grows by them.
pub fn live(
    call: &mut Call<'_, '_>,
    filter: Filter,
    names: [Value; 2],
    list: &[Value],
) -> Result<Value, Stop> {
    let mut key = format!("{filter:?}");
    for i in 0..call.arguments.len() {
        let given = call.given(i);
        if as_unknown(given).is_some() {
            let list = List::default().extend(call.mem, list.iter().copied());
            return Ok(make(call, filter, names, list));
        }
        // A namespace may be null.
        if given != Value::NULL {
            let units = text::units(call.store(), call.mem, given);
            key.extend(units.iter().map(|unit| format!(" {unit:x}")));
        }
        key.push(',');
    }
    kept_of(call, &key, filter, names, list)
}

/// [SameObject]: the live collection that `this` keeps under a name no script can spell.
pub fn kept(call: &mut Call<'_, '_>, name: &str, filter: Filter) -> Result<Value, Stop> {
    kept_of(call, name, filter, [Value::HOLE; 2], &[])
}

/// HTML §3.1.5, the collections of a document: its elements of these names that have the attribute.
pub fn of_document(
    call: &mut Call<'_, '_>,
    key: &str,
    names: [Name; 2],
    attribute: Option<Name>,
) -> Result<Value, Stop> {
    let names = names.map(|name| Value::name(name.0));
    let list: Vec<Value> = attribute.iter().map(|name| Value::name(name.0)).collect();
    kept_of(call, key, Filter::Html, names, &list)
}

/// The same with what the filter compares with.
pub fn kept_of(
    call: &mut Call<'_, '_>,
    name: &str,
    filter: Filter,
    names: [Value; 2],
    list: &[Value],
) -> Result<Value, Stop> {
    let (this, key) = (call.this_node(), platform::own_name(call.store(), name));
    if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
        return Ok(kept.value);
    }
    let list = List::default().extend(call.mem, list.iter().copied());
    let made = make(call, filter, names, list);
    platform::keep(call.interpreter, call.mem, this, key, made);
    Ok(made)
}

/// The node that a collection is of.
pub fn root_of(mem: &Mem, r: Ref<Object>) -> Ref<Node> {
    mem.get(state_of(mem, r)).root
}

/// HTML §2.6.4.2 "RadioNodeList": the controls of a form that go by the name.
pub fn radios(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    form: Ref<Node>,
    name: Name,
) -> Value {
    let names = [Value::name(name.0), Value::HOLE];
    make_of(
        interpreter,
        mem,
        form,
        Filter::Radios,
        names,
        List::default(),
    )
}

fn state_of(mem: &Mem, r: Ref<Object>) -> Ref<Collection> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a collection has its state")
}

/// The next node behind `at` that the collection may have, or its first.
fn step(mem: &Mem, of: &Collection, filter: Filter, at: Ref<Node>) -> Ref<Node> {
    match filter {
        Filter::Children | Filter::ChildElements | Filter::HtmlChildren => match at.some() {
            None => mem.get(of.root).first(),
            Some(at) => mem.get(at).next(),
        },
        Filter::Rows => tables::row_after(mem, of.root, at),
        _ => {
            // A control may stand outside of its form, and a label of its control.
            let is_wide = matches!(filter, Filter::Controls | Filter::Radios | Filter::Labels);
            let mut root = of.root;
            while let Some(above) = mem.get(root).parent().some().filter(|_| is_wide) {
                root = above;
            }
            let at = at.some().unwrap_or(root);
            node::after(mem, root, at).map_or(Ref::NONE, |found| found.0)
        }
    }
}

fn matches(store: &Store, mem: &Mem, of: &Collection, filter: Filter, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    if filter == Filter::Children {
        return true;
    }
    if !node.is_a(Kind::Element) {
        return false;
    }
    let name = node.name();
    let is = |want: Value, has: Name| want == Value::HOLE || want == Value::name(has.0);
    match filter {
        Filter::ChildElements | Filter::All | Filter::Rows | Filter::Document => true,
        Filter::DocumentNamed => {
            let is = |attribute: Name| {
                let value =
                    Attributes::find(mem, node::attributes(mem, r), QName::plain(attribute));
                value.is_some_and(|value| operate::strictly_equal(store, mem, value, of.names[0]))
            };
            is(Name::ID) || is_all_named(mem, r) && is(Name::NAME)
        }
        Filter::Qualified => {
            // The second is the first in lower case, for HTML's elements of an HTML document.
            let lowers = name.is_html() && node::is_html_document(mem, node.owner());
            is(
                of.names[usize::from(lowers)],
                node::written(store, mem, r).qualified(store),
            )
        }
        Filter::Named => {
            is(of.names[1], name.local_name(store))
                && (of.names[0] == Value::HOLE || {
                    let uri = name.uri(store).unwrap_or_else(|| "".into());
                    of.names[0] == Value::name(store.intern(uri).0)
                })
        }
        Filter::Classes => {
            let class = QName::plain(Name::CLASS);
            let Some(value) = Attributes::find(mem, node::attributes(mem, r), class) else {
                return false;
            };
            let quirks = mem.get(node.owner()).has(renderer_dom::flag::QUIRKS);
            let has = text::units(store, mem, value);
            let has: Vec<&[u16]> = tokens(&has).collect();
            (0..of.list.len()).all(|i| {
                let want = of
                    .list
                    .get(mem, i)
                    .and_then(Value::as_name)
                    .expect("a class's name");
                let want: Vec<u16> = store.text(Name(want)).units().collect();
                has.iter().any(|has| same(has, &want, quirks))
            })
        }
        Filter::ByName => {
            let value = Attributes::find(mem, node::attributes(mem, r), QName::plain(Name::NAME));
            name.space() == Space::Html
                && value
                    .is_some_and(|value| operate::strictly_equal(store, mem, value, of.names[0]))
        }
        Filter::Html | Filter::HtmlChildren => {
            let has = |at: Value| {
                let name = QName::plain(Name(at.as_name().expect("an attribute's name")));
                Attributes::find(mem, node::attributes(mem, r), name).is_some()
            };
            name.is_html()
                && of.names.contains(&Value::name(name.local().0))
                && of.list.get(mem, 0).is_none_or(has)
        }
        Filter::Global => {
            let of = |attribute: Name| {
                let value =
                    Attributes::find(mem, node::attributes(mem, r), QName::plain(attribute));
                value.is_some_and(|value| operate::strictly_equal(store, mem, value, of.names[0]))
            };
            let kinds = [Name::EMBED, Name::FORM, Name::IMG, Name::OBJECT];
            let has_name = name.is_html() && kinds.contains(&name.local());
            // The standard has the `id` of elements of HTML alone, and Chrome 159 that of any.
            of(Name::ID) || has_name && of(Name::NAME)
        }
        Filter::Options => States { store, mem }.select_of(r) == Some(of.root),
        Filter::Selected => {
            let states = States { store, mem };
            states.select_of(r) == Some(of.root) && states.is_selected(r)
        }
        Filter::Controls | Filter::Radios => {
            let states = States { store, mem };
            let is = |attribute: Name| {
                let value =
                    Attributes::find(mem, node::attributes(mem, r), QName::plain(attribute));
                value.is_some_and(|value| operate::strictly_equal(store, mem, value, of.names[0]))
            };
            forms::is_shown(states, r)
                && states.form(r) == Some(of.root)
                && (filter == Filter::Controls || is(Name::ID) || is(Name::NAME))
        }
        Filter::Fields => States { store, mem }.is_listed(r),
        Filter::Labels => {
            let states = States { store, mem };
            // Chrome 159 finds none in a tree that is neither a document's nor a shadow root's.
            let is_rooted = || {
                let root = mem.get(states.root(r));
                root.is_a(Kind::Document) || root.is(Class::ShadowRoot)
            };
            states.is_one(r, &["label"]) && states.labeled(r) == Some(of.root) && is_rooted()
        }
        Filter::Static | Filter::Children => unreachable!("asked of no node"),
    }
}

/// Infra §4.7 "split on ASCII whitespace".
pub fn tokens(units: &[u16]) -> impl Iterator<Item = &[u16]> {
    let parts = units.split(|unit| crate::reflect::is_space(*unit));
    parts.filter(|part| !part.is_empty())
}

fn same(a: &[u16], b: &[u16], folds: bool) -> bool {
    let of = |unit: u16| {
        if folds {
            crate::reflect::lower(unit)
        } else {
            unit
        }
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| of(*a) == of(*b))
}

/// A number that is another once a change was that may give the collection other nodes. A page that writes to each element of one that it
/// goes through finds the next behind the last.
fn changes(mem: &Mem, of: &Collection, filter: Filter) -> u32 {
    let document = mem.get(of.root).owner();
    let by_names = match filter {
        Filter::Static | Filter::Children | Filter::ChildElements | Filter::All => false,
        Filter::Qualified | Filter::Named | Filter::HtmlChildren | Filter::Rows => false,
        Filter::Document => false,
        Filter::Html => !of.list.is_empty(),
        Filter::Classes | Filter::ByName | Filter::Global | Filter::DocumentNamed => true,
        // Which form a control is of, and which options are selected, are states as well.
        Filter::Options | Filter::Selected | Filter::Controls => {
            return Changes::count(mem, document);
        }
        Filter::Radios | Filter::Fields | Filter::Labels => return Changes::count(mem, document),
    };
    Changes::of_rows(mem, document, by_names)
}

/// Whether what the collection has is said by the tree of its root alone.
fn is_below(filter: Filter) -> bool {
    !matches!(
        filter,
        Filter::Controls | Filter::Radios | Filter::Labels | Filter::Global
    )
}

/// The state of a collection with nothing in it that an older tree says. As in Chromium's NodeListsNodeData, only a change in the tree of its
/// root has it forget what it found.
fn fresh(mem: &mut Mem, r: Ref<Object>) -> (Ref<Collection>, Filter) {
    let state = state_of(mem, r);
    let of = mem.get(state);
    let filter = FILTERS[usize::from(of.filter)];
    if filter != Filter::Static {
        let (count, document) = (changes(mem, of, filter), mem.get(of.root).owner());
        if count != of.seen || document != of.document {
            let holds = document == of.document
                && is_below(filter)
                && !Changes::is_touched(mem, of.root, of.noted);
            let noted = Changes::count(mem, document);
            let of = mem.edit(state);
            (of.seen, of.noted, of.document) = (count, noted, document);
            if !holds {
                (of.found, of.is_counted, of.at) = (List::default(), 0, Ref::NONE);
            }
        }
    }
    (state, filter)
}

pub fn length(store: &Store, mem: &mut Mem, r: Ref<Object>) -> u32 {
    let (state, filter) = fresh(mem, r);
    let of = mem.get(state);
    if filter == Filter::Static {
        return of.list.len();
    }
    if of.is_counted != 0 {
        return of.found.len();
    }
    let next = |at: &Ref<Node>| step(mem, of, filter, *at).some();
    let all = std::iter::successors(next(&Ref::NONE), next);
    let all = all.filter(|at| matches(store, mem, of, filter, *at));
    let all: Vec<u64> = all.map(Ref::number).collect();
    let count = all.len() as u32;
    let found = List::default().extend(mem, all);
    let of = mem.edit(state);
    (of.found, of.is_counted) = (found, 1);
    count
}

pub fn item(store: &Store, mem: &mut Mem, r: Ref<Object>, index: u32) -> Ref<Node> {
    let (state, filter) = fresh(mem, r);
    let of = mem.get(state);
    if filter == Filter::Static {
        return node::of_value(of.list.get(mem, index).unwrap_or(Value::HOLE));
    }
    if of.is_counted != 0 {
        let found = of.found.get(mem, index).map(Ref::of_number);
        debug_assert!(
            found.is_none_or(|found| mem.stands(found)),
            "a node of a tree that did not change is there"
        );
        return found.unwrap_or(Ref::NONE);
    }
    // Behind the one found last, or before it anew from the start.
    let (mut at, mut left) = match of.at.some() {
        Some(at) if of.at_index == index => return at,
        Some(at) if of.at_index < index => (at, index - of.at_index - 1),
        _ => (Ref::NONE, index),
    };
    loop {
        let Some(next) = step(mem, of, filter, at).some() else {
            return Ref::NONE;
        };
        at = next;
        if matches(store, mem, of, filter, at) {
            if left == 0 {
                let of = mem.edit(state);
                (of.at, of.at_index) = (at, index);
                return at;
            }
            left -= 1;
        }
    }
}

/// §4.2.10.2 namedItem(): the first with this ID, or this name if it is an HTML element.
fn named(store: &Store, mem: &mut Mem, r: Ref<Object>, name: Name) -> Ref<Node> {
    let document = mem.get(root_of(mem, r)).owner();
    if name == Name::EMPTY || !node::has_name(store, mem, document, name) {
        return Ref::NONE;
    }
    let mut index = 0;
    while let Some(at) = item(store, mem, r, index).some() {
        let of = node::attributes(mem, at);
        let is = |attribute: Name| {
            let value = Attributes::find(mem, of, QName::plain(attribute));
            value.is_some_and(|value| {
                operate::strictly_equal(store, mem, value, Value::name(name.0))
            })
        };
        if is(store.name("id")) || mem.get(at).name().is_html() && is(Name::NAME) {
            return at;
        }
        index += 1;
    }
    Ref::NONE
}

fn is_collection(home: Home) -> bool {
    home.is(Home::NodeList) || home.is(Home::HTMLCollection)
}

/// Web IDL §3.9 Legacy platform objects, [[GetOwnProperty]]: what an object of the web has beside its properties.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Property> {
    let store = interpreter.store;
    let home = platform::interface_of(store, mem, r)?;
    if home == Home::Window {
        let Key::Index(index) = key else { return None };
        let document = window::showing_in(mem, r)?;
        let found = frames::by_index(interpreter, mem, document, index)?;
        return Some(Property {
            value: found,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    if home == Home::DOMTokenList
        && let Key::Index(index) = key
    {
        return tokens::at(store, mem, r, index).map(|value| Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    if matches!(
        home,
        Home::FileList
            | Home::DOMRectList
            | Home::DOMStringList
            | Home::TouchList
            | Home::SourceBufferList
    ) && let Key::Index(index) = key
    {
        return blob::file(mem, r, index).map(|value| Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    if home == Home::DataTransferItemList
        && let Key::Index(index) = key
    {
        return data_transfer::at(interpreter, mem, r, index).map(|value| Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    if plugins::is_list(home) {
        return plugins::own(interpreter, mem, r, home, key);
    }
    if home == Home::NamedNodeMap {
        return attr::own(interpreter, mem, r, key);
    }
    if svg::is_list(home)
        && let Key::Index(index) = key
    {
        return svg::at(interpreter, mem, r, index).map(|value| Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE | WRITABLE,
            place: Place::Computed,
        });
    }
    if matches!(home, Home::CSSRuleList | Home::StyleSheetList)
        && let Key::Index(index) = key
    {
        return stylesheet::at(interpreter, mem, r, index).map(|value| Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    let is_control = matches!(home, Home::HTMLSelectElement | Home::HTMLFormElement);
    if is_control && let Key::Index(index) = key {
        let found = control_at(store, mem, r, index)?;
        return Some(Property {
            value: Value::object(found),
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    // "Named property visibility": but for [LegacyOverrideBuiltIns] a property that a page gave the object hides the name.
    if let Key::Name(name) = key
        && home != Home::HTMLFormElement
        && interpreter.own_name(mem, r, name).is_some()
    {
        return None;
    }
    let named_of = match home {
        Home::HTMLFormElement => Some((r, true)),
        Home::HTMLFormControlsCollection => Some((root_of(mem, r), false)),
        _ => None,
    };
    if let (Some((form, is_form)), Key::Name(name)) = (named_of, key)
        && !name.is_symbol()
    {
        // A form's names come before what its prototype has, [LegacyOverrideBuiltIns], and a collection's behind.
        let above = mem.get(r).prototype;
        if !is_form && !above.is_none() && !matches!(interpreter.get(mem, above, key), Got::Absent)
        {
            return None;
        }
        let value = forms::named(interpreter, mem, form, name, is_form)?;
        return Some(Property {
            value,
            attributes: CONFIGURABLE,
            place: Place::Computed,
        });
    }
    if home == Home::HTMLAllCollection {
        let above = mem.get(r).prototype;
        let is_name = matches!(key, Key::Name(_));
        if is_name && !above.is_none() && !matches!(interpreter.get(mem, above, key), Got::Absent) {
            return None;
        }
        return of_all(interpreter, mem, r, key).map(|value| Property {
            value,
            attributes: CONFIGURABLE | if is_name { 0 } else { ENUMERABLE },
            place: Place::Computed,
        });
    }
    if !is_collection(home) {
        return None;
    }
    let (found, attributes) = match key {
        Key::Open(_) => return None,
        Key::Index(index) => (item(store, mem, r, index), ENUMERABLE | CONFIGURABLE),
        // [LegacyUnenumerableNamedProperties], and "named property visibility": what a prototype has comes first.
        Key::Name(name)
            if home.is(Home::HTMLCollection) && mem.get(r).prototype.some().is_some() =>
        {
            let above = mem.get(r).prototype;
            if !matches!(interpreter.get(mem, above, key), Got::Absent) {
                return None;
            }
            (named(store, mem, r, name), CONFIGURABLE)
        }
        Key::Name(_) => return None,
    };
    found.some().map(|found| Property {
        value: Value::object(found),
        attributes,
        place: Place::Computed,
    })
}

/// HTML §7.2.2.3 Named access on the Window object: the element of the window's document that goes by the name, or a collection of
/// them where there are more.
pub fn of_window(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    name: Name,
) -> Option<Value> {
    let store = interpreter.store;
    if name == Name::EMPTY {
        return None;
    }
    // A frame that a script gave another name goes by that.
    if let Some(window) = frames::by_name(interpreter, mem, document, name) {
        return Some(window);
    }
    if !node::has_name(store, mem, document, name) {
        return None;
    }
    let names = [Value::name(name.0), Value::HOLE];
    let all = make_of(
        interpreter,
        mem,
        document,
        Filter::Global,
        names,
        List::default(),
    );
    let r = all.as_object().expect("made as one");
    let first = item(store, mem, r, 0).some()?;
    let is_only = item(store, mem, r, 1).is_none();
    Some(if is_only { Value::object(first) } else { all })
}

/// The item of a select's options or of a form's elements.
fn control_at(store: &Store, mem: &Mem, r: Ref<Node>, index: u32) -> Option<Ref<Node>> {
    let states = States { store, mem };
    let all = if states.is_one(r, &["select"]) {
        states.options(r)
    } else {
        states.controls(r, forms::is_shown)
    };
    all.get(index as usize).copied()
}

/// HTML §2.6.4.2 namedItem() of a form's `elements`.
pub const CONTROLS: &[Built] = &[does("namedItem", |call| {
    let (form, name) = (root_of(call.mem, call.this_node()), call.name_of(0));
    let found = forms::named(call.interpreter, call.mem, form, name, false);
    Ok(found.unwrap_or(Value::NULL))
})];

/// Whether an interface "supports indexed properties": those that `indices` counts.
pub fn has_indices(home: Home) -> bool {
    is_collection(home)
        || plugins::is_list(home)
        || svg::is_list(home)
        || matches!(
            home,
            Home::HTMLAllCollection
                | Home::HTMLSelectElement
                | Home::HTMLFormElement
                | Home::Window
                | Home::DOMTokenList
                | Home::NamedNodeMap
                | Home::FileList
                | Home::DOMRectList
                | Home::DOMStringList
                | Home::TouchList
                | Home::SourceBufferList
                | Home::DataTransferItemList
                | Home::CSSStyleDeclaration
                | Home::CSSRuleList
                | Home::StyleSheetList
        )
}

/// How many indices an object of the web has beside its properties.
pub fn indices(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> u32 {
    let store = interpreter.store;
    match platform::interface_of(store, mem, r) {
        Some(home) if is_collection(home) => length(store, mem, r),
        Some(Home::HTMLAllCollection) => length(store, mem, r),
        Some(Home::HTMLSelectElement) => States { store, mem }.options(r).len() as u32,
        Some(Home::HTMLFormElement) => {
            let all = States { store, mem }.controls(r, forms::is_shown);
            all.len() as u32
        }
        Some(Home::Window) => match window::showing_in(mem, r) {
            Some(document) => frames::count(interpreter, mem, document),
            None => 0,
        },
        Some(Home::DOMTokenList) => tokens::count(store, mem, r),
        Some(Home::NamedNodeMap) => attr::count(mem, r),
        Some(home) if plugins::is_list(home) => plugins::count(home),
        Some(home) if svg::is_list(home) => svg::count(interpreter, mem, r),
        Some(
            Home::FileList
            | Home::DOMRectList
            | Home::DOMStringList
            | Home::TouchList
            | Home::SourceBufferList,
        ) => blob::count(mem, r),
        Some(Home::DataTransferItemList) => data_transfer::count(mem, r),
        Some(Home::CSSStyleDeclaration) => style::count(interpreter, mem, r),
        Some(Home::CSSRuleList | Home::StyleSheetList) => stylesheet::length(interpreter, mem, r),
        _ => 0,
    }
}
