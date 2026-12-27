//! XML §2.8 Prolog and Document Type Declaration, `XMLDecl`: what a document says of itself first.
//!
//! `encoding` is no matter here: `renderer_html::encoding` looked at it, and the text comes decoded.
//!
//! Residual. Not covered: `xmlVersion`, `xmlEncoding` and `xmlStandalone` of the document, which DOM no longer has and Chrome does, and the error
//! that Chrome makes of bytes that are no characters. The next diff builds: the document's own cells for the three, and a parser that is
//! told whether its text was whole. Absence shows as: a document in the wrong encoding that is shown with U+FFFD in it.

use crate::lexer::{Token, is_space};
use crate::reader::{Reader, Seen, State, Took};
use renderer_heap::Value;
use renderer_js::text;

impl Reader<'_> {
    pub fn in_declaration(&mut self, token: Token) -> Took {
        let is_blank = matches!(token, Token::Character(c) if is_space(c));
        let is_over = token == Token::InstructionEnd;
        match self.state {
            State::BeforeVersion => match token {
                Token::Character('v') => self.to(State::Version),
                _ if is_blank => Ok(()),
                _ => self.unexpected(token),
            },
            State::BeforeEncoding | State::BeforeStandalone => match token {
                Token::Character('e') if self.state == State::BeforeEncoding => {
                    self.to(State::Encoding)
                }
                Token::Character('s') => self.to(State::Standalone),
                _ if is_over => self.declared_itself(),
                _ if is_blank => Ok(()),
                _ => self.unexpected(token),
            },
            State::Version | State::Encoding | State::Standalone => {
                let Some(name) = self.qualified(token, &[Token::Equals])? else {
                    return Ok(());
                };
                // The first letter led here.
                let (own, behind, value) = match self.state {
                    State::Version => ("ersion", State::BehindVersion, State::VersionValue),
                    State::Encoding => ("ncoding", State::BehindEncoding, State::EncodingValue),
                    _ => ("tandalone", State::BehindStandalone, State::StandaloneValue),
                };
                if name.local != own {
                    let place = match self.state {
                        State::Version => " inside XML declaration",
                        _ => "",
                    };
                    return Err(self.wrong(format!("Unexpected name{place}: {name}")));
                }
                self.to(if token == Token::Equals {
                    value
                } else {
                    behind
                })
            }
            State::BehindVersion | State::BehindEncoding | State::BehindStandalone => match token {
                Token::Equals => self.to(match self.state {
                    State::BehindVersion => State::VersionValue,
                    State::BehindEncoding => State::EncodingValue,
                    _ => State::StandaloneValue,
                }),
                _ if is_blank => Ok(()),
                _ => self.unexpected(token),
            },
            State::VersionValue | State::EncodingValue | State::StandaloneValue => {
                match self.quoted(token)? {
                    Some(value) => {
                        let value = self.string(Some(value));
                        self.said(&value)
                    }
                    None => Ok(()),
                }
            }
            State::BehindVersionValue if is_blank => self.to(State::BeforeEncoding),
            State::BehindEncodingValue if is_blank => self.to(State::BeforeStandalone),
            _ if is_over => self.declared_itself(),
            _ if is_blank => Ok(()),
            _ => self.unexpected(token),
        }
    }

    fn said(&mut self, value: &str) -> Took {
        match self.state {
            State::VersionValue => {
                let minor = value.strip_prefix("1.").unwrap_or_default();
                if minor.is_empty() || !minor.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(self.wrong(format!("Invalid XML version: {value}")));
                }
                self.is_eleven = minor == "1";
                // XMLDocumentParserRs: whatever the version, the document has this one.
                self.declares_itself("<?xml version=\"1.0\"");
                self.to(State::BehindVersionValue)
            }
            State::EncodingValue => {
                self.declares_itself(&format!(" encoding=\"{value}\""));
                self.to(State::BehindEncodingValue)
            }
            _ => {
                if !matches!(value, "yes" | "no") {
                    let what = format!("Invalid standalone declaration value: {value}");
                    return Err(self.wrong(what));
                }
                self.is_alone = value == "yes";
                self.declares_itself(&format!(" standalone=\"{value}\""));
                self.to(State::BehindStandaloneValue)
            }
        }
    }

    fn declares_itself(&mut self, words: &str) {
        let (before, words) = (self.declaration, self.text(words));
        let before = Some(before).filter(|before| *before != Value::HOLE);
        let whole = before.map(|before| text::join(self.store, self.mem, before, words));
        self.declaration = whole.and_then(Result::ok).unwrap_or(words);
    }

    fn declared_itself(&mut self) -> Took {
        self.declares_itself("?>");
        self.seen = Seen::Declaration;
        self.to(State::Content)
    }
}
