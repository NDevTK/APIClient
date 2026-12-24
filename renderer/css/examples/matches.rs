//! Which elements of a page each selector matches: `matches <page.html> < <selectors>`, a line for each selector with the numbers of its
//! elements in the order of the tree; for a comparison with `querySelectorAll` over what `DOMParser` makes of the page.

#[path = "../tests/common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::matching::Matcher;
use renderer_css::memo::Memo;
use renderer_css::parser::Text;
use renderer_css::rules::Rules;
use renderer_css::selector::{ListId, Namespaces, Selectors};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use std::task::Poll;
use std::time::Instant;

fn parse(page: &Page, to: &mut Selectors, text: &str) -> Option<ListId> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut tokens = Tokens::default();
    while !tokens.step(&units, &mut Work::new(1000)) {}
    let text = Text {
        source: Source { units: &units },
        tokens: &tokens.list,
    };
    let reading = Reading {
        store: &page.store,
        namespaces: &Namespaces::default(),
        quirks: page.quirks(),
        nesting: None,
    };
    let mut parser = SelectorParser::new(0..text.end(), Relative::No, true, to);
    loop {
        if let Poll::Ready(list) = parser.step(text, reading, to, &mut Work::new(1000)) {
            return list;
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("a page");
    let html = std::fs::read(&path).expect("a page to read");
    let page = Page::parse(&String::from_utf8_lossy(&html));
    let elements = page.elements();
    let mut all = Selectors::default();
    let lines: Vec<_> = std::io::stdin()
        .lines()
        .map(|line| line.expect("a line"))
        .collect();
    let lists: Vec<_> = lines
        .iter()
        .map(|line| parse(&page, &mut all, line))
        .collect();
    let plain = page.plain();
    let of = page.matching(&all, &plain);
    let mut memo = Memo::new(&page.heap, &page.store, &Rules::default());
    let begun = Instant::now();
    let mut found = Vec::new();
    for list in &lists {
        let matches = |r| {
            let mut matcher = Matcher::list(of, (*list)?, r);
            loop {
                if let Poll::Ready(found) = matcher.step(of, &mut memo, &mut Work::new(7)) {
                    return found.then_some(());
                }
            }
        };
        let mut matches = matches;
        let mut numbers = Vec::new();
        for (i, r) in elements.iter().enumerate() {
            numbers.extend(matches(*r).map(|()| i.to_string()));
        }
        found.push(numbers.join(","));
    }
    let took = begun.elapsed().as_secs_f64() * 1e3;
    eprintln!(
        "{} elements, {} selectors in {took:.0} ms",
        elements.len(),
        lines.len()
    );
    for ((line, list), found) in lines.iter().zip(&lists).zip(found) {
        println!("{line}\t{}", if list.is_some() { &found } else { "-" });
    }
}
