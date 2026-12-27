//! XML §2.8 Prolog and Document Type Declaration, `doctypedecl`: the entities and the defaults of attributes of its internal subset. What
//! stands at the address of an external one is not read, as in Chrome 159.

use crate::lexer::{Token, is_in_name, is_space, starts_name};
use crate::reader::{PER_DEFAULT, Reader, State, Took, Written};
use renderer_heap::Value;

/// XML §2.3 `PubidChar`.
fn is_public(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | 'a'..='z' | 'A'..='Z' | '0'..='9')
        || "-'()+,./:=?;!*#@$_%".contains(c)
}

impl Reader<'_> {
    pub fn in_doctype(&mut self, token: Token) -> Took {
        let is_blank = matches!(token, Token::Character(c) if is_space(c));
        match self.state {
            State::BeforeDoctypeName => match token {
                _ if is_blank => Ok(()),
                Token::Character(c) if starts_name(c) => {
                    self.push(token);
                    self.to(State::DoctypeName)
                }
                _ => self.unexpected(token),
            },
            State::DoctypeName => match token {
                Token::TagEnd => {
                    self.doctype[0] = self.take_short();
                    self.doctype_ends()
                }
                _ if is_blank => {
                    self.doctype[0] = self.take_short();
                    self.to(State::InDoctype)
                }
                Token::Character(c) if is_in_name(c) => self.name_goes_on(token),
                _ => self.unexpected(token),
            },
            State::InDoctype => match token {
                Token::TagEnd => self.doctype_ends(),
                Token::Character('[') => self.to(State::Subset),
                Token::Character('S' | 'P') => {
                    self.push(token);
                    self.to(State::ExternalKeyword)
                }
                _ if is_blank => Ok(()),
                _ => self.unexpected(token),
            },
            State::ExternalKeyword => {
                self.push(token);
                let own = self.buffer.own.as_str();
                let is_begun = ["PUBLIC", "SYSTEM"].iter().any(|of| of.starts_with(own));
                match own {
                    "PUBLIC" => self.state = State::BeforePublic,
                    "SYSTEM" => self.state = State::BeforeSystem,
                    _ if is_begun => return Ok(()),
                    _ => return self.unexpected(token),
                }
                self.buffer.own.clear();
                Ok(())
            }
            State::BeforePublic | State::BeforeSystem => match token {
                _ if is_blank => Ok(()),
                Token::Single | Token::Double => {
                    self.quote = Some(token);
                    self.to(match self.state {
                        State::BeforePublic => State::Public,
                        _ => State::System,
                    })
                }
                _ => self.unexpected(token),
            },
            State::Public | State::System => {
                let is_public_one = self.state == State::Public;
                match token {
                    Token::Single | Token::Double if self.quote == Some(token) => {
                        self.quote = None;
                        self.doctype[if is_public_one { 1 } else { 2 }] = self.take_short();
                        return self.to(match is_public_one {
                            true => State::BeforeSystem,
                            false => State::InDoctype,
                        });
                    }
                    Token::Single | Token::Double => {}
                    Token::ReferenceEnd if is_public_one => {}
                    Token::Character(c) if !is_public_one || is_public(c) => {}
                    _ => return self.unexpected(token),
                }
                self.push(token);
                Ok(())
            }
            State::DefaultsElement
            | State::InDefaults
            | State::DefaultsName
            | State::DefaultsType
            | State::DefaultsKeyword
            | State::DefaultsValue => self.in_defaults(token, is_blank),
            State::BeforeEntityName
            | State::EntityName
            | State::BeforeParameterName
            | State::ParameterName
            | State::BeforeEntityValue
            | State::EntityValue
            | State::EntityReference
            | State::EntityNumber
            | State::ParameterInValue
            | State::ParameterInSubset => self.in_entity(token, is_blank),
            _ => self.in_subset(token, is_blank),
        }
    }

    fn name_goes_on(&mut self, token: Token) -> Took {
        if self.long() {
            return self.too_much();
        }
        self.push(token);
        Ok(())
    }

    /// XML §2.8 `intSubset`.
    fn in_subset(&mut self, token: Token, is_blank: bool) -> Took {
        match self.state {
            State::Subset => match token {
                Token::Character(']') => self.to(State::InDoctype),
                Token::Single | Token::Double => {
                    self.quote = Some(token);
                    self.to(State::SubsetString)
                }
                Token::CommentStart => self.to(State::SubsetComment),
                Token::InstructionStart => self.to(State::SubsetTarget),
                Token::DeclarationStart => self.to(State::DeclarationName),
                Token::Character('%') => {
                    self.reference = "%".to_owned();
                    self.to(State::ParameterInSubset)
                }
                _ if is_blank => Ok(()),
                _ => self.unexpected(token),
            },
            State::SubsetString => {
                if self.quote == Some(token) {
                    self.quote = None;
                    self.state = State::Subset;
                }
                Ok(())
            }
            State::SubsetComment => {
                if token == Token::CommentEnd {
                    self.state = State::Subset;
                }
                Ok(())
            }
            State::DeclarationName => match token {
                Token::Character('A'..='Z') => {
                    self.push(token);
                    Ok(())
                }
                _ if is_blank => {
                    let name = self.take_short();
                    self.to(match name.as_str() {
                        "ENTITY" => State::BeforeEntityName,
                        "ATTLIST" => State::DefaultsElement,
                        "NOTATION" | "ELEMENT" => State::SkippedDeclaration,
                        _ => {
                            let what = format!("Unknown markup declaration: {name}");
                            return Err(self.wrong(what));
                        }
                    })
                }
                _ => self.unexpected(token),
            },
            State::SkippedDeclaration => {
                if token == Token::TagEnd {
                    self.state = State::Subset;
                }
                Ok(())
            }
            state => unreachable!("{state:?} is another function's"),
        }
    }

    fn no_entity(&self, token: Token) -> Took {
        Err(self.wrong(format!("Unexpected token inside entity: {token}")))
    }

    /// XML §4.2 Entity Declarations. The name of a parameter entity is kept with its `%`.
    fn in_entity(&mut self, token: Token, is_blank: bool) -> Took {
        match self.state {
            State::BeforeEntityName | State::BeforeParameterName => match token {
                _ if is_blank => Ok(()),
                Token::Character('%') if self.state == State::BeforeEntityName => {
                    self.target = "%".to_owned();
                    self.to(State::BeforeParameterName)
                }
                Token::Character(c) if starts_name(c) => {
                    if self.state == State::BeforeEntityName {
                        self.target.clear();
                    }
                    self.target.push(c);
                    self.to(match self.state {
                        State::BeforeEntityName => State::EntityName,
                        _ => State::ParameterName,
                    })
                }
                _ => self.no_entity(token),
            },
            State::EntityName | State::ParameterName => match token {
                Token::Character(c) if is_in_name(c) => {
                    self.target.push(c);
                    Ok(())
                }
                _ if is_blank => self.to(State::BeforeEntityValue),
                _ => self.no_entity(token),
            },
            State::BeforeEntityValue => match token {
                _ if is_blank => Ok(()),
                // One that stands elsewhere is known, and nothing.
                Token::Character('S' | 'P') => {
                    let nothing = self.text("");
                    self.declare(nothing);
                    self.to(State::SkippedDeclaration)
                }
                Token::Single | Token::Double => {
                    self.quote = Some(token);
                    self.to(State::EntityValue)
                }
                _ => self.no_entity(token),
            },
            State::EntityValue => match token {
                Token::Single | Token::Double if self.quote == Some(token) => {
                    self.quote = None;
                    let value = self.take();
                    self.declare(value);
                    self.to(State::SkippedDeclaration)
                }
                Token::Single | Token::Double => {
                    self.push(token);
                    Ok(())
                }
                Token::ReferenceStart | Token::Character('&') => {
                    self.reference.clear();
                    self.to(State::EntityReference)
                }
                Token::Character('%') => {
                    self.reference = "%".to_owned();
                    self.to(State::ParameterInValue)
                }
                Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
                Token::Character(_) => {
                    self.push(token);
                    Ok(())
                }
                _ => self.no_entity(token),
            },
            State::EntityReference => match token {
                Token::Character('#') => self.to(State::EntityNumber),
                Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
                // XML §4.4.7 Bypassed: it is read where the entity is.
                Token::Character(c) => {
                    self.buffer.own.extend(['&', c]);
                    self.to(State::EntityValue)
                }
                _ => self.no_entity(token),
            },
            State::EntityNumber => match token {
                Token::ReferenceEnd | Token::Character(';') => {
                    let number = std::mem::take(&mut self.reference);
                    let c = self.numbered(&number)?;
                    self.buffer.own.push(c);
                    self.to(State::EntityValue)
                }
                Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
                Token::Character(c) => {
                    self.reference.push(c);
                    Ok(())
                }
                _ => self.no_entity(token),
            },
            State::ParameterInValue | State::ParameterInSubset => match token {
                Token::Character(c) if is_in_name(c) => {
                    self.reference.push(c);
                    Ok(())
                }
                Token::ReferenceEnd | Token::Character(';') => {
                    let name = std::mem::take(&mut self.reference);
                    let Some(own) = self.declared(&name) else {
                        return Err(self.wrong(format!("Undefined entity: {name}")));
                    };
                    if self.state == State::ParameterInValue {
                        self.buffer.own.push_str(&own);
                        return self.to(State::EntityValue);
                    }
                    self.state = State::Subset;
                    self.lexer.includes(&own)
                }
                _ => self.no_entity(token),
            },
            state => unreachable!("{state:?} is another function's"),
        }
    }

    fn declare(&mut self, value: Value) {
        let name = std::mem::take(&mut self.target);
        let name = self.intern(&name);
        self.entities = std::mem::take(&mut self.entities).extend(self.mem, [name, value]);
    }

    /// XML §3.3 Attribute-List Declarations, of which the defaults count alone.
    fn in_defaults(&mut self, token: Token, is_blank: bool) -> Took {
        match self.state {
            State::DefaultsElement => match token {
                _ if is_blank && self.is_empty() => Ok(()),
                _ if is_blank => {
                    self.target = self.take_short();
                    self.to(State::InDefaults)
                }
                Token::Character(c) if is_in_name(c) => self.name_goes_on(token),
                Token::TagEnd => {
                    self.buffer.own.clear();
                    self.to(State::Subset)
                }
                _ => self.unexpected(token),
            },
            State::InDefaults => match token {
                _ if is_blank => Ok(()),
                Token::TagEnd => self.to(State::Subset),
                Token::Character(c) if starts_name(c) => {
                    self.push(token);
                    self.to(State::DefaultsName)
                }
                _ => self.unexpected(token),
            },
            State::DefaultsName => match token {
                Token::Character(c) if is_in_name(c) => self.name_goes_on(token),
                _ if is_blank => {
                    let name = self.take_short();
                    let Some(written) = Written::of(&name) else {
                        return Err(self.wrong(format!("Qualified name is invalid: {name}")));
                    };
                    self.attribute = written;
                    self.to(State::DefaultsType)
                }
                _ => self.unexpected(token),
            },
            State::DefaultsType => match token {
                Token::Character('#') => {
                    self.push(token);
                    self.to(State::DefaultsKeyword)
                }
                Token::Single | Token::Double => {
                    self.quote = Some(token);
                    self.to(State::DefaultsValue)
                }
                Token::TagEnd => self.to(State::Subset),
                _ => Ok(()),
            },
            State::DefaultsKeyword => match token {
                Token::Character(c) if is_in_name(c) => self.name_goes_on(token),
                _ if is_blank => {
                    let is_fixed = self.take_short() == "#FIXED";
                    self.to(match is_fixed {
                        true => State::DefaultsType,
                        false => State::InDefaults,
                    })
                }
                Token::TagEnd => {
                    self.buffer.own.clear();
                    self.to(State::Subset)
                }
                _ => self.unexpected(token),
            },
            State::DefaultsValue => match token {
                Token::Single | Token::Double if self.quote == Some(token) => {
                    self.quote = None;
                    let value = self.take();
                    self.default(value);
                    self.to(State::InDefaults)
                }
                Token::Single | Token::Double => {
                    self.push(token);
                    Ok(())
                }
                Token::ReferenceStart | Token::Character('&') => {
                    self.reference.clear();
                    self.back = State::DefaultsValue;
                    self.to(State::Reference)
                }
                Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
                Token::Character(c) => {
                    self.buffer.own.push(if is_space(c) { ' ' } else { c });
                    Ok(())
                }
                _ => self.unexpected(token),
            },
            state => unreachable!("{state:?} is another function's"),
        }
    }

    /// The first default that an attribute of an element is given counts.
    fn default(&mut self, value: Value) {
        let name = std::mem::take(&mut self.attribute);
        let row = [&self.target, &name.prefix, &name.local].map(|of| self.intern(of));
        let all = *self.defaults;
        self.walked += u64::from(all.len() / PER_DEFAULT);
        let mut each = (0..all.len()).step_by(PER_DEFAULT as usize);
        if !each.any(|at| (0..3).all(|i| all.get(self.mem, at + i) == Some(row[i as usize]))) {
            let [element, prefix, local] = row;
            self.defaults = std::mem::take(&mut self.defaults)
                .extend(self.mem, [element, prefix, local, value]);
        }
    }
}
