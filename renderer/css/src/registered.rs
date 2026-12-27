//! css-properties-values-api-1 §2 Registered Custom Properties and §5 Syntax Strings: what `@property` says of a custom property, and
//! what a value of one comes to.

use crate::compute::{Computing, Context, Environment};
use crate::grammar::Grammar;
use crate::parser::Text as Read;
use crate::reader::{Reader, Reading};
use crate::token::{Kind, Source};
use crate::tokenizer::Tokens;
use crate::unit::Unit;
use crate::value::Values;
use crate::value_text;
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use std::sync::Arc;
use std::task::Poll;

/// A type that a syntax string can name, alone, with `+` and with `#`.
pub(crate) const TYPES: [(&str, [&str; 3]); 15] = [
    ("angle", ["<angle>", "<angle>+", "<angle>#"]),
    ("color", ["<color>", "<color>+", "<color>#"]),
    (
        "custom-ident",
        ["<custom-ident>", "<custom-ident>+", "<custom-ident>#"],
    ),
    ("image", ["<image>", "<image>+", "<image>#"]),
    ("integer", ["<integer>", "<integer>+", "<integer>#"]),
    ("length", ["<length>", "<length>+", "<length>#"]),
    (
        "length-percentage",
        [
            "<length-percentage>",
            "<length-percentage>+",
            "<length-percentage>#",
        ],
    ),
    ("number", ["<number>", "<number>+", "<number>#"]),
    (
        "percentage",
        ["<percentage>", "<percentage>+", "<percentage>#"],
    ),
    (
        "resolution",
        ["<resolution>", "<resolution>+", "<resolution>#"],
    ),
    ("string", ["<string>", "<string>+", "<string>#"]),
    ("time", ["<time>", "<time>+", "<time>#"]),
    (
        "transform-function",
        [
            "<transform-function>",
            "<transform-function>+",
            "<transform-function>#",
        ],
    ),
    (
        "transform-list",
        ["<transform-list>", "<transform-list>", "<transform-list>"],
    ),
    ("url", ["<url>", "<url>+", "<url>#"]),
];

#[derive(Clone, PartialEq, Debug)]
enum Component {
    /// By its place in `TYPES` and the multiplier's.
    Type(u8, u8),
    /// The word itself, with a multiplier.
    Word(Text, u8),
}

/// None is `*`, any value.
#[derive(Clone, PartialEq, Debug)]
pub struct Syntax(Option<Vec<Component>>);

#[derive(Clone, PartialEq, Debug)]
pub struct Registered {
    pub name: Name,
    pub syntax: Syntax,
    pub inherits: bool,
    pub initial: Option<Arc<Text>>,
}

impl Syntax {
    /// §5.4.2 Consume a syntax definition.
    pub fn read(text: &str) -> Option<Syntax> {
        let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0C']);
        if text == "*" {
            return Some(Syntax(None));
        }
        let component = |part: &str| {
            let part = part.trim_matches([' ', '\t', '\n', '\r', '\x0C']);
            let (name, multiplier) = match part.as_bytes().last()? {
                b'+' => (&part[..part.len() - 1], 1),
                b'#' => (&part[..part.len() - 1], 2),
                _ => (part, 0),
            };
            if let Some(name) = name.strip_prefix('<') {
                let name = name.strip_suffix('>')?;
                let at = TYPES.iter().position(|(own, _)| *own == name)?;
                let is_list = name == "transform-list";
                return (!is_list || multiplier == 0)
                    .then_some(Component::Type(at as u8, multiplier));
            }
            let units: Vec<u16> = name.encode_utf16().collect();
            let mut tokens = Tokens::default();
            let read = tokens.step(&units[..], &mut Work::new(u32::MAX));
            let source = Source { units: &units[..] };
            let [token] = tokens.list[..] else {
                return None;
            };
            let is_word = read && token.kind == Kind::Ident && !is_wide(&source.name(token));
            is_word.then(|| Component::Word(Text::from_units(&source.name(token)), multiplier))
        };
        let all: Option<Vec<Component>> = text.split('|').map(component).collect();
        all.map(|all| Syntax(Some(all)))
    }

    pub fn is_any(&self) -> bool {
        self.0.is_none()
    }

    /// §2.1 "computationally independent": the value comes to the same whatever is around it. As in Chrome 159 a gradient and a transform
    /// function by itself are not asked.
    pub fn is_independent(&self, store: &Store, value: &Text) -> bool {
        const ASKED: [&str; 3] = ["length", "length-percentage", "transform-list"];
        let is_asked = |of: &Component| matches!(of, Component::Type(at, _) if ASKED.contains(&TYPES[usize::from(*at)].0));
        if !self.0.iter().flatten().any(is_asked) {
            return true;
        }
        let environment = Environment::default();
        let here = Context::outside(&environment);
        let other = Context {
            size: here.size * 3.0,
            line: here.line * 5.0,
            root_size: here.root_size * 7.0,
            root_line: here.root_line * 11.0,
            place: &|| (5, 7),
            containers: &|| [Some(13.0), Some(17.0)],
            ..here
        };
        self.computed(store, &here, value) == self.computed(store, &other, value)
    }

    /// Whether what a value comes to goes by the size of the element's own font, and by the height of its lines.
    pub fn asks_font(&self, store: &Store, context: &Context<'_>, value: &Text) -> [bool; 2] {
        // Few values have such a unit: a digit stands before it.
        let units: Vec<u16> = value.units().collect();
        let is_one = |pair: &[u16]| {
            let [digit, letter] = [pair[0], pair[1]].map(|unit| u8::try_from(unit).unwrap_or(0));
            digit.is_ascii_digit() && b"ecil".contains(&letter.to_ascii_lowercase())
        };
        if self.is_any() || !units.windows(2).any(is_one) {
            return [false; 2];
        }
        let own = self.computed(store, context, value);
        let (size, line) = (context.size * 3.0 + 1.0, context.line * 3.0 + 1.0);
        let others = [Context { size, ..*context }, Context { line, ..*context }];
        others.map(|other| self.computed(store, &other, value) != own)
    }

    /// Whether a value is of the syntax.
    pub fn accepts(&self, store: &Store, value: &Text) -> bool {
        let environment = Environment::default();
        self.computed(store, &Context::outside(&environment), value)
            .is_some()
    }

    /// §2.4 Computed Value-Time Behavior: the text of what the value comes to, or none where it is not of the syntax.
    pub fn computed(&self, store: &Store, context: &Context<'_>, value: &Text) -> Option<Text> {
        let Some(components) = &self.0 else {
            return Some(value.clone());
        };
        match value {
            Text::Latin1(units) => computed(components, store, context, &units[..]),
            Text::Units(units) => computed(components, store, context, &units[..]),
        }
    }
}

fn is_wide(name: &[u16]) -> bool {
    let name = String::from_utf16_lossy(name).to_ascii_lowercase();
    let words = [
        "initial",
        "inherit",
        "unset",
        "revert",
        "revert-layer",
        "default",
    ];
    words.contains(&name.as_str())
}

fn computed<U: Unit>(
    components: &[Component],
    store: &Store,
    context: &Context<'_>,
    units: &[U],
) -> Option<Text> {
    let mut tokens = Tokens::default();
    let read = tokens.step(units, &mut Work::new(u32::MAX));
    assert!(read, "a text of 2^32 units");
    let text = Read {
        source: Source { units },
        tokens: &tokens.list,
    };
    let span = text.trimmed(0..text.end());
    components.iter().find_map(|component| match component {
        Component::Word(word, multiplier) => {
            let mut at = span.start;
            let mut words = Vec::new();
            while at < span.end {
                let token = text.tokens[at as usize];
                let is = token.kind == Kind::Ident && word.units().eq(text.source.name(token));
                if !is {
                    return None;
                }
                words.push(word.to_string());
                at = text.skip_spaces(at + 1);
                if at < span.end && *multiplier == 2 {
                    if text.tokens[at as usize].kind != Kind::Comma {
                        return None;
                    }
                    at = text.skip_spaces(at + 1);
                }
            }
            let one = words.len() == 1 || *multiplier > 0 && !words.is_empty();
            let between = if *multiplier == 2 { ", " } else { " " };
            one.then(|| Text::from(words.join(between).as_str()))
        }
        Component::Type(at, multiplier) => {
            let step = Grammar::get().typed(*at, *multiplier);
            let mut values = Values::default();
            let mut reader = Reader::new(step, span.clone());
            let reading = Reading {
                store,
                quirks: false,
            };
            let found = loop {
                let mut work = Work::new(u32::MAX);
                if let Poll::Ready(found) = reader.step(text, reading, &mut values, &mut work) {
                    break found?;
                }
            };
            let mut computing = Computing {
                context,
                from: &values,
                to: Values::default(),
                current: None,
                is_invalid: false,
                base: None,
            };
            let items = computing.of_a_type(&found.items);
            Some(Text::from_units(&value_text::write(
                store,
                &computing.to,
                &items,
            )))
        }
    })
}
