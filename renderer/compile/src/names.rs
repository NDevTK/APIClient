//! Which binding each identifier of a text names, and the declarations that may not stand beside each other.
//!
//! Identifiers wait under their name until a scope that binds it closes. Scopes close from the inside out, so what waits
//! since a scope opened stands inside of it, and closing costs what the scope binds and what that settles, whatever the
//! depth. What depends on the scopes between a binding and its identifier is answered once all are closed.

use renderer_base::{Numbered, Work};
use renderer_content::store::Name;
use renderer_content::tree::{
    At, Binding, Declared, Global, Hoist, Meaning, Node, Scope, ScopeKind, Tree,
};

/// A declaration that may not stand where it does.
#[derive(Debug)]
pub struct Conflict {
    pub at: u32,
    pub name: Name,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum UseKind {
    /// An identifier that may read or write the binding.
    Named,
    /// The one its declaration gives a value through.
    Declaring,
    /// A `var` on its way to its function, which no lexical declaration may be in the way of.
    Var,
    /// The function's name a block's function is copied to.
    Hoist(u32),
}

#[derive(Clone, Copy, Debug)]
struct Use {
    node: At,
    scope: u32,
    place: u32,
    kind: UseKind,
}

/// A scope that is open.
#[derive(Clone, Copy, Debug)]
struct Open {
    scope: u32,
    /// The first of `Names::uses` and of `Names::candidates` in it.
    uses: u32,
    candidates: usize,
    /// Its bindings settled so far, while it closes.
    settled: usize,
    /// Where `var` declares outside of it.
    variables: u32,
}

/// What is known of a scope once all are closed.
#[derive(Clone, Copy, Debug)]
struct Placed {
    depth: u32,
    /// The innermost dynamic scope around it or itself, by its depth.
    dynamic: Option<u32>,
}

pub struct Names {
    found: Numbered<(u32, Name), u32>,
    globals: Numbered<Name, u32>,
    uses: Vec<Use>,
    waiting: Numbered<Name, Vec<u32>>,
    open: Vec<Open>,
    pub scope: u32,
    /// Where a `var` declares now.
    variables: u32,
    /// Functions of blocks that closed, of which one may yet be copied to the function's variables.
    candidates: Vec<u32>,
    /// The hoist of a block function's binding.
    hoists: Numbered<u32, u32>,
    /// A module's own functions are lexical declarations: ECMAScript §16.2.1.1 Static Semantics: Early Errors.
    module: bool,
    /// Whether the text is a direct `eval`'s.
    is_direct: bool,
    placed: Vec<Placed>,
    observing: usize,
    settled: usize,
    bound: usize,
}

fn is_function(kind: ScopeKind) -> bool {
    matches!(
        kind,
        ScopeKind::Script
            | ScopeKind::Module
            | ScopeKind::Eval
            | ScopeKind::Function
            | ScopeKind::Arrow
            | ScopeKind::Initializer
    )
}

impl Names {
    pub fn new(module: bool, is_direct: bool) -> Names {
        Names {
            found: Numbered::default(),
            globals: Numbered::default(),
            uses: Vec::new(),
            waiting: Numbered::default(),
            open: Vec::new(),
            scope: 0,
            variables: 0,
            candidates: Vec::new(),
            hoists: Numbered::default(),
            module,
            is_direct,
            placed: Vec::new(),
            observing: 0,
            settled: 0,
            bound: 0,
        }
    }

    pub fn open(&mut self, tree: &mut Tree, kind: ScopeKind) -> u32 {
        let scope = u32::try_from(tree.scopes.len()).expect("2^32 scopes");
        tree.scopes.push(Scope {
            outer: (!self.open.is_empty()).then_some(self.scope),
            kind,
            function: 0,
            bindings: Vec::new(),
            functions: Vec::new(),
            observed: false,
            dynamic: kind == ScopeKind::With,
        });
        self.open.push(Open {
            scope,
            uses: u32::try_from(self.uses.len()).expect("2^32 identifiers"),
            candidates: self.candidates.len(),
            settled: 0,
            variables: self.variables,
        });
        self.scope = scope;
        if is_function(kind) || kind == ScopeKind::Body {
            self.variables = scope;
        }
        scope
    }

    /// Makes the parentheses that are the innermost scope the parameters of an arrow function.
    pub fn becomes_arrow(&mut self, tree: &mut Tree) {
        let kind = &mut tree.scopes[self.scope as usize].kind;
        debug_assert!(*kind == ScopeKind::Group, "an arrow's scope was {kind:?}");
        *kind = ScopeKind::Arrow;
        self.variables = self.scope;
    }

    /// Leaves parentheses that are an expression's, whose identifiers wait on.
    pub fn leave_group(&mut self, tree: &Tree) {
        let scope = &tree.scopes[self.scope as usize];
        debug_assert!(
            scope.kind == ScopeKind::Group && scope.bindings.is_empty(),
            "parentheses that are left bind nothing"
        );
        self.leave(tree);
    }

    fn leave(&mut self, tree: &Tree) {
        let open = self.open.pop().expect("a scope is open");
        debug_assert!(open.scope == self.scope, "the innermost scope closes");
        self.variables = open.variables;
        self.scope = tree.scopes[open.scope as usize].outer.unwrap_or(0);
    }

    pub fn name(&mut self, node: At, name: Name, place: u32) {
        self.wait(name, node, place, UseKind::Named);
    }

    pub fn declaring(&mut self, node: At, name: Name, place: u32) {
        self.wait(name, node, place, UseKind::Declaring);
    }

    fn wait(&mut self, name: Name, node: At, place: u32, kind: UseKind) {
        let at = u32::try_from(self.uses.len()).expect("2^32 identifiers");
        self.uses.push(Use {
            node,
            scope: self.scope,
            place,
            kind,
        });
        self.waiting.entry(name).or_default().push(at);
    }

    /// Whether `var` and functions of `scope` are properties of an object outside of the text.
    fn is_outside(tree: &Tree, scope: u32) -> bool {
        scope == 0
            && match tree.scopes[0].kind {
                ScopeKind::Script => true,
                ScopeKind::Eval => !tree.functions[0].strict,
                _ => false,
            }
    }

    /// The binding `scope` has of a name, or the parameters around it, which its lexical declarations may not repeat.
    fn beside(&self, tree: &Tree, scope: u32, name: Name) -> Option<u32> {
        let found = |scope: u32| self.found.get(&(scope, name)).copied();
        found(scope).or_else(|| {
            let of = &tree.scopes[scope as usize];
            match of.kind {
                ScopeKind::Body | ScopeKind::CatchBody => {
                    found(of.outer.expect("a body has parameters"))
                }
                _ => None,
            }
        })
    }

    /// Declares a name where the parser stands, and answers its binding, or none for one outside of the text.
    /// `same` allows a second function of one name in a block, as §B.3.2 does in sloppy code.
    pub fn declare(
        &mut self,
        tree: &mut Tree,
        name: Name,
        declared: Declared,
        place: u32,
        same: bool,
    ) -> Result<Option<u32>, Conflict> {
        let conflict = Err(Conflict { at: place, name });
        let scope = match declared {
            Declared::Var => self.variables,
            _ => self.scope,
        };
        if declared == Declared::Var && scope != self.scope {
            let last = self.waiting.get(&name).and_then(|w| w.last().copied());
            let told = last.is_some_and(|u| {
                let u = &self.uses[u as usize];
                u.kind == UseKind::Var && u.scope == self.scope
            });
            if !told {
                self.wait(name, 0, place, UseKind::Var);
            }
        }
        let hoisted = matches!(declared, Declared::Var | Declared::Function);
        let known = self.found.get(&(scope, name)).copied();
        if hoisted && Self::is_outside(tree, scope) {
            if known.is_some() {
                return conflict;
            }
            self.declare_global(tree, name, declared == Declared::Function, false);
            return Ok(None);
        }
        if let Some(known) = known {
            let binding = &mut tree.bindings[known as usize];
            match (binding.declared, declared) {
                (Declared::Itself, _) | (Declared::Parameter, Declared::Parameter) => {}
                // Only a plain function of sloppy code has a hoist.
                (Declared::BlockFunction, Declared::BlockFunction)
                    if same && self.hoists.contains_key(&known) =>
                {
                    return Ok(Some(known));
                }
                _ if self.module && scope == 0 && declared != Declared::Var => return conflict,
                (Declared::Function, Declared::Var) if self.module && scope == 0 => {
                    return conflict;
                }
                (Declared::Parameter, Declared::Var | Declared::Function)
                | (Declared::Var | Declared::Function, Declared::Var) => return Ok(Some(known)),
                (Declared::Var | Declared::Function, Declared::Function) => {
                    binding.declared = Declared::Function;
                    return Ok(Some(known));
                }
                _ => return conflict,
            }
        } else if declared.is_lexical() {
            let global = scope == 0 && self.globals.contains_key(&name);
            let around = self
                .beside(tree, scope, name)
                .is_some_and(|b| tree.bindings[b as usize].declared != Declared::Itself);
            if global || around {
                return conflict;
            }
        }
        Ok(Some(self.bind(tree, scope, name, declared, place)))
    }

    fn declare_global(&mut self, tree: &mut Tree, name: Name, function: bool, is_copy: bool) {
        let next = u32::try_from(tree.globals.len()).expect("2^32 globals");
        let at = *self.globals.entry(name).or_insert(next);
        if at == next {
            tree.globals.push(Global {
                name,
                function,
                is_copy,
            });
        }
        let global = &mut tree.globals[at as usize];
        global.function |= function;
        global.is_copy &= is_copy;
    }

    fn bind(
        &mut self,
        tree: &mut Tree,
        scope: u32,
        name: Name,
        declared: Declared,
        ready: u32,
    ) -> u32 {
        let binding = u32::try_from(tree.bindings.len()).expect("2^32 bindings");
        tree.bindings.push(Binding {
            name,
            declared,
            scope,
            captured: false,
            early: false,
            ready,
        });
        tree.scopes[scope as usize].bindings.push(binding);
        self.found.insert((scope, name), binding);
        binding
    }

    /// The innermost scope's binding of the name.
    pub fn here(&self, name: Name) -> Option<u32> {
        self.found.get(&(self.scope, name)).copied()
    }

    /// Whether the text's own scope declares the name.
    pub fn declares(&self, name: Name) -> bool {
        self.found.contains_key(&(0, name))
    }

    /// Whether functions declared here belong to the function's own statements.
    pub fn is_function_scope(&self) -> bool {
        self.scope == self.variables
    }

    /// The hoist of a function declared in a block, one for all the block declares of that name.
    pub fn hoist(&mut self, tree: &mut Tree, binding: u32, place: u32) -> u32 {
        if let Some(hoist) = self.hoists.get(&binding) {
            return *hoist;
        }
        let name = tree.bindings[binding as usize].name;
        let node = Node::Identifier {
            name,
            meaning: Meaning::Free,
        };
        let from = tree.add(node, place);
        let to = tree.add(node, place);
        self.declaring(from, name, place);
        let hoist = u32::try_from(tree.hoists.len()).expect("2^32 functions");
        tree.hoists.push(Hoist { from, to });
        self.hoists.insert(binding, hoist);
        hoist
    }

    /// A direct `eval` stands here.
    pub fn evaluates(&mut self, tree: &mut Tree, strict: bool) {
        let scope = &mut tree.scopes[self.scope as usize];
        scope.observed = true;
        scope.dynamic |= !strict;
    }

    /// Goes on closing the innermost scope: whether it is closed.
    pub fn close(&mut self, tree: &mut Tree, work: &mut Work) -> Result<bool, Conflict> {
        let open = *self.open.last().expect("a scope is open");
        let kind = tree.scopes[open.scope as usize].kind;
        if self.variables == open.scope {
            while self.candidates.len() > open.candidates {
                if work.is_done() {
                    return Ok(false);
                }
                work.charge(1);
                let hoist = self.candidates.pop().expect("just counted");
                self.copy_out(tree, open.scope, hoist);
            }
        }
        let mut settled = open.settled;
        while let Some(&binding) = tree.scopes[open.scope as usize].bindings.get(settled) {
            if !self.settle(tree, open, kind, binding, work)? {
                self.open.last_mut().expect("still open").settled = settled;
                return Ok(false);
            }
            settled += 1;
        }
        self.open.last_mut().expect("still open").settled = settled;
        if let Some(binding) = self.own(tree, open, kind) {
            debug_assert!(
                tree.scopes[open.scope as usize].bindings.last() == Some(&binding),
                "a function's own binding is settled next"
            );
            return Ok(false);
        }
        self.leave(tree);
        Ok(true)
    }

    /// Binds one of the names a function has without declaring them, if an identifier waits for it.
    fn own(&mut self, tree: &mut Tree, open: Open, kind: ScopeKind) -> Option<u32> {
        let names: &[(Name, Declared)] = match kind {
            ScopeKind::Function => &[
                (Name::ARGUMENTS, Declared::Arguments),
                (Name::THIS, Declared::This),
                (Name::NEW_TARGET, Declared::NewTarget),
                (Name::CALLEE, Declared::Callee),
                (Name::HOME, Declared::Home),
            ],
            ScopeKind::Initializer => &[
                (Name::THIS, Declared::This),
                (Name::NEW_TARGET, Declared::NewTarget),
                (Name::HOME, Declared::Home),
            ],
            // A direct `eval` has the `this` of what is around it.
            ScopeKind::Eval if self.is_direct => &[],
            ScopeKind::Script | ScopeKind::Module | ScopeKind::Eval => {
                &[(Name::THIS, Declared::This)]
            }
            _ => &[],
        };
        for &(name, declared) in names {
            let waits = self
                .waiting
                .get(&name)
                .and_then(|w| w.last())
                .is_some_and(|u| *u >= open.uses);
            if waits {
                return Some(self.bind(tree, open.scope, name, declared, 0));
            }
        }
        None
    }

    /// ECMAScript §B.3.2 Block-Level Function Declarations Web Legacy Compatibility Semantics: a block's function that no
    /// declaration was in the way of is a variable of the function too.
    fn copy_out(&mut self, tree: &mut Tree, scope: u32, hoist: u32) {
        let to = tree.hoists[hoist as usize].to;
        if to == 0 {
            return;
        }
        let Node::Identifier { name, .. } = tree.node(to) else {
            unreachable!("a hoist has two identifiers");
        };
        let forbidden = match self.beside(tree, scope, name) {
            Some(binding) => {
                let declared = tree.bindings[binding as usize].declared;
                declared.is_lexical() || declared == Declared::Parameter
            }
            None => false,
        };
        if forbidden {
            tree.hoists[hoist as usize].to = 0;
        } else if Self::is_outside(tree, scope) {
            self.declare_global(tree, name, false, true);
        } else if self
            .found
            .get(&(scope, name))
            .is_none_or(|b| tree.bindings[*b as usize].declared == Declared::Itself)
        {
            self.bind(tree, scope, name, Declared::Var, 0);
        }
    }

    /// Gives a binding of the closing scope the identifiers that wait for it: whether none does any more.
    fn settle(
        &mut self,
        tree: &mut Tree,
        open: Open,
        kind: ScopeKind,
        binding: u32,
        work: &mut Work,
    ) -> Result<bool, Conflict> {
        let of = &mut tree.bindings[binding as usize];
        let name = of.name;
        let own_arguments = name == Name::ARGUMENTS && of.declared == Declared::Itself;
        if own_arguments || self.found.get(&(open.scope, name)) != Some(&binding) {
            // Another binding of the name takes its place.
            work.charge(1);
            return Ok(true);
        }
        if name == Name::ARGUMENTS && of.declared == Declared::Var && kind == ScopeKind::Function {
            of.declared = Declared::Arguments;
        }
        let begins_with_arguments =
            name == Name::ARGUMENTS && of.declared == Declared::Var && kind == ScopeKind::Body;
        let lexical = of.declared.is_lexical();
        let simple = kind == ScopeKind::Catch { simple: true };
        // What §B.3.4 lets pass the parameter of a `catch`.
        let mut passing = Vec::new();
        let rested = loop {
            let last = self
                .waiting
                .get(&name)
                .and_then(|w| w.last().copied())
                .filter(|u| *u >= open.uses);
            let Some(at) = last else {
                break false;
            };
            if work.is_done() && passing.is_empty() {
                break true;
            }
            work.charge(1);
            let named = self.uses[at as usize];
            self.waiting
                .get_mut(&name)
                .expect("it has a last one")
                .pop();
            match named.kind {
                UseKind::Named | UseKind::Declaring => {
                    set_meaning(tree, named.node, Meaning::Binding(binding));
                }
                UseKind::Var if simple => {
                    if passing.is_empty() {
                        passing.push(at);
                    }
                }
                UseKind::Hoist(_) if simple => passing.push(at),
                UseKind::Var if lexical => {
                    return Err(Conflict {
                        at: named.place,
                        name,
                    });
                }
                UseKind::Var => {}
                UseKind::Hoist(hoist) if lexical => tree.hoists[hoist as usize].to = 0,
                UseKind::Hoist(_) => {
                    set_meaning(tree, named.node, Meaning::Binding(binding));
                }
            }
        };
        let done = self.waiting.entry(name).or_default();
        done.extend(passing.into_iter().rev());
        if rested {
            return Ok(false);
        }
        work.charge(1);
        if begins_with_arguments {
            let node = Node::Identifier {
                name,
                meaning: Meaning::Free,
            };
            let node = tree.add(node, 0);
            self.pass_out(tree, open.scope, name, node, 0, UseKind::Declaring);
        }
        if let Some(hoist) = self.hoists.get(&binding).copied() {
            let to = tree.hoists[hoist as usize].to;
            let place = tree.bindings[binding as usize].ready;
            self.pass_out(tree, open.scope, name, to, place, UseKind::Hoist(hoist));
            self.candidates.push(hoist);
        }
        Ok(true)
    }

    /// An identifier that waits outside of the closing scope.
    fn pass_out(
        &mut self,
        tree: &Tree,
        scope: u32,
        name: Name,
        node: At,
        place: u32,
        kind: UseKind,
    ) {
        let outer = tree.scopes[scope as usize].outer;
        let at = u32::try_from(self.uses.len()).expect("2^32 identifiers");
        self.uses.push(Use {
            node,
            scope: outer.expect("a block or a body has a scope around it"),
            place,
            kind,
        });
        self.waiting.entry(name).or_default().push(at);
    }

    /// Once every scope is closed: which function each belongs to, which bindings an inner function, a direct `eval` or an
    /// early identifier reaches, and which identifiers have to ask. Whether that is done.
    pub fn finish(&mut self, tree: &mut Tree, work: &mut Work) -> bool {
        debug_assert!(self.open.is_empty(), "a scope was left open");
        // Scopes are numbered before those inside of them.
        while self.observing < tree.scopes.len() {
            if work.is_done() {
                return false;
            }
            work.charge(1);
            let at = tree.scopes.len() - 1 - self.observing;
            self.observing += 1;
            let scope = &mut tree.scopes[at];
            let (observed, outer) = (scope.observed, scope.outer);
            // A sloppy `eval` declares in the function around it.
            let passes = scope.dynamic
                && scope.kind != ScopeKind::With
                && !is_function(scope.kind)
                && scope.kind != ScopeKind::Body;
            if passes {
                scope.dynamic = false;
            }
            if let Some(outer) = outer {
                let outer = &mut tree.scopes[outer as usize];
                outer.observed |= observed;
                outer.dynamic |= passes;
            }
        }
        while self.placed.len() < tree.scopes.len() {
            if work.is_done() {
                return false;
            }
            work.charge(1);
            let at = self.placed.len();
            let outer = tree.scopes[at].outer;
            let around = outer.map(|o| (self.placed[o as usize], tree.scopes[o as usize].function));
            let scope = &mut tree.scopes[at];
            let depth = around.map_or(0, |(o, _)| o.depth + 1);
            if !is_function(scope.kind) {
                scope.function = around.expect("a text's own scope is a function's").1;
            }
            self.placed.push(Placed {
                depth,
                dynamic: if scope.dynamic {
                    Some(depth)
                } else {
                    around.and_then(|(o, _)| o.dynamic)
                },
            });
        }
        while let Some(of) = self.uses.get(self.settled).copied() {
            if work.is_done() {
                return false;
            }
            work.charge(1);
            self.settled += 1;
            self.place(tree, of);
        }
        while let Some(binding) = tree.bindings.get_mut(self.bound) {
            if work.is_done() {
                return false;
            }
            work.charge(1);
            self.bound += 1;
            binding.captured |= tree.scopes[binding.scope as usize].observed;
        }
        true
    }

    fn place(&self, tree: &mut Tree, of: Use) {
        if of.kind == UseKind::Var {
            return;
        }
        let Node::Identifier { name, meaning } = tree.node(of.node) else {
            unreachable!("only identifiers name");
        };
        let dynamic = self.placed[of.scope as usize].dynamic;
        // No object of a `with` has a name that no identifier has.
        let asks = !matches!(
            name,
            Name::THIS | Name::NEW_TARGET | Name::CALLEE | Name::HOME
        );
        match meaning {
            Meaning::Binding(binding) => {
                let scope = tree.bindings[binding as usize].scope;
                let function = tree.scopes[of.scope as usize].function;
                let home = &tree.scopes[scope as usize];
                let captured = home.function != function;
                let switch = home.kind == ScopeKind::Switch;
                let bound = &mut tree.bindings[binding as usize];
                bound.captured |= captured;
                let before = of.place < bound.ready;
                bound.early |= of.kind == UseKind::Named
                    && match bound.declared {
                        Declared::Parameter => before,
                        declared => declared.is_late() && (captured || switch || before),
                    };
                // The variables that an `eval` declares come before the name of a function expression.
                let depth = self.placed[scope as usize].depth;
                let is_itself = tree.bindings[binding as usize].declared == Declared::Itself;
                if asks && dynamic.is_some_and(|d| d > depth || is_itself && d == depth) {
                    set_meaning(tree, of.node, Meaning::AskedBinding(binding));
                }
            }
            Meaning::Free if asks && dynamic.is_some() => {
                set_meaning(tree, of.node, Meaning::AskedFree);
            }
            _ => {}
        }
    }
}

fn set_meaning(tree: &mut Tree, at: At, to: Meaning) {
    match &mut tree.nodes[at as usize] {
        Node::Identifier { meaning, .. } => *meaning = to,
        node => unreachable!("{node:?} names nothing"),
    }
}
