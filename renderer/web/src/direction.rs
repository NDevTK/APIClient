//! HTML §3.2.6.4 The dir attribute: the directionality of an element, and what its text says of it.
//!
//! Residual. Not covered: a text of which something is unknown, whose example says the direction. The next diff builds: the question which
//! strong character comes first, asked of the unknown's domain. Absence shows as: a page of which only one direction is looked at where a
//! text that it was sent could turn it.

use crate::state::States;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::Ref;
use renderer_js::object::Class;
use renderer_js::text;

/// What was found of a direction: whether it is `rtl`, or that it is the one of a host.
enum Found {
    Is(bool),
    Of(Ref<Node>),
}

/// The state of a `dir` attribute.
#[derive(PartialEq, Eq)]
enum Says {
    Is(bool),
    Auto,
    Nothing,
}

/// The first strong direction in a text.
fn first(units: impl IntoIterator<Item = u16>) -> Option<bool> {
    let all = char::decode_utf16(units);
    all.filter_map(Result::ok)
        .find_map(|c| unicode::bidi::strong(c.into()))
}

impl States<'_> {
    /// "The directionality": whether it is `rtl`.
    pub fn goes_left(self, r: Ref<Node>) -> bool {
        let mut at = r;
        loop {
            let found = match self.says(at) {
                Says::Is(is_rtl) => return is_rtl,
                Says::Auto => self.auto_of(at),
                Says::Nothing if self.is_one(at, &["bdi"]) => self.auto_of(at),
                Says::Nothing if self.is_input(at, &["tel"]) => return false,
                Says::Nothing => {
                    // "Parent directionality".
                    let parent = self.mem.get(at).parent().some();
                    let host = |r: Ref<Node>| match self.mem.get(r).is(Class::ShadowRoot) {
                        true => self.mem.get(r).host(),
                        false => r,
                    };
                    let parent = parent.map(host);
                    match parent.filter(|r| self.mem.get(*r).is_a(Kind::Element)) {
                        Some(parent) => Some(Found::Of(parent)),
                        None => return false,
                    }
                }
            };
            match found {
                Some(Found::Of(other)) => at = other,
                Some(Found::Is(is_rtl)) => return is_rtl,
                None => return false,
            }
        }
    }

    fn says(self, r: Ref<Node>) -> Says {
        if !self.mem.get(r).name().is_html() {
            return Says::Nothing;
        }
        match self.keyword(r, "dir").as_str() {
            "rtl" => Says::Is(true),
            "ltr" => Says::Is(false),
            "auto" => Says::Auto,
            _ => Says::Nothing,
        }
    }

    /// "Auto directionality".
    fn auto_of(self, r: Ref<Node>) -> Option<Found> {
        const WRITTEN: [&str; 10] = [
            "hidden", "text", "search", "tel", "url", "email", "password", "submit", "reset",
            "button",
        ];
        if self.is_one(r, &["textarea"]) || self.is_input(r, &WRITTEN) {
            let value = match self.is_one(r, &["textarea"]) {
                true => self.area_value(r),
                false => self.input_value(r),
            };
            let is_rtl = first(value.encode_utf16()).unwrap_or(false);
            return (!value.is_empty()).then_some(Found::Is(is_rtl));
        }
        let is_slot = shadow::is_slot(self.mem.get(r)) && shadow::tree_of(self.mem, r).is_some();
        let shown = is_slot.then(|| shadow::assigned(self.store, self.mem, r));
        match shown.filter(|all| !all.is_empty()) {
            Some(shown) => shown.into_iter().find_map(|r| self.contained(r, true)),
            None => self.contained(r, false),
        }
    }

    /// Whether what is in the element says nothing of what is around it.
    fn is_apart(self, r: Ref<Node>) -> bool {
        self.mem.get(r).is_a(Kind::Element)
            && (self.is_one(r, &["bdi", "script", "style", "textarea"])
                || self.says(r) != Says::Nothing)
    }

    /// "Contained text auto directionality" of an element, or the direction of a text.
    fn contained(self, root: Ref<Node>, is_shown: bool) -> Option<Found> {
        if is_shown && self.is_apart(root) {
            return None;
        }
        let mut at = Some(root);
        while let Some(r) = at {
            let node = self.mem.get(r);
            if matches!(node.kind(), Kind::Text | Kind::CDataSection) {
                let units = text::units(self.store, self.mem, node.data());
                if let Some(is_rtl) = first(units) {
                    return Some(Found::Is(is_rtl));
                }
            }
            let is_apart = r != root && self.is_apart(r);
            if r != root
                && !is_apart
                && shadow::is_slot(node)
                && let Some(tree) = shadow::tree_of(self.mem, r)
            {
                return Some(Found::Of(self.mem.get(tree).host()));
            }
            let next = match is_apart {
                true => node::behind(self.mem, root, r),
                false => node::after(self.mem, root, r),
            };
            at = next.map(|found| found.0);
        }
        None
    }
}
