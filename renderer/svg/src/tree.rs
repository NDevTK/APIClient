//! The elements of SVG as who draws or measures them reads them.

use renderer_css::style::Style;
use renderer_dom::node::{self, Kind, Node};
use renderer_dom::{QName, Space, Tree as _, attributes};
use renderer_heap::Ref;
use renderer_js::text;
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
        let value = get(QName::plain(local)).or_else(|| old(name).flatten())?;
        Some(text::whole(self.laid.store, self.laid.mem, value).to_string())
    }

    /// The local name of an element of SVG, or none of another node.
    pub fn tag(&self, r: Ref<Node>) -> Option<String> {
        let of = self.laid.mem.get(r);
        let is_svg = of.is_a(Kind::Element) && of.name().space() == Space::Svg;
        is_svg.then(|| self.laid.store.text(of.name().local()).to_string())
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

/// Elements that are painted where something names them and not where they are.
pub const UNSEEN: [&str; 18] = [
    "clipPath",
    "defs",
    "desc",
    "filter",
    "linearGradient",
    "marker",
    "mask",
    "metadata",
    "pattern",
    "radialGradient",
    "script",
    "stop",
    "style",
    "symbol",
    "title",
    "view",
    "animate",
    "set",
];
