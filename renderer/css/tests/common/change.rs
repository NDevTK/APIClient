//! Changes of a small document that are the same at each run.

use super::page::Page;
use super::random::Random;
use renderer_dom::{Kind, Node, QName, Tree, attributes, focus, node, pointed};
use renderer_heap::Mem;
use renderer_heap::Ref;
use renderer_js::store::Store;
use renderer_js::text;

const TAGS: [&str; 9] = [
    "div", "p", "span", "li", "ul", "input", "fieldset", "bdi", "legend",
];

/// The document before all changes.
pub fn html() -> String {
    let mut row = String::new();
    for i in 0..12 {
        row += &format!(
            "<div class='{}'><p class=b>x<span class=c>y</span></p><ul><li class=a><li><li id=x{i}><b class=b></b></ul>\
             <fieldset><legend><input></legend><input><span class='a b'></span></fieldset></div>",
            ["a", "b", "c d", ""][i % 4]
        );
    }
    format!("<!doctype html><body>{row}")
}

/// One leaves its place, and the focus with it where that is in it: HTML §6.6.4 "focus fixup". The pointer is over nothing where it was in it.
fn goes(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if pointed::is_around(store, mem, r, pointed::over(mem, document)) {
        pointed::set_over(store, mem, document, None);
    }
    let has_focus = focus::leaves_with(mem, r);
    node::remove(mem, r);
    if has_focus {
        focus::set(mem, document, Ref::NONE, false);
    }
}

/// Changes one thing, and says what. `outside`: elements that were taken out.
pub fn change(page: &mut Page, random: &mut Random, outside: &mut Vec<Ref<Node>>) -> String {
    let elements = page.elements();
    let r = match random.below(8) {
        0 => elements[random.below(3)],
        _ => random.of(&elements),
    };
    let (store, mem) = (&page.store, &mut page.world.mem);
    let within = |mem: &renderer_heap::Mem, r: Ref<Node>, other: Ref<Node>| {
        std::iter::successors(Some(other), |r| mem.get(*r).parent().some()).any(|at| at == r)
    };
    match random.below(14) {
        0..=5 => {
            let (name, values): (&str, &[&str]) = random.of(&[
                ("class", &["a", "b", "c", "a b", "b c", "a b c", ""][..]),
                ("class", &["a", "b", "c", "a b", "b c", "a b c", ""][..]),
                ("id", &["x", "y", "z"][..]),
                ("data-k", &["v", "w"][..]),
                ("lang", &["en", "de"][..]),
                ("dir", &["rtl", "ltr"][..]),
                ("disabled", &[""][..]),
                ("title", &["t", "u"][..]),
                ("style", &["top: 1px", "font-size: 2em", "--v1: 7"][..]),
                (
                    "style",
                    &["color: red", "opacity: 0.5; color: blue", ""][..],
                ),
            ]);
            let value = text::of_str(mem, random.of(values));
            let name = QName::plain(store.name(name));
            if random.below(4) == 0 {
                attributes::remove(mem, r, name);
                "an attribute goes".into()
            } else {
                attributes::set(store, mem, r, name, value);
                "an attribute".into()
            }
        }
        6..=7 => {
            // One goes in, be it new, from elsewhere, or one that was taken out.
            let root = elements[0];
            let new = match random.below(3) {
                0 => outside.pop(),
                1 => Some(random.of(&elements)),
                _ => None,
            };
            let new = new.filter(|new| !within(mem, *new, r) && *new != root);
            let new = new.unwrap_or_else(|| {
                let document = mem.get(root).owner();
                let name = QName::html(store.name(random.of(&TAGS)));
                node::element(store, mem, document, name, Ref::NONE, 0)
            });
            if mem.get(new).parent().some().is_some() {
                goes(store, mem, new);
            }
            let kids: Vec<_> = node::children(mem, r).collect();
            let before = match random.below(kids.len() + 1) {
                at if at < kids.len() => kids[at],
                _ => Ref::NONE,
            };
            node::insert(mem, r, new, before);
            "one goes in".into()
        }
        8..=9 if !elements[..3].contains(&r) => {
            goes(store, mem, r);
            outside.push(r);
            "one goes out".into()
        }
        12 => {
            let document = mem.get(r).owner();
            focus::set(
                mem,
                document,
                if random.below(4) == 0 { Ref::NONE } else { r },
                false,
            );
            "the focus".into()
        }
        13 => {
            let document = mem.get(r).owner();
            let over = (random.below(4) != 0).then_some(r);
            pointed::set_over(store, mem, document, over);
            "the pointer".into()
        }
        _ => {
            if let Some(text) = mem.get(r).first().some()
                && mem.get(text).is_a(Kind::Text)
            {
                let new = text::of_str(mem, "other");
                node::set_data(mem, text, new);
                node::remove(mem, text);
            }
            "a text".into()
        }
    }
}
