//! The style rules that match each element of a page: `style_rules <page.html> <sheet.css>`. Writes how long the index takes to make and
//! every element to be matched by it, and holds the result against trying every rule on every element.

#[path = "../tests/common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::matching::{Matcher, Matching};
use renderer_css::media::Machine;
use renderer_css::memo::Memo;
use renderer_css::rules::{Finding, Found, Rules, Used};
use renderer_css::selector::{Combinator, Selectors, Simple};
use renderer_css::sheet::{Reader, RuleKind, Sheet};
use std::sync::Arc;
use std::task::Poll;

/// The rules that match, each with its specificity and whether it is for a pseudo-element, found without the index.
fn all(
    sheet: &Sheet,
    rules: &Rules,
    of: Matching<'_>,
    memo: &mut Memo,
    element: renderer_heap::Ref<renderer_dom::Node>,
) -> Vec<(u32, u32, bool)> {
    let mut found = Vec::new();
    for number in 0.. {
        let Some(rule) = rules.get(number).map(|of| &sheet.rules[of.rule as usize]) else {
            break;
        };
        let (RuleKind::Style(list) | RuleKind::NestedDeclarations(list)) = rule.kind else {
            unreachable!("only style rules have a number");
        };
        let list = sheet.selectors.list(list);
        for complex in list.start..list.end {
            if rule.declarations.is_empty() {
                break;
            }
            let of_it = sheet.selectors.complexes[complex as usize];
            let pseudo = |part: &Simple| *part == Simple::Combinator(Combinator::Pseudo);
            let parts = sheet.selectors.parts(of_it);
            let skipped = parts.iter().rposition(pseudo).map_or(0, |at| at + 1);
            if skipped > 2 {
                continue;
            }
            let mut matcher = Matcher::default();
            matcher.ask(complex, of_it.start + skipped as u32, element, false);
            if matcher.step(of, memo, &mut Work::new(u32::MAX)) == Poll::Ready(true) {
                found.push((number, of_it.specificity.0, skipped > 0));
            }
        }
    }
    found.sort_unstable_by_key(|f| (f.2, f.0, std::cmp::Reverse(f.1)));
    found.dedup_by_key(|f| (f.2, f.0));
    found
}

/// Seconds of processor time of this process, from the kernel's own count.
fn processor() -> f64 {
    let stat =
        std::fs::read_to_string("/proc/self/schedstat").expect("Linux's scheduler statistics");
    let ran = stat.split(' ').next().and_then(|ns| ns.parse::<f64>().ok());
    ran.expect("nanoseconds this process ran") / 1e9
}

fn main() {
    let mut args = std::env::args().skip(1);
    let html = std::fs::read(args.next().expect("a page")).expect("a page to read");
    let css = std::fs::read_to_string(args.next().expect("a sheet")).expect("a sheet to read");
    let page = Page::parse(&String::from_utf8_lossy(&html));
    let elements = page.elements();
    let mut reader = Reader::new(page.quirks());
    let begun = processor();
    let Poll::Ready(sheet) = reader.step(css.as_bytes(), &page.store, &mut Work::new(u32::MAX))
    else {
        panic!("it rests with work left");
    };
    let read = processor() - begun;
    let sheet = Arc::new(sheet);
    let begun = processor();
    let rules = Rules::new(
        vec![Used {
            origin: Origin::Author,
            sheet: sheet.clone(),
            base: None,
        }],
        &Machine::default(),
    );
    let made = processor() - begun;
    let plain = page.plain();
    let none = Selectors::default();
    let of = page.matching(&none, &plain);
    let mut best = f64::MAX;
    let mut found: Vec<Vec<Found>> = Vec::new();
    let mut tried = 0;
    for _ in 0..20 {
        found.clear();
        let begun = processor();
        let mut memo = Memo::new(&page.heap, &page.store, &rules);
        let mut finding = Finding::default();
        for r in &elements {
            finding.begin(&rules, of, &mut memo, *r);
            loop {
                let mut work = Work::new(1000);
                if let Poll::Ready(rules) = finding.step(&rules, of, &mut memo, *r, &mut work) {
                    found.push(rules.to_vec());
                    break;
                }
            }
        }
        best = best.min(processor() - begun);
        tried = finding.tried;
    }
    let hits: usize = found.iter().map(Vec::len).sum();
    println!(
        "{} elements, {} selectors: sheet {:.2} ms, index {:.2} ms, every element {:.2} ms at least of 20, {tried} followed, {hits} rules match",
        elements.len(),
        rules.len(),
        read * 1e3,
        made * 1e3,
        best * 1e3,
    );
    if args.next().is_some() {
        let mut memo = Memo::new(&page.heap, &page.store, &rules);
        let mut wrong = 0;
        for (r, found) in elements.iter().zip(&found) {
            let of = page.matching(&sheet.selectors, &plain);
            let mut by_one: Vec<_> = found
                .iter()
                .map(|f| (f.rule, f.specificity.0, f.pseudo.is_some()))
                .collect();
            by_one.sort_unstable_by_key(|f| (f.2, f.0, std::cmp::Reverse(f.1)));
            by_one.dedup_by_key(|f| (f.2, f.0));
            wrong += usize::from(by_one != all(&sheet, &rules, of, &mut memo, *r));
        }
        println!("{wrong} elements have other rules without the index");
    }
}
