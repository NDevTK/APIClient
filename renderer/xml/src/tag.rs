//! XML §3.1 Start-Tags, End-Tags, and Empty-Element Tags, and Namespaces in XML §5 and §6.

use crate::lexer::{Token, Wrong, is_space, starts_name};
use crate::reader::{
    ATTRIBUTES, PER_ATTRIBUTE, PER_DEFAULT, PER_OPEN, PER_SPACE, Reader, State, Took, Written, XML,
    XMLNS,
};
use renderer_heap::{List, Value};
use renderer_js::store::Name;
use std::collections::HashSet;

const NONE: Value = Value::name(Name::EMPTY.0);

impl Reader<'_> {
    pub fn in_tag(&mut self, token: Token) -> Took {
        let is_blank = matches!(token, Token::Character(c) if is_space(c));
        match self.state {
            State::TagName => {
                let Some(name) = self.qualified(token, &[Token::TagEnd, Token::EmptyTagEnd])?
                else {
                    return Ok(());
                };
                self.element = self.element_name(name)?;
                match token {
                    Token::TagEnd => self.starts(false),
                    Token::EmptyTagEnd => self.starts(true),
                    _ => self.to(State::InTag),
                }
            }
            State::InTag => match token {
                Token::Character(c) if starts_name(c) => {
                    self.attribute_at = self.lexer.at;
                    self.name.push(c);
                    self.to(State::AttributeName)
                }
                _ => self.goes_on(token, is_blank),
            },
            State::AttributeName => {
                if let Some(name) = self.qualified(token, &[Token::Equals])? {
                    self.attribute = name;
                    self.state = match token {
                        Token::Equals => State::AttributeValue,
                        _ => State::BehindAttributeName,
                    };
                }
                Ok(())
            }
            State::BehindAttributeName => match token {
                Token::Equals => self.to(State::AttributeValue),
                _ if is_blank => Ok(()),
                _ => self.no_tag(token),
            },
            State::AttributeValue => match self.quoted(token)? {
                Some(value) => self.attribute(value),
                None => Ok(()),
            },
            State::BehindAttributeValue => {
                if is_blank {
                    self.state = State::InTag;
                }
                self.goes_on(token, is_blank)
            }
            State::EndTagName => {
                let Some(name) = self.qualified(token, &[Token::TagEnd])? else {
                    return Ok(());
                };
                self.element = self.element_name(name)?;
                match token {
                    Token::TagEnd => self.ends(),
                    _ => self.to(State::BehindEndTagName),
                }
            }
            _ => match token {
                Token::TagEnd => self.ends(),
                _ if is_blank => Ok(()),
                _ => Err(self.wrong(format!("Unexpected token inside closing tag: {token}"))),
            },
        }
    }

    fn goes_on(&mut self, token: Token, is_blank: bool) -> Took {
        match token {
            Token::TagEnd => self.starts(false),
            Token::EmptyTagEnd => self.starts(true),
            _ if is_blank => Ok(()),
            _ => self.no_tag(token),
        }
    }

    fn no_tag(&self, token: Token) -> Took {
        Err(self.wrong(format!("Unexpected token inside opening tag: {token}")))
    }

    fn element_name(&self, name: Written) -> Result<Written, Wrong> {
        match name.prefix.as_str() {
            // Chrome 159 has them in a fragment.
            "xml" | "xmlns" if !self.is_fragment => Err(self.wrong(format!(
                "'{}' cannot be an element name prefix",
                name.prefix
            ))),
            _ => Ok(name),
        }
    }

    /// An attribute, or a namespace that the tag declares.
    fn attribute(&mut self, value: Value) -> Took {
        self.state = State::BehindAttributeValue;
        let name = std::mem::take(&mut self.attribute);
        let is_default = name.prefix.is_empty() && name.local == "xmlns";
        if name.prefix != "xmlns" && !is_default {
            if self.attributes.len() / PER_ATTRIBUTE >= ATTRIBUTES {
                return self.too_much();
            }
            let row = [
                self.intern(&name.prefix),
                self.intern(&name.local),
                value,
                Value::number(self.attribute_at.row.into()),
                Value::number(self.attribute_at.column.into()),
            ];
            self.attributes = std::mem::take(&mut self.attributes).extend(self.mem, row);
            return Ok(());
        }
        let uri = self.string(Some(value));
        let what = match name.local.as_str() {
            _ if is_default => {
                let is_taken = matches!(uri.as_str(), "xmlns" | "xml" | XML | XMLNS);
                is_taken.then(|| format!("Namespace '{uri}' cannot be default"))
            }
            "xmlns" => Some("Cannot redefine XMLNS prefix".to_owned()),
            "xml" if uri != XML => {
                Some("Default XMLNS prefix cannot be rebound to another value".to_owned())
            }
            local => uri
                .is_empty()
                .then(|| format!("Cannot undefine prefix '{local}'")),
        };
        if let Some(what) = what {
            return Err(self.wrong(what));
        }
        let prefix = if is_default { "" } else { &name.local };
        let (prefix, uri) = (self.intern(prefix), self.intern(&uri));
        self.declares(prefix, uri);
        Ok(())
    }

    /// How many of `spaces` are not the current tag's.
    fn spaces_around(&self) -> u32 {
        match self.open.len().checked_sub(1) {
            Some(last) => {
                let count = self.open.get(self.mem, last).and_then(Value::as_number);
                count.expect("the last of each five is a number") as u32
            }
            None => 0,
        }
    }

    /// The tag declares a namespace. The first that it gives a prefix counts.
    fn declares(&mut self, prefix: Value, uri: Value) {
        let (from, all) = (self.spaces_around(), *self.spaces);
        self.walked += u64::from((all.len() - from) / PER_SPACE);
        let mut own = (from..all.len()).step_by(PER_SPACE as usize);
        if !own.any(|at| all.get(self.mem, at) == Some(prefix)) {
            self.spaces = std::mem::take(&mut self.spaces).extend(self.mem, [prefix, uri]);
        }
    }

    /// What a prefix stands for here, the empty name for no namespace. None for one that nothing declares.
    fn space(&mut self, prefix: Value) -> Option<Value> {
        let all = *self.spaces;
        let count = all.len() / PER_SPACE;
        for back in 1..=count {
            self.walked += 1;
            let at = (count - back) * PER_SPACE;
            if all.get(self.mem, at) == Some(prefix) {
                return all.get(self.mem, at + 1);
            }
        }
        match () {
            () if prefix == NONE => Some(NONE),
            () if prefix == self.intern("xml") => Some(self.intern(XML)),
            () if prefix == self.intern("xmlns") => Some(self.intern(XMLNS)),
            () => None,
        }
    }

    /// The attributes that the document type gives each element of this name, where the tag has none by the name: XML §3.3.2.
    fn defaults(&mut self) {
        let all = *self.defaults;
        if all.is_empty() {
            return;
        }
        let name = self.intern(&self.element.to_string());
        let own = *self.attributes;
        self.walked +=
            u64::from(all.len() / PER_DEFAULT) * (1 + u64::from(own.len() / PER_ATTRIBUTE));
        for at in (0..all.len()).step_by(PER_DEFAULT as usize) {
            let of = |i| all.get(self.mem, at + i).expect("inside the list");
            let [element, prefix, local, value] = [0, 1, 2, 3].map(of);
            let mut each = (0..own.len()).step_by(PER_ATTRIBUTE as usize);
            let is_same = |at: u32| {
                own.get(self.mem, at) == Some(prefix) && own.get(self.mem, at + 1) == Some(local)
            };
            if element != name || each.any(is_same) {
                continue;
            }
            let xmlns = self.intern("xmlns");
            if prefix == xmlns || prefix == NONE && local == xmlns {
                let uri = self.string(Some(value));
                let uri = self.intern(&uri);
                self.declares(if prefix == NONE { NONE } else { local }, uri);
                continue;
            }
            let at = self.lexer.at;
            let [row, column] = [at.row, at.column].map(|at| Value::number(at.into()));
            let row = [prefix, local, value, row, column];
            self.attributes = std::mem::take(&mut self.attributes).extend(self.mem, row);
        }
    }

    /// A start tag is whole.
    fn starts(&mut self, is_empty: bool) -> Took {
        self.state = State::Content;
        self.defaults();
        let element = std::mem::take(&mut self.element);
        let ([prefix, local], uri) = self.resolved(&element)?;
        let own = std::mem::take(&mut self.attributes);
        let count = own.len() / PER_ATTRIBUTE;
        let mut attributes = Vec::with_capacity(count as usize);
        let position = |reader: &Self, at: u32| {
            let of = |i| own.get(reader.mem, at + i).and_then(Value::as_number);
            let [row, column] = [3, 4].map(|i| of(i).expect("a number") as u32);
            crate::Position { row, column }
        };
        for at in (0..own.len()).step_by(PER_ATTRIBUTE as usize) {
            let of = |i| own.get(self.mem, at + i).expect("inside the list");
            let [prefix, local, value] = [0, 1, 2].map(of);
            let uri = match prefix {
                NONE => NONE,
                prefix => match self.space(prefix) {
                    Some(uri) => uri,
                    None => {
                        let [prefix, local] = [prefix, local].map(|of| self.string(Some(of)));
                        if self.is_fragment {
                            self.unbound = self.text(&format!(
                                "Namespace prefix {prefix} for attribute {local} is not declared."
                            ));
                        }
                        return Err(Wrong {
                            what: format!("Attribute {prefix}:{local} prefix is unbound"),
                            at: position(self, at),
                        });
                    }
                },
            };
            attributes.push([uri, prefix, local, value]);
        }
        self.walked += u64::from(count);
        let mut seen = HashSet::with_capacity(attributes.len());
        let twice = attributes
            .iter()
            .position(|[uri, _, local, _]| !seen.insert((uri.as_name(), local.as_name())));
        if let Some(twice) = twice {
            let [uri, prefix, local, _] = attributes[twice];
            let name = self.shown([prefix, local, uri]);
            return Err(Wrong {
                what: format!("Attribute '{name}' is redefined"),
                at: position(self, twice as u32 * PER_ATTRIBUTE),
            });
        }
        let from = self.spaces_around();
        let around = renderer_dom::node::value(self.current);
        self.open_element([prefix, local, uri], from, &attributes)?;
        if is_empty {
            self.close_element(around, from);
        } else {
            let row = [around, prefix, local, uri, Value::number(from.into())];
            // How many there are around the next tag's own.
            let row = [
                row[0],
                row[1],
                row[2],
                row[3],
                Value::number(self.spaces.len().into()),
            ];
            self.open = std::mem::take(&mut self.open).extend(self.mem, row);
        }
        Ok(())
    }

    /// The prefix, the local name and the namespace of an element. In a fragment one whose prefix nothing declares has it in its local
    /// name, as in Chrome 159.
    fn resolved(&mut self, element: &Written) -> Result<([Value; 2], Value), Wrong> {
        let prefix = self.intern(&element.prefix);
        let is_none = self.is_fragment && element.prefix == "xmlns";
        match self.space(prefix).filter(|_| !is_none) {
            Some(uri) => Ok(([prefix, self.intern(&element.local)], uri)),
            None if self.is_fragment => Ok(([NONE, self.intern(&element.to_string())], NONE)),
            None => Err(self.wrong(format!("Element {element} prefix is unbound"))),
        }
    }

    /// A name with its namespace, as the message has it.
    fn shown(&self, [prefix, local, uri]: [Value; 3]) -> String {
        let [prefix, local, uri] = [prefix, local, uri].map(|of| self.string(Some(of)));
        let name = Written { prefix, local };
        match uri.is_empty() {
            true => name.to_string(),
            false => format!("{{{uri}}}{name}"),
        }
    }

    /// An end tag is whole.
    fn ends(&mut self) -> Took {
        self.state = State::Content;
        let element = std::mem::take(&mut self.element);
        let ([prefix, local], uri) = self.resolved(&element)?;
        let own = [prefix, local, uri];
        let last = self.open.len() - PER_OPEN;
        let of = |i| self.open.get(self.mem, last + i).expect("inside the list");
        let [around, prefix, local, uri] = [0, 1, 2, 3].map(of);
        let open = [prefix, local, uri];
        self.open = std::mem::take(&mut self.open).cut(self.mem, last);
        if own != open {
            let [own, open] = [own, open].map(|of| self.shown(of));
            return Err(self.wrong(format!("Unexpected closing tag: {own} != {open}")));
        }
        let from = self.spaces_around();
        self.close_element(around, from);
        Ok(())
    }

    /// The namespaces that end with an element are gone.
    pub fn forget_spaces(&mut self, from: u32) {
        self.spaces = match from {
            0 => List::default(),
            _ => std::mem::take(&mut self.spaces).cut(self.mem, from),
        };
    }
}
