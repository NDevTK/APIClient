//! Which elements selectors match, by Chrome's answers.

#[path = "common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::matching::{Matcher, Memo};
use renderer_css::parser::Text;
use renderer_css::selector::{ListId, Namespaces, Selectors};
use renderer_css::selector_parser::{Reading, SelectorParser};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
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
    let mut parser = SelectorParser::new(0..tokens.end(), false, to);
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
            let mut memo = Memo::new(&page.heap, &page.store);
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
        let mut memo = Memo::new(&page.heap, &page.store);
        assert_eq!(
            found(&page, &all, list, &mut memo, 1),
            numbers,
            "{selector}"
        );
    }
}
