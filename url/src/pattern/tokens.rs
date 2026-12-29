//! URL Pattern §2.1.2 Tokenizing.

use super::Wrong;
use unicode::{is_id_continue, is_id_start};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Open,
    Close,
    Regexp,
    Name,
    Char,
    EscapedChar,
    /// `?` or `+`.
    OtherModifier,
    Asterisk,
    End,
    InvalidChar,
}

impl Kind {
    /// What a TypeError calls it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Open => "'{'",
            Kind::Close => "'}'",
            Kind::Regexp => "regex group",
            Kind::Name => "named group",
            Kind::Char => "character",
            Kind::EscapedChar => "escaped character",
            Kind::OtherModifier => "modifier",
            Kind::Asterisk => "asterisk",
            Kind::End => "end of pattern",
            Kind::InvalidChar => "invalid character",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Token {
    pub kind: Kind,
    /// Where it begins, in code points.
    pub index: usize,
    pub value: String,
}

/// §2.1.2 "is a valid name code point".
pub fn is_of_name(c: char, is_first: bool) -> bool {
    match is_first {
        true => c == '$' || c == '_' || is_id_start(c.into()),
        false => ['$', '\u{200C}', '\u{200D}'].contains(&c) || is_id_continue(c.into()),
    }
}

/// `is_strict`: the policy, by which what is no pattern is an error and not a token.
pub fn tokenize(input: &[char], is_strict: bool) -> Result<Vec<Token>, Wrong> {
    let mut all = Vec::new();
    let mut at = 0;
    while at < input.len() {
        // Where the next one begins, and its kind and value, or why it is none.
        let (next, found) = match input[at] {
            '*' => (at + 1, Ok((Kind::Asterisk, at..at + 1))),
            '+' | '?' => (at + 1, Ok((Kind::OtherModifier, at..at + 1))),
            '{' => (at + 1, Ok((Kind::Open, at..at + 1))),
            '}' => (at + 1, Ok((Kind::Close, at..at + 1))),
            '\\' if at + 1 == input.len() => (at + 1, Err(trailing(at))),
            '\\' => (at + 2, Ok((Kind::EscapedChar, at + 1..at + 2))),
            ':' => {
                let start = at + 1;
                let is_its = |(i, c): &(usize, &char)| is_of_name(**c, *i == 0);
                let len = input[start..].iter().enumerate().take_while(is_its).count();
                match len {
                    0 => (start, Err(format!("Missing parameter name at index {at}."))),
                    len => (start + len, Ok((Kind::Name, start..start + len))),
                }
            }
            '(' => match regexp(input, at + 1) {
                Ok(len) => (at + 1 + len + 1, Ok((Kind::Regexp, at + 1..at + 1 + len))),
                Err(why) => (at + 1, Err(why)),
            },
            _ => (at + 1, Ok((Kind::Char, at..at + 1))),
        };
        let (kind, value) = match found {
            Ok(found) => found,
            Err(why) if is_strict => return Err(Wrong(why)),
            Err(_) => (Kind::InvalidChar, at..next),
        };
        all.push(Token {
            kind,
            index: at,
            value: input[value].iter().collect(),
        });
        at = next;
    }
    all.push(Token {
        kind: Kind::End,
        index: at,
        value: String::new(),
    });
    Ok(all)
}

fn trailing(at: usize) -> String {
    format!("Trailing escape character at index {at}.")
}

/// How long the regular expression is that begins here, behind its `(`, and has its `)` behind it.
fn regexp(input: &[char], start: usize) -> Result<usize, String> {
    let (mut depth, mut at) = (1, start);
    let is_ascii = |at: usize| match input.get(at) {
        Some(c) if !c.is_ascii() => {
            let c = u32::from(*c);
            Err(format!("Invalid non-ASCII character {c:#x} at index {at}."))
        }
        _ => Ok(()),
    };
    while let Some(c) = input.get(at) {
        is_ascii(at)?;
        match c {
            '?' if at == start => return Err(format!("Regex cannot start with '?' at index {at}")),
            '\\' if at + 1 == input.len() => return Err(trailing(at)),
            '\\' => {
                at += 1;
                is_ascii(at)?;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return match at - start {
                        0 => Err(format!("Missing regex at index {}.", start - 1)),
                        len => Ok(len),
                    };
                }
            }
            '(' => {
                depth += 1;
                match input.get(at + 1) {
                    Some('?') => {}
                    None => return Err(format!("Unbalanced regex at index {at}.")),
                    Some(_) => {
                        return Err(format!(
                            "Unnamed capturing groups are not allowed at index {}.",
                            at + 1
                        ));
                    }
                }
            }
            _ => {}
        }
        at += 1;
    }
    Err(format!("Unbalanced regex at index {}.", start - 1))
}
