//! Selectors from the standard input, a line each, as this crate has them: a line, its text, its text within `p, #q { }` (`=` where that is
//! the same), and the specificity of `:is(<line>, *)`; for a comparison with a browser's.

use renderer_base::Work;
use renderer_content::store::Store;
use renderer_css::parser::Text;
use renderer_css::selector::{ListId, Namespaces, Selectors};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::serialize;
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use std::task::Poll;

fn parse(store: &Store, to: &mut Selectors, text: &str, nesting: Option<ListId>) -> Option<ListId> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut tokens = Tokens::default();
    while !tokens.step(&units, &mut Work::new(1000)) {}
    let text = Text {
        source: Source { units: &units },
        tokens: &tokens.list,
    };
    let reading = Reading {
        store,
        namespaces: &Namespaces::default(),
        nesting,
        quirks: false,
    };
    let mut parser = SelectorParser::new(0..text.end(), relative(nesting), true, to);
    loop {
        if let Poll::Ready(list) = parser.step(text, reading, to, &mut Work::new(3)) {
            return list;
        }
    }
}

fn main() {
    let store = Store::new();
    for line in std::io::stdin().lines() {
        let line = line.expect("a line");
        let mut all = Selectors::default();
        let text = |list: Option<ListId>, all: &Selectors| {
            let text = |list| serialize::selectors(&store, all, list);
            list.map_or("-".into(), |list| String::from_utf16_lossy(&text(list)))
        };
        let plain = parse(&store, &mut all, &line, None);
        let plain = text(plain, &all);
        let around = parse(&store, &mut all, "p, #q", None);
        let nested = parse(&store, &mut all, &line, around);
        let nested = text(nested, &all);
        let nested = if nested == plain { "=" } else { &nested };
        let is = parse(&store, &mut all, &format!(":is({line},*)"), None);
        let is = is.map_or("?".into(), |list| {
            let all = all.list(list).specificity.0;
            format!("{},{},{}", all >> 20, all >> 10 & 0x3FF, all & 0x3FF)
        });
        println!("{line}\t{plain}\t{nested}\t{is}");
    }
}

fn relative(nesting: Option<ListId>) -> Relative {
    if nesting.is_some() {
        Relative::Nested
    } else {
        Relative::No
    }
}
