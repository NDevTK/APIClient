//! What all functions of a tree agree on before the code of one is made: which bindings live in an environment.

use renderer_base::Work;
use renderer_content::source::Plan;
use renderer_content::tree::{At, Declared, List, Node, Tree};

/// Cells an environment can have beside its head and its outer one.
const ENVIRONMENT: u8 = 30;

/// A plan that is made.
#[derive(Default)]
pub struct Planner {
    plan: Plan,
}

impl Planner {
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
        while let Some(binding) = tree.bindings.get(plan.homes.len()) {
            if work.is_done() {
                return Ok(None);
            }
            work.charge(1);
            // A script's own declarations are seen by every function of it and by other scripts, so they live in its
            // environment whoever uses them.
            let own = binding.scope == 0 && binding.declared != Declared::This;
            if !binding.captured && !own {
                plan.homes.push(None);
                continue;
            }
            let size = &mut plan.sizes[binding.scope as usize];
            if *size == ENVIRONMENT {
                return Err((
                    binding.ready,
                    "a scope with more bindings used by inner functions than one environment holds: split it",
                ));
            }
            plan.homes.push(Some(*size));
            *size += 1;
        }
        Ok(Some(std::mem::take(plan)))
    }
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
