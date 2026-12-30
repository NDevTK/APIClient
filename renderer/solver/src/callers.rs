//! Which functions of a page call another, read off its texts: docs/scheduler-policy.md. A function that sends what it is given says nothing of
//! that, and who calls it makes it: the fields of a form are in the code of the component, and the request in the client of the interface.
//!
//! A call of a member by a name is taken for one of the function that an object has by it, where that object is called the same there, or no
//! other function of the page is held by the name.

use crate::record::Kind;
use crate::stands;
use renderer_content::source::Source;
use renderer_content::tree::{At, Meaning, Node, Tree};
use renderer_js::store::{Name, Store};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The member that a function is, or that is called: its name, and that of the object or of the member which has it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Member {
    pub name: Name,
    pub of: Option<Name>,
}

/// A call: the function in whose own code it stands, and where in the tree of that.
type Site = (u32, At);

/// Of a script, by the numbers of its functions.
struct Read {
    calls: HashMap<Name, Vec<(Member, Site)>>,
    held: HashMap<u32, Member>,
    /// Those that call what a name of the script's own scope is, by that.
    names: HashMap<u32, Vec<Site>>,
    /// The names of that scope that the text gives a function, or a member of an object which it gives one.
    given: HashSet<u32>,
}

/// What a script that came calls: names of members, and functions by their codes.
#[derive(Default)]
pub(crate) struct Calls {
    names: HashSet<Name>,
    codes: HashSet<u32>,
}

#[derive(Default)]
pub(crate) struct Callers {
    scripts: BTreeMap<u32, Read>,
    /// The calls of a function by such a name, whose value it is, by the code of that: each with its script.
    named: HashMap<u32, Vec<(u32, Site)>>,
    /// How many functions of all scripts are held by each name.
    held: HashMap<Name, u32>,
    /// What the names of a script's own scope are that it gives a function and has from another script, by the script.
    constants: HashMap<(u32, u32), (Kind, String)>,
}

/// The node without what an optional chain has around it.
fn bare(tree: &Tree, mut at: At) -> Node {
    while let Node::Optional(of) | Node::Chain(of) = tree.node(tree.bare(at)) {
        at = of;
    }
    tree.node(tree.bare(at))
}

/// The binding of the text's own scope that stands there.
fn of_scope(tree: &Tree, at: At) -> Option<u32> {
    match tree.node(tree.bare(at)) {
        Node::Identifier {
            meaning: Meaning::Binding(binding),
            ..
        } if tree.bindings[binding as usize].scope == 0 => Some(binding),
        _ => None,
    }
}

/// The member that is called.
fn called(tree: &Tree, at: At) -> Option<Member> {
    let Node::Member { object, name } = bare(tree, at) else {
        return None;
    };
    let of = match bare(tree, object) {
        Node::Member { name, .. } => Some(name),
        _ => None,
    };
    Some(Member { name, of })
}

/// The name that a text has for a value, and that of its object where the first says only that it is an identifier.
pub(crate) type Says = (String, Option<String>);

/// What the text calls the value there: the last name of `folder.value.parent_id`.
fn name_at(store: &Store, source: &Source, at: At) -> Option<Says> {
    let (name, object) = last_name(store, source, at)?;
    let is_bare = stands::identifies(&name).is_some_and(|of| of.is_empty());
    let of = object.filter(|_| is_bare);
    let of = of.and_then(|of| last_name(store, source, of));
    Some((name, of.map(|(of, _)| of)))
}

/// The last name of what stands there that is one of the page's, and the object which has it so.
fn last_name(store: &Store, source: &Source, at: At) -> Option<(String, Option<At>)> {
    let tree = &source.tree;
    let mut left = vec![at];
    while let Some(at) = left.pop() {
        match bare(tree, at) {
            Node::Member { object, name } => {
                let name = store.text(name).to_string();
                match &name[..] {
                    // Vue has the value of a "ref" so, and React that of one of its own.
                    "value" | "current" => left.push(object),
                    _ if name == "id" || name.len() > 2 => return Some((name, Some(object))),
                    _ => {}
                }
            }
            Node::Identifier { name, meaning } => {
                let first = match meaning {
                    Meaning::Binding(binding) => source.first(binding).map(|first| first.name),
                    _ => None,
                };
                let name = store.text(first.unwrap_or(name)).to_string();
                if name.len() > 2 && name != "undefined" {
                    return Some((name, None));
                }
            }
            // `a?.b` for an older language, and `a ?? b`: the first that says one.
            Node::Conditional { then, other, .. } => left.extend([other, then]),
            Node::Logical { a, b, .. } => left.extend([b, a]),
            Node::Call { callee, arguments } => {
                let encodes = |name| {
                    let name = store.text(name).to_string();
                    matches!(&name[..], "encodeURIComponent" | "encodeURI" | "String")
                };
                if let Node::Identifier {
                    name,
                    meaning: Meaning::Free,
                } = tree.node(tree.bare(callee))
                    && encodes(name)
                {
                    left.extend(tree.items(arguments).first());
                }
            }
            _ => {}
        }
    }
    None
}

fn read(tree: &Tree) -> Read {
    let mut held = HashMap::new();
    let mut holds = |at: At, of: Option<Name>| {
        let mut put = |key: At, value: At| {
            let key = match tree.node(key) {
                Node::Text(name) | Node::Identifier { name, .. } => Some(name),
                _ => None,
            };
            if let (Some(name), Node::Function(function)) = (key, tree.node(tree.bare(value))) {
                let is = held.entry(function).or_insert(Member { name, of });
                is.of = is.of.or(of);
            }
        };
        match tree.node(tree.bare(at)) {
            Node::Object(list) => {
                for item in tree.items(list) {
                    if let Node::Property { key, value, .. } = tree.node(*item) {
                        put(key, value);
                    }
                }
            }
            Node::Class(class) => {
                let elements = tree.classes[class as usize].elements.iter();
                elements.for_each(|element| put(element.key, element.value));
            }
            _ => {}
        }
    };
    // The calls, each by where it stands.
    let mut calls: Vec<(u32, At, Result<Member, u32>)> = Vec::new();
    let mut given = HashSet::new();
    for (at, node) in (0..).zip(&tree.nodes) {
        match *node {
            Node::Object(_) => holds(at, None),
            Node::Class(class) => {
                holds(at, None);
                for element in &tree.classes[class as usize].elements {
                    if let Node::Text(name) | Node::Identifier { name, .. } = tree.node(element.key)
                    {
                        holds(element.value, Some(name));
                    }
                }
            }
            Node::Property { key, value, .. } => {
                if let Node::Text(name) | Node::Identifier { name, .. } = tree.node(key) {
                    holds(value, Some(name));
                }
            }
            Node::Declare { target, value } | Node::Assign { target, value } => {
                if let Node::Member { name, .. } = tree.node(tree.bare(target)) {
                    holds(value, Some(name));
                }
            }
            Node::Call { callee, arguments } if arguments.count > 0 => {
                let of = match of_scope(tree, callee) {
                    Some(binding) => Some(Err(binding)),
                    None => called(tree, callee).map(Ok),
                };
                for of in tree.items(arguments) {
                    given.extend(of_scope(tree, *of));
                    if let Node::Object(all) = tree.node(tree.bare(*of)) {
                        let values = tree
                            .items(all)
                            .iter()
                            .filter_map(|of| match tree.node(*of) {
                                Node::Property { value, .. } => of_scope(tree, value),
                                _ => None,
                            });
                        given.extend(values);
                    }
                }
                calls.extend(of.map(|of| (tree.places[at as usize], at, of)));
            }
            _ => {}
        }
    }
    let functions = (0..).zip(&tree.functions).skip(1);
    let functions = functions.map(|(i, of)| (of.from, Reverse(of.to), i));
    let mut functions: Vec<_> = functions.collect();
    functions.sort_unstable();
    let mut functions = functions.into_iter().peekable();
    calls.sort_by_key(|of| of.0);
    let mut inside: Vec<(u32, u32)> = Vec::new();
    let mut of = Read {
        calls: HashMap::new(),
        held,
        names: HashMap::new(),
        given,
    };
    for (at, node, call) in calls {
        while let Some((from, Reverse(to), function)) = functions.next_if(|of| of.0 <= at) {
            inside.truncate(
                inside
                    .iter()
                    .rposition(|of| of.0 > from)
                    .map_or(0, |i| i + 1),
            );
            inside.push((to, function));
        }
        inside.truncate(inside.iter().rposition(|of| of.0 > at).map_or(0, |i| i + 1));
        let Some((_, function)) = inside.last().copied() else {
            continue;
        };
        match call {
            Ok(member) => of
                .calls
                .entry(member.name)
                .or_default()
                .push((member, (function, node))),
            Err(binding) => of.names.entry(binding).or_default().push((function, node)),
        }
    }
    of
}

impl Callers {
    /// There is one more script: what it calls. `value`: the code of the function that a name of its own scope is. `constant`: the text, the number or
    /// the truth that it is.
    pub fn comes(
        &mut self,
        source: &Source,
        value: impl Fn(u32) -> Option<u32>,
        constant: impl Fn(u32) -> Option<(Kind, String)>,
    ) -> Calls {
        let read = read(&source.tree);
        let script = source.first_code;
        let mut calls = Calls {
            names: read.calls.keys().copied().collect(),
            ..Calls::default()
        };
        // One that the text declares is read there.
        let far = read.given.iter().filter(|of| source.first(**of).is_none());
        for binding in far {
            let is = constant(*binding).map(|is| ((script, *binding), is));
            self.constants.extend(is);
        }
        for (binding, by) in &read.names {
            if let Some(code) = value(*binding) {
                calls.codes.insert(code);
                let by = by.iter().map(|by| (script, *by));
                self.named.entry(code).or_default().extend(by);
            }
        }
        for of in read.held.values() {
            *self.held.entry(of.name).or_default() += 1;
        }
        self.scripts.insert(script, read);
        calls
    }

    /// Whether one of these calls may be one of this function.
    pub fn has_call(&self, calls: &Calls, script: u32, code: u32) -> bool {
        let named = |member: Member| calls.names.contains(&member.name);
        calls.codes.contains(&code) || self.member(script, code).is_some_and(named)
    }

    /// The value that a script's text has at a place, or that the name there has which it does not write again.
    fn value(&self, store: &Store, script: u32, at: At) -> Option<(Kind, String)> {
        let source = store.source_of(script).0;
        let tree = &source.tree;
        let Node::Identifier {
            meaning: Meaning::Binding(binding),
            ..
        } = tree.node(tree.bare(at))
        else {
            return stands::literal(store, tree, at);
        };
        match source.first(binding) {
            Some(first) if first.is_written || first.value == 0 => None,
            Some(first) => stands::literal(store, tree, first.value),
            None => self.constants.get(&(script, binding)).cloned(),
        }
    }

    /// What the most calls of that function call what they have at a place of its arguments, from 0 on, where a tool did not shorten the name, and
    /// for one that is only an identifier what they call its object.
    pub fn say(&self, store: &Store, (script, code): (u32, u32), argument: usize) -> Option<Says> {
        let mut all: BTreeMap<Says, u32> = BTreeMap::new();
        for (script, (_, at)) in self.calls(script, code) {
            let source = store.source_of(script).0;
            let Node::Call { arguments, .. } = source.tree.node(at) else {
                unreachable!("it was read as a call");
            };
            let at = source.tree.items(arguments).get(argument);
            let name = at.and_then(|at| name_at(store, source, *at));
            if let Some(name) = name {
                *all.entry(name).or_default() += 1;
            }
        }
        let most = all
            .into_iter()
            .max_by_key(|(name, count)| (*count, Reverse(name.clone())));
        most.map(|(name, _)| name)
    }

    pub fn has(&self, script: u32) -> bool {
        self.scripts.contains_key(&script)
    }

    /// The member that the function of this code is.
    pub fn member(&self, script: u32, code: u32) -> Option<Member> {
        self.scripts
            .get(&script)?
            .held
            .get(&(code - script))
            .copied()
    }

    /// Whether a call of the first is taken for one of the function that is the second.
    pub fn is(&self, called: Member, own: Member) -> bool {
        let is_own = called.of.is_some() && called.of == own.of;
        called.name == own.name && (is_own || self.held.get(&own.name) == Some(&1))
    }

    /// The calls of that function, each with the script that it stands in.
    fn calls(&self, script: u32, code: u32) -> Vec<(u32, Site)> {
        let named = self.named.get(&code);
        let mut all: Vec<_> = named.into_iter().flatten().copied().collect();
        if let Some(member) = self.member(script, code) {
            for (script, read) in &self.scripts {
                let calls = read.calls.get(&member.name).into_iter().flatten();
                let calls = calls.filter(|(of, _)| self.is(*of, member));
                all.extend(calls.map(|(_, site)| (*script, *site)));
            }
        }
        all
    }

    /// The functions in whose own code a call of that one stands, each by its script and its code, once.
    pub fn of(&self, script: u32, code: u32) -> Vec<(u32, u32)> {
        let calls = self.calls(script, code).into_iter();
        let mut all: Vec<_> = calls
            .map(|(script, (by, _))| (script, script + by))
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// What the most calls of that function have in the page's own text for a place of its arguments, which is a member of the last of `inside`,
    /// if any do. `argument`: from 0 on.
    pub fn give(
        &self,
        store: &Store,
        (script, code): (u32, u32),
        argument: usize,
        inside: &[String],
    ) -> Option<(Kind, String)> {
        let mut all: BTreeMap<String, (u32, Kind)> = BTreeMap::new();
        for (script, (_, at)) in self.calls(script, code) {
            let tree = &store.source_of(script).0.tree;
            let Node::Call { arguments, .. } = tree.node(at) else {
                unreachable!("it was read as a call");
            };
            let mut at = tree.items(arguments).get(argument).copied();
            for name in inside {
                at = match at.map(|at| tree.node(tree.bare(at))) {
                    Some(Node::Object(all)) => stands::named(store, tree, all, name),
                    _ => None,
                };
            }
            if let Some((kind, text)) = at.and_then(|at| self.value(store, script, at)) {
                all.entry(text).or_insert((0, kind)).0 += 1;
            }
        }
        let most = all
            .into_iter()
            .max_by_key(|(text, (count, _))| (*count, Reverse(text.clone())));
        most.map(|(text, (_, kind))| (kind, text))
    }
}
