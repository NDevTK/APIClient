//! What the focus reaches: `:focus-within` goes up in the flat tree, through the slot that shows an element, and a host has the focus that
//! something in its shadow tree has.

#[path = "common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::matching::Elements;
use renderer_css::media::Machine;
use renderer_css::pseudo::State;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::rules::{Rules, Used};
use renderer_css::scopes::Scopes;
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use renderer_dom::node::{self, Changes};
use renderer_dom::{Node, QName, Tree, attributes, focus, shadow};
use renderer_heap::Ref;
use renderer_js::text;
use std::sync::Arc;
use std::task::Poll;

#[test]
fn the_focus_goes_up_the_flat_tree() {
    const CSS: &[u8] =
        b":focus-within { top: 1px } :focus { left: 1px } div:focus-within > b { right: 1px }";
    let mut page = Page::parse(
        "<!doctype html><body><div><b></b><section><input><u></u></section></div><p><input></p>",
    );
    let elements = page.elements();
    let named = |page: &Page, name: &str| {
        let is = |r: &&Ref<Node>| {
            let local = page.world.mem.get(**r).name().local();
            page.store.text(local).to_string() == name
        };
        *elements.iter().find(is).expect("it is in the page")
    };
    let [host, shown, other] = ["section", "input", "u"].map(|name| named(&page, name));
    // The host shows its first child in a slot that lies in an element of its shadow tree, which has an input of its own.
    let document = page.document;
    let (store, mem) = (&page.store, &mut page.world.mem);
    let root = node::shadow_root(mem, host, 0);
    let mut new = |name: &str| {
        let name = QName::html(store.name(name));
        node::element(store, mem, document, name, Ref::NONE, 0)
    };
    let [around, slot, inner] = ["div", "slot", "input"].map(&mut new);
    let [name, slotted] = ["name", "slot"].map(|name| QName::plain(store.name(name)));
    let value = text::of_str(mem, "s");
    attributes::set(store, mem, slot, name, value);
    attributes::set(store, mem, shown, slotted, value);
    node::insert(mem, around, slot, Ref::NONE);
    node::insert(mem, root, around, Ref::NONE);
    node::insert(mem, root, inner, Ref::NONE);
    shadow::enters(store, mem, slot);

    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Arc::new(Rules::new(sheets, &Machine::default()));
    let mut scopes = Scopes::new(rules.clone());
    // The shadow tree has the same sheet.
    let none = Arc::new(Rules::new(Vec::new(), &Machine::default()));
    scopes.put(root, &none, &rules);
    let mut maker = Maker::new(&page.store, &rules, Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let mut all = elements.clone();
    all.extend([around, slot, inner]);
    let mut seen = Changes::count(&page.world.mem, document);
    let last = elements[elements.len() - 1];
    let mut within = Vec::new();
    for new in [shown, inner, last, shown, other, Ref::NONE, inner] {
        focus::set(&mut page.world.mem, document, new, false);
        let changed = Changes::since(&page.world.mem, document, seen);
        seen = Changes::count(&page.world.mem, document);
        resolver.changed(changed);
        let (none, plain) = (Selectors::default(), page.plain());
        let of = page.matching(&none, &plain);
        let mut fresh = Resolver::new(&page.heap, &page.store);
        for r in &all {
            let mut style = |resolver: &mut Resolver| {
                let work = &mut Work::new(u32::MAX);
                match resolver.style(&mut maker, &scopes, of, *r, work) {
                    Poll::Ready(style) => style,
                    Poll::Pending => unreachable!("it rests with work left"),
                }
            };
            let (ours, theirs) = (style(&mut resolver), style(&mut fresh));
            let name = page.world.mem.get(*r).name().local();
            let name = page.store.text(name).to_string();
            assert!(ours.is(&theirs), "{name}, change {}", within.len());
        }
        within.push([around, slot, host].map(|r| plain.is(r, State::FocusWithin)));
    }
    assert_eq!(within[0], [true; 3], "the slot shows what has the focus");
    assert_eq!(within[1], [false, false, true]);
    assert_eq!(within[2], [false; 3]);
}

/// What has the focus goes to another place, which takes it from there: nothing around either place is in this state any more.
#[test]
fn the_focus_leaves_with_what_had_it() {
    for (css, is_late) in [
        (":focus-within { top: 1px }", false),
        (":focus-within { top: 1px }", true),
        ("section:focus-within { top: 1px }", false),
        ("section:focus-within { top: 1px }", true),
    ] {
        let mut page = Page::parse(
            "<!doctype html><body><section><p></p><section><section><input></section></section></section>",
        );
        let read = Reader::new(false).step(css.as_bytes(), &page.store, &mut Work::new(u32::MAX));
        let Poll::Ready(sheet) = read else {
            unreachable!("it rests with work left");
        };
        let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
        let rules = Arc::new(Rules::new(sheets, &Machine::default()));
        let scopes = Scopes::new(rules.clone());
        let mut maker = Maker::new(&page.store, &rules, Environment::default());
        let mut resolver = Resolver::new(&page.heap, &page.store);
        let (elements, document) = (page.elements(), page.document);
        let (around, input) = (elements[3], elements[elements.len() - 1]);
        let mut seen = 0;
        for turn in 0..3 {
            let mem = &mut page.world.mem;
            match turn {
                0 => {}
                1 => focus::set(mem, document, input, false),
                _ => {
                    node::remove(mem, input);
                    if is_late {
                        node::insert(mem, around, input, Ref::NONE);
                        focus::set(mem, document, Ref::NONE, false);
                    } else {
                        focus::set(mem, document, Ref::NONE, false);
                        node::insert(mem, around, input, Ref::NONE);
                    }
                }
            }
            resolver.changed(Changes::since(&page.world.mem, document, seen));
            seen = Changes::count(&page.world.mem, document);
            let (none, plain) = (Selectors::default(), page.plain());
            let of = page.matching(&none, &plain);
            let mut fresh = Resolver::new(&page.heap, &page.store);
            for (i, r) in elements.iter().enumerate() {
                let mut style = |resolver: &mut Resolver| {
                    let work = &mut Work::new(u32::MAX);
                    match resolver.style(&mut maker, &scopes, of, *r, work) {
                        Poll::Ready(style) => style,
                        Poll::Pending => unreachable!("it rests with work left"),
                    }
                };
                let (ours, theirs) = (style(&mut resolver), style(&mut fresh));
                assert!(ours.is(&theirs), "{css}, {is_late}, turn {turn}, {i}");
            }
        }
    }
}
