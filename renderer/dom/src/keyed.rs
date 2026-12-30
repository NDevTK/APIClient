//! The elements of a document that have a key by which a selector asks for them: a tag, an id, a class or an attribute's name. A script that
//! asks for one key again and again while the tree stays as it is walks it for the first two times, and then has them here. The same of what
//! else a script asks a whole document for.
//!
//! What was asked for is a fact of the path, so that each path that is made again walks as often as before.

use crate::node::{Changes, Node};
use renderer_heap::{Cells, List, Mem, Ref, record};

record! {
    /// One key of a document, and the next.
    pub struct Keyed = 186 {
        /// Whether `nodes` has all of them.
        is_whole: u16,
        /// `Changes::of_tree` as it was asked for: at another number it says nothing.
        tree: u32,
        key: u64,
        /// By their numbers, in tree order. All of them are in the document while its tree is that.
        nodes: List<u64>,
        next: Ref<Keyed>,
    }
}

/// How often a key was asked for since the tree changed.
pub enum Asked {
    Never,
    Once,
    /// More often, and these have it.
    Again(Cells<u64>),
}

/// A document remembers so many keys: a page that goes by more in turns walks for each.
const MOST: usize = 8;

fn all(mem: &Mem, document: Ref<Node>) -> impl Iterator<Item = Ref<Keyed>> + '_ {
    let tree = Changes::of_tree(mem, document);
    let next = move |r: Ref<Keyed>| r.some().filter(|r| mem.get(*r).tree == tree);
    let first = next(Changes::keyed(mem, document));
    std::iter::successors(first, move |r| next(mem.get(*r).next))
}

/// Notes that a script asks for the elements of a key.
pub fn ask(mem: &mut Mem, document: Ref<Node>, key: u64) -> Asked {
    let known: Vec<Ref<Keyed>> = all(mem, document).collect();
    if let Some(own) = known.iter().map(|r| mem.get(*r)).find(|own| own.key == key) {
        return match own.is_whole != 0 {
            true => Asked::Again(*own.nodes),
            false => Asked::Once,
        };
    }
    if known.len() >= MOST {
        mem.edit(known[MOST - 2]).next = Ref::NONE;
    }
    let tree = Changes::of_tree(mem, document);
    let (r, new) = mem.make::<Keyed>(0);
    (new.tree, new.key) = (tree, key);
    new.next = known.first().copied().unwrap_or(Ref::NONE);
    Changes::set_keyed(mem, document, r);
    Asked::Never
}

/// These are all the elements that have it, of a key that was asked for once.
pub fn keep(mem: &mut Mem, document: Ref<Node>, key: u64, nodes: impl IntoIterator<Item = u64>) {
    let own = all(mem, document).find(|r| mem.get(*r).key == key);
    let Some(own) = own else {
        debug_assert!(false, "the tree changed within a query");
        return;
    };
    let nodes = List::default().extend(mem, nodes);
    let own = mem.edit(own);
    (own.nodes, own.is_whole) = (nodes, 1);
}

/// The key of the elements that may have a sheet, which is no selector's: those have their sort in the higher half.
pub const OWNERS: u64 = u64::MAX;

/// Those of a key as `ask` has them, which are found in one go where they are not there.
pub fn listed(
    mem: &mut Mem,
    document: Ref<Node>,
    key: u64,
    find: impl FnOnce(&Mem) -> Vec<Ref<Node>>,
) -> Vec<Ref<Node>> {
    if let Asked::Again(nodes) = ask(mem, document, key) {
        let all = (0..nodes.len()).filter_map(|at| nodes.get(mem, at));
        return all.map(Ref::of_number).collect();
    }
    let all = find(mem);
    keep(mem, document, key, all.iter().map(|r| r.number()));
    all
}

/// Those that `ask` gave, if it did.
pub fn kept(mem: &Mem, document: Ref<Node>, key: u64) -> Option<Cells<u64>> {
    let own = all(mem, document).map(|r| mem.get(r));
    let mut own = own.filter(|own| own.key == key && own.is_whole != 0);
    own.next().map(|own| *own.nodes)
}
