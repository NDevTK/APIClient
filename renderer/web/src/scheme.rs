//! css-color-adjust-1 §2 Preferred Color Schemes: which of them a document says that it goes with, by its first meta element of that name,
//! and what a document in a frame has from the element that shows it.
//!
//! Residual. Not covered: a frame whose document another renderer has. The next diff builds: the same two answers in the message with the
//! size of such a frame. Absence shows as: an advertisement on a light ground in a page that is dark.

use crate::style::tokenized;
use crate::window;
use renderer_css::scheme::Schemes;
use renderer_css::style::Style;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The bits of `window::Extent`: the element that shows the document is of the dark scheme, and the document is asked for that one.
pub const AROUND: u16 = 1;
pub const ASKED: u16 = 2;

fn content(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let get = |name| attributes::get(mem, r, QName::plain(store.name(name)));
    let name = text::whole(store, mem, get("name")?).to_string();
    let is_one = name.eq_ignore_ascii_case("color-scheme");
    get("content").filter(|_| is_one)
}

/// A meta element came into the document, or an attribute of it changed there.
pub fn meta(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    if content(store, mem, r).is_some() {
        node::note_schemes(mem, mem.get(r).owner());
    }
}

/// §2.2 The color-scheme Meta Tag: HTML §4.2.5.1 "obtain a page's supported color-schemes". `prefers_dark`: what the window asks for.
pub fn of_page(store: &Store, mem: &Mem, document: Ref<Node>, prefers_dark: bool) -> Schemes {
    let none = Schemes {
        prefers_dark,
        ..Schemes::default()
    };
    if !node::has_schemes(mem, document) {
        return none;
    }
    let all = std::iter::successors(Some(document), |at| {
        Some(node::after(mem, document, *at)?.0)
    });
    let mut metas = all.filter(|r| mem.get(*r).name() == QName::html(Name::META));
    let read = |r| {
        let text = text::whole(store, mem, content(store, mem, r)?);
        tokenized(&text, |text| Schemes::read(store, text))
    };
    let named = metas.find_map(read);
    named.map_or(none, |[light, dark]| Schemes {
        light,
        dark,
        prefers_dark,
    })
}

/// StyleEngine::ResolveColorSchemeForEmbedding: the bits for the document that an element of this style shows, in a document of these.
pub fn within(style: &Style, schemes: Schemes) -> u16 {
    let is_open = style.has("color-scheme", "normal") && !schemes.light && !schemes.dark;
    let asked = if is_open {
        schemes.prefers_dark
    } else {
        style.is_dark
    };
    (u16::from(style.is_dark) * AROUND) | (u16::from(asked) * ASKED)
}

/// Whether the element is of the dark scheme that shows the document of the realm that runs.
pub fn is_around(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    window::scheme(interpreter, mem) & AROUND != 0
}
