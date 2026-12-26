//! The pieces that a text is taken as: what the lexer of the crate `xml` makes of each character, which Chrome 159 reads XML with.

use std::collections::VecDeque;

/// Where a character stands, in lines and characters from 0 on.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Position {
    pub row: u32,
    pub column: u32,
}

/// Why a document is not well formed: XML §1.2 "fatal error", in the words that Chrome's page has for it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wrong {
    pub what: String,
    pub at: Position,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    /// `<?` and `?>`.
    InstructionStart,
    InstructionEnd,
    DoctypeStart,
    /// `<`, `</`, `>` and `/>`.
    TagStart,
    EndTagStart,
    TagEnd,
    EmptyTagEnd,
    CommentStart,
    CommentEnd,
    CDataStart,
    CDataEnd,
    /// `&` and `;`.
    ReferenceStart,
    ReferenceEnd,
    /// `<!` of one inside of the document type.
    DeclarationStart,
    Equals,
    Single,
    Double,
    Character(char),
}

impl Token {
    pub fn text(self, of: &mut [u8; 4]) -> &str {
        match self {
            Token::InstructionStart => "<?",
            Token::InstructionEnd => "?>",
            Token::DoctypeStart => "<!DOCTYPE",
            Token::TagStart => "<",
            Token::EndTagStart => "</",
            Token::TagEnd => ">",
            Token::EmptyTagEnd => "/>",
            Token::CommentStart => "<!--",
            Token::CommentEnd => "-->",
            Token::CDataStart => "<![CDATA[",
            Token::CDataEnd => "]]>",
            Token::ReferenceStart => "&",
            Token::ReferenceEnd => ";",
            Token::DeclarationStart => "<!",
            Token::Equals => "=",
            Token::Single => "'",
            Token::Double => "\"",
            Token::Character(c) => c.encode_utf8(of),
        }
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text(&mut [0; 4]))
    }
}

renderer_base::numbered! {
    /// What the characters so far have begun.
    pub enum State {
        Normal,
        /// `<`
        Less,
        /// `<!`
        Bang,
        /// `<!-`
        BangDash,
        /// Behind so many characters of `<![CDATA[` and of `<!DOCTYPE`.
        CData,
        Doctype,
        /// `/`
        Slash,
        InComment,
        /// `-` and `--` in a comment.
        CommentDash,
        CommentDashes,
        InCData,
        /// `]` and `]]` in a section, and outside of one.
        CDataBracket,
        CDataBrackets,
        Bracket,
        Brackets,
        InInstruction,
        /// `?`
        Question,
        InDoctype,
        InDeclaration,
        InSingle,
        InDouble,
    }
}

/// How deep and how long what entities stand for may be, as Chrome has it: XML §4.4 lets it grow without end.
const DEPTH: u8 = 10;
const LENGTH: usize = 1_000_000;

#[derive(Default)]
pub struct Lexer {
    pub state: State,
    /// What a tag's end leads back to: `Normal` or `InDoctype`.
    pub back: State,
    /// How much of a long mark was read.
    pub length: u8,
    /// Where the token begins, and where the next character stands.
    pub at: Position,
    pub head: Position,
    pub is_inside: bool,
    pub was_return: bool,
    /// Characters that come before those of the input: one that was looked at, and what an entity stands for.
    pub queue: VecDeque<char>,
    pub depth: u8,
}

pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\t' | '\r')
}

/// XML §2.3 `NameStartChar`.
pub fn starts_name(c: char) -> bool {
    matches!(c,
        ':' | 'A'..='Z' | '_' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}' | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

/// XML §2.3 `NameChar`.
pub fn is_in_name(c: char) -> bool {
    starts_name(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

impl Lexer {
    pub fn wrong(&self, what: impl Into<String>) -> Wrong {
        Wrong {
            what: what.into(),
            at: self.at,
        }
    }

    /// The next character of the input, after XML §2.11 End-of-Line Handling. None for one that is no character of its own.
    pub fn reads(&mut self, c: char) -> Option<char> {
        self.depth = 0;
        let is_second = std::mem::take(&mut self.was_return) && c == '\n';
        if is_second {
            return None;
        }
        self.was_return = c == '\r';
        let c = if self.was_return { '\n' } else { c };
        self.begins();
        match c {
            '\n' => {
                self.head.row += 1;
                self.head.column = 0;
            }
            _ => self.head.column += 1,
        }
        Some(c)
    }

    fn begins(&mut self) {
        if !std::mem::replace(&mut self.is_inside, true) {
            self.at = self.head;
        }
    }

    /// The next of the characters that wait.
    pub fn waiting(&mut self) -> Option<char> {
        let c = self.queue.pop_front()?;
        self.begins();
        Some(c)
    }

    /// XML §4.4.2 Included: the text of an entity is read in the place of its reference.
    pub fn includes(&mut self, text: &str) -> Result<(), Wrong> {
        if text.is_empty() {
            return Ok(());
        }
        self.depth += 1;
        if self.depth > DEPTH || self.queue.len() > LENGTH {
            return Err(self.wrong("Entity too big"));
        }
        for c in text.chars().rev() {
            self.queue.push_front(c);
        }
        Ok(())
    }

    /// Takes the next character. The token that it ends, if it ends one.
    pub fn take(&mut self, c: char) -> Result<Option<Token>, Wrong> {
        let token = self.next(c)?;
        self.is_inside = token.is_none();
        Ok(token)
    }

    fn to(&mut self, state: State) -> Result<Option<Token>, Wrong> {
        self.state = state;
        Ok(None)
    }

    fn ends(&mut self, state: State, token: Token) -> Result<Option<Token>, Wrong> {
        self.state = state;
        Ok(Some(token))
    }

    /// The token ends before this character, which is read again.
    fn before(&mut self, c: char, state: State, token: Token) -> Result<Option<Token>, Wrong> {
        self.queue.push_front(c);
        self.ends(state, token)
    }

    fn not(&self, read: &str, c: char) -> Result<Option<Token>, Wrong> {
        Err(self.wrong(format!("Unexpected token '{read}' before '{c}'")))
    }

    fn next(&mut self, c: char) -> Result<Option<Token>, Wrong> {
        let own = Token::Character(c);
        match self.state {
            State::Normal => match c {
                '<' => self.to(State::Less),
                '/' => self.to(State::Slash),
                ']' => self.to(State::Bracket),
                '>' => Ok(Some(Token::TagEnd)),
                '=' => Ok(Some(Token::Equals)),
                '"' => Ok(Some(Token::Double)),
                '\'' => Ok(Some(Token::Single)),
                '&' => Ok(Some(Token::ReferenceStart)),
                ';' => Ok(Some(Token::ReferenceEnd)),
                _ => Ok(Some(own)),
            },
            State::Less => match c {
                '?' => self.ends(State::InInstruction, Token::InstructionStart),
                '/' => self.ends(self.back, Token::EndTagStart),
                '!' => self.to(State::Bang),
                _ if is_space(c) || is_in_name(c) => self.before(c, self.back, Token::TagStart),
                _ => self.not("<", c),
            },
            State::Bang => match c {
                '-' => self.to(State::BangDash),
                '[' | 'D' => {
                    self.length = 3;
                    self.to(if c == '[' {
                        State::CData
                    } else {
                        State::Doctype
                    })
                }
                'E' | 'A' | 'N' if self.back == State::InDoctype => {
                    self.before(c, State::InDeclaration, Token::DeclarationStart)
                }
                _ => self.not("<!", c),
            },
            State::BangDash => match c {
                '-' => self.ends(State::InComment, Token::CommentStart),
                _ => self.not("<!-", c),
            },
            State::CData | State::Doctype => self.long(c),
            State::Slash => match c {
                '>' => self.ends(self.back, Token::EmptyTagEnd),
                _ => self.before(c, self.back, Token::Character('/')),
            },
            State::InComment => match c {
                '-' => self.to(State::CommentDash),
                _ => Ok(Some(own)),
            },
            State::CommentDash => match c {
                '-' => self.to(State::CommentDashes),
                _ => self.before(c, State::InComment, Token::Character('-')),
            },
            State::CommentDashes => match c {
                '>' => self.ends(self.back, Token::CommentEnd),
                _ => self.not("--", c),
            },
            State::InCData => match c {
                ']' => self.to(State::CDataBracket),
                _ => Ok(Some(own)),
            },
            State::CDataBracket | State::CDataBrackets | State::Bracket | State::Brackets => {
                self.bracket(c)
            }
            State::InInstruction => match c {
                '?' => self.to(State::Question),
                '<' => Ok(Some(Token::TagStart)),
                '>' => Ok(Some(Token::TagEnd)),
                '=' => Ok(Some(Token::Equals)),
                '"' => Ok(Some(Token::Double)),
                '\'' => Ok(Some(Token::Single)),
                '&' => Ok(Some(Token::ReferenceStart)),
                ';' => Ok(Some(Token::ReferenceEnd)),
                _ => Ok(Some(own)),
            },
            State::Question => match c {
                '>' => self.ends(self.back, Token::InstructionEnd),
                _ => self.before(c, State::InInstruction, Token::Character('?')),
            },
            State::InDoctype => match c {
                '>' => {
                    self.back = State::Normal;
                    self.ends(State::Normal, Token::TagEnd)
                }
                '<' => self.to(State::Less),
                '&' => Ok(Some(Token::ReferenceStart)),
                ';' => Ok(Some(Token::ReferenceEnd)),
                '"' => Ok(Some(Token::Double)),
                '\'' => Ok(Some(Token::Single)),
                _ => Ok(Some(own)),
            },
            State::InDeclaration => match c {
                '<' => self.not("<!", c),
                '>' => self.ends(self.back, Token::TagEnd),
                '&' => Ok(Some(Token::ReferenceStart)),
                ';' => Ok(Some(Token::ReferenceEnd)),
                '"' => self.ends(State::InDouble, Token::Double),
                '\'' => self.ends(State::InSingle, Token::Single),
                _ => Ok(Some(own)),
            },
            State::InSingle if c == '\'' => self.ends(State::InDeclaration, Token::Single),
            State::InDouble if c == '"' => self.ends(State::InDeclaration, Token::Double),
            State::InSingle | State::InDouble => Ok(Some(own)),
        }
    }

    /// The marks `<![CDATA[` and `<!DOCTYPE`, of which so much was read.
    fn long(&mut self, c: char) -> Result<Option<Token>, Wrong> {
        let (mark, state, token) = match self.state {
            State::CData => ("<![CDATA[", State::InCData, Token::CDataStart),
            _ => ("<!DOCTYPE", State::InDoctype, Token::DoctypeStart),
        };
        let at = usize::from(self.length);
        if mark.as_bytes()[at] != c as u32 as u8 || !c.is_ascii() {
            return self.not(&mark[..at], c);
        }
        self.length += 1;
        if at + 1 < mark.len() {
            return Ok(None);
        }
        if state == State::InDoctype {
            self.back = state;
        }
        self.ends(state, token)
    }

    /// Behind `]` or `]]`, in a section or in a text, where `]]>` may not stand.
    fn bracket(&mut self, c: char) -> Result<Option<Token>, Wrong> {
        let is_in = matches!(self.state, State::CDataBracket | State::CDataBrackets);
        let back = if is_in { State::InCData } else { self.back };
        let is_second = matches!(self.state, State::CDataBrackets | State::Brackets);
        match c {
            ']' if !is_second => self.to(match is_in {
                true => State::CDataBrackets,
                false => State::Brackets,
            }),
            '>' if is_second => self.ends(self.back, Token::CDataEnd),
            _ => {
                self.queue.push_front(c);
                if is_second {
                    self.queue.push_front(']');
                }
                self.ends(back, Token::Character(']'))
            }
        }
    }

    /// Whether the end of the input would cut a token off.
    pub fn is_cut(&self) -> bool {
        self.state != State::Normal
    }
}
