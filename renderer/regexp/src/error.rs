//! The early errors of a pattern, and what a page reads of them.

use renderer_base::Text;

/// Why a pattern or its flags are refused.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reason {
    /// An unknown or a doubled flag, or `u` beside `v`; the only reason that is about the flags.
    Flags,
    UnterminatedGroup,
    UnmatchedParenthesis,
    NothingToRepeat,
    LoneBracket,
    IncompleteQuantifier,
    QuantifierOrder,
    /// A quantifier behind a look that takes none.
    Quantifier,
    Group,
    EmptyModifiers,
    RepeatedModifier,
    ModifierDashes,
    GroupName,
    DuplicateGroupName,
    /// `\k` without a name behind it.
    NamedReference,
    /// `\k<name>` where no group has the name.
    UnknownGroupName,
    EscapeAtEnd,
    Escape,
    DecimalEscape,
    UnicodeEscape,
    Property,
    ClassProperty,
    UnterminatedClass,
    /// A range one of whose ends is no single character.
    ClassRange,
    ClassOrder,
    ClassCharacter,
    ClassOperation,
    /// A negated class one of whose members may be a string of several characters.
    NegatedStrings,
}

impl Reason {
    /// Chrome 159.0.8154.112's words for it, measured by constructing a pattern of each; the standard states none.
    pub fn words(self) -> &'static str {
        match self {
            Reason::Flags => "Invalid flags",
            Reason::UnterminatedGroup => "Unterminated group",
            Reason::UnmatchedParenthesis => "Unmatched ')'",
            Reason::NothingToRepeat => "Nothing to repeat",
            Reason::LoneBracket => "Lone quantifier brackets",
            Reason::IncompleteQuantifier => "Incomplete quantifier",
            Reason::QuantifierOrder => "numbers out of order in {} quantifier",
            Reason::Quantifier => "Invalid quantifier",
            Reason::Group => "Invalid group",
            Reason::EmptyModifiers => "Invalid flag group",
            Reason::RepeatedModifier => "Repeated flag in flag group",
            Reason::ModifierDashes => "Multiple dashes in flag group",
            Reason::GroupName => "Invalid capture group name",
            Reason::DuplicateGroupName => "Duplicate capture group name",
            Reason::NamedReference => "Invalid named reference",
            Reason::UnknownGroupName => "Invalid named capture referenced",
            Reason::EscapeAtEnd => "\\ at end of pattern",
            Reason::Escape => "Invalid escape",
            Reason::DecimalEscape => "Invalid decimal escape",
            Reason::UnicodeEscape => "Invalid Unicode escape",
            Reason::Property => "Invalid property name",
            Reason::ClassProperty => "Invalid property name in character class",
            Reason::UnterminatedClass => "Unterminated character class",
            Reason::ClassRange => "Invalid character class",
            Reason::ClassOrder => "Range out of order in character class",
            Reason::ClassCharacter => "Invalid character in character class",
            Reason::ClassOperation => "Invalid set operation in character class",
            Reason::NegatedStrings => "Negated character class may contain strings",
        }
    }
}

/// Where a pattern stops being one, and why.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyntaxError {
    /// The unit it was found at, in the flags for [`Reason::Flags`] and in the pattern for every other.
    pub at: usize,
    pub reason: Reason,
}

impl SyntaxError {
    pub(crate) fn new(at: usize, reason: Reason) -> SyntaxError {
        SyntaxError { at, reason }
    }

    /// The message of the error `new RegExp(pattern, flags)` throws, as Chrome 159.0.8154.112 words it.
    pub fn message(&self, pattern: &Text, flags: &Text) -> Text {
        let mut units: Vec<u16> = Vec::new();
        let mut say = |text: &str| units.extend(text.encode_utf16());
        if self.reason == Reason::Flags {
            say("Invalid flags supplied to RegExp constructor '");
            units.extend(flags.units());
            units.push(u16::from(b'\''));
        } else {
            say("Invalid regular expression: /");
            units.extend(pattern.units());
            units.push(u16::from(b'/'));
            units.extend(flags.units());
            units.extend(": ".encode_utf16());
            units.extend(self.reason.words().encode_utf16());
        }
        Text::from_units(&units)
    }
}
