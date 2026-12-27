//! What single scripts have beside what all have, as "Developing OpenType Fonts" for each of them and HarfBuzz have it.

use super::buffer::Buffer;
use super::normal::Mode;
use super::plan::Builder;
use super::{Font, Plan, arabic, hangul, hebrew, thai};
use unicode::character::Script;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shaper {
    Default,
    /// The letters of Arabic, and of the scripts that join as it does.
    Arabic(Script),
    Hebrew,
    Thai(Script),
    Hangul,
}

/// The tags that a script may have in a font, the newest first: "Script tags" of OpenType 1.9.1.
pub fn tags(script: Script) -> Vec<[u8; 4]> {
    let own = script.code().map(|c| c.to_ascii_lowercase());
    let new = |newer: &[u8; 3]| {
        let of = |last: u8| [newer[0], newer[1], newer[2], last];
        vec![of(b'3'), of(b'2'), own]
    };
    match &own {
        b"beng" => new(b"bng"),
        b"deva" => new(b"dev"),
        b"gujr" => new(b"gjr"),
        b"guru" => new(b"gur"),
        b"knda" => new(b"knd"),
        b"mlym" => new(b"mlm"),
        b"orya" => new(b"ory"),
        b"taml" => new(b"tml"),
        b"telu" => new(b"tel"),
        b"mymr" => vec![*b"mym3", *b"mym2", own],
        b"hira" => vec![*b"kana"],
        b"laoo" => vec![*b"lao "],
        b"yiii" => vec![*b"yi  "],
        b"nkoo" => vec![*b"nko "],
        b"vaii" => vec![*b"vai "],
        b"zyyy" | b"zinh" | b"zzzz" => vec![*b"DFLT"],
        _ => vec![own],
    }
}

/// Whether letters of the script go from the right.
pub fn is_from_right(script: Script) -> bool {
    matches!(
        script.code(),
        b"Arab"
            | b"Hebr"
            | b"Syrc"
            | b"Thaa"
            | b"Cprt"
            | b"Khar"
            | b"Phnx"
            | b"Nkoo"
            | b"Lydi"
            | b"Avst"
            | b"Armi"
            | b"Phli"
            | b"Prti"
            | b"Sarb"
            | b"Orkh"
            | b"Samr"
            | b"Mand"
            | b"Merc"
            | b"Mero"
            | b"Mani"
            | b"Mend"
            | b"Nbat"
            | b"Narb"
            | b"Palm"
            | b"Phlp"
            | b"Hatr"
            | b"Adlm"
            | b"Rohg"
            | b"Sogo"
            | b"Sogd"
            | b"Elym"
            | b"Chrs"
            | b"Yezi"
            | b"Ougr"
            | b"Gara"
            | b"Sidt"
    )
}

impl Shaper {
    /// `found`: the tag of the script in GSUB, if there is one.
    ///
    /// Residual. Not covered: the scripts whose syllables are put into another order, from Devanagari to Javanese, which are shaped as others
    /// are. The next diffs build: Indic, Khmer, Myanmar and the Universal Shaping Engine. Absence shows as: a vowel sign behind its letter
    /// that belongs before it.
    pub fn of(script: Script, found: Option<[u8; 4]>) -> Shaper {
        match script.code() {
            b"Arab" => Shaper::Arabic(script),
            b"Syrc" if found.is_some_and(|found| found != *b"DFLT") => Shaper::Arabic(script),
            b"Hebr" => Shaper::Hebrew,
            b"Thai" | b"Laoo" => Shaper::Thai(script),
            b"Hang" => Shaper::Hangul,
            _ => Shaper::Default,
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Shaper::Hangul => Mode::Never,
            _ => Mode::Composed,
        }
    }

    /// Whether marks take no room.
    pub fn has_wide_marks(self) -> bool {
        self == Shaper::Hangul
    }

    /// Whether marks and pairs have places where the font has none for them.
    pub fn is_helped(self) -> bool {
        !matches!(self, Shaper::Thai(_))
    }

    /// The script that GPOS has to be for, if it is to be done at all.
    pub fn gpos(self) -> Option<[u8; 4]> {
        (self == Shaper::Hebrew).then_some(*b"hebr")
    }

    pub fn wants(self, builder: &mut Builder<'_>) {
        match self {
            Shaper::Arabic(script) => arabic::wants(builder, script),
            Shaper::Hangul => {
                for tag in hangul::FEATURES {
                    builder.add(tag, 0, 1);
                }
            }
            _ => {}
        }
    }

    pub fn wants_not(self, builder: &mut Builder<'_>) {
        if self == Shaper::Hangul {
            // On for all but jamo: `hangul::masks`.
            builder.add(*b"calt", 0, 1);
        }
    }

    /// Changes the characters before glyphs are looked for.
    pub fn prepare(self, buffer: &mut Buffer, font: &Font<'_>, plan: &Plan) {
        match self {
            Shaper::Thai(script) => thai::prepare(buffer, font, script, plan),
            Shaper::Hangul => hangul::prepare(buffer, font),
            _ => {}
        }
    }

    /// Two characters that become one here alone.
    pub fn composed(self, first: u32, mark: u32, font: &Font<'_>) -> Option<u32> {
        match self {
            Shaper::Hebrew if !font.has_marks => hebrew::composed(first, mark),
            _ => None,
        }
    }

    /// Puts marks into another order than that of their classes.
    pub fn reorder(self, buffer: &mut Buffer, start: usize, end: usize) {
        match self {
            Shaper::Arabic(_) => arabic::reorder(buffer, start, end),
            Shaper::Hebrew => hebrew::reorder(buffer, start, end),
            _ => {}
        }
    }

    /// Says which glyphs a feature is for.
    pub fn masks(self, buffer: &mut Buffer, font: &Font<'_>, plan: &Plan) {
        match self {
            Shaper::Arabic(script) => arabic::masks(buffer, font, plan, script),
            Shaper::Hangul => hangul::masks(buffer, plan),
            _ => {}
        }
    }
}
