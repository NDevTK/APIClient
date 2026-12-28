//! Which functions of a page call another, read off its texts: docs/scheduler-policy.md. A function that sends what it is given says nothing of
//! that, and who calls it makes it: the fields of a form are in the code of the component, and the request in the client of the interface.
//!
//! A call of a member by a name is taken for one of the function that an object has by it, where that object is called the same there, or no
//! other function of the page is held by the name.

use renderer_content::source::Source;
use renderer_content::tree::{At, Meaning, Node, Tree};
use renderer_js::store::Name;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

/// The member that a function is, or that is called: its name, and that of the object or of the member which has it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Member {
    pub name: Name,
    pub of: Option<Name>,
}

/// Of a script, by the numbers of its functions.
struct Read {
    calls: HashMap<Name, Vec<(Member, u32)>>,
    held: HashMap<u32, Member>,
    /// Those that call what a name of the script's own scope is, by that.
    names: HashMap<u32, Vec<u32>>,
}

#[derive(Default)]
pub(crate) struct Callers {
    scripts: BTreeMap<u32, Read>,
    /// The functions that call one by such a name, whose value it is, by the code of that: each by its script and its code.
    named: HashMap<u32, Vec<(u32, u32)>>,
    /// How many functions of all scripts are held by each name.
    held: HashMap<Name, u32>,
}

/// The name that a value is called by.
fn name(tree: &Tree, at: At) -> Option<Name> {
    match tree.node(tree.bare(at)) {
        Node::Member { name, .. } | Node::Text(name) => Some(name),
        Node::Optional(of) | Node::Chain(of) => name_of(tree, of),
        _ => None,
    }
}

fn name_of(tree: &Tree, at: At) -> Option<Name> {
    match tree.node(tree.bare(at)) {
        Node::Member { name, .. } => Some(name),
        Node::Optional(of) => name(tree, of),
        _ => None,
    }
}

/// The member that is called.
fn called(tree: &Tree, mut at: At) -> Option<Member> {
    while let Node::Optional(of) | Node::Chain(of) = tree.node(tree.bare(at)) {
        at = of;
    }
    match tree.node(tree.bare(at)) {
        Node::Member { object, name: own } => Some(Member {
            name: own,
            of: name(tree, object),
        }),
        _ => None,
    }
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
    let mut calls: Vec<(u32, Result<Member, u32>)> = Vec::new();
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
                let of = match tree.node(tree.bare(callee)) {
                    Node::Identifier {
                        meaning: Meaning::Binding(binding),
                        ..
                    } if tree.bindings[binding as usize].scope == 0 => Some(Err(binding)),
                    _ => called(tree, callee).map(Ok),
                };
                calls.extend(of.map(|of| (tree.places[at as usize], of)));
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
    };
    for (at, call) in calls {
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
                .push((member, function)),
            Err(binding) => of.names.entry(binding).or_default().push(function),
        }
    }
    of
}

impl Callers {
    /// There is one more script. `value`: the code of the function that a name of its own scope is.
    pub fn comes(&mut self, source: &Source, value: impl Fn(u32) -> Option<u32>) {
        let read = read(&source.tree);
        let script = source.first_code;
        for (binding, by) in &read.names {
            if let Some(code) = value(*binding) {
                let by = by.iter().map(|by| (script, script + by));
                self.named.entry(code).or_default().extend(by);
            }
        }
        for of in read.held.values() {
            *self.held.entry(of.name).or_default() += 1;
        }
        self.scripts.insert(script, read);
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

    /// The functions in whose own code a call of that one stands, each by its script and its code, once.
    pub fn of(&self, script: u32, code: u32) -> Vec<(u32, u32)> {
        let named = self.named.get(&code);
        let mut all: Vec<(u32, u32)> = named.into_iter().flatten().copied().collect();
        if let Some(member) = self.member(script, code) {
            for (script, read) in &self.scripts {
                let calls = read.calls.get(&member.name).into_iter().flatten();
                let calls = calls.filter(|(of, _)| self.is(*of, member));
                all.extend(calls.map(|(_, by)| (*script, script + by)));
            }
        }
        all.sort_unstable();
        all.dedup();
        all
    }
}
