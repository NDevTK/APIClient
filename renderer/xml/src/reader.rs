//! What a text means piece by piece: the grammar of the crate `xml`, with what Chromium 159 adds to it, state by state as it has them.

use crate::Rest;
use crate::lexer::{Lexer, Position, Token, Wrong, is_in_name, is_space, starts_name};
use renderer_base::Text;
use renderer_dom::Node;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::store::{Name, Store};
use renderer_js::text;

renderer_base::numbered! {
    /// Where in the grammar the next token stands.
    pub enum State {
        Start,
        Content,
        // XML §3.1 Start-Tags, End-Tags, and Empty-Element Tags.
        TagName,
        InTag,
        AttributeName,
        BehindAttributeName,
        AttributeValue,
        BehindAttributeValue,
        EndTagName,
        BehindEndTagName,
        InstructionTarget,
        InstructionData,
        Comment,
        CData,
        Reference,
        // XML §2.8 Prolog and Document Type Declaration, its `XMLDecl`.
        BeforeVersion,
        Version,
        BehindVersion,
        VersionValue,
        BehindVersionValue,
        BeforeEncoding,
        Encoding,
        BehindEncoding,
        EncodingValue,
        BehindEncodingValue,
        BeforeStandalone,
        Standalone,
        BehindStandalone,
        StandaloneValue,
        BehindStandaloneValue,
        // And its `doctypedecl`.
        BeforeDoctypeName,
        DoctypeName,
        InDoctype,
        ExternalKeyword,
        BeforePublic,
        Public,
        BeforeSystem,
        System,
        Subset,
        SubsetString,
        SubsetComment,
        SubsetTarget,
        SubsetData,
        DeclarationName,
        SkippedDeclaration,
        BeforeEntityName,
        EntityName,
        BeforeParameterName,
        ParameterName,
        BeforeEntityValue,
        EntityValue,
        EntityReference,
        EntityNumber,
        ParameterInValue,
        ParameterInSubset,
        DefaultsElement,
        InDefaults,
        DefaultsName,
        DefaultsType,
        DefaultsKeyword,
        DefaultsValue,
    }
}

renderer_base::numbered! {
    /// How far the document is: an XML declaration comes before all else, and the type before the root.
    #[derive(PartialOrd, Ord)]
    pub enum Seen {
        Nothing,
        Characters,
        Declaration,
        Comment,
        Doctype,
        Element,
    }
}

/// A name as it is written.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Written {
    pub prefix: String,
    pub local: String,
}

impl Written {
    pub fn of(text: &str) -> Option<Written> {
        let (prefix, local) = match text.split_once(':') {
            Some(("", _)) => return None,
            Some((prefix, local)) => (prefix, local),
            None => ("", text),
        };
        let is_one = !local.is_empty() && !local.contains(':');
        is_one.then(|| Written {
            prefix: prefix.to_owned(),
            local: local.to_owned(),
        })
    }
}

impl std::fmt::Display for Written {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.prefix.is_empty() {
            write!(f, "{}:", self.prefix)?;
        }
        f.write_str(&self.local)
    }
}

/// As with Chrome's limits, a name longer than this and an element with more attributes end the document.
const NAME: usize = 1 << 18;
pub const ATTRIBUTES: u32 = 1 << 16;
const LIMIT: &str =
    "This document is larger/more complex than allowed by the parser's configuration";

pub const XML: &str = "http://www.w3.org/XML/1998/namespace";
pub const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// A text that grows: what was read before the last rest, and since.
#[derive(Default)]
pub struct Buffer {
    pub before: Option<Value>,
    pub own: String,
}

/// How many values the lists of a reader have for each of what they hold.
pub const PER_ATTRIBUTE: u32 = 5;
pub const PER_OPEN: u32 = 5;
pub const PER_SPACE: u32 = 2;
pub const PER_ENTITY: u32 = 2;
pub const PER_DEFAULT: u32 = 4;

/// A reader while a step works on it. What is a list here stays in the heap, and the rest is written back where the step ends.
pub struct Reader<'a> {
    pub store: &'a Store,
    pub mem: &'a mut Mem,
    pub lexer: Lexer,
    pub state: State,
    /// Where a reference leads back to.
    pub back: State,
    pub seen: Seen,
    pub buffer: Buffer,
    /// What was read of a qualified name, of a reference, and the target of an instruction or the name of an entity.
    pub name: String,
    pub reference: String,
    pub target: String,
    pub quote: Option<Token>,
    pub element: Written,
    pub attribute: Written,
    pub attribute_at: Position,
    /// The document says that it is one of XML 1.1, and that it is `standalone`.
    pub is_eleven: bool,
    pub is_alone: bool,
    /// Whether the entities of HTML are known: HTML §14.2 Parsing XML documents, of the public identifiers of XHTML.
    pub knows_html: bool,
    /// The name and the identifiers of the document type.
    pub doctype: [String; 3],
    /// The attributes of the tag: prefix, local name, value, and the row and the column that each begins at.
    pub attributes: List<Value>,
    /// The elements that are open: the node around, prefix, local name and namespace, and how many `spaces` there were.
    pub open: List<Value>,
    /// The namespaces that prefixes stand for, the innermost last.
    pub spaces: List<Value>,
    pub entities: List<Value>,
    /// XML §3.3.2 Attribute Defaults: the name of the element, prefix, local name and value.
    pub defaults: List<Value>,
    pub document: Ref<Node>,
    pub current: Ref<Node>,
    /// The text that the characters go to, and what it is to have.
    pub leaf: Ref<Node>,
    pub leaf_text: Value,
    /// Those of `Parser`, and why it rests behind the character at hand.
    pub is_shown: bool,
    pub made: List<Value>,
    pub ended: List<Value>,
    pub is_fragment: bool,
    pub held: Ref<Node>,
    pub held_into: Ref<Node>,
    pub declaration: Value,
    pub unbound: Value,
    pub stopped: Option<Rest>,
    /// Work done beside the characters.
    pub walked: u64,
    pub is_wrong: bool,
}

pub type Took = Result<(), Wrong>;

impl Reader<'_> {
    pub fn wrong(&self, what: impl Into<String>) -> Wrong {
        self.lexer.wrong(what)
    }

    pub fn unexpected(&self, token: Token) -> Took {
        Err(self.wrong(format!("Unexpected token: {token}")))
    }

    pub fn to(&mut self, state: State) -> Took {
        self.state = state;
        Ok(())
    }

    /// XML §2.2 Characters.
    pub fn is_character(&self, c: char) -> bool {
        match self.is_eleven {
            true => !matches!(c, '\0' | '\u{FFFE}' | '\u{FFFF}'),
            false => {
                !matches!(c, '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}')
            }
        }
    }

    /// The same without those of XML 1.1 that a document has as references alone.
    pub fn is_plain(&self, c: char) -> bool {
        let is_restricted = matches!(c, '\u{1}'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{7F}'..='\u{84}' | '\u{86}'..='\u{9F}');
        self.is_character(c) && !(self.is_eleven && is_restricted)
    }

    pub fn no_character(&self, c: u32) -> Took {
        Err(self.wrong(format!("Invalid character U+{c:04X}")))
    }

    pub fn too_much(&self) -> Took {
        Err(self.wrong(LIMIT))
    }

    // The text that is gathered.

    pub fn push(&mut self, token: Token) {
        self.buffer.own.push_str(token.text(&mut [0; 4]));
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.own.is_empty() && self.buffer.before.is_none()
    }

    pub fn take(&mut self) -> Value {
        let own = std::mem::take(&mut self.buffer.own);
        let before = self.buffer.before.take();
        self.joined(before, &own)
    }

    /// A text with more behind it.
    pub fn joined(&mut self, before: Option<Value>, own: &str) -> Value {
        let own = self.text(own);
        match before {
            Some(before) => text::join(self.store, self.mem, before, own).unwrap_or(before),
            None => own,
        }
    }

    pub fn text(&mut self, own: &str) -> Value {
        match own.is_empty() {
            true => Value::name(Name::EMPTY.0),
            false => text::of_str(self.mem, own),
        }
    }

    /// The same of one that is short, as a name is.
    pub fn take_short(&mut self) -> String {
        let own = std::mem::take(&mut self.buffer.own);
        match self.buffer.before.take() {
            Some(before) => text::whole(self.store, self.mem, before).to_string() + &own,
            None => own,
        }
    }

    pub fn intern(&self, name: &str) -> Value {
        Value::name(self.store.intern(Text::from(name)).0)
    }

    pub fn string(&self, value: Option<Value>) -> String {
        let value = value.expect("inside the list");
        text::whole(self.store, self.mem, value).to_string()
    }

    /// Takes the next token.
    pub fn token(&mut self, token: Token) -> Took {
        match self.state {
            State::Start => self.at_start(token),
            State::Content => self.in_content(token),
            State::TagName
            | State::InTag
            | State::AttributeName
            | State::BehindAttributeName
            | State::AttributeValue
            | State::BehindAttributeValue
            | State::EndTagName
            | State::BehindEndTagName => self.in_tag(token),
            State::InstructionTarget
            | State::InstructionData
            | State::SubsetTarget
            | State::SubsetData => self.in_instruction(token),
            State::Comment => self.in_comment(token),
            State::CData => self.in_cdata(token),
            State::Reference => self.in_reference(token),
            State::BeforeVersion
            | State::Version
            | State::BehindVersion
            | State::VersionValue
            | State::BehindVersionValue
            | State::BeforeEncoding
            | State::Encoding
            | State::BehindEncoding
            | State::EncodingValue
            | State::BehindEncodingValue
            | State::BeforeStandalone
            | State::Standalone
            | State::BehindStandalone
            | State::StandaloneValue
            | State::BehindStandaloneValue => self.in_declaration(token),
            _ => self.in_doctype(token),
        }
    }

    /// The input ends here.
    pub fn end(&mut self) -> Took {
        self.lexer.at = self.lexer.head;
        let what = if self.lexer.is_cut() {
            "Unexpected end of stream"
        } else if self.open.len() > u32::from(self.is_fragment) * PER_OPEN {
            "Unexpected end of stream: still inside the root element"
        } else if self.seen < Seen::Element {
            "Unexpected end of stream: no root element found"
        } else if self.state != State::Content {
            "Unexpected end of stream"
        } else {
            // Only a fragment has characters behind its last tag.
            if !self.is_empty() {
                let last = self.take();
                self.characters(last);
            }
            self.settles();
            return Ok(());
        };
        Err(self.wrong(what))
    }

    fn at_start(&mut self, token: Token) -> Took {
        match token {
            Token::Character(c) if is_space(c) => {
                self.seen = Seen::Characters;
                self.to(State::Content)
            }
            Token::Character(_) => self.outside(token),
            Token::TagStart | Token::CommentStart | Token::DoctypeStart => {
                self.state = State::Content;
                self.in_content(token)
            }
            Token::InstructionStart => self.to(State::InstructionTarget),
            _ => self.unexpected(token),
        }
    }

    fn outside(&self, token: Token) -> Took {
        Err(self.wrong(format!(
            "Unexpected characters outside the root element: {token}"
        )))
    }

    /// XML §2.4 Character Data and Markup.
    fn in_content(&mut self, token: Token) -> Took {
        let is_inside = !self.open.is_empty();
        match token {
            Token::Character(c) if !is_inside => match is_space(c) {
                true => return Ok(()),
                false => return self.outside(token),
            },
            Token::Character(c) if !self.is_plain(c) => return self.no_character(c.into()),
            Token::Character(_) => {
                self.push(token);
                return Ok(());
            }
            Token::CommentEnd
            | Token::TagEnd
            | Token::Equals
            | Token::Single
            | Token::Double
            | Token::InstructionEnd
            | Token::EmptyTagEnd => {
                if !is_inside {
                    return self.outside(token);
                }
                self.push(token);
                return Ok(());
            }
            Token::ReferenceStart if is_inside => {
                self.back = State::Content;
                return self.to(State::Reference);
            }
            Token::ReferenceEnd if is_inside => {
                self.push(token);
                return Ok(());
            }
            _ => {}
        }
        let characters = (!self.is_empty()).then(|| self.take());
        self.state = match token {
            Token::TagStart if is_inside || self.seen < Seen::Element => State::TagName,
            Token::EndTagStart if is_inside => State::EndTagName,
            Token::CommentStart => State::Comment,
            Token::DoctypeStart if self.seen < Seen::Doctype => State::BeforeDoctypeName,
            Token::InstructionStart => State::InstructionTarget,
            Token::CDataStart if is_inside => State::CData,
            _ => return self.unexpected(token),
        };
        self.seen = self.seen.max(match token {
            Token::TagStart => Seen::Element,
            Token::CommentStart => Seen::Comment,
            Token::DoctypeStart => Seen::Doctype,
            _ => self.seen,
        });
        if let Some(characters) = characters {
            self.characters(characters);
        }
        Ok(())
    }

    fn in_comment(&mut self, token: Token) -> Took {
        match token {
            Token::CommentEnd => {
                let data = self.take();
                self.comment(data);
                self.to(State::Content)
            }
            Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
            _ => {
                self.push(token);
                Ok(())
            }
        }
    }

    fn in_cdata(&mut self, token: Token) -> Took {
        match token {
            Token::CDataEnd => {
                let data = self.take();
                self.cdata(data);
                self.to(State::Content)
            }
            Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
            _ => {
                self.push(token);
                Ok(())
            }
        }
    }

    /// XML §2.6 Processing Instructions. Those inside of the document type are read over.
    fn in_instruction(&mut self, token: Token) -> Took {
        let is_in_subset = matches!(self.state, State::SubsetTarget | State::SubsetData);
        let ends = if is_in_subset {
            State::Subset
        } else {
            State::Content
        };
        let is_target = matches!(self.state, State::InstructionTarget | State::SubsetTarget);
        if !is_target {
            return match token {
                Token::InstructionEnd => {
                    let data = self.take();
                    let target = std::mem::take(&mut self.target);
                    if !is_in_subset {
                        self.instruction(&target, data);
                    }
                    self.to(ends)
                }
                Token::Character(c) if !self.is_character(c) => self.no_character(c.into()),
                // Those before the first that is none are not its own.
                Token::Character(c) if self.is_empty() && c.is_whitespace() => Ok(()),
                _ => {
                    self.push(token);
                    Ok(())
                }
            };
        }
        match token {
            Token::Character(c) if self.is_empty() && starts_name(c) => {
                self.push(token);
                Ok(())
            }
            Token::Character(c) if !self.is_empty() && is_in_name(c) => match self.long() {
                true => self.too_much(),
                false => {
                    self.push(token);
                    Ok(())
                }
            },
            Token::InstructionEnd | Token::Character(' ' | '\n' | '\t' | '\r') => {
                let target = self.take_short();
                let is_over = token == Token::InstructionEnd;
                if target.is_empty() {
                    let what = "Encountered processing instruction without a name";
                    return Err(self.wrong(what));
                }
                if target == "xml" && !is_over && self.seen == Seen::Nothing {
                    return self.to(State::BeforeVersion);
                }
                if target.eq_ignore_ascii_case("xml") {
                    return Err(self.wrong(MISPLACED.replace("{}", &target)));
                }
                if !is_in_subset {
                    self.seen = self.seen.max(Seen::Declaration);
                }
                if is_over {
                    if !is_in_subset {
                        let data = self.text("");
                        self.instruction(&target, data);
                    }
                    return self.to(ends);
                }
                self.target = target;
                self.to(if is_in_subset {
                    State::SubsetData
                } else {
                    State::InstructionData
                })
            }
            _ => {
                let read = self.take_short();
                Err(self.wrong(format!(
                    "Unexpected token inside processing instruction: <?{read}{token}"
                )))
            }
        }
    }

    /// Whether the name that is gathered is as long as one may be.
    pub fn long(&self) -> bool {
        self.buffer.own.len() > NAME
    }

    /// Reads a qualified name. What it is once a space or one of `ends` comes behind it.
    pub fn qualified(&mut self, token: Token, ends: &[Token]) -> Result<Option<Written>, Wrong> {
        match token {
            Token::Character(':') if !self.name.is_empty() && !self.name.contains(':') => {
                self.name.push(':');
                Ok(None)
            }
            Token::Character(c)
                if c != ':'
                    && match self.name.is_empty() {
                        true => starts_name(c),
                        false => is_in_name(c),
                    } =>
            {
                if self.name.len() > NAME {
                    self.too_much()?;
                }
                self.name.push(c);
                Ok(None)
            }
            _ if ends.contains(&token) || matches!(token, Token::Character(c) if is_space(c)) => {
                let name = std::mem::take(&mut self.name);
                match Written::of(&name) {
                    Some(written) => Ok(Some(written)),
                    None => Err(self.wrong(format!("Qualified name is invalid: {name}"))),
                }
            }
            _ => Err(self.wrong(format!("Unexpected token inside qualified name: {token}"))),
        }
    }

    /// Reads a value in quotes: XML §3.3.3 Attribute-Value Normalization. The value once it ends.
    pub fn quoted(&mut self, token: Token) -> Result<Option<Value>, Wrong> {
        let is_quote = matches!(token, Token::Single | Token::Double);
        match token {
            Token::Character(c) if self.quote.is_none() && is_space(c) => {}
            _ if is_quote && self.quote.is_none() => self.quote = Some(token),
            _ if is_quote && self.quote == Some(token) => {
                self.quote = None;
                return Ok(Some(self.take()));
            }
            _ if is_quote => self.push(token),
            Token::ReferenceStart if self.quote.is_some() => {
                self.back = self.state;
                self.state = State::Reference;
            }
            Token::TagStart | Token::InstructionStart => {
                return Err(self.wrong("'<' is not allowed in attributes"));
            }
            Token::Character(c) if !self.is_plain(c) => self.no_character(c.into())?,
            _ if self.quote.is_none() => self.unexpected(token)?,
            Token::Character(c) if is_space(c) => self.buffer.own.push(' '),
            _ => self.push(token),
        }
        Ok(None)
    }

    /// XML §4.1 Character and Entity References.
    fn in_reference(&mut self, token: Token) -> Took {
        match token {
            Token::Character(c)
                if match self.reference.is_empty() {
                    true => starts_name(c) || c == '#',
                    false => is_in_name(c),
                } =>
            {
                self.reference.push(c);
                Ok(())
            }
            Token::ReferenceEnd | Token::Character(';') => {
                let name = std::mem::take(&mut self.reference);
                self.state = self.back;
                self.referred(&name)
            }
            _ => Err(self.wrong(format!("Unexpected token inside entity: {token}"))),
        }
    }

    fn referred(&mut self, name: &str) -> Took {
        let c = match name {
            "" => return Err(self.wrong("Encountered empty entity")),
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "apos" => '\'',
            "quot" => '"',
            _ => match name.strip_prefix('#') {
                Some(number) => self.numbered(number)?,
                None => return self.entity(name),
            },
        };
        self.buffer.own.push(c);
        Ok(())
    }

    fn entity(&mut self, name: &str) -> Took {
        if self.knows_html
            && let Some(own) = renderer_html::entity(name)
        {
            self.buffer.own.push_str(&own);
            return Ok(());
        }
        let Some(own) = self.declared(name) else {
            return Err(self.wrong(format!("Unexpected entity: {name}")));
        };
        if self.state == State::Content {
            return self.lexer.includes(&own);
        }
        self.buffer.own.push_str(&own);
        Ok(())
    }

    /// What an entity stands for by the document's own word. The first word for it counts.
    pub fn declared(&mut self, name: &str) -> Option<String> {
        let (name, all) = (self.intern(name), *self.entities);
        self.walked += u64::from(all.len() / PER_ENTITY);
        let mut each = (0..all.len()).step_by(PER_ENTITY as usize);
        let at = each.find(|at| all.get(self.mem, *at) == Some(name))?;
        Some(self.string(all.get(self.mem, at + 1)))
    }

    /// The character of a number, which may be one that the text itself cannot have.
    pub fn numbered(&self, number: &str) -> Result<char, Wrong> {
        let value = match number.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        let Ok(value) = value else {
            return Err(self.wrong(format!("Invalid numeric entity: {number}")));
        };
        match char::from_u32(value).filter(|c| self.is_character(*c)) {
            Some(c) => Ok(c),
            None => Err(self.no_character(value).expect_err("it is none")),
        }
    }
}

const MISPLACED: &str = "Invalid processing instruction: <?{}\nThe XML spec only allows \"<?xml\" at the very beginning of the file, with no whitespace, \
comments, or any elements before it";
