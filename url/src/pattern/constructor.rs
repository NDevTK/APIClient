//! URL Pattern §1.6 Constructor string parsing.

use super::canonical;
use super::parts::Options;
use super::tokens::{Kind, Token, tokenize};
use super::{
    Asks, Component, HASH, HOSTNAME, Init, PASSWORD, PATHNAME, PORT, PROTOCOL, SEARCH, USERNAME,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Init,
    Authority,
    Done,
    /// In the component of this place.
    In(usize),
}

struct Parser<'a> {
    input: &'a [char],
    tokens: Vec<Token>,
    result: Init,
    start: usize,
    at: usize,
    increment: usize,
    depth: u32,
    brackets: i32,
    is_special: bool,
    state: State,
    asks: Asks<'a>,
}

/// "Parse a constructor string". None where it has a protocol of which it has to be known whether it matches a special scheme: see `Asks`.
pub(super) fn parse(input: &str, asks: Asks<'_>) -> Result<Init, super::Stop> {
    let input: Vec<char> = input.chars().collect();
    let tokens = tokenize(&input, false).expect("no error of the lenient policy");
    let mut parser = Parser {
        input: &input,
        tokens,
        result: Init::default(),
        start: 0,
        at: 0,
        increment: 1,
        depth: 0,
        brackets: 0,
        is_special: false,
        state: State::Init,
        asks,
    };
    while parser.at < parser.tokens.len() {
        parser.increment = 1;
        if parser.tokens[parser.at].kind == Kind::End {
            match parser.state {
                State::Init => {
                    parser.rewinds();
                    if parser.is(0, '#') {
                        parser.goes(State::In(HASH), 1);
                    } else if parser.is_search_prefix() {
                        parser.goes(State::In(SEARCH), 1);
                    } else {
                        parser.goes(State::In(PATHNAME), 0);
                    }
                }
                State::Authority => parser.rewinds_to(State::In(HOSTNAME)),
                _ => {
                    parser.goes(State::Done, 0);
                    break;
                }
            }
            parser.at += parser.increment;
            continue;
        }
        let kind = parser.tokens[parser.at].kind;
        if kind == Kind::Open {
            parser.depth += 1;
        } else if parser.depth > 0 {
            parser.depth -= u32::from(kind == Kind::Close);
            if parser.depth == 0 {
                parser.turn()?;
            }
        } else {
            parser.turn()?;
        }
        parser.at += parser.increment;
    }
    let mut result = parser.result;
    if result.parts[HOSTNAME].is_some() {
        result.parts[PORT].get_or_insert_default();
    }
    Ok(result)
}

impl Parser<'_> {
    /// "Is a non-special pattern char" of the token so many places on.
    fn is(&self, on: usize, value: char) -> bool {
        let token = self.tokens.get(self.at + on);
        let token = token.unwrap_or_else(|| self.tokens.last().expect("the end is one"));
        let is_char = matches!(
            token.kind,
            Kind::Char | Kind::EscapedChar | Kind::InvalidChar
        );
        is_char && token.value.chars().eq([value])
    }

    fn is_search_prefix(&self) -> bool {
        if self.is(0, '?') {
            return true;
        }
        if self.tokens[self.at].value != "?" {
            return false;
        }
        let before = self.at.checked_sub(1).map(|at| self.tokens[at].kind);
        !matches!(
            before,
            Some(Kind::Name | Kind::Regexp | Kind::Close | Kind::Asterisk)
        )
    }

    fn rewinds(&mut self) {
        (self.at, self.increment) = (self.start, 0);
    }

    fn rewinds_to(&mut self, state: State) {
        self.rewinds();
        self.state = state;
    }

    /// "Make a component string".
    fn component(&self) -> String {
        let at = |at: usize| self.tokens[at.min(self.tokens.len() - 1)].index;
        self.input[at(self.start)..at(self.at)].iter().collect()
    }

    /// "Change state".
    fn goes(&mut self, to: State, skip: usize) {
        let from = self.state;
        if let State::In(part) = from {
            self.result.parts[part] = Some(self.component());
        }
        // Where they stand in an address, with the authority behind the protocol.
        let place = |state| match state {
            State::Init => None,
            State::Authority => Some(PROTOCOL),
            State::In(part) => Some(part),
            State::Done => None,
        };
        if let (Some(from), Some(to)) = (place(from), place(to)) {
            let parts = &mut self.result.parts;
            if from <= PASSWORD && to >= PORT {
                parts[HOSTNAME].get_or_insert_default();
            }
            if from <= PORT && to >= SEARCH {
                let path = if self.is_special { "/" } else { "" };
                parts[PATHNAME].get_or_insert_with(|| path.to_owned());
            }
            if from <= PATHNAME && to == HASH {
                parts[SEARCH].get_or_insert_default();
            }
        }
        self.state = to;
        self.at += skip;
        (self.start, self.increment) = (self.at, 0);
    }

    /// The steps of the state that it is in, for the next token.
    fn turn(&mut self) -> Result<(), super::Stop> {
        let State::In(part) = self.state else {
            match self.state {
                State::Init if self.is(0, ':') => self.rewinds_to(State::In(PROTOCOL)),
                State::Authority if self.is(0, '@') => self.rewinds_to(State::In(USERNAME)),
                State::Authority
                    if self.is(0, '/') || self.is_search_prefix() || self.is(0, '#') =>
                {
                    self.rewinds_to(State::In(HOSTNAME));
                }
                _ => {}
            }
            return Ok(());
        };
        match part {
            PROTOCOL if self.is(0, ':') => {
                let of = self.component();
                let options = Options {
                    delimiter: None,
                    prefix: None,
                };
                let component = Component::compile(PROTOCOL, &of, options, &canonical::protocol)?;
                self.is_special = (self.asks)(&component)?;
                let has_slashes = self.is(1, '/') && self.is(2, '/');
                match (has_slashes, self.is_special) {
                    (true, _) => self.goes(State::Authority, 3),
                    (_, true) => self.goes(State::Authority, 1),
                    _ => self.goes(State::In(PATHNAME), 1),
                }
            }
            USERNAME if self.is(0, ':') => self.goes(State::In(PASSWORD), 1),
            USERNAME | PASSWORD if self.is(0, '@') => self.goes(State::In(HOSTNAME), 1),
            HOSTNAME if self.is(0, '[') => self.brackets += 1,
            HOSTNAME if self.is(0, ']') => self.brackets -= 1,
            HOSTNAME if self.is(0, ':') && self.brackets == 0 => self.goes(State::In(PORT), 1),
            HOSTNAME | PORT if self.is(0, '/') => self.goes(State::In(PATHNAME), 0),
            HOSTNAME | PORT | PATHNAME if self.is_search_prefix() => {
                self.goes(State::In(SEARCH), 1)
            }
            HOSTNAME | PORT | PATHNAME | SEARCH if self.is(0, '#') => self.goes(State::In(HASH), 1),
            _ => {}
        }
        Ok(())
    }
}
