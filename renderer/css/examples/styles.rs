//! Every longhand of every element of a page: `styles <page.html> <sheet.css> <names> [pseudo-element]`, in the form that `styles.cjs` writes Chrome's in; the
//! file `names` begins with a line of the properties to write.

#[path = "../tests/common/page.rs"]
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
use renderer_dom::{Kind, Node, Tree};
use renderer_heap::Ref;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;
use url::Url;

fn main() {
    let mut args = std::env::args().skip(1);
    let html = std::fs::read(args.next().expect("a page")).expect("a page to read");
    let css = std::fs::read_to_string(args.next().expect("a sheet")).unwrap_or_default();
    let names = std::fs::read_to_string(args.next().expect("names")).expect("a file with names");
    let names: Vec<&str> = names
        .lines()
        .next()
        .expect("a line")
        .split(' ')
        .skip(1)
        .collect();
    let pseudo = args.next();
    let page = Page::parse(&String::from_utf8_lossy(&html));
    let elements = page.elements();
    let mut reader = Reader::new(false);
    let css: Vec<u16> = css.encode_utf16().collect();
    let sheet = reader.step(&css, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = sheet else {
        panic!("it rests with work left");
    };
    let base = Url::parse("http://a.test/", None).map(Arc::new);
    let sheets = vec![
        Used {
            origin: Origin::Browser,
            sheet: renderer_css::browser_sheet::read(&page.store),
            base: None,
        },
        Used {
            origin: Origin::Author,
            sheet: Arc::new(sheet),
            base: base.clone(),
        },
    ];
    // Chrome without a window has no mouse.
    let words = ["any-hover", "any-pointer", "hover", "pointer"].map(|feature| (feature, "none"));
    let machine = Machine {
        words: words.to_vec(),
        ..Machine::default()
    };
    let rules = Arc::new(Rules::new(sheets, &machine));
    let scopes = Scopes::new(rules.clone());
    let (plain, none) = (page.plain(), Selectors::default());
    let of = page.matching(&none, &plain);
    let mem = &page.world.mem;
    let environment = Environment {
        base,
        ..Environment::default()
    };
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let mut maker = Maker::new(&page.store, &rules, environment);
    let mut texts: Vec<String> = Vec::new();
    let mut numbers: HashMap<String, usize> = HashMap::new();
    // What the parser made of a `noscript` is no element where scripts run.
    let within = |r: Ref<Node>| {
        let around =
            std::iter::successors(mem.get(r).parent().some(), |r| mem.get(*r).parent().some());
        let is =
            |r: &Ref<Node>| page.store.text(mem.get(*r).name().local()).to_string() == "noscript";
        around
            .filter(|r| mem.get(*r).is_a(Kind::Element))
            .any(|r| is(&r))
    };
    let pseudo = pseudo.map(|name| Element::named(&name, false).expect("a pseudo-element"));
    for r in elements.iter().filter(|r| !within(**r)) {
        let mut style = loop {
            if let Poll::Ready(style) =
                resolver.style(&mut maker, &scopes, of, *r, &mut Work::new(1000))
            {
                break style;
            }
        };
        if let Some(name) = pseudo {
            style = resolver.pseudo(&mut maker, &scopes, of, *r, (name, 0));
        }
        let resolved = Resolved {
            store: &page.store,
            style: &style,
            registered: &rules.registered,
            is_item: false,
            has_box: false,
            used: None,
            in_lines: false,
        };
        let text = |name: &&str| String::from_utf16_lossy(&resolved.text(name));
        let line = names.iter().map(text).collect::<Vec<_>>().join("\t");
        let number = *numbers.entry(line.clone()).or_insert_with(|| {
            texts.push(line);
            texts.len() - 1
        });
        println!("E {number} {}", page.store.text(mem.get(*r).name().local()));
    }
    for text in texts {
        println!("S {}", text.replace('\n', "\\n"));
    }
}
