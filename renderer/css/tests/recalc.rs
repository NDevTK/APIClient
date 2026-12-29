//! Styles that followed changes of a tree are those that the tree has when all are made anew.

#[path = "common/change.rs"]
mod change;
#[path = "common/page.rs"]
mod page;
#[path = "common/random.rs"]
mod random;

use change::change;
use page::Page;
use random::Random;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::media::Machine;
use renderer_css::pseudo::Element;
use renderer_css::resolver::{Maker, Resolver};
use renderer_css::rules::{Rules, Used};
use renderer_css::scopes::Scopes;
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use renderer_css::style::Style;
use renderer_dom::node::{Change, Changes};
use renderer_dom::{Node, QName, Tree, attributes, node};
use renderer_heap::Ref;
use renderer_js::text;
use std::sync::Arc;
use std::task::Poll;

/// What a rule asks, each with a declaration that nothing else has.
const SELECTORS: [&str; 106] = [
    ".a:has(.b) .c",
    ".b:has(> .c) + *",
    "p:is(:where(.a):has(.c) *)",
    "div:has(:is(.a .b))",
    "div:has(.a + .b)",
    ".a",
    "#x",
    "div",
    ".a .b",
    ".a > .c",
    ".b + .c",
    ".a ~ .b",
    ".a + p .c",
    ".b ~ div > span",
    ":first-child",
    "p:last-child .a",
    "span:only-child",
    "li:nth-child(2n)",
    "li:nth-last-of-type(2) .b",
    "div > :nth-child(odd)",
    ".a > p + :first-of-type",
    ":is(.a > :nth-last-child(2)) + *",
    ".b > i:nth-child(2) u",
    ".a:only-of-type ~ .b",
    "ul :not(:last-of-type) > .c",
    ".c:nth-child(2 of .a)",
    ":empty",
    ".a:empty + *",
    "[data-k]",
    "[data-k=v] .a",
    "[data-k=v] + .b",
    ":is(.a .b, .c > p)",
    ":not(.a, .b .c)",
    ".b:not(.a *) span",
    "div:has(.c)",
    "div:has(> .a) .b",
    "p:has(+ .b)",
    ".a:has(~ .c) span",
    ".a.b:has(+ * .c) > :first-child > *",
    "p:has(~ div .a) + *",
    ":has(+ .c) .b:has(~ .a)",
    ".c:has(~ * :disabled)",
    ".a:has(:empty) .b",
    "p:has(> .c:first-child)",
    "div:has(.a:not(.b)) span",
    ":has(> .b + .c) > .a",
    ".b:has(input:disabled) *",
    "div:has([data-k=v]) .c",
    "div:has(> :nth-child(2 of .b))",
    "p:has(:is(.a, #x) > *) + .c",
    ":lang(en) p",
    ":dir(rtl)",
    ":dir(rtl) + .a",
    "fieldset:disabled",
    "input:disabled + .c",
    ":enabled",
    ":where(.b) .c",
    "#x ~ * .a",
    "* + *",
    ".b > :not(:last-child)",
    "ul li",
    "#y #x",
    ".a.b.c span",
    ".c::before",
    ".a:hover .b::before",
    ".b .c::before",
    "[title] [data-k]",
    "body.a *",
    "html.b .c",
    ".a > * > .b",
    ".a + * > * > .c",
    ".a > .b + .c > *",
    ":first-child > :first-child > *",
    ".b:has(.c) ~ * > * > *",
    ".a > .b > * > * > * > *",
    ".a:has(+ * .c) > * > :last-child",
    "input:disabled ~ *",
    ":disabled > :enabled + *",
    ":empty ~ .a > *",
    ":not(:empty) + .b",
    ".b:enabled ~ .a",
    ".a > :is(.b:has(> *), :has(.c > *)) ~ :is(.a:has(> *), :has(.b > *))",
    ".c :has(.a) + *",
    "ul > .a:not(:has(.b)) .c",
    ".b[data-k]:has([data-k=v]) *",
    "div.a:is(.b, #x):has(.c) ~ .a > *",
    ":focus-within",
    ".a:focus-within .b",
    "p:focus-within + * *",
    ".b:focus > :first-child",
    "div:has(:focus) > .c",
    ".a:has(~ :focus-within) + *",
    "p:has(~ ul .a) + *",
    ".b:has(~ fieldset .b) ~ *",
    ":has(~ .c) + * > *",
    "p:has(+ ul .c) ~ fieldset",
    ":hover",
    ".a:hover",
    ".b:hover > .c",
    "p:not(:hover) + *",
    ":hover ~ .b span",
    "div:hover::before",
    ".b:is(:hover, .a) .c",
    "li:hover:first-child *",
    "div:has(li:hover) .b",
    "p:has(+ :hover)",
];

/// One of so many of the rules, so that one does not hide that another was not asked again. `goes_up`: also those by which one goes by what is
/// in it or beside it.
fn sheet(random: &mut Random, of: usize, goes_up: bool) -> String {
    let mut css = String::new();
    for (i, selector) in SELECTORS.iter().enumerate() {
        let is_up = selector.contains(":has") || selector.contains(" of ");
        if random.below(of) != 0 || is_up && !goes_up {
            continue;
        }
        // Some go on to what is in the element, some do not.
        let sets = match i % 6 {
            0 => format!("letter-spacing: {i}px"),
            1 => format!("--v{}: {i}", i % 9),
            2 => format!("top: {i}px"),
            3 => format!("font-size: {}px", 10 + i),
            4 => format!("left: calc(var(--v1, 3) * {i}px)"),
            _ => format!("word-spacing: {i}rem; width: 2em"),
        };
        css += &format!("{selector} {{ {sets} }}\n");
    }
    if of > 3 {
        return css;
    }
    css + "html.a { font-size: 20px } li { order: sibling-index() } ::before { content: attr(title) }\n\
           p { width: inherit; color: currentcolor } .c { color: red } .b { all: unset }\n\
           .a { display: flex } .a.c { justify-items: legacy left; zoom: 2 } * { justify-items: legacy } .b.c { color-scheme: dark }"
}

/// The style of an element and of its `::before`, or of none.
type Own = [Arc<Style>; 2];

fn styles(
    page: &Page,
    rules: &Scopes,
    (maker, resolver): (&mut Maker, &mut Resolver),
    elements: &[Ref<Node>],
    piece: u32,
) -> Vec<Own> {
    let (plain, none) = (page.plain(), Selectors::default());
    let of = page.matching(&none, &plain);
    let one = |r: &Ref<Node>| {
        let own = loop {
            let step = resolver.style(maker, rules, of, *r, &mut Work::new(piece));
            if let Poll::Ready(style) = step {
                break style;
            }
        };
        let before = resolver.pseudo(maker, rules, of, *r, (Element::Before, 0));
        [own, before]
    };
    elements.iter().map(one).collect()
}

/// Whether two styles say the same, however their custom properties are kept.
fn is_same(one: &Style, other: &Style) -> bool {
    let (names, others) = (one.custom(), other.custom());
    let has = |name: &_| one.variables.get(*name) == other.variables.get(*name);
    let rows = one.rows.iter().zip(&other.rows);
    rows.into_iter().all(|(a, b)| Arc::ptr_eq(a, b))
        && names.len() == others.len()
        && names.iter().all(has)
}

#[test]
fn styles_follow_changes() {
    for seed in 1..=40 {
        let mut random = Random::new(seed);
        let goes_up = seed % 3 != 0;
        let css = sheet(&mut random, 3, goes_up);
        let mut page = Page::parse(&change::html());
        let used = |origin, sheet| Used::whole(origin, sheet, None);
        let read = |page: &Page, css: &str| {
            let work = &mut Work::new(u32::MAX);
            let Poll::Ready(sheet) = Reader::new(false).step(css.as_bytes(), &page.store, work)
            else {
                unreachable!("it rests with work left");
            };
            used(Origin::Author, Arc::new(sheet))
        };
        let browsers = renderer_css::browser_sheet::read(&page.store);
        let mut sheets = vec![used(Origin::Browser, browsers), read(&page, &css)];
        let made = |sheets: &[Used]| Arc::new(Rules::new(sheets, &Machine::default()));
        let mut rules = Scopes::new(made(&sheets));
        let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
        let mut resolver = Resolver::new(&page.heap, &page.store);
        let mut seen = Changes::count(&page.world.mem, page.document);
        let mut outside = Vec::new();
        // On every other page a script asks these alone, so that most have no style as something changes.
        let all = page.elements();
        let few: Vec<_> = (0..12).map(|_| random.of(&all)).collect();
        for turn in 0..40 {
            let changes: Vec<String> = (0..random.of(&[1, 1, 1, 2, 4]))
                .map(|_| change(&mut page, &mut random, &mut outside))
                .collect();
            let nodes = Changes::told(&page.world.mem, page.document, seen);
            seen = Changes::count(&page.world.mem, page.document);
            let asks = rules.asks(page.store.name("style"));
            let all = |is: &dyn Fn(Change) -> bool| -> Vec<Ref<Node>> {
                let all = nodes.iter().filter(|(_, what)| is(*what));
                all.map(|(r, _)| *r).collect()
            };
            let (own, over) = (
                all(&|of| of == Change::Style),
                all(&|of| of == Change::Pointed),
            );
            resolver.changed(all(&|of| matches!(of, Change::State | Change::Tree)));
            match asks {
                true => resolver.changed(own),
                false => resolver.restyled(own),
            }
            resolver.pointed((&page.store, &page.world.mem), &rules, page.document, over);
            // A sheet comes, goes, or takes the place of another, be it before one that is there.
            if random.below(5) == 0 {
                let at = 1 + random.below(sheets.len());
                let goes =
                    usize::from(sheets.len() > 2 && at < sheets.len() && random.below(2) == 0);
                let new = (goes == 0 || random.below(3) == 0)
                    .then(|| read(&page, &sheet(&mut random, 20, goes_up)));
                sheets.splice(at..at + goes, new);
                let machine = Machine::default();
                let new = Arc::new(Rules::after(rules.document(), &sheets, &machine));
                let by = new.since(rules.document()).expect("selectors alone");
                rules.exchange(new);
                resolver.exchange(&page.world.mem, &rules, page.document, &by);
            }
            let mut elements = page.elements();
            if random.below(3) == 0 {
                // The page asks one alone, and changes more before it goes on.
                let piece = random.of(&[1, 40]);
                let (plain, none) = (page.plain(), Selectors::default());
                let of = page.matching(&none, &plain);
                let work = &mut Work::new(piece);
                let _ = resolver.style(&mut maker, &rules, of, random.of(&elements), work);
                continue;
            }
            if random.below(3) == 0 {
                resolver = resolver.clone();
            }
            if seed % 2 == 0 {
                elements.retain(|r| few.contains(r));
            } else if random.below(3) == 0 {
                elements.retain(|_| random.below(3) != 0);
            }
            let piece = random.of(&[1, 7, u32::MAX]);
            let ours = styles(&page, &rules, (&mut maker, &mut resolver), &elements, piece);
            let mut fresh = Resolver::new(&page.heap, &page.store);
            // By the same sheets, read as if none had been there before.
            let anew = Scopes::new(made(&sheets));
            let theirs = styles(&page, &anew, (&mut maker, &mut fresh), &elements, u32::MAX);
            for (i, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
                for (part, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                    let differs = |name: &&str| ours.named(name) != theirs.named(name);
                    let names = ["letter-spacing", "top", "left", "font-size", "word-spacing"];
                    assert!(
                        is_same(ours, theirs),
                        "seed {seed}, turn {turn}, behind {changes:?}: part {part} of element {i}: {:?}",
                        names.iter().find(|name| differs(name)),
                    );
                }
            }
        }
    }
}

/// css-cascade-5 §7.2: of the style around it an element goes by what is inherited, and by the rest of it where one of its rules tells it so.
#[test]
fn a_style_goes_by_what_it_inherits() {
    const CSS: &[u8] = b"@property --own { syntax: '<integer>'; inherits: false; initial-value: 0 }\n\
                         p { --own: inherit; left: calc(var(--own) * 1px) } u { width: inherit } b { bottom: 3px } i { width: 1rem }";
    let html = "<!doctype html><body><div><p>x</p><u><b>x</b></u><b><i>x</i></b></div>";
    let mut page = Page::parse(html);
    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    let all = |maker: &mut Maker, resolver: &mut Resolver, page: &Page| {
        styles(page, &rules, (maker, resolver), &elements, u32::MAX)
    };
    let mut old = all(&mut maker, &mut resolver, &page);
    let [html, _, _, div, p, u, _, b, i] = elements[..] else {
        unreachable!("nine elements");
    };
    let style = QName::plain(page.store.name("style"));
    // What is set, and who else than its element has another style by it.
    for (r, value, others) in [
        (div, "top: 1px", &[][..]),
        (div, "width: 7px", &[u][..]),
        (div, "--own: 4; width: 7px", &[p][..]),
        (html, "overflow: hidden", &[][..]),
        (b, "position: absolute", &[][..]),
        (html, "font-size: 9px", &elements[..]),
        (i, "top: 1px", &[][..]),
    ] {
        let mem = &mut page.world.mem;
        let value = text::of_str(mem, value);
        attributes::set(&page.store, mem, r, style, value);
        resolver.changed([r]);
        let new = all(&mut maker, &mut resolver, &page);
        for (at, other) in elements.iter().enumerate() {
            let is_other = !Arc::ptr_eq(&old[at][0], &new[at][0]);
            let is_told = *other == r || others.contains(other);
            assert_eq!(is_other, is_told, "{at}");
            old[at] = new[at].clone();
        }
    }
    assert_eq!(old[4][0].named("left").number().map(|n| n.0), Some(4.0));
    assert_eq!(old[5][0].named("width").number().map(|n| n.0), Some(7.0));
    assert_eq!(old[8][0].named("width").number().map(|n| n.0), Some(9.0));
}

/// css-conditional-5 §5: a container of another size has others made that go by it, by a unit in a rule or in a custom property, and nobody
/// else that is in it.
#[test]
fn a_container_reaches_who_asks_for_it() {
    const CSS: &[u8] = b"div { display: block; container-type: inline-size } ::before { color: red; width: var(--w) } i { width: 10cqw }\n\
                         u { --w: 10cqw } b::after { --o: 1cqh } @container (width > 5px) { s { top: 1px } }";
    let html = "<!doctype html><body><p>x</p><div><i>x</i><u>x</u><b>x</b><s>x</s><p>x</p><p><q>x</q></p></div>";
    let page = Page::parse(html);
    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    let row = (&mut maker, &mut resolver);
    styles(&page, &rules, row, &elements, u32::MAX);
    resolver.take_told();
    resolver.resize(elements[4], Some([Some(100.0), None]));
    let row = (&mut maker, &mut resolver);
    let new = styles(&page, &rules, row, &elements, u32::MAX);
    let told = resolver.take_told().expect("few").all();
    let is_told: Vec<bool> = elements.iter().map(|r| told.contains(r)).collect();
    let is_one = |at: usize| (5..9).contains(&at);
    assert_eq!(is_told, (0..elements.len()).map(is_one).collect::<Vec<_>>());
    let width = |at: usize, part: usize| new[at][part].named("width").number().map(|n| n.0);
    assert_eq!([width(5, 0), width(6, 1)], [Some(10.0); 2]);
}

/// A class that no rule asks beside its own element is followed up without a look at the rest of the page.
#[test]
fn a_change_costs_what_it_reaches() {
    const CSS: &[u8] = b".a { top: 1px } .open .menu { left: 1px } li + li { right: 1px } .row:hover .b { color: red }\n\
                         :first-child { bottom: 0 } .none { transform: none }";
    let items: String = (0..5000)
        .map(|i| format!("<li><b id=x{i}>x</b><i>y</i>"))
        .collect();
    let html = format!("<!doctype html><body><p class=menu><u>x</u></p><ul>{items}</ul>");
    let mut page = Page::parse(&html);
    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    let row = (&mut maker, &mut resolver);
    styles(&page, &rules, row, &elements, u32::MAX);
    let class = QName::plain(page.store.name("class"));
    let (body, last) = (elements[2], elements[elements.len() - 1]);
    // What is set, and how many elements have another style behind it: one that is told of has another, or is the one that changed.
    let menu = elements[3];
    for (r, value, others) in [
        (last, "a", vec![last]),
        (last, "a", vec![last]),
        (last, "none", vec![last]),
        (body, "open", vec![body, menu]),
        (body, "", vec![body, menu]),
    ] {
        let mem = &mut page.world.mem;
        let value = text::of_str(mem, value);
        attributes::set(&page.store, mem, r, class, value);
        resolver.changed([r]);
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let mut work = Work::new(u32::MAX);
        let done = resolver.follow(&mut maker, &rules, of, &mut work);
        assert!(done.is_ready());
        let mut told = resolver.take_told().expect("few").all();
        let mut seen = std::collections::HashSet::new();
        told.retain(|r| seen.insert(*r));
        assert_eq!(told, others);
        // Whoever has it above has another chain, which is all that is looked through.
        assert!(r == body || work.charged() < 200, "{}", work.charged());
    }
}

/// Whom rules reach from a state of the body has nothing to do with a child that it gets, nor with a class of its own that they do not ask.
#[test]
fn a_change_is_none_of_a_state() {
    const CSS: &[u8] = b"body:hover * { top: 1px } :focus + * { left: 1px } :hover ~ * u { left: 2px } .open .menu { left: 1px }\n\
                         :disabled > * { top: 2px } body:not(:hover) > :first-child b { color: red } p:empty + * { top: 3px }\n\
                         .open > :nth-child(5n+1) { left: 3px } u:nth-last-child(2) { left: 4px } b:last-of-type i { left: 5px }";
    let items = "<li><b>x</b><i>y</i>".repeat(3300);
    let html = format!("<!doctype html><body><p class=menu><u>x</u></p><ul>{items}</ul><p></p><p>");
    let mut page = Page::parse(&html);
    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    styles(
        &page,
        &rules,
        (&mut maker, &mut resolver),
        &elements,
        u32::MAX,
    );
    let (body, menu, list) = (elements[2], elements[3], elements[5]);
    let [before, last] = [2, 1].map(|at| elements[elements.len() - at]);
    let mut counts = |page: &Page, r: Ref<Node>| {
        resolver.changed([r]);
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let done = resolver.follow(&mut maker, &rules, of, &mut Work::new(u32::MAX));
        assert!(done.is_ready());
        resolver.take_counts()
    };
    let new = |page: &mut Page, into: Ref<Node>| {
        let (store, mem) = (&page.store, &mut page.world.mem);
        let (document, name) = (mem.get(into).owner(), QName::html(store.name("div")));
        let new = node::element(store, mem, document, name, Ref::NONE, 0);
        node::insert(mem, into, new, Ref::NONE);
    };
    new(&mut page, body);
    // The body, and the one that is new is looked at.
    assert_eq!(counts(&page, body), [1, 1]);
    new(&mut page, list);
    assert_eq!(counts(&page, list), [1, 1]);
    // What is behind one that is empty no more.
    new(&mut page, before);
    let [matched, walked] = counts(&page, before);
    assert_eq!(matched, 2, "the paragraph and the element behind it");
    assert!(walked < 8, "{walked}");
    let class = QName::plain(page.store.name("class"));
    for (r, value) in [(body, "none"), (last, "none"), (menu, "menu none")] {
        let value = text::of_str(&mut page.world.mem, value);
        attributes::set(&page.store, &mut page.world.mem, r, class, value);
        let [matched, walked] = counts(&page, r);
        // The chain of each that is in the body is another, which all of them are looked through for.
        assert_eq!(matched, 1);
        assert!(r == body || walked < 8, "{walked}");
    }
}

/// An element that comes is filled behind that, before anybody asks a style: what it was before is known, which is nothing.
#[test]
fn an_element_that_comes_and_is_filled_costs_itself() {
    let items = "<li><b>x</b><i>y</i>".repeat(3300);
    let mut page = Page::parse(&format!("<!doctype html><body><ul>{items}</ul>"));
    let css = b"li:has(.on) { top: 1px } ul:has(u) b { left: 1px }";
    let read = Reader::new(false).step(css, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    let row = (&mut maker, &mut resolver);
    styles(&page, &rules, row, &elements, u32::MAX);
    let mut filled = |name: &str, is_first: bool| {
        let (store, mem) = (&page.store, &mut page.world.mem);
        let mut into = elements[3];
        let mut changed = vec![into];
        for name in ["li", "p", name] {
            let (document, name) = (mem.get(into).owner(), QName::html(store.name(name)));
            let new = node::element(store, mem, document, name, Ref::NONE, 0);
            node::insert(mem, into, new, Ref::NONE);
            changed.push(new);
            into = new;
        }
        if is_first {
            changed.reverse();
        }
        resolver.changed(changed);
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let done = resolver.follow(&mut maker, &rules, of, &mut Work::new(u32::MAX));
        assert!(done.is_ready());
        resolver.take_counts()[0]
    };
    for is_first in [false, true] {
        let matched = filled("s", is_first);
        assert!(matched < 4, "{matched}");
    }
    assert!(filled("u", true) > 3300, "each `b` in the list");
}

/// A sheet that comes is asked of whoever has what its selectors name, and so it is as it goes.
#[test]
fn a_sheet_costs_whom_it_reaches() {
    let items = "<li><b>x</b><i>y</i>".repeat(3300);
    let page = Page::parse(&format!(
        "<!doctype html><body><p id=menu>x</p><ul>{items}</ul><p>"
    ));
    let read = |css: &str| {
        let read = Reader::new(false).step(css.as_bytes(), &page.store, &mut Work::new(u32::MAX));
        let Poll::Ready(sheet) = read else {
            unreachable!("it rests with work left");
        };
        Used::whole(Origin::Author, Arc::new(sheet), None)
    };
    let own = read("b { top: 1px } li:first-child i { left: 1px }");
    let made = |sheets: Vec<Used>| Arc::new(Rules::new(&sheets, &Machine::default()));
    let mut rules = Scopes::new(made(vec![own.clone()]));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let row = (&mut maker, &mut resolver);
    styles(&page, &rules, row, &page.elements(), u32::MAX);
    let new = read("#menu { position: absolute } ul > #menu { color: red } i.gone { top: 2px }");
    for sheets in [vec![new, own.clone()], vec![own]] {
        let new = made(sheets);
        let by = new.since(rules.document()).expect("selectors alone");
        rules.exchange(new);
        resolver.changed([]);
        resolver.exchange(&page.world.mem, &rules, page.document, &by);
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let done = resolver.follow(&mut maker, &rules, of, &mut Work::new(u32::MAX));
        assert!(done.is_ready());
        assert_eq!(resolver.take_counts()[0], 1);
        let told = resolver.take_told().expect("few").all();
        assert_eq!(told, [page.elements()[3]]);
    }
}

/// A question is asked no further than it reaches: `:valid` where a control changes, and `:has()` of an element that has all that is named
/// beside it.
#[test]
fn a_question_stops_where_it_is_none() {
    const CSS: &[u8] = b".x:valid { top: 1px } .form:invalid .x { left: 1px } .all.few:has(.no) .menu { top: 1px }\n\
                         .far > .all:has(.no) ~ * { left: 1px } .all:focus-within .none { top: 1px }";
    let items = "<li class=all><b>x</b><i>y</i>".repeat(3300);
    let mut page = Page::parse(&format!(
        "<!doctype html><body class=all><form class='all form'><div class=all><p class=all>x</p></div><input></form><ul class=all>{items}</ul>"
    ));
    let read = Reader::new(false).step(CSS, &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let sheets = vec![Used::whole(Origin::Author, Arc::new(sheet), None)];
    let rules = Scopes::new(Arc::new(Rules::new(&sheets, &Machine::default())));
    let mut maker = Maker::new(&page.store, rules.document(), Environment::default());
    let mut resolver = Resolver::new(&page.heap, &page.store);
    let elements = page.elements();
    let row = (&mut maker, &mut resolver);
    styles(&page, &rules, row, &elements, u32::MAX);
    let title = QName::plain(page.store.name("title"));
    // The paragraph in the form, the field, and an item of the list.
    for (at, walked) in [(5, 0), (6, page.elements().len()), (100, 0)] {
        let value = text::of_str(&mut page.world.mem, "other");
        attributes::set(&page.store, &mut page.world.mem, elements[at], title, value);
        resolver.changed([elements[at]]);
        let (plain, none) = (page.plain(), Selectors::default());
        let of = page.matching(&none, &plain);
        let done = resolver.follow(&mut maker, &rules, of, &mut Work::new(u32::MAX));
        assert!(done.is_ready());
        let [matched, nodes] = resolver.take_counts();
        assert_eq!(matched, 1);
        assert!(nodes as usize <= 2 * walked, "{at}: {nodes}");
    }
}
