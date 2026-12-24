//! What Chrome 159.0.8154.112 says of elements in small documents: the cascade, inheritance, custom properties, attributes, and what a
//! value is by others of the element.

#[path = "common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::media::Machine;
use renderer_css::pseudo::Element;
use renderer_css::resolved::Resolved;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::rules::{Rules, Used};
use renderer_css::scopes::Scopes;
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use renderer_dom::{Attributes, QName, node};
use renderer_js::text;
use std::sync::Arc;
use std::task::Poll;

/// Behind `= ` a document in a line, with its sheet in a `style` element, and below it a line for each property of the element with the id
/// `e`, or with `::` of its pseudo-element: the name and the value.
#[test]
fn elements_are_as_in_chrome() {
    let mut wrong = Vec::new();
    let all = format!("\n{}", include_str!("chrome/elements.txt"));
    for case in all.split("\n= ").skip(1) {
        let (html, lines) = case.split_once('\n').expect("a case has lines");
        let css = html
            .split_once("<style>")
            .and_then(|(_, css)| css.split_once("</style>"));
        let css = css.map_or("", |(css, _)| css);
        let page = Page::parse(html);
        let mut reader = Reader::new(page.quirks());
        let read = reader.step(css.as_bytes(), &page.store, &mut Work::new(u32::MAX));
        let Poll::Ready(sheet) = read else {
            unreachable!("it rests with work left");
        };
        let used = |origin, sheet| Used {
            origin,
            sheet,
            base: None,
        };
        let sheets = vec![
            used(
                Origin::Browser,
                renderer_css::browser_sheet::read(&page.store),
            ),
            used(Origin::Author, Arc::new(sheet)),
        ];
        let rules = Scopes::new(Arc::new(Rules::new(sheets, &Machine::default())));
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let mem = &page.world.mem;
        let id = QName::plain(page.store.name("id"));
        let is = |r: &_| {
            let value = Attributes::find(mem, node::attributes(mem, *r), id);
            value.is_some_and(|v| text::whole(&page.store, mem, v).to_string() == "e")
        };
        let element = page
            .elements()
            .into_iter()
            .find(is)
            .expect("an element with the id");
        for piece in [1, u32::MAX] {
            let environment = Environment::default();
            let mut resolver = Resolver::new(&page.heap, &page.store);
            let mut maker = Maker::new(&page.store, rules.document(), environment);
            let style = loop {
                let step = resolver.style(&mut maker, &rules, of, element, &mut Work::new(piece));
                if let Poll::Ready(style) = step {
                    break style;
                }
            };
            for line in lines.lines() {
                let (name, chrome) = line.split_once(": ").expect("a line has two parts");
                let (pseudo, name) = match name.strip_prefix("::").and_then(|n| n.split_once(' ')) {
                    Some((pseudo, name)) => (Element::named(pseudo, false), name),
                    None => (None, name),
                };
                let style = match pseudo {
                    Some(pseudo) => resolver.pseudo(&mut maker, &rules, of, element, (pseudo, 0)),
                    None => style.clone(),
                };
                let resolved = Resolved {
                    store: &page.store,
                    style: &style,
                    registered: &rules.document().registered,
                    is_item: false,
                    has_box: false,
                    used: None,
                    in_lines: false,
                };
                let ours = String::from_utf16_lossy(&resolved.text(name));
                if ours != chrome {
                    wrong.push(format!(
                        "{html}\n  {name}\n  Chrome {chrome}\n  ours   {ours}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
