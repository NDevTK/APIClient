//! URL Pattern §2.1.5 Parsing, §2.2 Converting part lists to regular expressions and §2.3 Converting part lists to pattern strings.

use super::Wrong;
use super::tokens::{Kind as Lexeme, Token, is_of_name, tokenize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    FixedText,
    Regexp,
    SegmentWildcard,
    FullWildcard,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modifier {
    None,
    Optional,
    ZeroOrMore,
    OneOrMore,
}

impl Modifier {
    /// "Convert a modifier to a string".
    fn text(self) -> &'static str {
        match self {
            Modifier::None => "",
            Modifier::Optional => "?",
            Modifier::ZeroOrMore => "*",
            Modifier::OneOrMore => "+",
        }
    }

    pub fn repeats(self) -> bool {
        matches!(self, Modifier::ZeroOrMore | Modifier::OneOrMore)
    }
}

/// §2.1.3 Parts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Part {
    pub kind: Kind,
    /// The text, or the regular expression.
    pub value: String,
    pub modifier: Modifier,
    pub name: String,
    pub prefix: String,
    pub suffix: String,
}

/// §2.1.4 Options, but for "ignore case".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub delimiter: Option<char>,
    pub prefix: Option<char>,
}

const FULL_WILDCARD: &str = ".*";

impl Options {
    /// "Generate a segment wildcard regexp".
    fn segment_wildcard(self) -> String {
        let delimiter = self.delimiter.map(String::from).unwrap_or_default();
        format!("[^{}]+?", escape_regexp(&delimiter))
    }
}

/// An "encoding callback".
pub type Encodes<'a> = &'a dyn Fn(&str) -> Result<String, Wrong>;

struct Parser<'a> {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token>>,
    encodes: Encodes<'a>,
    options: Options,
    parts: Vec<Part>,
    pending: String,
    next_name: u32,
}

/// "Parse a pattern string".
pub fn parse(input: &str, options: Options, encodes: Encodes<'_>) -> Result<Vec<Part>, Wrong> {
    let input: Vec<char> = input.chars().collect();
    let mut parser = Parser {
        tokens: tokenize(&input, true)?.into_iter().peekable(),
        encodes,
        options,
        parts: Vec::new(),
        pending: String::new(),
        next_name: 0,
    };
    while parser.tokens.peek().is_some() {
        parser.goes_on()?;
    }
    Ok(parser.parts)
}

impl Parser<'_> {
    fn takes(&mut self, kind: Lexeme) -> Option<String> {
        let token = self.tokens.next_if(|token| token.kind == kind);
        token.map(|token| token.value)
    }

    fn needs(&mut self, kind: Lexeme) -> Result<(), Wrong> {
        match self.takes(kind) {
            Some(_) => Ok(()),
            None => {
                let found = self.tokens.peek().expect("the end is one");
                let (what, wanted) = (found.kind.name(), kind.name());
                let (value, at) = (&found.value, found.index);
                Err(Wrong(format!(
                    "Unexpected {what} '{value}' at index {at}, expected {wanted}."
                )))
            }
        }
    }

    /// The regular expression of a "regexp or wildcard token".
    fn takes_group(&mut self, name: Option<&String>) -> Option<String> {
        let regexp = self.takes(Lexeme::Regexp);
        regexp.or_else(|| match name {
            None => self
                .takes(Lexeme::Asterisk)
                .map(|_| FULL_WILDCARD.to_owned()),
            Some(_) => None,
        })
    }

    fn takes_modifier(&mut self) -> Modifier {
        let token = self.takes(Lexeme::OtherModifier);
        match token.or_else(|| self.takes(Lexeme::Asterisk)).as_deref() {
            Some("?") => Modifier::Optional,
            Some("*") => Modifier::ZeroOrMore,
            Some(_) => Modifier::OneOrMore,
            None => Modifier::None,
        }
    }

    /// "Consume text".
    fn takes_text(&mut self) -> String {
        let mut all = String::new();
        while let Some(more) =
            (self.takes(Lexeme::Char)).or_else(|| self.takes(Lexeme::EscapedChar))
        {
            all += &more;
        }
        all
    }

    /// One turn of the loop of "parse a pattern string".
    fn goes_on(&mut self) -> Result<(), Wrong> {
        let char = self.takes(Lexeme::Char);
        let name = self.takes(Lexeme::Name);
        let group = self.takes_group(name.as_ref());
        if name.is_some() || group.is_some() {
            let mut prefix = char.unwrap_or_default();
            if !prefix.is_empty() && self.options.prefix.map(String::from).as_ref() != Some(&prefix)
            {
                self.pending += &prefix;
                prefix.clear();
            }
            self.adds_pending()?;
            let modifier = self.takes_modifier();
            return self.adds((prefix, String::new()), name, group, modifier);
        }
        if let Some(fixed) = char.or_else(|| self.takes(Lexeme::EscapedChar)) {
            self.pending += &fixed;
            return Ok(());
        }
        if self.takes(Lexeme::Open).is_some() {
            let prefix = self.takes_text();
            let name = self.takes(Lexeme::Name);
            let group = self.takes_group(name.as_ref());
            let suffix = self.takes_text();
            self.needs(Lexeme::Close)?;
            let modifier = self.takes_modifier();
            return self.adds((prefix, suffix), name, group, modifier);
        }
        self.adds_pending()?;
        self.needs(Lexeme::End)
    }

    /// "Maybe add a part from the pending fixed value".
    fn adds_pending(&mut self) -> Result<(), Wrong> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let text = std::mem::take(&mut self.pending);
        self.adds_text(&text, Modifier::None)
    }

    fn adds_text(&mut self, text: &str, modifier: Modifier) -> Result<(), Wrong> {
        let value = (self.encodes)(text)?;
        self.parts.push(Part {
            kind: Kind::FixedText,
            value,
            modifier,
            name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
        });
        Ok(())
    }

    /// "Add a part".
    fn adds(
        &mut self,
        (prefix, suffix): (String, String),
        name: Option<String>,
        group: Option<String>,
        modifier: Modifier,
    ) -> Result<(), Wrong> {
        let is_text = name.is_none() && group.is_none();
        if is_text && modifier == Modifier::None {
            self.pending += &prefix;
            return Ok(());
        }
        self.adds_pending()?;
        if is_text {
            debug_assert!(
                suffix.is_empty(),
                "all of its text is before the group that it has not"
            );
            return match prefix.is_empty() {
                true => Ok(()),
                false => self.adds_text(&prefix, modifier),
            };
        }
        let own = self.options.segment_wildcard();
        let (kind, value) = match group {
            None => (Kind::SegmentWildcard, String::new()),
            Some(of) if of == own => (Kind::SegmentWildcard, String::new()),
            Some(of) if of == FULL_WILDCARD => (Kind::FullWildcard, String::new()),
            Some(of) => (Kind::Regexp, of),
        };
        let name = name.unwrap_or_else(|| {
            self.next_name += 1;
            (self.next_name - 1).to_string()
        });
        if self.parts.iter().any(|part| part.name == name) {
            let at = self.tokens.peek().expect("the end is one").index;
            let why = format!("Duplicate group name '{name}' at index {at}.");
            return Err(Wrong(why));
        }
        let (prefix, suffix) = ((self.encodes)(&prefix)?, (self.encodes)(&suffix)?);
        self.parts.push(Part {
            kind,
            value,
            modifier,
            name,
            prefix,
            suffix,
        });
        Ok(())
    }
}

fn escaped(text: &str, those: &str) -> String {
    let mut all = String::new();
    for c in text.chars() {
        if those.contains(c) {
            all.push('\\');
        }
        all.push(c);
    }
    all
}

/// "Escape a regexp string".
fn escape_regexp(text: &str) -> String {
    escaped(text, ".+*?^${}()[]|/\\")
}

/// "Escape a pattern string".
pub fn escape_pattern(text: &str) -> String {
    escaped(text, "+*?:{}()\\")
}

/// "Generate a regular expression and name list", without the names: those of the parts that have one, in their order.
pub fn regexp(parts: &[Part], options: Options) -> String {
    let mut all = "^".to_owned();
    for part in parts {
        let modifier = part.modifier.text();
        if part.kind == Kind::FixedText {
            let text = escape_regexp(&part.value);
            all += &match part.modifier {
                Modifier::None => text,
                _ => format!("(?:{text}){modifier}"),
            };
            continue;
        }
        let value = match part.kind {
            Kind::SegmentWildcard => options.segment_wildcard(),
            Kind::FullWildcard => FULL_WILDCARD.to_owned(),
            _ => part.value.clone(),
        };
        let (prefix, suffix) = (escape_regexp(&part.prefix), escape_regexp(&part.suffix));
        let is_bare = prefix.is_empty() && suffix.is_empty();
        all += &match (is_bare, part.modifier.repeats()) {
            (true, false) => format!("({value}){modifier}"),
            (true, true) => format!("((?:{value}){modifier})"),
            (false, false) => format!("(?:{prefix}({value}){suffix}){modifier}"),
            (false, true) => {
                let end = match part.modifier {
                    Modifier::ZeroOrMore => "?",
                    _ => "",
                };
                format!("(?:{prefix}((?:{value})(?:{suffix}{prefix}(?:{value}))*){suffix}){end}")
            }
        };
    }
    all + "$"
}

fn is_numbered(part: &Part) -> bool {
    part.name.starts_with(|c: char| c.is_ascii_digit())
}

fn begins_as_name(text: &str) -> bool {
    text.chars().next().is_some_and(|c| is_of_name(c, false))
}

/// "Generate a pattern string".
pub fn pattern(parts: &[Part], options: Options) -> String {
    let own_prefix = options.prefix.map(String::from).unwrap_or_default();
    let mut all = String::new();
    for (at, part) in parts.iter().enumerate() {
        let modifier = part.modifier.text();
        if part.kind == Kind::FixedText {
            let text = escape_pattern(&part.value);
            all += &match part.modifier {
                Modifier::None => text,
                _ => format!("{{{text}}}{modifier}"),
            };
            continue;
        }
        let before = at.checked_sub(1).map(|at| &parts[at]);
        let is_own_name = !is_numbered(part);
        let is_wildcard = part.kind == Kind::SegmentWildcard;
        let mut is_grouped =
            !part.suffix.is_empty() || !part.prefix.is_empty() && part.prefix != own_prefix;
        if !is_grouped && is_own_name && is_wildcard && part.modifier == Modifier::None {
            let next = parts.get(at + 1);
            let next = next.filter(|next| next.prefix.is_empty() && next.suffix.is_empty());
            is_grouped = next.is_some_and(|next| match next.kind {
                Kind::FixedText => begins_as_name(&next.value),
                _ => is_numbered(next),
            });
        }
        let is_behind_prefix = |before: &Part| {
            let last = before.value.chars().last();
            before.kind == Kind::FixedText && last.is_some() && last == options.prefix
        };
        is_grouped |= part.prefix.is_empty() && before.is_some_and(is_behind_prefix);
        if is_grouped {
            all.push('{');
        }
        all += &escape_pattern(&part.prefix);
        if is_own_name {
            all.push(':');
            all += &part.name;
        }
        match part.kind {
            Kind::Regexp => all += &format!("({})", part.value),
            Kind::SegmentWildcard if !is_own_name => {
                all += &format!("({})", options.segment_wildcard());
            }
            Kind::FullWildcard => {
                let is_plain = !is_own_name
                    && (before.is_none_or(|of| {
                        of.kind == Kind::FixedText || of.modifier != Modifier::None
                    }) || is_grouped
                        || !part.prefix.is_empty());
                all += if is_plain { "*" } else { "(.*)" };
            }
            _ => {}
        }
        if is_wildcard && is_own_name && begins_as_name(&part.suffix) {
            all.push('\\');
        }
        all += &escape_pattern(&part.suffix);
        if is_grouped {
            all.push('}');
        }
        all += modifier;
    }
    all
}
