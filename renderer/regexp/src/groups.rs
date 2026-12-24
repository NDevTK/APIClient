//! Which capturing groups may take no part in a match (ECMAScript §22.2.2.1 Notation: a group that has not is undefined), and
//! where in the tree a group stands.

use crate::syntax::Syntax;
use crate::tree::{Kind, Link};
use std::collections::BTreeSet;

pub(crate) struct Groups {
    /// Those that a match may leave out, by number.
    pub optional: Vec<u32>,
    /// The nodes around the group that was asked for, and itself. Empty where no match of the pattern has it.
    pub around: BTreeSet<Link>,
}

impl Groups {
    /// Looks at each node once. What stands inside a look that must not match never takes part.
    pub fn of(syntax: &Syntax, wanted: Option<u32>) -> Groups {
        let tree = &syntax.tree;
        let forks = |alternatives: Link| tree.at(alternatives).next != Link::NONE;
        // Each with the place in `seen` of the node around it.
        let mut seen: Vec<(Link, Option<usize>)> = Vec::new();
        let mut open = vec![(syntax.alternatives, None, forks(syntax.alternatives))];
        let mut groups = Groups {
            optional: Vec::new(),
            around: BTreeSet::new(),
        };
        while let Some((at, parent, optional)) = open.pop() {
            if at == Link::NONE {
                continue;
            }
            let node = tree.at(at);
            let own = Some(seen.len());
            seen.push((at, parent));
            open.push((node.next, parent, optional));
            match node.kind {
                Kind::Alternative { terms } => open.push((terms, own, optional)),
                Kind::Group {
                    number,
                    alternatives,
                } => {
                    if let Some(number) = number.filter(|_| optional) {
                        groups.optional.push(number);
                    }
                    if number.is_some() && number == wanted {
                        let mut around = own;
                        while let Some(place) = around {
                            groups.around.insert(seen[place].0);
                            around = seen[place].1;
                        }
                    }
                    open.push((alternatives, own, optional || forks(alternatives)));
                }
                Kind::Look {
                    inverted: false,
                    alternatives,
                    ..
                } => open.push((alternatives, own, optional || forks(alternatives))),
                Kind::Repeat { of, min, max, .. } if max > 0 => {
                    open.push((of, own, optional || min == 0));
                }
                _ => {}
            }
        }
        groups.optional.sort_unstable();
        groups
    }
}
