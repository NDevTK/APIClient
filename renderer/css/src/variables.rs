//! css-variables-1 §2 and §3: the custom properties of an element, and the arbitrary substitution functions of css-values-5 §8.
//!
//! Residual. Not covered: `if()` and functions that a page defines, which make a value invalid. The next diff builds them on the pieces
//! here. Absence shows as: a declaration with one of them has no effect.

use crate::containers;
use crate::keywords::Keyword;
use crate::parser::{Span, Text as Read};
use crate::registered::Syntax;
use crate::token::{Kind as TokenKind, Source};
use crate::tokenizer::Tokens;
use crate::unit::Unit;
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use std::collections::HashMap;
use std::sync::Arc;

/// The custom properties that an element has: its own, and behind them those of the elements around. None is a value that is invalid
/// at computed-value time.
#[derive(Default, Debug)]
pub struct Variables {
    around: Option<Arc<Variables>>,
    own: Own,
    depth: u32,
    /// The text of one of them, or of one that an own one stands before, may have a unit that is relative to a container.
    pub(crate) may_ask: bool,
}

/// Custom properties with their values.
pub type Own = HashMap<Name, Option<Arc<Text>>, Seeded>;

/// Rows that are looked through for one name.
const DEEPEST: u32 = 3;

impl Variables {
    pub fn get(&self, name: Name) -> Option<&Arc<Text>> {
        let mut at = Some(self);
        while let Some(variables) = at {
            if let Some(value) = variables.own.get(&name) {
                return value.as_ref();
            }
            at = variables.around.as_deref();
        }
        None
    }

    /// Those of an element in one that has `around`: the same, if nothing of `own` is another value.
    pub fn with(around: &Arc<Variables>, own: Own) -> Arc<Variables> {
        if own
            .iter()
            .all(|(name, value)| around.get(*name) == value.as_ref())
        {
            return around.clone();
        }
        let mut texts = own.values().flatten();
        let may_ask = around.may_ask || texts.any(|text| containers::names_unit(text));
        let (mut own, mut around) = (own, around.clone());
        // All but the outermost row are copied, which has most of them on most pages.
        while around.depth + 1 >= DEEPEST || around.own.len() < own.len() {
            for (name, value) in &around.own {
                own.entry(*name).or_insert_with(|| value.clone());
            }
            match &around.around {
                Some(next) => around = next.clone(),
                None => {
                    return Arc::new(Variables {
                        around: None,
                        own,
                        depth: 0,
                        may_ask,
                    });
                }
            }
        }
        Arc::new(Variables {
            depth: around.depth + 1,
            around: Some(around),
            own,
            may_ask,
        })
    }

    /// Whether both rows of two that have the same behind them say the same. Others that do may count as different.
    pub fn are_same(one: &Arc<Variables>, other: &Arc<Variables>) -> bool {
        let is_same = |a: &Option<Arc<Variables>>, b: &Option<Arc<Variables>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        Arc::ptr_eq(one, other) || is_same(&one.around, &other.around) && one.own == other.own
    }

    /// All names that have a value, once each.
    pub fn names(&self) -> Vec<Name> {
        let mut seen: HashMap<Name, bool, Seeded> = HashMap::default();
        let mut at = Some(self);
        while let Some(variables) = at {
            for (name, value) in &variables.own {
                seen.entry(*name).or_insert(value.is_some());
            }
            at = variables.around.as_deref();
        }
        let some = seen.into_iter().filter(|(_, some)| *some);
        some.map(|(name, _)| name).collect()
    }
}

/// What a value is put together from, a function before its fallback.
#[derive(Clone, Debug)]
enum Piece {
    /// Units as they stand.
    Units(std::ops::Range<u32>),
    /// The value of the custom property, or the pieces before the index if it has none and a fallback is written.
    Variable(Name, Option<u32>),
    /// The value of the environment variable, likewise.
    Environment(Name, Option<u32>),
    /// The attribute's text as a value of the kind, likewise.
    Attribute(Name, Arc<Kind>, Option<u32>),
    Unbuilt,
}

/// css-values-5 §8.7: what an attribute's text is read as.
#[derive(Debug)]
enum Kind {
    /// A string.
    Raw,
    Number,
    /// A number with this unit behind it.
    Unit(String),
    Typed(Syntax),
}

/// What is known of a custom property.
pub enum Known {
    /// None where it has no value.
    Value(Option<Arc<Text>>),
    /// It is found first.
    Waits,
}

/// What the values of an element are put together from beside their own text.
pub struct Sources<'a> {
    pub variable: &'a dyn Fn(Name) -> Known,
    /// The text of an attribute of the element, by its name.
    pub attribute: &'a dyn Fn(Name) -> Option<Text>,
}

/// How far a value is put together.
#[derive(Default)]
pub struct Putting {
    to: Vec<u16>,
    /// The next piece.
    at: usize,
    is_invalid: bool,
}

pub enum Put {
    /// It goes on once this custom property is known.
    Asks(Name),
    /// The text with all put in, or none where it is invalid at computed-value time.
    Done(Option<Text>),
}

/// A value that holds a substitution, cut into pieces.
#[derive(Debug)]
pub struct Cut {
    text: Text,
    pieces: Vec<Piece>,
}

impl Cut {
    /// None where the text holds none.
    pub fn of(store: &Store, text: &Text) -> Option<Cut> {
        let cut = match text {
            Text::Latin1(units) => pieces(store, &units[..]),
            Text::Units(units) => pieces(store, &units[..]),
        };
        cut.map(|pieces| Cut {
            text: text.clone(),
            pieces,
        })
    }

    /// The custom properties that it names.
    pub fn names(&self) -> impl Iterator<Item = Name> + '_ {
        self.pieces.iter().filter_map(|piece| match piece {
            Piece::Variable(name, _) => Some(*name),
            _ => None,
        })
    }

    /// Goes on. The names behind one that is invalid are asked for all the same, since they may be in a cycle with this. `is_in_cycle`: it is
    /// known to be, and as in Chrome 159 no fallback behind that counts any more.
    pub fn step(
        &self,
        store: &Store,
        from: &Sources<'_>,
        own: &mut Putting,
        is_in_cycle: bool,
    ) -> Put {
        let Putting { to, at, is_invalid } = own;
        let own: Vec<u16> = self.text.units().collect();
        // Behind what was put in a token begins, and before it one ends.
        let mut put = |units: &[u16]| {
            let joins = to
                .last()
                .zip(units.first())
                .is_some_and(|(a, b)| may_join(*a, *b));
            if joins {
                to.extend("/**/".encode_utf16());
            }
            to.extend(units);
            to.len() <= MOST
        };
        while let Some(piece) = self.pieces.get(*at) {
            *at += 1;
            let (value, fallback) = match piece {
                Piece::Units(range) => {
                    *is_invalid |= !put(&own[range.start as usize..range.end as usize]);
                    continue;
                }
                Piece::Variable(name, fallback) => match (from.variable)(*name) {
                    Known::Value(value) => (value, fallback),
                    Known::Waits => {
                        *at -= 1;
                        return Put::Asks(*name);
                    }
                },
                Piece::Environment(name, fallback) => (environment(store, *name), fallback),
                Piece::Attribute(name, kind, fallback) => {
                    let text = (from.attribute)(*name);
                    let value = attribute(store, kind, text, fallback.is_some());
                    (value.map(Arc::new), fallback)
                }
                Piece::Unbuilt => {
                    *is_invalid = true;
                    continue;
                }
            };
            match (value, fallback) {
                (Some(value), behind) => {
                    *is_invalid |= !put(&value.units().collect::<Vec<_>>());
                    *at = behind.map_or(*at, |behind| behind as usize);
                }
                (None, Some(behind)) if is_in_cycle => {
                    (*is_invalid, *at) = (true, *behind as usize);
                }
                (None, Some(_)) => {}
                (None, None) => *is_invalid = true,
            }
        }
        Put::Done((!*is_invalid).then(|| Text::from_units(to)))
    }
}

/// css-variables-1 §3: a value too long is invalid. As many units as Chrome 159 allows.
const MOST: usize = 1 << 21;

/// Whether two units of two tokens could be read as one token.
fn may_join(before: u16, behind: u16) -> bool {
    let word = |unit: u16| {
        unit >= 0x80
            || u8::try_from(unit)
                .is_ok_and(|b| b.is_ascii_alphanumeric() || b"-_\\#@.+%".contains(&b))
    };
    word(before) && (word(behind) || behind == 0x28) || (before, behind) == (0x2F, 0x2A)
}

/// css-env-1 §2: what Chrome 159 has on a screen without cut-outs.
fn environment(store: &Store, name: Name) -> Option<Arc<Text>> {
    let name = store.text(name).to_string();
    let zero = [
        "safe-area-inset-",
        "safe-area-max-inset-",
        "keyboard-inset-",
    ];
    let is = zero.iter().any(|start| name.starts_with(start));
    is.then(|| Arc::new(Text::from("0px")))
}

fn pieces<U: Unit>(store: &Store, units: &[U]) -> Option<Vec<Piece>> {
    let mut tokens = Tokens::default();
    let read = tokens.step(units, &mut Work::new(u32::MAX));
    assert!(read, "a text of 2^32 units");
    let text = Read {
        source: Source { units },
        tokens: &tokens.list,
    };
    let mut pieces = Vec::new();
    let mut last = 0;
    // The functions whose fallbacks are being cut: each with its piece and the index of its closing bracket.
    let mut open: Vec<(usize, u32)> = Vec::new();
    let mut at = 0;
    let end = text.end();
    let mut found = false;
    let units_to = |pieces: &mut Vec<Piece>, from: u32, to: u32| {
        if from < to {
            pieces.push(Piece::Units(from..to));
        }
    };
    loop {
        while let Some((piece, close)) = open.last().copied().filter(|(_, close)| *close <= at) {
            let token = text.tokens.get(close as usize);
            units_to(
                &mut pieces,
                last,
                token.map_or(units.len() as u32, |t| t.start),
            );
            last = token.map_or(units.len() as u32, |t| t.end);
            at = at.max(close + 1);
            let behind = pieces.len() as u32;
            let (Piece::Variable(_, to) | Piece::Environment(_, to) | Piece::Attribute(_, _, to)) =
                &mut pieces[piece]
            else {
                unreachable!("only these have a fallback");
            };
            *to = Some(behind);
            open.pop();
        }
        if at >= end {
            break;
        }
        let token = text.tokens[at as usize];
        if token.kind != TokenKind::Function || !crate::declaration::is_substitution(text, token) {
            at += 1;
            continue;
        }
        found = true;
        units_to(&mut pieces, last, token.start);
        let close = token.link.min(end);
        let name = text.skip_spaces(at + 1);
        let comma = text.find(at + 1..close, |kind| kind == TokenKind::Comma);
        let of = |piece: fn(Name, Option<u32>) -> Piece| {
            let name = Text::from_units(&text.source.name(text.tokens[name as usize]));
            piece(store.intern(name), None)
        };
        let piece = if text.source.is(token, "var") {
            of(Piece::Variable)
        } else if text.source.is(token, "env") {
            of(Piece::Environment)
        } else if text.source.is(token, "attr") {
            let behind = text.skip_spaces(name + 1).min(comma.min(close));
            match kind(text, text.trimmed(behind..comma.min(close))) {
                Some(kind) => {
                    let name = Text::from_units(&text.source.name(text.tokens[name as usize]));
                    Piece::Attribute(store.intern(name), Arc::new(kind), None)
                }
                None => Piece::Unbuilt,
            }
        } else {
            Piece::Unbuilt
        };
        let unbuilt = matches!(piece, Piece::Unbuilt);
        pieces.push(piece);
        if comma < close && !unbuilt {
            open.push((pieces.len() - 1, close));
            at = text.skip_spaces(comma + 1).min(close);
            last = text.tokens[comma as usize]
                .end
                .max(match text.tokens.get(at as usize) {
                    Some(token) => token.start,
                    None => units.len() as u32,
                });
            continue;
        }
        last = text
            .tokens
            .get(close as usize)
            .map_or(units.len() as u32, |t| t.end);
        at = close + 1;
    }
    units_to(&mut pieces, last, units.len() as u32);
    found.then_some(pieces)
}

/// What stands behind the attribute's name.
fn kind<U: Unit>(text: Read<'_, U>, span: Span) -> Option<Kind> {
    let Some(token) = text.get(span.start).filter(|_| !span.is_empty()) else {
        return Some(Kind::Raw);
    };
    if text.source.is_delim(token, b'%') {
        return Some(Kind::Unit("%".into()));
    }
    if !matches!(token.kind, TokenKind::Ident | TokenKind::Function) {
        return None;
    }
    let word = String::from_utf16_lossy(&text.source.name(token)).to_ascii_lowercase();
    match token.kind {
        TokenKind::Ident if word == "raw-string" => Some(Kind::Raw),
        TokenKind::Ident if word == "number" => Some(Kind::Number),
        TokenKind::Ident => crate::numeric::Unit::of(&word).map(|_| Kind::Unit(word)),
        TokenKind::Function if word == "type" => {
            let inside = text.trimmed(span.start + 1..token.link.min(span.end));
            let units = &text.source.units;
            let first = text.tokens.get(inside.start as usize)?.start as usize;
            let last = text.tokens[inside.end as usize - 1].end as usize;
            let syntax = U::text(&units[first..last]).to_string();
            Syntax::read(&syntax).map(Kind::Typed)
        }
        _ => None,
    }
}

/// The number that a text begins with. As in Chrome 159 its first token is one, and what stands behind that says nothing.
fn leading<U: Unit>(units: &[U]) -> Option<String> {
    let mut tokens = Tokens::default();
    let read = tokens.step(units, &mut Work::new(u32::MAX));
    assert!(read, "a text of 2^32 units");
    let first = tokens.list.first();
    let first = first.filter(|token| token.kind == TokenKind::Number)?;
    let mut to = String::new();
    crate::numeric::write(Source { units }.number(*first), &mut to);
    Some(to)
}

/// The attribute's text as a value: none where there is none, or it is not of the kind.
fn attribute(store: &Store, kind: &Kind, text: Option<Text>, has_fallback: bool) -> Option<Text> {
    let Some(text) = text else {
        // css-values-5 §8.7: a string is empty then, unless something else is said.
        let is_raw = matches!(kind, Kind::Raw) && !has_fallback;
        return is_raw.then(|| Text::from("\"\""));
    };
    let number = || match &text {
        Text::Latin1(units) => leading(&units[..]),
        Text::Units(units) => leading(&units[..]),
    };
    match kind {
        Kind::Raw => {
            let mut to = Vec::new();
            crate::serialize::string(text.units(), &mut to);
            Some(Text::from_units(&to))
        }
        Kind::Number => number().map(|number| Text::from(&number[..])),
        Kind::Unit(unit) => number().map(|number| Text::from(format!("{number}{unit}").as_str())),
        Kind::Typed(syntax) => syntax.accepts(store, &text).then_some(text),
    }
}

/// The whole of a text that is read again.
pub fn whole<U: Unit>(text: Read<'_, U>) -> Span {
    text.trimmed(0..text.end())
}

/// The CSS-wide keyword that a text comes to once all is put in, if it is one and nothing else.
pub fn wide(text: &Text) -> Option<Keyword> {
    fn read<U: Unit>(units: &[U]) -> Option<Keyword> {
        let mut tokens = Tokens::default();
        let read = tokens.step(units, &mut Work::new(u32::MAX));
        assert!(read, "a text of 2^32 units");
        let text = Read {
            source: Source { units },
            tokens: &tokens.list,
        };
        let own = whole(text);
        let token = text.get(own.start).filter(|_| own.len() == 1)?;
        let is_word = token.kind == TokenKind::Ident;
        is_word.then(|| crate::keywords::wide(&text.source.name_text(token).to_string()))?
    }
    // Most values begin with something else.
    let space = |unit: &u16| matches!(unit, 0x20 | 0x09 | 0x0A | 0x0C | 0x0D);
    let first = text.units().find(|unit| !space(unit))?;
    let may_be = |unit: u8| b"iurIUR\\/".contains(&unit);
    u8::try_from(first).is_ok_and(may_be).then_some(())?;
    match text {
        Text::Latin1(units) => read(&units[..]),
        Text::Units(units) => read(&units[..]),
    }
}
