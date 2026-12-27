//! DOM §4.2.4 `getElementById` for who asks a tree more than once without a change between: Blink's TreeScope has such a map.

use crate::node::{self, Kind, Node, Tree};
use crate::{QName, attributes};
use renderer_base::Text;
use renderer_heap::{Mem, Ref};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::collections::HashMap;
use std::sync::Arc;

/// The first element of each id in the trees that were asked, as long as none of them changes.
#[derive(Clone, Default)]
pub struct Ids(HashMap<Ref<Node>, Arc<HashMap<Text, Ref<Node>>>>);

impl Ids {
    /// The one in the tree that `near` is in.
    pub fn find(
        &mut self,
        store: &Store,
        mem: &Mem,
        near: Ref<Node>,
        id: &str,
    ) -> Option<Ref<Node>> {
        let up = |r: &Ref<Node>| mem.get(*r).parent().some();
        let root = std::iter::successors(Some(near), up).last()?;
        let made = || Arc::new(all_in(store, mem, root));
        let all = self.0.entry(root).or_insert_with(made);
        all.get(&Text::from(id)).copied().filter(|_| !id.is_empty())
    }

    /// The one that a reference to the same document names: SVG 2 §16.1.
    pub fn by_href(
        &mut self,
        store: &Store,
        mem: &Mem,
        near: Ref<Node>,
        address: &str,
    ) -> Option<Ref<Node>> {
        self.find(store, mem, near, address.strip_prefix('#')?)
    }

    /// What it knows of one tree alone.
    pub fn of(&self, root: Ref<Node>) -> Ids {
        let own = self.0.get(&root).map(|all| (root, all.clone()));
        Ids(own.into_iter().collect())
    }
}

fn all_in(store: &Store, mem: &Mem, root: Ref<Node>) -> HashMap<Text, Ref<Node>> {
    let mut all = HashMap::new();
    let next = |at: &Ref<Node>| node::after(mem, root, *at).map(|next| next.0);
    for r in std::iter::successors(Some(root), next) {
        if mem.get(r).is_a(Kind::Element)
            && let Some(id) = attributes::get(mem, r, QName::plain(Name::ID))
        {
            all.entry(text::whole(store, mem, id)).or_insert(r);
        }
    }
    all
}
