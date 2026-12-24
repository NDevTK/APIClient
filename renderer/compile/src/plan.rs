//! What all functions of a tree agree on before the code of one is made: which bindings live in an environment.

use renderer_base::Work;
use renderer_content::source::{Own, Plan};
use renderer_content::tree::{At, Declared, ElementKind, List, Node, ScopeKind, Tree};

/// Bindings of a function that get cells of its frame: those past them live in environments, whoever uses them, so that room
/// is left for what is being computed.
const IN_FRAME: u8 = 96;

/// A plan that is made.
#[derive(Default)]
pub struct Planner {
    plan: Plan,
    /// Beside each function, its bindings that have cells of the frame so far.
    framed: Vec<u8>,
    /// Scopes whose own cells are given out, and classes.
    opened: usize,
    classed: usize,
}

impl Planner {
    /// Whether nothing was planned yet.
    pub fn is_new(&self) -> bool {
        self.plan.writes.is_empty()
    }

    /// Goes on until the plan is whole or the work is done. An error is the place and the name of what is not built.
    pub fn step(
        &mut self,
        tree: &Tree,
        work: &mut Work,
    ) -> Result<Option<Plan>, (u32, &'static str)> {
        let plan = &mut self.plan;
        // Nodes stand behind those inside of them.
        while let Some(node) = tree.nodes.get(plan.writes.len()) {
            if work.is_done() {
                return Ok(None);
            }
            work.charge(1);
            let writes = writes(tree, &plan.writes, *node, work);
            plan.writes.push(writes);
        }
        plan.sizes.resize(tree.scopes.len(), 0);
        self.framed.resize(tree.functions.len(), 0);
        while let Some(binding) = tree.bindings.get(plan.homes.len()) {
            if work.is_done() {
                return Ok(None);
            }
            work.charge(1);
            // A script's own declarations are seen by every function of it and by other scripts, so they live in its
            // environment whoever uses them.
            let own = binding.scope == 0 && binding.declared != Declared::This;
            let framed = &mut self.framed[tree.scopes[binding.scope as usize].function as usize];
            // `arguments` of sloppy code has the parameters themselves for its elements.
            let shared = binding.declared == Declared::Parameter && {
                let scope = &tree.scopes[binding.scope as usize];
                let function = &tree.functions[scope.function as usize];
                let is_arguments =
                    |i: &u32| tree.bindings[*i as usize].declared == Declared::Arguments;
                work.charge(1);
                function.simple && !function.strict && scope.bindings.iter().any(is_arguments)
            };
            if !binding.captured && !own && !shared && *framed < IN_FRAME {
                *framed += 1;
                plan.homes.push(None);
                continue;
            }
            let home = take(&mut plan.sizes, binding.scope).ok_or((
                binding.ready,
                "a scope with more than 65,535 bindings that inner functions use",
            ))?;
            plan.homes.push(Some(home));
        }
        while let Some(scope) = tree.scopes.get(self.opened) {
            if work.is_done() {
                return Ok(None);
            }
            work.charge(1);
            let number = self.opened as u32;
            self.opened += 1;
            // What an `eval` declares in a script is the global object's, and in the text of another `eval` its function's.
            let has_object = scope.dynamic
                && !matches!(
                    scope.kind,
                    ScopeKind::Script | ScopeKind::Module | ScopeKind::Eval
                );
            if has_object {
                let place = tree.functions[scope.function as usize].from;
                let home = take(&mut plan.sizes, number).ok_or((
                    place,
                    "a scope with more than 65,535 bindings around an eval",
                ))?;
                plan.owns.insert(Own::Object(number), home);
            }
        }
        while let Some(class) = tree.classes.get(self.classed) {
            if work.is_done() {
                return Ok(None);
            }
            work.charge(1 + class.elements.len() as u64);
            let number = self.classed as u32;
            self.classed += 1;
            for (i, element) in class.elements.iter().enumerate() {
                // What a class computes once and its initializers read each time.
                let mut wants = Vec::new();
                let method = !matches!(element.kind, ElementKind::Field | ElementKind::StaticBlock);
                match tree.node(element.key) {
                    Node::PrivateName { name, .. } => {
                        wants.push(Own::Private(number, name));
                        if method && !element.is_static {
                            wants.push(Own::Method(number, i as u32));
                        }
                    }
                    Node::Computed(_) if element.kind == ElementKind::Field => {
                        wants.push(Own::Key(number, i as u32));
                    }
                    _ => {}
                }
                for own in wants {
                    if plan.owns.contains_key(&own) {
                        continue;
                    }
                    let home = take(&mut plan.sizes, class.scope)
                        .ok_or((class.from, "a class with more than 65,535 private names"))?;
                    plan.owns.insert(own, home);
                }
            }
            if let (Node::Function(function), Some(_)) =
                (tree.node(class.constructor), class.fields)
            {
                plan.fielded.insert(function);
            }
        }
        Ok(Some(std::mem::take(plan)))
    }
}

/// The next cell of a scope's environment.
fn take(sizes: &mut [u16], scope: u32) -> Option<u16> {
    let size = &mut sizes[scope as usize];
    let home = *size;
    *size = home.checked_add(1)?;
    Some(home)
}

/// Whether evaluating a node writes a binding, from `known` of the nodes before it.
fn writes(tree: &Tree, known: &[bool], node: Node, work: &mut Work) -> bool {
    let w = |at: At| known[at as usize];
    let mut any = |list: List| {
        work.charge(u64::from(list.count / 8));
        tree.items(list).iter().any(|at| w(*at))
    };
    match node {
        Node::Nothing
        | Node::Number(_)
        | Node::BigInt(_)
        | Node::Text(_)
        | Node::Undefined
        | Node::Null
        | Node::Boolean(_)
        | Node::Identifier { .. }
        | Node::ImportMeta
        | Node::Regexp(_)
        | Node::Piece { .. }
        | Node::Function(_)
        | Node::Super { .. } => false,
        Node::Group(a)
        | Node::Computed(a)
        | Node::Spread(a)
        | Node::Member { object: a, .. }
        | Node::PrivateMember { object: a, .. }
        | Node::Optional(a)
        | Node::Chain(a)
        | Node::Unary { a, .. } => w(a),
        Node::Property {
            key: a, value: b, ..
        }
        | Node::Index { object: a, key: b }
        | Node::Math { a, b, .. }
        | Node::Compare { a, b, .. }
        | Node::In { a, b }
        | Node::InstanceOf { a, b }
        | Node::Logical { a, b, .. } => w(a) || w(b),
        Node::Conditional { test, then, other } => w(test) || w(then) || w(other),
        Node::Call { callee, arguments } | Node::New { callee, arguments } => {
            w(callee) || any(arguments)
        }
        Node::Object(list) | Node::Array(list) | Node::Template(list) | Node::Comma(list) => {
            any(list)
        }
        _ => true,
    }
}
