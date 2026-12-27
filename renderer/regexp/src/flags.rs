//! ECMA-262 §22.2.4.1 RegExp and §22.2.3.3 RegExpInitialize: the flags.

use crate::error::{Reason, SyntaxError};
use renderer_base::Text;

/// A set of flags, a bit each.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Flags(u8);

/// The letters, in the order `RegExp.prototype.flags` gives them.
const LETTERS: [(u8, Flags); 8] = [
    (b'd', Flags::HAS_INDICES),
    (b'g', Flags::GLOBAL),
    (b'i', Flags::IGNORE_CASE),
    (b'm', Flags::MULTILINE),
    (b's', Flags::DOT_ALL),
    (b'u', Flags::UNICODE),
    (b'v', Flags::UNICODE_SETS),
    (b'y', Flags::STICKY),
];

impl Flags {
    pub const HAS_INDICES: Flags = Flags(1);
    pub const GLOBAL: Flags = Flags(2);
    pub const IGNORE_CASE: Flags = Flags(4);
    pub const MULTILINE: Flags = Flags(8);
    pub const DOT_ALL: Flags = Flags(16);
    pub const UNICODE: Flags = Flags(32);
    pub const UNICODE_SETS: Flags = Flags(64);
    pub const STICKY: Flags = Flags(128);

    pub const fn has(self, flags: Flags) -> bool {
        self.0 & flags.0 == flags.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn with(self, flags: Flags) -> Flags {
        Flags(self.0 | flags.0)
    }

    pub const fn without(self, flags: Flags) -> Flags {
        Flags(self.0 & !flags.0)
    }

    /// Whether a pattern is read in code points: `u` or `v`.
    pub const fn code_points(self) -> bool {
        self.0 & (Flags::UNICODE.0 | Flags::UNICODE_SETS.0) != 0
    }

    pub(crate) fn of_letter(unit: u16) -> Option<Flags> {
        LETTERS.iter().find(|l| u16::from(l.0) == unit).map(|l| l.1)
    }

    /// The flags `text` spells, each once and `u` not beside `v`. It reads no further than the first that is wrong, so at
    /// most nine units.
    pub fn read(text: &Text) -> Result<Flags, SyntaxError> {
        let mut flags = Flags::default();
        for (at, unit) in text.units().enumerate() {
            let both = Flags::UNICODE.with(Flags::UNICODE_SETS);
            match Flags::of_letter(unit).filter(|f| !flags.has(*f)) {
                Some(flag) if !flags.with(flag).has(both) => flags = flags.with(flag),
                _ => return Err(SyntaxError::new(at, Reason::Flags)),
            }
        }
        Ok(flags)
    }
}
