//! The syntax, by the cases of css-parsing-tests (github.com/CourtBouillon/css-parsing-tests, CC0) and by cases of its own, each read in
//! one step and in many, out of both forms of a text where it has both.

#[path = "../common/json.rs"]
mod json;

use json::Json;
use renderer_base::Work;
use renderer_css::parser::{Begun, Contents, Declared, Grammar, Parser, Span, Text};
use renderer_css::token::{Kind, Source, Token, flag};
use renderer_css::tokenizer::{Tokens, unicode_range};
use renderer_css::unit::Unit;
use std::task::Poll;

fn tokens<U: Unit>(units: &[U], work: u32) -> Vec<Token> {
    let mut tokens = Tokens::default();
    while !tokens.step(units, &mut Work::new(work)) {}
    tokens.list
}

/// The component values of a span as the cases write them.
fn values<U: Unit>(text: Text<'_, U>, span: Span) -> Vec<Json> {
    let mut values = Vec::new();
    let mut at = span.start;
    while at < span.end {
        let token = text.get(at).expect("a token of the span");
        let behind = text.behind(at);
        value(text, at, token, &mut values);
        at = behind;
    }
    values
}

fn value<U: Unit>(text: Text<'_, U>, at: u32, token: Token, to: &mut Vec<Json>) {
    let source = text.source;
    let name = || Json::Text(source.name(token));
    let tagged = |tag: &str, rest: Vec<Json>| Json::List([vec![Json::text(tag)], rest].concat());
    let error = |what: &str| tagged("error", vec![Json::text(what)]);
    let block = |tag: &str| tagged(tag, values(text, at + 1..token.link.min(text.end())));
    let number = |tag: &str| {
        let written = token.start as usize..token.link as usize;
        let written = source.units[written].iter().map(|u| u.unit()).collect();
        let kind = if token.has(flag::INTEGER) {
            "integer"
        } else {
            "number"
        };
        tagged(
            tag,
            vec![
                Json::Text(written),
                Json::Number(source.number(token)),
                Json::text(kind),
            ],
        )
    };
    let made = match token.kind {
        Kind::Ident => tagged("ident", vec![name()]),
        Kind::AtKeyword => tagged("at-keyword", vec![name()]),
        Kind::Hash => {
            let kind = if token.has(flag::ID) {
                "id"
            } else {
                "unrestricted"
            };
            tagged("hash", vec![name(), Json::text(kind)])
        }
        Kind::Function => {
            let inside = values(text, at + 1..token.link.min(text.end()));
            tagged("function", [vec![name()], inside].concat())
        }
        Kind::String => {
            to.push(tagged("string", vec![Json::Text(source.text(token))]));
            if token.has(flag::UNCLOSED) {
                to.push(error("eof-in-string"));
            }
            return;
        }
        Kind::Url => {
            to.push(tagged("url", vec![Json::Text(source.text(token))]));
            if token.has(flag::UNCLOSED) {
                to.push(error("eof-in-url"));
            }
            return;
        }
        Kind::BadString => error("bad-string"),
        Kind::BadUrl => error("bad-url"),
        Kind::CloseRound => error(")"),
        Kind::CloseSquare => error("]"),
        Kind::CloseCurly => error("}"),
        Kind::OpenRound => block("()"),
        Kind::OpenSquare => block("[]"),
        Kind::OpenCurly => block("{}"),
        Kind::Number => number("number"),
        Kind::Percentage => number("percentage"),
        Kind::Dimension => match number("dimension") {
            Json::List(list) => Json::List([list, vec![name()]].concat()),
            other => other,
        },
        Kind::Whitespace => Json::text(" "),
        Kind::Delim | Kind::Cdo | Kind::Cdc | Kind::Colon | Kind::Semicolon | Kind::Comma => {
            let written = &source.units[token.start as usize..token.end as usize];
            Json::Text(written.iter().map(|u| u.unit()).collect())
        }
    };
    to.push(made);
}

/// What the cases expect, with what the standard has changed since: two delimiters where a match had a token of its own.
fn modern(expected: &Json) -> Json {
    let Json::List(list) = expected else {
        return expected.clone();
    };
    let old = ["~=", "|=", "^=", "$=", "*=", "||"].map(Json::text);
    let each = list.iter().flat_map(|v| match v {
        Json::Text(units) if old.contains(v) => {
            units.iter().map(|u| Json::Text(vec![*u])).collect()
        }
        v => vec![modern(v)],
    });
    Json::List(each.collect())
}

fn cases(text: &str) -> Vec<(Vec<u16>, Json)> {
    let cases = Json::read(text);
    let pairs = cases.list().as_chunks::<2>().0;
    pairs
        .iter()
        .map(|[input, output]| (input.units().to_vec(), output.clone()))
        .collect()
}

/// Runs the case in one step and in steps of one unit, as 16-bit units and, where it fits, as bytes.
fn each_way(
    input: &[u16],
    check: impl Fn(&dyn Fn(u32) -> Json, u32),
    run: impl Fn(&[u16], u32) -> Json,
    narrow: impl Fn(&[u8], u32) -> Json,
) {
    let bytes: Option<Vec<u8>> = input.iter().map(|u| u8::try_from(*u).ok()).collect();
    for work in [u32::MAX, 1] {
        check(&|work| run(input, work), work);
        if let Some(bytes) = &bytes {
            check(&|work| narrow(bytes, work), work);
        }
    }
}

macro_rules! each_way {
    ($input:expr, $expected:expr, $of:path) => {
        each_way(
            $input,
            |run, work| {
                let input = String::from_utf16_lossy($input);
                assert_eq!(&run(work), $expected, "{input:?} in steps of {work}");
            },
            $of,
            $of,
        )
    };
}

fn component_values<U: Unit>(units: &[U], work: u32) -> Json {
    let tokens = tokens(units, work);
    let text = Text {
        source: Source { units },
        tokens: &tokens,
    };
    Json::List(values(text, 0..text.end()))
}

#[test]
fn component_value_list() {
    let cases = cases(include_str!(
        "../css-parsing-tests/component_value_list.json"
    ));
    let ranges = |json: &Json| json.list().iter().any(|v| v.is("unicode-range"));
    // Since those were written only the descriptor of that name reads a range (css-syntax-3 §4.3.1): `unicode_ranges` below.
    let (old, cases): (Vec<_>, Vec<_>) = cases
        .into_iter()
        .partition(|(_, expected)| ranges(expected));
    assert_eq!((cases.len(), old.len()), (41, 9));
    for (input, expected) in cases {
        each_way!(&input, &modern(&expected), component_values);
    }
}

/// Everything is valid, and a block is not read but written down as it stands.
#[derive(Default)]
struct Plain {
    found: Vec<Json>,
    /// Style rules are nested: their contents are read in turn.
    nested: bool,
    open: Vec<Vec<Json>>,
    asked: bool,
}

impl Plain {
    /// Each question is asked twice.
    fn rests(&mut self) -> bool {
        self.asked = !self.asked;
        self.asked
    }

    fn put(&mut self, item: Json) {
        match self.open.last_mut() {
            Some(open) => open.push(item),
            None => self.found.push(item),
        }
    }

    fn block<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        tag: Vec<Json>,
        prelude: &Span,
    ) -> Poll<Begun<()>> {
        let open =
            (prelude.end..text.end()).find(|at| text.tokens[*at as usize].kind == Kind::OpenCurly);
        if self.nested {
            self.open.push(tag);
            return Poll::Ready(Some(((), Contents::Mixed)));
        }
        let block = open.map(|at| {
            Json::List(values(
                text,
                at + 1..text.tokens[at as usize].link.min(text.end()),
            ))
        });
        self.put(Json::List(
            [tag, vec![block.unwrap_or(Json::Null)]].concat(),
        ));
        Poll::Ready(None)
    }
}

impl<U: Unit> Grammar<U> for Plain {
    type Context = ();

    fn declaration(
        &mut self,
        text: Text<'_, U>,
        _: (),
        d: Declared,
        behind_rule: bool,
        _: &mut Work,
    ) -> Poll<bool> {
        if self.rests() {
            return Poll::Pending;
        }
        if behind_rule && self.nested {
            self.put(Json::text("&"));
        }
        let name = Json::Text(text.source.name(text.tokens[d.name as usize]));
        let value = Json::List(values(text, d.value));
        self.put(Json::List(vec![
            Json::text("declaration"),
            name,
            value,
            Json::Bool(d.important),
        ]));
        Poll::Ready(true)
    }

    fn rule(&mut self, text: Text<'_, U>, _: (), prelude: Span, _: &mut Work) -> Poll<Begun<()>> {
        if self.rests() {
            return Poll::Pending;
        }
        let tag = vec![
            Json::text("qualified rule"),
            Json::List(values(text, prelude.clone())),
        ];
        self.block(text, tag, &prelude)
    }

    fn at_rule(
        &mut self,
        text: Text<'_, U>,
        _: (),
        name: u32,
        prelude: Span,
        block: bool,
        _: &mut Work,
    ) -> Poll<Begun<()>> {
        if self.rests() {
            return Poll::Pending;
        }
        let name = Json::Text(text.source.name(text.tokens[name as usize]));
        let tag = vec![
            Json::text("at-rule"),
            name,
            Json::List(values(text, prelude.clone())),
        ];
        if !block {
            self.put(Json::List([tag, vec![Json::Null]].concat()));
            return Poll::Ready(None);
        }
        self.block(text, tag, &prelude)
    }

    fn end(&mut self, _: Text<'_, U>, (): (), _: Span) {
        let rule = self.open.pop().expect("an open rule");
        self.put(Json::List(rule));
    }
}

fn parse<U: Unit>(units: &[U], work: u32, mut parser: Parser<()>, nested: bool) -> Json {
    let tokens = tokens(units, work);
    let text = Text {
        source: Source { units },
        tokens: &tokens,
    };
    let mut plain = Plain {
        nested,
        ..Plain::default()
    };
    while !parser.step(text, &mut plain, &mut Work::new(work)) {}
    assert!(plain.open.is_empty(), "each rule that began ended");
    Json::List(plain.found)
}

fn sheet<U: Unit>(units: &[U], work: u32) -> Json {
    parse(units, work, Parser::new((), Contents::Rules), false)
}

fn contents<U: Unit>(units: &[U], work: u32) -> Json {
    parse(units, work, Parser::new((), Contents::Mixed), false)
}

fn declarations<U: Unit>(units: &[U], work: u32) -> Json {
    parse(units, work, Parser::new((), Contents::Declarations), false)
}

fn nested<U: Unit>(units: &[U], work: u32) -> Json {
    parse(units, work, Parser::new((), Contents::Rules), true)
}

/// `modern`, without the errors, which nobody is told of, and without the space around a prelude and a value.
fn trimmed(expected: &Json) -> Json {
    let trim = |list: &Json| {
        let mut list = list.list();
        let space = Json::text(" ");
        while list.first() == Some(&space) {
            list = &list[1..];
        }
        while list.last() == Some(&space) {
            list = &list[..list.len() - 1];
        }
        Json::List(list.to_vec())
    };
    let items = expected.list().iter().filter(|item| !item.is("error"));
    let items = items.map(|item| {
        let mut parts = item.list().to_vec();
        let at = if item.is("qualified rule") { 1 } else { 2 };
        parts[at] = trim(&parts[at]);
        modern(&Json::List(parts))
    });
    Json::List(items.collect())
}

#[test]
fn stylesheet() {
    for (input, expected) in cases(include_str!("../css-parsing-tests/stylesheet.json")) {
        each_way!(&input, &trimmed(&expected), sheet);
    }
}

#[test]
fn blocks_contents() {
    for (input, expected) in cases(include_str!("../css-parsing-tests/blocks_contents.json")) {
        each_way!(&input, &trimmed(&expected), contents);
    }
}

#[test]
fn declaration_list() {
    for (input, expected) in cases(include_str!("../css-parsing-tests/declaration_list.json")) {
        each_way!(&input, &trimmed(&expected), declarations);
    }
}

/// css-syntax-3 §5.5.5's lists of declarations and rules, in brief: a name for a declaration, `{}` round a rule's contents, `&` where a
/// list of declarations stands behind a rule.
fn brief(json: &Json) -> String {
    let words = |items: &[Json]| items.iter().map(brief).collect::<Vec<_>>().join(" ");
    let written = |json: &Json| String::from_utf16_lossy(json.units());
    match json {
        Json::Text(_) => written(json),
        _ if json.is("declaration") => written(&json.list()[1]),
        _ if json.is("qualified rule") => format!("{{{}}}", words(&json.list()[2..])),
        _ if json.is("at-rule") => format!(
            "@{}{{{}}}",
            written(&json.list()[1]),
            words(&json.list()[3..])
        ),
        Json::List(items) => words(items),
        other => format!("{other:?}"),
    }
}

#[test]
fn lists_of_declarations_and_rules() {
    let cases = [
        ("a{b:c;d:e}", "{b d}"),
        (
            "a{b:c;&:hover{d:e}f:g;h:i;@media x{j:k}l:m}",
            "{b {d} & f h @media{j} & l}",
        ),
        ("a{&x{}b:c}", "{{} & b}"),
        ("a{b:c;!{}d:e;@{}f:g}", "{b {} & d {} & f}"),
        // A block as the whole value is a declaration's, and one beside something else makes a rule of it.
        ("a{b:{c:d};e:f}", "{b e}"),
        ("a{b:{c:d} !important;e:f}", "{b e}"),
        ("a{b:hover{c:d}e:f}", "{{c} & e}"),
        ("a{b:{c:d}x{e:f}g:h}", "{{c} {e} & g}"),
        ("a{--b:hover{c:d};e:f}", "{--b e}"),
        ("--a:hover{b:c}d{e:f}", "{e}"),
        ("a{b;c:d}", "{c}"),
        ("a{b c}d{e:f}", "{} {e}"),
        ("}a{b:c}", "{b}"),
        ("a{b:(c};d:e}f{g:h}", "{b}"),
        ("<!-- a{<!-- b:c} -->", "{}"),
        ("a{b:c", "{b}"),
        ("@x a{b:c}d", "@x{b}"),
        ("@x{a{b:c}} @y;", "@x{{b}} @y{Null}"),
    ];
    for (input, expected) in cases {
        for work in [u32::MAX, 1] {
            let found = nested(input.as_bytes(), work);
            assert_eq!(brief(&found), expected, "{input}");
        }
    }
}

/// A style attribute's text by Chrome 159: a closing brace is a token like another, and an invalid declaration takes all up to the
/// semicolon along.
#[test]
fn stray_ends_of_declarations() {
    let cases = [
        ("}b:c", ""),
        ("}b:c;d:e", "d"),
        ("b:c;}d:e;f:g", "b f"),
        ("--b:c}d;e:f", "--b e"),
        ("@x } y;d:e", "@x{Null} d"),
        ("@x } y{}d:e", "@x{} d"),
        ("b{c:d}e:f;g:h", "g"),
        ("b:c{}d:e;f:g", "f"),
        ("--b:c{}d:e;f:g", "--b f"),
        ("];b:c", "b"),
        ("b:c;}", "b"),
    ];
    for (input, expected) in cases {
        for work in [u32::MAX, 1] {
            let found = declarations(input.as_bytes(), work);
            assert_eq!(brief(&found), expected, "{input}");
        }
    }
}

/// A string, a url and a comment longer than one piece of them, cut at every place around the pieces' ends.
#[test]
fn long_tokens() {
    let long = "x\\41 ".repeat(9000);
    for shift in 0..8 {
        let shift = " ".repeat(shift);
        let input = format!("{shift}'{long}'url({long})/*{long}*/url({long}(\\) x)a");
        let mut tokens = Tokens::default();
        let mut steps = 0;
        while !tokens.step(input.as_bytes(), &mut Work::new(1)) {
            steps += 1;
        }
        assert!(steps > 12, "{steps} steps");
        let source = Source {
            units: input.as_bytes(),
        };
        let list = &tokens.list[usize::from(!shift.is_empty())..];
        let kinds: Vec<_> = list.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [Kind::String, Kind::Url, Kind::BadUrl, Kind::Ident]);
        let text: Vec<u16> = "xA".repeat(9000).encode_utf16().collect();
        assert!(source.text(list[0]) == text && source.text(list[1]) == text);
    }
}

#[test]
fn unicode_ranges() {
    let cases = [
        ("u+0-7F", Some((0, 0x7F, 6))),
        ("U+26", Some((0x26, 0x26, 4))),
        ("u+4??", Some((0x400, 0x4FF, 5))),
        ("u+??????", Some((0, 0xFF_FFFF, 8))),
        ("u+1234567", Some((0x12_3456, 0x12_3456, 8))),
        ("u+1?-2", Some((0x10, 0x1F, 4))),
        ("u+1-x", Some((1, 1, 3))),
        ("u+", None),
        ("u-1", None),
        ("v+1", None),
    ];
    for (input, expected) in cases {
        let source = Source {
            units: input.as_bytes(),
        };
        assert_eq!(unicode_range(source, 0), expected, "{input}");
    }
}
