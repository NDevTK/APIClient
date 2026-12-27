//! The elements of SVG as who draws or measures them reads them.

use renderer_css::style::Style;
use renderer_dom::node::{self, Kind, Node};
use renderer_dom::{QName, Space, Tree as _, attributes};
use renderer_heap::Ref;
use renderer_js::text;
use renderer_layout::drawing;
use renderer_layout::place::Laid;
use std::sync::Arc;

/// The drawing of an element as a reader has it.
#[derive(Clone, Copy)]
pub struct Tree<'a> {
    pub laid: Laid<'a>,
}

impl Tree<'_> {
    pub fn attribute(&self, element: Ref<Node>, name: &str) -> Option<String> {
        let local = self.laid.store.name(name);
        let get = |name| attributes::get(self.laid.mem, element, name);
        // SVG 2 §16.1.5 Deprecated XLink URL reference attributes.
        let old = |name| (name == "href").then(|| get(QName::new(Space::XLink, local)));
        let (store, mem) = (self.laid.store, self.laid.mem);
        let value = attributes::animated(store, mem, element, local)
            .or_else(|| get(QName::plain(local)))
            .or_else(|| old(name).flatten())?;
        Some(text::whole(store, mem, value).to_string())
    }

    /// The local name of an element of SVG, or none of another node.
    pub fn tag(&self, r: Ref<Node>) -> Option<String> {
        drawing::tag(self.laid.store, self.laid.mem, r)
    }

    /// Whether a node is an element that is rendered, unless its style says otherwise: where it is, or as the one that a `use` names.
    pub fn is_seen(&self, r: Ref<Node>, is_named: bool) -> bool {
        let Laid { store, mem, .. } = self.laid;
        match is_named {
            true => drawing::may_be_seen(store, mem, r),
            false => drawing::is_seen(store, mem, r),
        }
    }

    pub fn style(&self, element: Ref<Node>) -> Arc<Style> {
        (self.laid.style)(element)
    }

    pub fn children(&self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + '_ {
        node::children(self.laid.mem, r)
    }

    /// The nodes around one, from the nearest on, and itself first.
    pub fn above(&self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + '_ {
        let up = |r: &Ref<Node>| self.laid.mem.get(*r).parent().some();
        std::iter::successors(Some(r), up)
    }

    pub fn next(&self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.laid.mem.get(r).next().some()
    }

    /// The element of a file that an address names, whose root is that where it has no fragment.
    pub fn in_file(&self, file: Ref<Node>, address: &str) -> Option<Ref<Node>> {
        match address.split_once('#') {
            Some((_, id)) if !id.is_empty() => self.named(file, &format!("#{id}")),
            _ => self.children(file).find(|r| self.tag(*r).is_some()),
        }
    }

    /// The element that a reference in the document of another one names: SVG 2 §16.1.
    pub fn named(&self, from: Ref<Node>, address: &str) -> Option<Ref<Node>> {
        let mem = self.laid.mem;
        let id = address.strip_prefix('#').filter(|id| !id.is_empty())?;
        let root = std::iter::successors(Some(from), |r| mem.get(*r).parent().some()).last()?;
        let next = |at: &Ref<Node>| node::after(mem, root, *at).map(|next| next.0);
        let mut all = std::iter::successors(Some(root), next);
        all.find(|r| {
            mem.get(*r).is_a(Kind::Element) && self.attribute(*r, "id").as_deref() == Some(id)
        })
    }
}
