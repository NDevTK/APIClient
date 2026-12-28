//! What is said of the place under the pointer: where the link there leads, and the words of `title` (HTML §3.2.6.1 The title attribute). The
//! browser shows the one at the edge of the page and the other beside the pointer.
//!
//! Residual. Not covered: what a control says without a title, as why a form does not take it or which file was chosen. The next diff builds:
//! those words, with the validation messages. Absence shows as: a required field that says nothing while the pointer rests on it.

use crate::context_menu::{link, resolved};
use crate::state::States;
use crate::visit::{Happened, happened};
use renderer_dom::name::Space;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, attributes, shadow};
use renderer_heap::{Mem, Ref};
use renderer_js::machine::Step;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The words of the nearest element around that has some: Blink's HitTestResult::Title. An SVG element has them in a `title` in it.
fn title(store: &Store, mem: &Mem, at: Ref<Node>) -> Option<String> {
    let of = |r: &Ref<Node>| {
        let own = mem.get(*r);
        if !own.is_a(Kind::Element) {
            return None;
        }
        if own.name().space() == Space::Svg {
            let name = QName::svg(Name::TITLE);
            let words = node::children(mem, *r).find(|kid| mem.get(*kid).name() == name);
            return words.map(|words| States { store, mem }.descendant_text(words));
        }
        let title = attributes::get(mem, *r, QName::plain(store.name("title")))?;
        Some(text::whole(store, mem, title).to_string())
    };
    let around = std::iter::successors(Some(at), |r| shadow::flat_parent(store, mem, *r));
    { around }.find_map(|r| of(&r))
}

fn under(s: &mut Step<'_, '_>, at: Option<Ref<Node>>) -> (String, String) {
    let Some(at) = at else {
        return Default::default();
    };
    let store = s.interpreter.store;
    let to = link(s, at).and_then(|href| resolved(s, href));
    let link = to.map(|to| text::whole(store, s.mem, to).to_string());
    let title = title(store, s.mem, at);
    (link.unwrap_or_default(), title.unwrap_or_default())
}

/// The pointer went from one element to another, or from none or to none. Who runs the page hears of it where that says something else, and
/// always where it left what the page took away.
pub fn goes(s: &mut Step<'_, '_>, from: Option<Ref<Node>>, to: Option<Ref<Node>>) {
    let is_gone = from.is_some_and(|from| !node::is_connected(s.mem, from));
    let (was, is) = (under(s, from), under(s, to));
    if is_gone || was != is {
        let (link, title) = is;
        happened(s.interpreter, s.mem, || Happened::Under { link, title });
    }
}
