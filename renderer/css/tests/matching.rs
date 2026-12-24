//! Which elements selectors match, by Chrome's answers.

#[path = "common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::matching::Matcher;
use renderer_css::media::Machine;
use renderer_css::memo::Memo;
use renderer_css::parser::Text;
use renderer_css::rules::{Finding, Rules, Used};
use renderer_css::selector::{ListId, Namespaces, Selectors};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::sheet::Reader;
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_dom::{QName, attributes};
use renderer_js::text;
use std::sync::Arc;
use std::task::Poll;

fn parse(page: &Page, to: &mut Selectors, text: &str) -> ListId {
    let mut tokens = Tokens::default();
    while !tokens.step(text.as_bytes(), &mut Work::new(1000)) {}
    let source = Source {
        units: text.as_bytes(),
    };
    let tokens = Text {
        source,
        tokens: &tokens.list,
    };
    let reading = Reading {
        store: &page.store,
        namespaces: &Namespaces::default(),
        quirks: page.quirks(),
        nesting: None,
    };
    let mut parser = SelectorParser::new(0..tokens.end(), Relative::No, true, to);
    let list = parser.step(tokens, reading, to, &mut Work::new(u32::MAX));
    let Poll::Ready(Some(list)) = list else {
        panic!("{text} is no selector");
    };
    list
}

/// The numbers of the page's elements that a selector matches.
fn found(page: &Page, all: &Selectors, list: ListId, memo: &mut Memo, work: u32) -> String {
    let plain = page.plain();
    let of = page.matching(all, &plain);
    let mut numbers = Vec::new();
    for (i, r) in page.elements().iter().enumerate() {
        let mut matcher = Matcher::list(of, list, *r);
        let found = loop {
            if let Poll::Ready(found) = matcher.step(of, memo, &mut Work::new(work)) {
                break found;
            }
        };
        numbers.extend(found.then(|| i.to_string()));
    }
    numbers.join(",")
}

/// A page, and behind it a line for each selector: it, and the numbers of the elements that `querySelectorAll` finds in Chrome
/// 159.0.8154.112, in what its `DOMParser` makes of the page. The first of the two pages is in quirks mode.
#[test]
fn as_chrome_finds_them() {
    let pages = pages();
    assert_eq!(
        pages.iter().map(|page| page.0.quirks()).collect::<Vec<_>>(),
        [true, false]
    );
    for (page, cases) in &pages {
        let mut all = Selectors::default();
        let lists: Vec<_> = cases
            .iter()
            .map(|case| parse(page, &mut all, case[0]))
            .collect();
        for work in [u32::MAX, 1] {
            let mut memo = Memo::new(&page.heap, &page.store, &Rules::default());
            for ([selector, numbers], list) in cases.iter().zip(&lists) {
                assert_eq!(
                    found(page, &all, *list, &mut memo, work),
                    *numbers,
                    "{selector}"
                );
            }
        }
    }
}

/// The case of names and values, by Chrome 159.0.8154.112.
#[test]
fn case_of_names() {
    let quirks = "<p id=p class='a B' type=AB data-x=Ab title=Ab>";
    let html = "<!doctype html><p id=p class='a B' type=AB data-x=Ab title=Ab><svg viewBox=A type=AB><linearGradient/></svg>";
    // 0 to 2 are the root, the head and the body.
    let cases = [
        (quirks, ".A.b", "3"),
        (quirks, "#P", "3"),
        (quirks, "[class='A B']", ""),
        (html, ".A", ""),
        (html, ".a.B", "3"),
        (html, "#P", ""),
        (html, "P", "3"),
        (html, "[TYPE=ab]", "3"),
        (html, "[data-x=ab], [title=ab]", ""),
        (html, "[data-x=ab i]", "3"),
        (html, "linearGradient", "5"),
        // By HTML §4.16.2 these two match nothing.
        (html, "lineargradient", "5"),
        (html, "[viewbox]", "4"),
        (html, "[VIEWBOX=a]", ""),
    ];
    for (html, selector, numbers) in cases {
        let page = Page::parse(html);
        let mut all = Selectors::default();
        let list = parse(&page, &mut all, selector);
        let mut memo = Memo::new(&page.heap, &page.store, &Rules::default());
        assert_eq!(
            found(&page, &all, list, &mut memo, 1),
            numbers,
            "{selector}"
        );
    }
}

/// The pages of the file, and each with its lines.
fn pages() -> Vec<(Page, Vec<[&'static str; 2]>)> {
    let mut pages: Vec<(Page, Vec<[&str; 2]>)> = Vec::new();
    for line in include_str!("chrome/matches.txt").lines() {
        match line.split_once('\t') {
            Some((selector, numbers)) => pages
                .last_mut()
                .expect("a page")
                .1
                .push([selector, numbers]),
            None => pages.push((Page::parse(line), Vec::new())),
        }
    }
    pages
}

/// The rules of each element, by the index.
fn rules_of(page: &Page, rules: &Rules, memo: &mut Memo, work: u32) -> Vec<Vec<u32>> {
    let (plain, none) = (page.plain(), Selectors::default());
    let of = page.matching(&none, &plain);
    let mut finding = Finding::default();
    let of_one = |r: &renderer_heap::Ref<renderer_dom::Node>| {
        finding.begin(rules, of, memo, *r);
        loop {
            if let Poll::Ready(found) = finding.step(rules, of, memo, *r, &mut Work::new(work)) {
                return found.iter().map(|found| found.rule).collect();
            }
        }
    };
    page.elements().iter().map(of_one).collect()
}

/// The same selectors as the rules of a sheet, found by the index, and once more after the tree changed.
#[test]
fn by_the_index() {
    for (mut page, cases) in pages() {
        let text: String = cases
            .iter()
            .map(|case| format!("{}{{left:0}}", case[0]))
            .collect();
        let mut reader = Reader::new(page.quirks());
        let sheet = reader.step(text.as_bytes(), &page.store, &mut Work::new(u32::MAX));
        let Poll::Ready(sheet) = sheet else {
            panic!("it rests with work left");
        };
        let rules = Rules::new(
            vec![Used {
                origin: Origin::Author,
                sheet: Arc::new(sheet),
                base: None,
            }],
            &Machine::default(),
        );
        let elements = page.elements();
        let mut expected = vec![Vec::new(); elements.len()];
        for (rule, case) in cases.iter().enumerate() {
            for number in case[1].split(',').filter(|number| !number.is_empty()) {
                expected[number.parse::<usize>().expect("a number")].push(rule as u32);
            }
        }
        let mut memo = Memo::new(&page.heap, &page.store, &rules);
        for work in [u32::MAX, 1] {
            assert_eq!(rules_of(&page, &rules, &mut memo, work), expected);
        }
        let mem = &mut page.world.mem;
        for (i, r) in elements.iter().enumerate().skip(3).step_by(7) {
            let class = QName::plain(page.store.name(["class", "id", "data-k", "lang"][i % 4]));
            let value = text::of_str(mem, ["a b", "x1", "v", "en"][i % 4]);
            attributes::set(&page.store, mem, *r, class, value);
        }
        memo.changed();
        let mut fresh = Memo::new(&page.heap, &page.store, &rules);
        let after = rules_of(&page, &rules, &mut memo, 3);
        assert_eq!(after, rules_of(&page, &rules, &mut fresh, u32::MAX));
        assert_ne!(after, expected);
    }
}

/// 5,000 elements in a row of which no two have one chain, and rules that all have to be followed: no step does more than it was given
/// and a little, however long the row is.
#[test]
fn a_step_is_no_longer_than_its_work() {
    const COUNT: usize = 5000;
    const QUANTUM: u32 = 200;
    let items: String = (0..COUNT)
        .map(|i| format!("<li class='c c{i}' data-x>{i}</li>"))
        .collect();
    let page = Page::parse(&format!("<!doctype html><ul>{items}</ul>"));
    let rules = [
        "li:nth-child(5001)",
        "li:nth-last-of-type(5001)",
        "li:nth-last-child(5001)",
        "li:last-of-type.d",
        ".d ~ .c + .c ~ .c",
        "ul:has(.d) .c",
        "ul:has(.c + .d) .c",
        ":not(.c, .d) ~ .c",
        "div * * .c",
        "li:nth-child(3n of .c:not(.d)) > .c",
    ];
    let text = rules.join("{left:0}") + "{left:0}";
    let sheet = Reader::new(false).step(text.as_bytes(), &page.store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = sheet else {
        panic!("it rests with work left");
    };
    let rules = Rules::new(
        vec![Used {
            origin: Origin::Author,
            sheet: Arc::new(sheet),
            base: None,
        }],
        &Machine::default(),
    );
    let (plain, none) = (page.plain(), Selectors::default());
    let of = page.matching(&none, &plain);
    let mut memo = Memo::new(&page.heap, &page.store, &rules);
    let mut finding = Finding::default();
    let (mut most, mut steps, mut found) = (0, 0, 0);
    // The last ones have the most before them.
    for r in page.elements().iter().rev().take(100) {
        finding.begin(&rules, of, &mut memo, *r);
        loop {
            let mut work = Work::new(QUANTUM);
            let step = finding.step(&rules, of, &mut memo, *r, &mut work);
            (most, steps) = (work.charged().max(most), steps + 1);
            if let Poll::Ready(rules) = step {
                found += rules.len();
                break;
            }
        }
    }
    assert_eq!(found, 0);
    assert!(steps > 5_000, "{steps} steps");
    assert!(
        most <= u64::from(QUANTUM) + 1,
        "{most} units in a step of {QUANTUM}"
    );
}
