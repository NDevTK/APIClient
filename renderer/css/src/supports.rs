//! css-conditional-5 §2 Feature queries: the @supports rule, and §8 `CSS.supports()`.

use crate::block::{Of, ValueReader};
use crate::condition::{ConditionReader, Op, Tests};
use crate::parser::{Span, Text};
use crate::selector::{Namespaces, Selectors};
use crate::selector_parser::{Reading, Relative, SelectorParser};
use crate::token::{Kind, flag};
use crate::unit::Unit;
use crate::value::Values;
use renderer_base::Work;
use renderer_content::store::Store;
use std::task::Poll;

/// What each function names, in Chrome 159.
const TECHNOLOGIES: &[&str] = &[
    "features-opentype",
    "features-aat",
    "color-colrv0",
    "color-colrv1",
    "color-sbix",
    "color-cbdt",
    "variations",
    "palettes",
];
const FORMATS: &[&str] = &["woff", "truetype", "opentype", "woff2", "collection"];
const RULES: &[&str] = &[
    "@charset",
    "@import",
    "@namespace",
    "@media",
    "@supports",
    "@container",
    "@layer",
    "@scope",
    "@starting-style",
    "@keyframes",
    "@-webkit-keyframes",
    "@font-face",
    "@font-feature-values",
    "@font-palette-values",
    "@counter-style",
    "@property",
    "@position-try",
    "@view-transition",
    "@page",
    "@function",
];

/// `CSS.supports(property, value)`.
pub fn declaration<U: Unit>(store: &Store, name: &[u16], text: Text<'_, U>, span: Span) -> bool {
    let Some(of) = Of::named(store, name) else {
        return false;
    };
    let span = text.trimmed(span);
    if span.is_empty() && matches!(of, Of::Property(_)) {
        return false;
    }
    let mut reader = ValueReader::new(of, span);
    let read = reader.step(
        text,
        store,
        false,
        &mut Values::default(),
        &mut Work::new(u32::MAX),
    );
    matches!(read, Poll::Ready(Some(_)))
}

struct Reads<'a>(&'a Store);

fn truth(holds: bool) -> Option<(Op, String)> {
    // A test that failed is known to: its number says how it came out.
    Some((Op::Test(u32::from(holds)), String::new()))
}

impl<U: Unit> Tests<U> for Reads<'_> {
    /// `<supports-decl>`.
    fn bracket(&mut self, text: Text<'_, U>, within: Span) -> Option<(Op, String)> {
        let name = text
            .get(within.start)
            .filter(|t| !within.is_empty() && t.kind == Kind::Ident)?;
        let colon = text.skip_spaces(within.start + 1);
        text.get(colon)
            .filter(|t| colon < within.end && t.kind == Kind::Colon)?;
        let mut value = text.trimmed(colon + 1..within.end);
        // §5.5.6 of css-syntax-3: `!important` is no part of the value.
        let mark =
            |at: u32| at >= value.start && text.source.is_delim(text.tokens[at as usize], b'!');
        if let Some(last) = text
            .get(value.end.wrapping_sub(1))
            .filter(|t| !value.is_empty() && t.kind == Kind::Ident)
            && text.source.is(last, "important")
        {
            let mut at = value.end - 1;
            while at > value.start && text.tokens[at as usize - 1].kind == Kind::Whitespace {
                at -= 1;
            }
            if at > value.start && mark(at - 1) {
                value = text.trimmed(value.start..at - 1);
            }
        }
        truth(declaration(self.0, &text.source.name(name), text, value))
    }

    fn function(&mut self, text: Text<'_, U>, at: u32, within: Span) -> Option<(Op, String)> {
        let function = text.tokens[at as usize];
        let one = text.get(within.start).filter(|_| within.len() == 1);
        let named = |kind: Kind, names: &[&str]| {
            let token = one.filter(|token| token.kind == kind);
            token.is_some_and(|token| {
                let units = &text.source.units[token.start as usize..token.end as usize];
                let name = U::text(units).to_string().to_ascii_lowercase();
                !token.has(flag::ALTERED) && names.contains(&name.as_str())
            })
        };
        if text.source.is(function, "selector") {
            let mut selectors = Selectors::default();
            let mut parser = SelectorParser::new(within.clone(), Relative::No, true, &selectors);
            let namespaces = Namespaces::default();
            let reading = Reading {
                store: self.0,
                namespaces: &namespaces,
                quirks: false,
                nesting: None,
            };
            let read = parser.step(text, reading, &mut selectors, &mut Work::new(u32::MAX));
            // One complex selector, and no list.
            let single = text.find(within.clone(), |kind| kind == Kind::Comma) >= within.end;
            return truth(single && matches!(read, Poll::Ready(Some(_))));
        }
        if text.source.is(function, "font-tech") {
            return truth(named(Kind::Ident, TECHNOLOGIES));
        }
        if text.source.is(function, "font-format") {
            return truth(named(Kind::Ident, FORMATS));
        }
        if text.source.is(function, "at-rule") {
            return truth(named(Kind::AtKeyword, RULES));
        }
        None
    }
}

/// Whether the condition of `span` holds; none where it is none. What is not known of here is not supported.
pub fn condition<U: Unit>(store: &Store, text: Text<'_, U>, span: Span) -> Option<bool> {
    let mut reader = ConditionReader::new(text.trimmed(span), false);
    let read = reader.step(text, &mut Reads(store), &mut Work::new(u32::MAX));
    let Poll::Ready(condition) = read else {
        panic!("a condition of 2^32 tokens");
    };
    Some(condition?.evaluate(Some(false), |test| Some(test == 1)) == Some(true))
}

/// css-cascade-5 §2: what stands in the `supports()` of an import: a condition, or a declaration without brackets around it.
pub fn imported<U: Unit>(store: &Store, text: Text<'_, U>, span: Span) -> bool {
    condition(store, text, span.clone()).unwrap_or_else(|| {
        let read = Reads(store).bracket(text, span);
        matches!(read, Some((Op::Test(1), _)))
    })
}

/// `CSS.supports(conditionText)`: §8 "or if it is a supports condition within parentheses".
pub fn text<U: Unit>(store: &Store, text: Text<'_, U>) -> bool {
    let whole = text.trimmed(0..text.end());
    match condition(store, text, whole.clone()) {
        Some(holds) => holds,
        None => matches!(
            <Reads<'_> as Tests<U>>::bracket(&mut Reads(store), text, whole),
            Some((Op::Test(1), _))
        ),
    }
}
