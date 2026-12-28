//! Texts of code that were read, each kept with its tree: a function's code is made from it at the first call, and
//! `Function.prototype.toString` is a slice of it.

use crate::store::{Name, Store};
use crate::tree::{At, Export, FunctionKind, Meaning, Node, ScopeKind, Tree};
use renderer_base::{Text, Work};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// What stands around the text of a direct `eval`: ECMAScript §19.2.1.1 PerformEval ( source, strictCaller, direct ).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Around {
    pub strict: bool,
    pub new_target: bool,
    pub super_property: bool,
    pub super_call: bool,
    /// In a class's field initializer or static block, where `arguments` names nothing.
    pub no_arguments: bool,
    pub privates: Vec<Name>,
    /// Where the call stands, and none for an indirect `eval`.
    pub site: Option<Site>,
}

/// The scope of a text that was read in which a direct `eval` stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    /// The number of the text's source in the store.
    pub source: u32,
    pub scope: u32,
}

impl Site {
    /// The scope around it, in its own text or in the one that its text stands in.
    pub fn outer(self, store: &Store) -> Option<Site> {
        let source = store.source(self.source);
        match source.tree.scopes[self.scope as usize].outer {
            Some(scope) => Some(Site { scope, ..self }),
            None => source.entry.site(),
        }
    }
}

impl Around {
    /// What stands around the direct `eval` of this number in a text.
    pub fn of(store: &Store, source: u32, eval: u32) -> Around {
        let call = store.source(source).tree.evals[eval as usize];
        let site = Site {
            source,
            scope: call.scope,
        };
        let mut around = Around {
            strict: call.strict,
            site: Some(site),
            ..Around::default()
        };
        // Whether the function is found whose `new.target` and `super` it has.
        let mut is_found = false;
        let mut at = Some(site);
        while let Some(site) = at {
            let of = store.source(site.source);
            let scope = &of.tree.scopes[site.scope as usize];
            let kind = of.tree.functions[scope.function as usize].kind;
            match (scope.kind, &of.entry) {
                (ScopeKind::Class, _) => {
                    let classes = of.tree.classes.iter();
                    for class in classes.filter(|class| class.scope == site.scope) {
                        for element in &class.elements {
                            if let Node::PrivateName { name, .. } = of.tree.node(element.key) {
                                around.privates.push(name);
                            }
                        }
                    }
                }
                (ScopeKind::Function, _) if !is_found => {
                    is_found = true;
                    around.new_target = true;
                    around.super_property = kind != FunctionKind::Normal;
                    around.super_call = kind == FunctionKind::Derived;
                }
                (ScopeKind::Initializer, _) if !is_found => {
                    is_found = true;
                    around.new_target = true;
                    around.super_property = true;
                    around.no_arguments = true;
                }
                (ScopeKind::Eval, Entry::Eval(outer)) if !is_found => {
                    is_found = true;
                    around.new_target = outer.new_target;
                    around.super_property = outer.super_property;
                    around.super_call = outer.super_call;
                    around.no_arguments = outer.no_arguments;
                }
                _ => {}
            }
            at = site.outer(store);
        }
        around.privates.sort_unstable_by_key(|name| name.0);
        around.privates.dedup();
        around
    }
}

/// What a text is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Script,
    /// A script that is run for what it comes to: ECMAScript §16.1.6 ScriptEvaluation ( scriptRecord ).
    Valued,
    Module,
    /// An indirect `eval`, and with what stands around it a direct one.
    Eval(Around),
    /// The function expression `new Function` writes out, whose parameters end with the parenthesis at
    /// `parameters_end`: ECMAScript §20.2.1.1.1 CreateDynamicFunction ( ctor, newTarget, kind, paramArgs, bodyArg ).
    Function {
        parameters_end: u32,
        /// The scope that it stands in, where it is not the global one.
        site: Option<Site>,
    },
}

impl Entry {
    /// The scope of another text that this one stands in.
    pub fn site(&self) -> Option<Site> {
        match self {
            Entry::Eval(around) => around.site,
            Entry::Function { site, .. } => *site,
            Entry::Script | Entry::Valued | Entry::Module => None,
        }
    }
}

/// Where the bindings of a text live that a function other than their own names, which all its functions agree on.
#[derive(Debug, Default)]
pub struct Plan {
    /// Beside each node, whether evaluating it can write a binding of the function it stands in.
    pub writes: Vec<bool>,
    /// Beside each binding, its cell in its scope's environment, if it lives in one.
    pub homes: Vec<Option<u32>>,
    /// Beside each scope, the cells of its environment, and none where it needs none.
    pub sizes: Vec<u32>,
    /// The cells of a class's scope that its text does not name.
    pub owns: HashMap<Own, u32>,
    /// The constructors whose instances have fields or private methods.
    pub fielded: HashSet<u32>,
}

/// What a class keeps in its scope for its initializers, with the class's number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Own {
    /// The private name that this one stands for: ECMAScript §6.2.12 Private Names.
    Private(u32, Name),
    /// A private method of the instances, by its place among the elements.
    Method(u32, u32),
    /// The key of a field that is computed once.
    Key(u32, u32),
    /// Of a scope and no class: the object of a `with`, or the one whose properties are the variables that direct `eval`s
    /// declared there, a hole before one did.
    Object(u32),
}

/// What the text gives a binding first.
#[derive(Clone, Copy, Debug)]
pub struct First {
    /// The node of the value, or 0 for one that is taken from another.
    pub value: At,
    /// The name of the property that it is taken from, or its own.
    pub name: Name,
    /// Whether the text writes it anywhere else.
    pub is_written: bool,
}

/// A text that was read.
#[derive(Debug)]
pub struct Source {
    pub text: Arc<Text>,
    pub entry: Entry,
    pub tree: Tree,
    pub plan: Plan,
    /// The number of its top level's code. Those of its functions follow in the tree's order.
    pub first_code: u32,
    /// Of a module: the bindings and the exports by their names, once someone asks.
    bound: OnceLock<HashMap<Name, u32>>,
    /// Of a text with a direct `eval`: its bindings by their scopes and names.
    named: OnceLock<HashMap<(u32, Name), u32>>,
    exported: OnceLock<HashMap<Name, usize>>,
    /// What the text gives each binding first, once someone asks.
    first: OnceLock<HashMap<u32, First>>,
    /// Where each line begins, once someone asks for one.
    lines: OnceLock<Vec<u32>>,
    said: OnceLock<Option<String>>,
    /// The text as a value has it, once a function of it is asked for its text.
    whole: OnceLock<Name>,
}

/// Where each line of a text begins: ECMAScript §12.3 Line Terminators.
pub fn lines(text: &Text) -> Vec<u32> {
    let mut begin = vec![0];
    let mut before = 0;
    for (i, unit) in (0..).zip(text.units()) {
        if before == 0x0D && unit == 0x0A {
            begin.pop();
        }
        if matches!(unit, 0x0A | 0x0D | 0x2028 | 0x2029) {
            begin.push(i + 1);
        }
        before = unit;
    }
    begin
}

/// The line and the column of a unit among these lines, each from 1 on.
pub fn position(lines: &[u32], at: u32) -> (u32, u32) {
    let line = lines.partition_point(|begin| *begin <= at);
    (line as u32, at - lines[line - 1] + 1)
}

impl Source {
    /// The line and the column of a unit, each from 1 on.
    pub fn position(&self, at: u32) -> (u32, u32) {
        position(self.lines.get_or_init(|| lines(&self.text)), at)
    }

    /// What the text says that it is called: ECMA-426 §11 Extracting source map URLs has the comment's form, and Chrome reads
    /// `//# sourceURL=` so.
    pub fn said(&self) -> Option<&str> {
        let said = self.said.get_or_init(|| {
            let mark = "sourceURL=".encode_utf16().collect::<Vec<u16>>();
            let units: Vec<u16> = self.text.units().collect();
            let is_begun = |at: usize| {
                let begin = at.checked_sub(4).map(|begin| &units[begin..at]);
                begin.is_some_and(|begin| {
                    begin == [0x2F, 0x2F, 0x23, 0x20] || begin == [0x2F, 0x2F, 0x40, 0x20]
                })
            };
            let mut found = units
                .windows(mark.len())
                .enumerate()
                .rev()
                .filter(|(_, window)| *window == mark);
            let (at, _) = found.find(|(at, _)| is_begun(*at))?;
            let rest = units[at + mark.len()..].iter().copied();
            let line = rest.take_while(|unit| !matches!(unit, 0x0A | 0x0D | 0x2028 | 0x2029));
            let line = String::from_utf16_lossy(&line.collect::<Vec<u16>>());
            let line = line.trim();
            (!line.is_empty() && !line.contains([' ', '\t', '"', '\''])).then(|| line.to_owned())
        });
        said.as_deref()
    }

    /// The whole text, by which a value names it.
    pub fn whole(&self, store: &Store) -> Name {
        *self.whole.get_or_init(|| store.intern_shared(&self.text))
    }

    pub fn new(text: Arc<Text>, entry: Entry, tree: Tree, plan: Plan, first_code: u32) -> Source {
        Source {
            text,
            entry,
            tree,
            plan,
            first_code,
            bound: OnceLock::new(),
            named: OnceLock::new(),
            exported: OnceLock::new(),
            first: OnceLock::new(),
            lines: OnceLock::new(),
            said: OnceLock::new(),
            whole: OnceLock::new(),
        }
    }

    /// The binding of a name at the top of a module.
    pub fn module_binding(&self, name: Name) -> Option<u32> {
        let names = self.bound.get_or_init(|| {
            let bindings = self.tree.scopes[0].bindings.iter();
            let name = |at: &u32| (self.tree.bindings[*at as usize].name, *at);
            bindings.map(name).collect()
        });
        names.get(&name).copied()
    }

    /// The binding that a scope has of a name.
    pub fn binding(&self, scope: u32, name: Name) -> Option<u32> {
        let names = self.named.get_or_init(|| {
            let bindings = self.tree.bindings.iter().zip(0..);
            bindings.map(|(of, at)| ((of.scope, of.name), at)).collect()
        });
        names.get(&(scope, name)).copied()
    }

    /// What a declaration in the text gives the binding.
    pub fn first(&self, binding: u32) -> Option<First> {
        let all = self.first.get_or_init(|| {
            let tree = &self.tree;
            let declared = tree.nodes.iter().filter_map(|node| match node {
                Node::Declare { target, value } => Some((*target, *value)),
                _ => None,
            });
            let functions = tree.scopes.iter().flat_map(|scope| scope.functions.iter());
            let mut all = HashMap::new();
            let mut left: Vec<(At, At, Option<Name>)> = Vec::new();
            for (target, value) in declared.chain(functions.copied()) {
                left.push((target, value, None));
                while let Some((target, value, key)) = left.pop() {
                    match tree.node(tree.bare(target)) {
                        Node::Identifier {
                            name,
                            meaning: Meaning::Binding(binding),
                        } => {
                            let name = key.unwrap_or(name);
                            all.entry(binding).or_insert(First {
                                value,
                                name,
                                is_written: false,
                            });
                        }
                        Node::Default { target, .. } => left.push((target, 0, key)),
                        Node::Property { key, value, .. } => {
                            let key = match tree.node(key) {
                                Node::Text(name) | Node::Identifier { name, .. } => Some(name),
                                _ => None,
                            };
                            left.push((value, 0, key));
                        }
                        Node::ArrayPattern(list) | Node::ObjectPattern(list) => {
                            let parts = tree.items(list).iter();
                            left.extend(parts.map(|part| (*part, 0, None)));
                        }
                        _ => {}
                    }
                }
            }
            for node in &tree.nodes {
                let (Node::Assign { target, .. }
                | Node::Compound { target, .. }
                | Node::LogicalAssign { target, .. }
                | Node::Update { target, .. }) = node
                else {
                    continue;
                };
                left.push((*target, 0, None));
                while let Some((target, ..)) = left.pop() {
                    match tree.node(tree.bare(target)) {
                        Node::Identifier {
                            meaning: Meaning::Binding(binding),
                            ..
                        } => {
                            if let Some(of) = all.get_mut(&binding) {
                                of.is_written = true;
                            }
                        }
                        Node::Default { target, .. } | Node::Rest(target) => {
                            left.push((target, 0, None));
                        }
                        Node::Property { value, .. } => left.push((value, 0, None)),
                        Node::ArrayPattern(list) | Node::ObjectPattern(list) => {
                            left.extend(tree.items(list).iter().map(|part| (*part, 0, None)));
                        }
                        _ => {}
                    }
                }
            }
            all
        });
        all.get(&binding).copied()
    }

    /// The export of a name, among those that name one.
    pub fn export(&self, name: Name) -> Option<&Export> {
        let names = self.exported.get_or_init(|| {
            let exports = self.tree.module.exports.iter().enumerate();
            exports
                .filter_map(|(i, export)| Some((export.name?, i)))
                .collect()
        });
        names.get(&name).map(|i| &self.tree.module.exports[*i])
    }
}

/// Units of a text looked at between two looks at the work left, and those a unit of work pays for.
const PIECE: usize = 4096;
const UNITS_PER_WORK: usize = 64;

/// The digest a text is looked up by, computed in pieces. Two texts may share one, so what is found is compared.
#[derive(Clone, Copy, Debug, Default)]
pub struct Digest {
    sum: u64,
    at: usize,
}

impl Digest {
    /// Goes on until the whole text is in the digest (true) or the work is done.
    pub fn step(&mut self, text: &Text, work: &mut Work) -> bool {
        while self.at < text.len() {
            if work.is_done() {
                return false;
            }
            let to = text.len().min(self.at + PIECE);
            let mut add = |word: u64| {
                self.sum = (self.sum.rotate_left(5) ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            };
            match text {
                Text::Latin1(units) => {
                    for word in units[self.at..to].chunks(8) {
                        add(word.iter().fold(0, |v, unit| v << 8 | u64::from(*unit)));
                    }
                }
                Text::Units(units) => {
                    for word in units[self.at..to].chunks(4) {
                        add(word.iter().fold(0, |v, unit| v << 16 | u64::from(*unit)));
                    }
                }
            }
            work.charge((1 + (to - self.at) / UNITS_PER_WORK) as u64);
            self.at = to;
        }
        true
    }

    /// The digest of a whole text, its length in it.
    pub fn value(self) -> u64 {
        (self.sum ^ self.at as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
}

/// Goes on comparing two texts from the unit `at` on: whether they are equal, once that is known.
pub fn compare(a: &Text, b: &Text, at: &mut usize, work: &mut Work) -> Option<bool> {
    if a.len() != b.len() {
        return Some(false);
    }
    while *at < a.len() {
        if work.is_done() {
            return None;
        }
        let to = a.len().min(*at + PIECE);
        let same = match (a, b) {
            (Text::Latin1(a), Text::Latin1(b)) => a[*at..to] == b[*at..to],
            (Text::Units(a), Text::Units(b)) => a[*at..to] == b[*at..to],
            // Equal texts have one form.
            _ => false,
        };
        if !same {
            return Some(false);
        }
        work.charge((1 + (to - *at) / UNITS_PER_WORK) as u64);
        *at = to;
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(text: &Text, units: u32) -> (u64, u32) {
        let (mut digest, mut steps) = (Digest::default(), 1);
        while !digest.step(text, &mut Work::new(units)) {
            steps += 1;
        }
        (digest.value(), steps)
    }

    #[test]
    fn a_digest_is_the_same_however_often_it_rests() {
        let text = Text::from(&"a text of code; ".repeat(10_000)[..]);
        let (whole, one) = digest(&text, 1_000_000);
        let (rested, many) = digest(&text, 1);
        assert_eq!((whole, one), (rested, 1));
        assert!(many > 30, "{many} steps");
        assert_ne!(
            digest(&Text::from("\0"), 9).0,
            digest(&Text::from("\0\0"), 9).0
        );
    }

    #[test]
    fn texts_are_equal_to_their_last_unit() {
        let long = "x".repeat(10_000);
        let same = |a: &str, b: &str| {
            let (a, b, mut at) = (Text::from(a), Text::from(b), 0);
            loop {
                if let Some(same) = compare(&a, &b, &mut at, &mut Work::new(1)) {
                    return same;
                }
            }
        };
        assert!(same(&long, &long));
        assert!(!same(&format!("{long}a"), &format!("{long}b")));
        assert!(!same("a", "aa"));
    }
}
