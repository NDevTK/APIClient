//! Where a parser stands between two units of its input, for who asks what a text would mean there.

use crate::state::{Parser, State, flag};
use renderer_content::store::Name;
use renderer_heap::{Mem, Ref};

/// Where the next unit goes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Place {
    /// Between the tags of an ordinary element.
    Markup,
    /// In the text of the element of this name, which only its own end tag ends: RCDATA, RAWTEXT or script data.
    Text(Name),
    /// HTML §13.2.5.27 Script data double escaped state and those after it: an end tag ends no more than that.
    DoubleEscaped,
    /// HTML §13.2.5.5 PLAINTEXT state, which nothing ends.
    Plain,
    /// In a tag of this name, or `None` before its name is read, and beside its attributes' values.
    Tag(Option<Name>),
    /// In the value of an attribute of a tag, both by their names, and in this quote if in one.
    Value {
        tag: Name,
        attribute: Name,
        quote: Option<u8>,
    },
    Comment,
    /// HTML §13.2.5.41 Bogus comment state, a DOCTYPE or a processing instruction: the next `>` ends it.
    UpToTagEnd,
    CData,
}

impl Parser {
    /// Where the parser stands that rests for more input.
    pub fn place(mem: &Mem, r: Ref<Parser>) -> Place {
        let parser = mem.get(r);
        let state = match State::of(parser.state) {
            // These go on in the state they came from.
            State::CharacterReference
            | State::NamedCharacterReference
            | State::NumericCharacterReference
            | State::HexadecimalReferenceStart
            | State::HexadecimalReference
            | State::DecimalReference
            | State::TextLess
            | State::TextEndTagOpen
            | State::TextEndTagName => State::of(parser.back),
            state => state,
        };
        // An end tag has no element whose text begins behind it.
        let tag = Name(parser.tag);
        let named = (parser.flags & flag::END == 0).then_some(tag);
        let value = |quote| Place::Value {
            tag,
            attribute: Name(parser.attribute),
            quote,
        };
        use State as S;
        match state {
            S::Data => Place::Markup,
            S::PlainText => Place::Plain,
            S::RcData
            | S::RawText
            | S::ScriptData
            | S::ScriptLess
            | S::ScriptEscapeStart
            | S::ScriptEscapeStartDash
            | S::ScriptEscaped
            | S::ScriptEscapedDash
            | S::ScriptEscapedDashDash
            | S::ScriptEscapedLess
            | S::ScriptDoubleEscapeStart => Place::Text(Name(parser.last_tag)),
            S::ScriptDoubleEscaped
            | S::ScriptDoubleEscapedDash
            | S::ScriptDoubleEscapedDashDash
            | S::ScriptDoubleEscapedLess
            | S::ScriptDoubleEscapeEnd => Place::DoubleEscaped,
            S::TagOpen | S::EndTagOpen | S::TagName => Place::Tag(None),
            S::BeforeAttributeName
            | S::AttributeName
            | S::AfterAttributeName
            | S::AfterAttributeValue
            | S::SelfClosingStartTag => Place::Tag(named),
            S::BeforeAttributeValue | S::ValueUnquoted => value(None),
            S::ValueDoubleQuoted => value(Some(b'"')),
            S::ValueSingleQuoted => value(Some(b'\'')),
            S::CommentStart
            | S::CommentStartDash
            | S::Comment
            | S::CommentLess
            | S::CommentLessBang
            | S::CommentLessBangDash
            | S::CommentLessBangDashDash
            | S::CommentEndDash
            | S::CommentEnd
            | S::CommentEndBang => Place::Comment,
            S::CDataSection | S::CDataSectionBracket | S::CDataSectionEnd => Place::CData,
            S::BogusComment
            | S::MarkupDeclarationOpen
            | S::Doctype
            | S::BeforeDoctypeName
            | S::DoctypeName
            | S::AfterDoctypeName
            | S::AfterDoctypePublicKeyword
            | S::BeforeDoctypePublicIdentifier
            | S::PublicDoubleQuoted
            | S::PublicSingleQuoted
            | S::AfterDoctypePublicIdentifier
            | S::BetweenDoctypeIdentifiers
            | S::AfterDoctypeSystemKeyword
            | S::BeforeDoctypeSystemIdentifier
            | S::SystemDoubleQuoted
            | S::SystemSingleQuoted
            | S::AfterDoctypeSystemIdentifier
            | S::BogusDoctype
            | S::InstructionOpen
            | S::InstructionTarget
            | S::AfterInstructionTarget
            | S::InstructionData
            | S::InstructionQuestionable => Place::UpToTagEnd,
            S::CharacterReference
            | S::NamedCharacterReference
            | S::NumericCharacterReference
            | S::HexadecimalReferenceStart
            | S::HexadecimalReference
            | S::DecimalReference
            | S::TextLess
            | S::TextEndTagOpen
            | S::TextEndTagName => {
                unreachable!("a reference and an end tag go back to a state that reads text")
            }
        }
    }
}
