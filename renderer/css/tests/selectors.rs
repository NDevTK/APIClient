//! Selectors, by Chrome's answers and css-parsing-tests.

#[path = "common/json.rs"]
mod json;

use json::Json;
use renderer_base::Work;
use renderer_content::store::Store;
use renderer_css::parser::Text;
use renderer_css::selector::{ListId, Namespaces, Nth, Selectors};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::serialize;
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use std::task::Poll;

/// What a text is parsed with and into.
struct Sheet {
    store: Store,
    namespaces: Namespaces,
    selectors: Selectors,
}

impl Sheet {
    fn new() -> Sheet {
        Sheet {
            store: Store::new(),
            namespaces: Namespaces::default(),
            selectors: Selectors::default(),
        }
    }

    fn parse(&mut self, text: &str, nesting: Option<ListId>, work: u32) -> Option<ListId> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut tokens = Tokens::default();
        while !tokens.step(&units, &mut Work::new(work)) {}
        let text = Text {
            source: Source { units: &units },
            tokens: &tokens.list,
        };
        let reading = Reading {
            store: &self.store,
            namespaces: &self.namespaces,
            nesting,
            quirks: false,
        };
        let mut parser =
            SelectorParser::new(0..text.end(), relative(nesting), true, &self.selectors);
        loop {
            let mut work = Work::new(work);
            if let Poll::Ready(list) = parser.step(text, reading, &mut self.selectors, &mut work) {
                return list;
            }
        }
    }

    fn specificity(&mut self, text: &str) -> String {
        let list = self.parse(&format!(":is({text},*)"), None, 1);
        list.map_or("?".into(), |list| {
            let all = self.selectors.list(list).specificity.0;
            format!("{},{},{}", all >> 20, all >> 10 & 0x3FF, all & 0x3FF)
        })
    }

    fn text(&self, list: Option<ListId>) -> String {
        let text = |list| serialize::selectors(&self.store, &self.selectors, list);
        list.map_or("-".into(), |list| String::from_utf16_lossy(&text(list)))
    }
}

/// Each line: a selector; the `selectorText` that Chrome 159.0.8154.112 gives a rule with it, `-` where it has no such rule; that of
/// one within `p, #q { }`, `=` where it is the same; and the specificity of `:is(<selector>, *)`, by its DevTools.
#[test]
fn as_chrome_has_them() {
    let mut wrong = 0;
    for line in include_str!("chrome/selectors.txt").lines() {
        let [input, plain, nested, specificity] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line:?} has not four parts");
        };
        let nested = if nested == "=" { plain } else { nested };
        for work in [u32::MAX, 1] {
            let mut sheet = Sheet::new();
            let list = sheet.parse(input, None, work);
            let found = sheet.text(list);
            if list.is_none() {
                assert_eq!(sheet.selectors, Selectors::default(), "{input}");
            }
            let around = sheet.parse("p, #q", None, work);
            let list = sheet.parse(input, around, work);
            let found = [found, sheet.text(list), sheet.specificity(input)];
            if found != [plain, nested, specificity] {
                wrong += 1;
                println!("{input}\n  {found:?}\n  {:?}", [plain, nested, specificity]);
                break;
            }
        }
    }
    assert_eq!(wrong, 0);
}

/// Each line: `@namespace` rules, a selector behind them, and its text by Chrome 159.0.8154.112.
#[test]
fn in_namespaces() {
    for line in include_str!("chrome/namespaces.txt").lines() {
        let [rules, input, text] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line:?} has not three parts");
        };
        let mut sheet = Sheet::new();
        for rule in rules.split_terminator(';') {
            let words: Vec<_> = rule.split(' ').skip(1).collect();
            let name = |text: &str| sheet.store.name(text.trim_matches('"'));
            match words[..] {
                [uri] => sheet.namespaces.default = Some(name(uri)),
                [prefix, uri] => {
                    let pair = (name(prefix), name(uri));
                    sheet.namespaces.prefixes.push(pair);
                }
                _ => panic!("{rule:?}"),
            }
        }
        let list = sheet.parse(input, None, 1);
        assert_eq!(sheet.text(list), text, "{line}");
    }
}

/// `:nth-child()` and css-syntax-3 §6 by css-parsing-tests.
#[test]
fn an_plus_b() {
    let cases = Json::read(include_str!("css-parsing-tests/An+B.json"));
    let cases = cases.list().as_chunks::<2>().0;
    assert!(cases.len() > 100);
    for [input, expected] in cases {
        let mut sheet = Sheet::new();
        let input = String::from_utf16_lossy(input.units());
        let list = sheet.parse(&format!(":nth-child({input})"), None, 1);
        let found = list.map(|_| {
            let nth = sheet.selectors.nths[0];
            Json::List(vec![
                Json::Number(nth.step.into()),
                Json::Number(nth.offset.into()),
            ])
        });
        assert_eq!(found.unwrap_or(Json::Null), *expected, "{input:?}");
    }
}

#[test]
fn places_that_nth_holds() {
    let holds = |step, offset| {
        let nth = Nth {
            step,
            offset,
            last: false,
            typed: false,
            of: None,
        };
        (1..=9)
            .filter(|place| nth.holds(*place))
            .collect::<Vec<_>>()
    };
    assert_eq!(holds(2, 1), [1, 3, 5, 7, 9]);
    assert_eq!(holds(2, 0), [2, 4, 6, 8]);
    assert_eq!(holds(0, 4), [4]);
    assert_eq!(holds(-1, 3), [1, 2, 3]);
    assert_eq!(holds(3, -1), [2, 5, 8]);
    assert_eq!(holds(-2, -1), []);
    assert_eq!(holds(i32::MIN, i32::MAX), []);
    assert_eq!(holds(i32::MAX, i32::MIN), []);
}

fn relative(nesting: Option<ListId>) -> Relative {
    if nesting.is_some() {
        Relative::Nested
    } else {
        Relative::No
    }
}
