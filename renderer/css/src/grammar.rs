//! css-values-4 §2 Value Definition Syntax: the definitions of the properties and of the types they name, read once into the steps
//! of the machine that reads a value (`reader.rs`).
//!
//! Five signs are this table's own. `{1,4}=` leaves out a repetition that says what stands before it. `+center`, `+1x` and `+,`
//! give what the text does not have, `~center` reads what is not given, and `left:start` gives something else for what the text
//! has. `]=zeros` and its like change what the bracket found, by a `Rule`.

use crate::keywords::{Keyword, Keywords};
use crate::numeric::{Measure, Unit};
use crate::properties::{LONGHANDS, SHORTHANDS, longhand};
use crate::types::TYPES;
use crate::value::Item;
use std::collections::HashMap;
use std::sync::OnceLock;

/// A step of the machine. A place is an index in `Grammar::steps`.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// This keyword, given as that one.
    Keyword(Keyword, Keyword),
    /// One of a set, by its index in `Grammar::sets`.
    OneOf(u32),
    Give(Item),
    Skip(Keyword),
    Comma,
    SkipComma,
    SkipSlash,
    Slash,
    /// A value of a basic type.
    Basic(Basic),
    Enter(Keyword),
    /// The end of the function or the brackets.
    Leave,
    OpenSquare,
    /// Goes on here, and there where that fails.
    Split(u32),
    Jump(u32),
    Call(u32),
    /// The end of a definition.
    Return,
    /// What a property of a shorthand begins and ends with.
    Property(u16),
    PropertyEnds,
    /// Repetitions, of which the last ones are left out where they say nothing.
    Trimmed,
    /// What a rule is about, up to `PartsEnd`.
    Ruled(Rule),
    /// The first step of one of several, whose place is its number.
    Part(u8),
    PartsEnd,
    /// `&&` and `||`, by their index in `Grammar::choices`.
    Any(u32),
    /// The one with this number has been read, of the choice.
    Did(u8, u32),
}

/// What becomes of the items in a bracket.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// They are left out where every number in them is zero.
    Zeros,
    /// The parts of `||` stay in the order of the text.
    Written,
    /// Where it is zero pixels.
    ZeroPixels,
    /// Where they say the center.
    Center,
    /// Where they are half a turn.
    Half,
    /// Where nothing but a comma is left of them.
    Comma,
    /// Where they are nothing at all: brackets that hold no name, a one, `0%`, `100%`.
    Empty,
    One,
    Start,
    End,
    /// A colour with two places is two stops of it.
    Twice,
    /// css-anchor-position-1 §3.1.1: an area whose second half says what it is without it.
    Area,
}

const RULES: [(&str, Rule); 12] = [
    ("=zeros", Rule::Zeros),
    ("=written", Rule::Written),
    ("=pixels", Rule::ZeroPixels),
    ("=center", Rule::Center),
    ("=half", Rule::Half),
    ("=comma", Rule::Comma),
    ("=twice", Rule::Twice),
    ("=empty", Rule::Empty),
    ("=one", Rule::One),
    ("=start", Rule::Start),
    ("=end", Rule::End),
    ("=area", Rule::Area),
];

/// Parts that stand in any order.
#[derive(Debug, Default)]
pub struct Choice {
    pub parts: Vec<u32>,
    /// Those without which it is not complete. None where one of them is enough.
    pub needed: Option<u32>,
    pub behind: u32,
}

/// A type that the machine reads by itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Basic {
    Numeric(Numeric),
    /// `<number>` or `<percentage>`, given as a number.
    NumberOrPercentage,
    /// Likewise, from 0 to 1.
    Share,
    /// What a colour's channel is made of: a number, a percentage, an angle, `none`, or one of the first colour's channels, by the
    /// index of their letters in `CHANNELS`.
    Channel(u8),
    /// Likewise for a hue, which is no percentage; the other channels are no angles.
    HueChannel(u8),
    /// The unitless zero, given as an angle.
    Zero,
    /// A name, but none of a set by its index in `Grammar::sets`.
    CustomIdent(u32),
    DashedIdent,
    String,
    /// css-fonts-4 §6.12: a string of four characters.
    Tag,
    /// svg-2 §9.3 Path data in a string.
    Path,
    /// A number taken as an integer, towards zero.
    Truncated,
    Url,
    /// A string that is taken as a url.
    StringUrl,
    HexColor,
    NamedColor,
    /// css-values-5 §10.1 calc-size(): the calculation, and what it is of.
    SizeSum,
    BasisSum,
    /// A family's name: a string, or names that are one string together.
    Family,
    /// A string that is taken as a name.
    StringName,
    AnyValue,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Numeric {
    pub measure: Measure,
    /// A percentage is one too.
    pub percent: bool,
    pub integer: bool,
    /// What is above the range is its end.
    pub clamped: bool,
    /// Whether `anchor()` and `anchor-size()` can stand in it.
    pub anchor: bool,
    pub anchor_size: bool,
    pub from: f32,
    pub to: f32,
}

pub const CHANNELS: [&str; 7] = ["rgb", "hsl", "hwb", "lab", "lch", "xyz", "alpha"];

/// A syntax that a reader is given by itself, for no property.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alone {
    Length,
    Ratio,
    Integer,
    Resolution,
    Number,
}

/// In the order of `Alone`.
const ALONE: [&str; 5] = [
    "<length>",
    "<ratio>",
    "<integer>",
    "<resolution>",
    "<number>",
];

#[derive(Debug, Default)]
pub struct Grammar {
    pub keywords: Keywords,
    pub steps: Vec<Step>,
    pub sets: Vec<Vec<Keyword>>,
    pub choices: Vec<Choice>,
    /// Where the definition of each longhand begins, then of each shorthand.
    pub longhands: Vec<u32>,
    pub shorthands: Vec<u32>,
    alone: Vec<u32>,
    /// Those of `registered::TYPES`, three for each.
    typed: Vec<u32>,
    pub colors: Vec<Keyword>,
}

impl Grammar {
    /// Where the definition begins.
    pub fn alone(&self, syntax: Alone) -> u32 {
        self.alone[syntax as usize]
    }

    pub(crate) fn typed(&self, of: u8, multiplier: u8) -> u32 {
        self.typed[usize::from(of) * 3 + usize::from(multiplier)]
    }

    /// The definitions, read at the first use.
    pub fn get() -> &'static Grammar {
        static GRAMMAR: OnceLock<Grammar> = OnceLock::new();
        GRAMMAR.get_or_init(|| {
            let mut making = Making::default();
            making.make();
            making.grammar
        })
    }
}

#[derive(Default)]
struct Making {
    grammar: Grammar,
    types: HashMap<&'static str, u32>,
    /// Calls of types whose place is not known yet.
    calls: Vec<(usize, &'static str)>,
}

/// Whether the sign opens something that `]` or `)` closes.
fn opens(sign: &str) -> bool {
    sign == "[" || sign.ends_with('(') || sign.ends_with("'[")
}

/// A definition's text, cut into signs.
struct Signs {
    signs: Vec<&'static str>,
    at: usize,
}

impl Signs {
    fn peek(&self) -> &'static str {
        self.signs.get(self.at).copied().unwrap_or("")
    }

    fn next(&mut self) -> &'static str {
        self.at += 1;
        self.signs[self.at - 1]
    }

    fn take(&mut self, sign: &str) -> bool {
        let is = self.peek() == sign;
        self.at += usize::from(is);
        is
    }
}

/// A type may have spaces within its angle brackets; every other sign ends at one, and a bracket's repetition stands behind it.
fn signs(text: &'static str) -> Signs {
    let mut signs = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let end = if rest.starts_with('<') {
            rest.find('>').expect("a type ends") + 1
        } else if let Some(quoted) = rest.strip_prefix('\'') {
            // A bracket itself, or a property's name before one that holds its part.
            let close = quoted.find('\'').expect("a quoted sign ends") + 2;
            close + usize::from(close > 3)
        } else if rest.starts_with(']') {
            1
        } else {
            // A comma is a sign by itself, but for one behind `+` and `~`.
            let word = |c: char| c.is_ascii_alphanumeric() || "-:%+.".contains(c);
            let own = usize::from(rest.starts_with(['~', '=']));
            let end = rest[own..]
                .find(|c| !word(c))
                .map_or(rest.len(), |end| end + own);
            match rest.as_bytes()[end.min(rest.len() - 1)] {
                b',' | b'/' if matches!(&rest[..end], "+" | "~") => 2,
                b'(' => end + 1,
                _ if rest.starts_with("||") || rest.starts_with("&&") => 2,
                b'{' if end == 0 => {
                    let close = rest.find('}').expect("a repetition ends") + 1;
                    close + usize::from(rest[close..].starts_with('='))
                }
                _ => end.max(1),
            }
        };
        signs.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    Signs { signs, at: 0 }
}

impl Making {
    fn make(&mut self) {
        for (name, text) in TYPES {
            let at = self.definition(text);
            let before = self.types.insert(name, at);
            debug_assert!(before.is_none(), "<{name}> is defined twice");
        }
        self.grammar.longhands = LONGHANDS
            .iter()
            .map(|p| self.definition(p.syntax))
            .collect();
        self.grammar.shorthands = SHORTHANDS
            .iter()
            .map(|p| self.definition(p.syntax))
            .collect();
        self.grammar.alone = ALONE.map(|syntax| self.definition(syntax)).to_vec();
        let typed = crate::registered::TYPES.iter().flat_map(|(_, all)| all);
        self.grammar.typed = typed.map(|syntax| self.definition(syntax)).collect();
        for (at, name) in std::mem::take(&mut self.calls) {
            let place = self.types.get(name);
            let place = place.unwrap_or_else(|| panic!("<{name}> has no definition"));
            self.grammar.steps[at] = Step::Call(*place);
        }
        self.grammar.colors = (crate::color::NAMED.iter().map(|(name, _)| *name))
            .chain(crate::color::SYSTEM.iter().copied())
            .map(|name| self.grammar.keywords.put(name))
            .collect();
        self.grammar.colors.sort_unstable();
    }

    fn at(&self) -> u32 {
        self.grammar.steps.len() as u32
    }

    fn put(&mut self, step: Step) -> usize {
        self.grammar.steps.push(step);
        self.grammar.steps.len() - 1
    }

    fn definition(&mut self, text: &'static str) -> u32 {
        let start = self.at();
        let mut signs = signs(text);
        self.either(&mut signs);
        assert_eq!(signs.at, signs.signs.len(), "a sign is left over in {text}");
        self.put(Step::Return);
        start
    }

    /// The signs of one alternative, of one part of `||` or `&&`, or up to a closing bracket: where they end.
    fn end_of(signs: &Signs, ends: &[&str]) -> usize {
        let mut depth = 0;
        let mut at = signs.at;
        while let Some(sign) = signs.signs.get(at) {
            if depth == 0 && (ends.contains(sign) || matches!(*sign, "]" | ")")) {
                break;
            }
            depth += i32::from(opens(sign));
            depth -= i32::from(matches!(*sign, "]" | ")"));
            at += 1;
        }
        at
    }

    /// `a | b`. Keywords beside each other are one step.
    fn either(&mut self, signs: &mut Signs) {
        let mut ends = Vec::new();
        loop {
            let set = self.set(signs);
            let end = Making::end_of(signs, &["|"]);
            let last = signs.signs.get(end) != Some(&"|");
            let split = (!last).then(|| self.put(Step::Split(0)));
            match set {
                Some(set) => {
                    self.grammar.sets.push(set);
                    let set = self.grammar.sets.len() as u32 - 1;
                    self.put(Step::OneOf(set));
                }
                None => self.any(signs, end),
            }
            let Some(split) = split else { break };
            signs.take("|");
            ends.push(self.put(Step::Jump(0)));
            self.grammar.steps[split] = Step::Split(self.at());
        }
        let behind = self.at();
        for end in ends {
            self.grammar.steps[end] = Step::Jump(behind);
        }
    }

    /// Two alternatives or more that are a keyword each. It stands behind them then.
    fn set(&mut self, signs: &mut Signs) -> Option<Vec<Keyword>> {
        let word = |s: &str| {
            s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-')
                && !s.contains([':', '('])
        };
        let mut at = signs.at;
        let mut set = Vec::new();
        while signs.signs.get(at).is_some_and(|s| word(s)) {
            let next = signs.signs.get(at + 1);
            if !matches!(next, None | Some(&("|" | "]" | ")"))) {
                break;
            }
            set.push(self.grammar.keywords.put(signs.signs[at]));
            signs.at = at + 1;
            if next != Some(&"|") {
                break;
            }
            at += 2;
        }
        if set.len() < 2 {
            signs.at -= set.len().min(1);
            return None;
        }
        set.sort_unstable();
        Some(set)
    }

    /// `a || b` and `a && b`, up to `end`. They do not stand beside each other in one bracket.
    fn any(&mut self, signs: &mut Signs, end: usize) {
        let first = Making::end_of(signs, &["|", "||", "&&"]);
        if first == end {
            return self.row(signs, end);
        }
        let all = signs.signs[first] == "&&";
        let choice = self.grammar.choices.len() as u32;
        self.grammar.choices.push(Choice::default());
        self.put(Step::Any(choice));
        let (mut parts, mut needed) = (Vec::new(), 0);
        loop {
            let end = Making::end_of(signs, &["|", "||", "&&"]);
            let number = parts.len() as u8;
            // An optional part among `&&` is one that is not needed.
            let optional = all && signs.signs[end - 1] == "?" && Making::is_one(signs, end - 1);
            needed |= u32::from(!optional) << number;
            parts.push(self.at());
            self.put(Step::Part(number));
            self.row(signs, end - usize::from(optional));
            signs.at = end;
            self.put(Step::Did(number, choice));
            if !(signs.take("||") || signs.take("&&")) {
                break;
            }
        }
        self.grammar.choices[choice as usize] = Choice {
            parts,
            needed: all.then_some(needed),
            behind: self.at(),
        };
        self.put(Step::PartsEnd);
    }

    /// Whether the signs up to `end` are one thing, that is, whether what stands there is about all of them.
    fn is_one(signs: &Signs, end: usize) -> bool {
        let mut depth = 0;
        let ends = signs.signs[signs.at..end].iter().filter(|sign| {
            depth += i32::from(opens(sign));
            let closes = matches!(**sign, "]" | ")");
            depth -= i32::from(closes);
            depth == 0 && !sign.starts_with(['{', '#', '*', '?']) && **sign != "+"
        });
        ends.count() == 1
    }

    /// Things one behind another.
    fn row(&mut self, signs: &mut Signs, end: usize) {
        while signs.at < end {
            self.repeated(signs);
        }
    }

    /// A thing with what stands behind it: `?`, `*`, `+`, `#`, `{a,b}`, alone or two of them.
    fn repeated(&mut self, signs: &mut Signs) {
        let from = signs.at;
        let once = Making::behind(signs);
        let mut marks = Vec::new();
        signs.at = once;
        while signs.peek().starts_with(['?', '*', '#', '{'])
            || signs.peek() == "+"
            || signs.peek().starts_with('=')
        {
            marks.push(signs.next());
        }
        let behind = signs.at;
        self.marked(signs, from, &marks);
        signs.at = behind;
    }

    /// The place behind the thing that begins here.
    fn behind(signs: &Signs) -> usize {
        let sign = signs.signs[signs.at];
        if !opens(sign) {
            return signs.at + 1;
        }
        let within = Signs {
            signs: signs.signs.clone(),
            at: signs.at + 1,
        };
        Making::end_of(&within, &[]) + 1
    }

    fn marked(&mut self, signs: &mut Signs, from: usize, marks: &[&'static str]) {
        let Some((mark, marks)) = marks.split_last() else {
            signs.at = from;
            return self.one(signs);
        };
        match *mark {
            "?" => {
                let split = self.put(Step::Split(0));
                self.marked(signs, from, marks);
                self.grammar.steps[split] = Step::Split(self.at());
            }
            "*" => {
                let split = self.put(Step::Split(0));
                self.marked(signs, from, marks);
                self.put(Step::Jump(split as u32));
                self.grammar.steps[split] = Step::Split(self.at());
            }
            "+" | "#" => {
                let start = self.at();
                self.marked(signs, from, marks);
                let split = self.put(Step::Split(0));
                if *mark == "#" {
                    self.put(Step::Comma);
                }
                self.put(Step::Jump(start));
                self.grammar.steps[split] = Step::Split(self.at());
            }
            mark if mark.starts_with('=') => {
                let rule = RULES
                    .iter()
                    .find(|rule| rule.0 == mark)
                    .expect("it is a rule's");
                self.put(Step::Ruled(rule.1));
                self.marked(signs, from, marks);
                self.put(Step::PartsEnd);
            }
            counted => self.counted(signs, from, marks, counted),
        }
    }

    /// `{a}`, `{a,}` and `{a,b}`, with commas between them behind `#`.
    fn counted(&mut self, signs: &mut Signs, from: usize, marks: &[&'static str], counted: &str) {
        let trimmed = counted.ends_with('=');
        let numbers = counted.trim_end_matches('=').trim_matches(['{', '}']);
        let (least, most) = numbers.split_once(',').unwrap_or((numbers, numbers));
        let number = |n: &str| n.parse::<u8>().expect("a repetition is a number");
        let (commas, marks) = match marks.split_last() {
            Some((&"#", marks)) => (true, marks),
            _ => (false, marks),
        };
        if trimmed {
            self.put(Step::Trimmed);
        }
        let mut splits = Vec::new();
        for i in 0..number(most) {
            if i >= number(least) {
                splits.push(self.put(Step::Split(0)));
            }
            if i > 0 && commas {
                self.put(Step::Comma);
            }
            if trimmed {
                self.put(Step::Part(i));
            }
            self.marked(signs, from, marks);
        }
        for split in splits {
            self.grammar.steps[split] = Step::Split(self.at());
        }
        if trimmed {
            self.put(Step::PartsEnd);
        }
    }

    fn one(&mut self, signs: &mut Signs) {
        let sign = signs.next();
        match sign {
            "[" => {
                self.either(signs);
                assert!(signs.take("]"), "a bracket is open");
            }
            "," => {
                self.put(Step::Comma);
            }
            "/" => {
                self.put(Step::Slash);
            }
            "'['" => {
                self.put(Step::OpenSquare);
            }
            "']'" => {
                self.put(Step::Leave);
            }
            _ => {
                if let Some(name) = sign.strip_suffix("'[") {
                    let property = longhand(name.trim_start_matches('\''));
                    self.put(Step::Property(property));
                    self.either(signs);
                    assert!(signs.take("]"), "a property's part is open");
                    self.put(Step::PropertyEnds);
                } else if let Some(name) = sign.strip_suffix('(') {
                    let name = self.grammar.keywords.put_function(name);
                    self.put(Step::Enter(name));
                    if signs.peek() != ")" {
                        self.either(signs);
                    }
                    assert!(signs.take(")"), "a function is open");
                    self.put(Step::Leave);
                } else if let Some(given) = sign.strip_prefix('+') {
                    let given = self.given(given);
                    self.put(Step::Give(given));
                } else if sign == "~," {
                    self.put(Step::SkipComma);
                } else if sign == "~/" {
                    self.put(Step::SkipSlash);
                } else if let Some(name) = sign.strip_prefix('~') {
                    let name = self.grammar.keywords.put(name);
                    self.put(Step::Skip(name));
                } else if let Some(name) = sign.strip_prefix('<') {
                    self.type_of(name.trim_end_matches('>'));
                } else {
                    let (from, to) = sign.split_once(':').unwrap_or((sign, sign));
                    let from = self.grammar.keywords.put(from);
                    match self.given(to) {
                        Item::Keyword(to) => {
                            self.put(Step::Keyword(from, to));
                        }
                        to => {
                            self.put(Step::Skip(from));
                            self.put(Step::Give(to));
                        }
                    }
                }
            }
        }
    }

    /// A keyword, a comma, or a number with its unit, which is an integer where it has none.
    fn given(&mut self, text: &str) -> Item {
        let unit = text.trim_start_matches(|c: char| c.is_ascii_digit());
        match text[..text.len() - unit.len()].parse() {
            Ok(number) => {
                let unit = match unit {
                    "" => Unit::Integer,
                    "%" => Unit::Percent,
                    name => Unit::of(name).expect("a number has a unit"),
                };
                Item::Numeric(unit, 0, number)
            }
            Err(_) if text == "," => Item::Comma,
            Err(_) if text == "/" => Item::Slash,
            Err(_) => Item::Keyword(self.grammar.keywords.put(text)),
        }
    }

    fn type_of(&mut self, text: &'static str) {
        if let Some(name) = text.strip_prefix('\'') {
            // `<'name'#>` is one of the property's list.
            let (name, one) = name.split_once('\'').expect("a quoted name ends");
            let property = longhand(name);
            self.put(Step::Property(property));
            if one.is_empty() {
                self.put(Step::Call(self.grammar.longhands[usize::from(property)]));
            } else {
                let syntax = LONGHANDS[usize::from(property)].syntax;
                let mut signs = signs(syntax.trim_start_matches("none | ").trim_end_matches('#'));
                self.either(&mut signs);
            }
            self.put(Step::PropertyEnds);
            return;
        }
        let (name, rest) = text.split_once(' ').unwrap_or((text, ""));
        match self.basic(name, rest) {
            Some(basic) => {
                self.put(Step::Basic(basic));
            }
            None => {
                let at = self.put(Step::Call(u32::MAX));
                self.calls.push((at, name));
            }
        }
    }

    fn basic(&mut self, name: &str, rest: &str) -> Option<Basic> {
        let (mut from, mut to) = (f32::NEG_INFINITY, f32::INFINITY);
        let (mut anchor, mut anchor_size, mut clamped) = (false, false, false);
        let mut not = Vec::new();
        for word in rest.split_whitespace() {
            if let Some(range) = word.strip_prefix('[') {
                let (a, b) = range
                    .trim_end_matches(']')
                    .split_once(',')
                    .expect("a range has two ends");
                let number = |n: &str| n.replace('∞', "inf").parse().expect("a number");
                (from, to) = (number(a), number(b));
            } else if let Some(word) = word.strip_prefix('!') {
                not.push(self.grammar.keywords.put(word));
            }
            anchor |= word == "anchor";
            anchor_size |= word == "anchor-size";
            clamped |= word == "clamped";
        }
        let numeric = |measure, percent| {
            let integer = name == "integer";
            Some(Basic::Numeric(Numeric {
                measure,
                percent,
                integer,
                clamped,
                anchor,
                anchor_size,
                from,
                to,
            }))
        };
        match name {
            "integer" | "number" => numeric(Measure::Number, false),
            "percentage" => numeric(Measure::Percent, true),
            "length" => numeric(Measure::Length, false),
            "length-percentage" => numeric(Measure::Length, true),
            "angle" => numeric(Measure::Angle, false),
            "time" => numeric(Measure::Time, false),
            "resolution" => numeric(Measure::Resolution, false),
            "flex" => numeric(Measure::Flex, false),
            "number-or-percentage" => Some(Basic::NumberOrPercentage),
            "channel" => CHANNELS
                .iter()
                .position(|c| *c == rest)
                .map(|c| Basic::Channel(c as u8)),
            "hue-channel" => CHANNELS
                .iter()
                .position(|c| *c == rest)
                .map(|c| Basic::HueChannel(c as u8)),
            "share" => Some(Basic::Share),
            "zero" => Some(Basic::Zero),
            "tag" => Some(Basic::Tag),
            "custom-ident" => {
                not.sort_unstable();
                self.grammar.sets.push(not);
                Some(Basic::CustomIdent(self.grammar.sets.len() as u32 - 1))
            }
            "dashed-ident" => Some(Basic::DashedIdent),
            "string" => Some(Basic::String),
            "path-data" => Some(Basic::Path),
            "truncated" => Some(Basic::Truncated),
            "url" => Some(Basic::Url),
            "string-url" => Some(Basic::StringUrl),
            "hex-color" => Some(Basic::HexColor),
            "named-color" => Some(Basic::NamedColor),
            "size-sum" => Some(Basic::SizeSum),
            "basis-sum" => Some(Basic::BasisSum),
            "family" => Some(Basic::Family),
            "string-name" => Some(Basic::StringName),
            "any-value" => Some(Basic::AnyValue),
            _ => None,
        }
    }
}
