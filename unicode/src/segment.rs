//! UAX #29 Unicode Text Segmentation: where the characters, the words and the sentences of a text end, with ICU's own changes to the
//! standard's classes as Chromium 159 carries them.

use crate::{Runs, names};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Grapheme,
    Word,
    Sentence,
}

/// Declares the classes of an algorithm in the order of tables.bin.
macro_rules! classes {
    ($module:ident, $table:ident: $($name:ident)*) => {
        mod $module {
            use super::*;

            #[derive(Clone, Copy, PartialEq, Eq, Debug)]
            #[repr(u8)]
            pub enum Class { $($name),* }

            const ALL: &[Class] = &[$(Class::$name),*];

            pub fn class(code_point: u32) -> Class {
                static RUNS: OnceLock<Runs> = OnceLock::new();
                let runs = RUNS.get_or_init(|| Runs::of(names::$table));
                of(runs.class(code_point))
            }

            pub fn of(number: u8) -> Class {
                ALL[usize::from(number)]
            }
        }
    };
}

// Mark: an Extend that is no InCB=Extend.
classes!(grapheme, GRAPHEMES: Other CR LF Control Extend Joiner RI Prepend SpacingMark L V T LV Lvt Pictographic Consonant Linker Mark);
// Ideograph: a letter of Han or Hiragana, whose words are in a dictionary, as those of Katakana and of Complex are; Iteration: a mark
// of Han that repeats or changes one; Sign: an ideograph of another script, a word by itself.
classes!(word, WORDS: Other CR LF Newline Extend Joiner Format RI WSegSpace ALetter HebrewLetter Numeric ExtendNumLet SingleQuote DoubleQuote
    MidNumLet MidLetter MidNum Katakana Ideograph Complex Pictographic PictographicLetter Iteration Sign Hangul);
classes!(sentence, SENTENCES: Other CR LF Sep Extend Format Sp Lower Upper OLetter Numeric ATerm SContinue STerm Close);

/// What a word asks a dictionary for, which is not built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dictionary;

/// One segment while its characters go by.
///
/// `last` is the class of the last character that a rule looks at, `raw` that of the very last, and `flags` what the algorithm keeps
/// beside them. `held` is where the segment ends if what is to come does not hold it together, and `before` the class that stands in
/// front of that place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Segment {
    kind: Kind,
    /// Whether a sentence ends at a Greek question mark.
    is_greek: bool,
    units: u32,
    held: Option<u32>,
    last: u8,
    raw: u8,
    before: u8,
    flags: u8,
}

// The flags of a character.
/// A consonant with marks behind it and a linker among them: rule GB9c.
const LINKED: u8 = 1;
/// A consonant with nothing but such marks behind it.
const CONSONANT: u8 = 2;
/// A picture with nothing but marks behind it: rule GB11.
const PICTURE: u8 = 4;
/// An odd number of regional indicators: rules GB12 and GB13, and WB15 and WB16.
const FLAG: u8 = 8;

// Those of a word.
/// It has a letter or a number.
const WORDLIKE: u8 = 1;
/// It has a connector.
const CONNECTED: u8 = 2;

// Those of a sentence.
/// The letter before a full stop is of a case: rule SB7.
const CASED: u8 = 1;
/// Behind the terminator and what closes it are spaces: rules SB9 and SB10.
const SPACED: u8 = 2;
/// Something closes it.
const CLOSED: u8 = 4;

impl Segment {
    pub fn new(kind: Kind, is_greek: bool) -> Segment {
        Segment {
            kind,
            is_greek,
            units: 0,
            held: None,
            last: 0,
            raw: 0,
            before: 0,
            flags: 0,
        }
    }

    /// All but the kind and the language, for one who keeps it as numbers.
    pub fn save(self) -> [u32; 3] {
        let of = [self.last, self.raw, self.before, self.flags];
        [
            self.units,
            self.held.map_or(0, |at| at + 1),
            u32::from_le_bytes(of),
        ]
    }

    pub fn restore(self, [units, held, of]: [u32; 3]) -> Segment {
        let [last, raw, before, flags] = of.to_le_bytes();
        Segment {
            units,
            held: held.checked_sub(1),
            last,
            raw,
            before,
            flags,
            ..self
        }
    }

    /// Whether a word has a letter or a number in it, or several connectors.
    pub fn is_wordlike(&self) -> bool {
        self.kind == Kind::Word && self.flags & WORDLIKE != 0
    }

    /// How many units have gone by.
    pub fn units(&self) -> u32 {
        self.units
    }

    /// How many units it has where the text ends here.
    pub fn end(&self) -> u32 {
        self.held.unwrap_or(self.units)
    }

    /// The next character: how many units the segment has if it ends before this one, or before one gone by.
    pub fn push(&mut self, code_point: u32) -> Result<Option<u32>, Dictionary> {
        let ends = self.units > 0
            && match self.kind {
                Kind::Grapheme => self.ends_character(grapheme::class(code_point)),
                Kind::Word => self.ends_word(word_class(code_point))?,
                Kind::Sentence => self.ends_sentence(self.sentence_class(code_point)),
            };
        if ends {
            return Ok(Some(self.end()));
        }
        match self.kind {
            Kind::Grapheme => self.go_by_character(grapheme::class(code_point)),
            Kind::Word => self.go_by_word(word_class(code_point)),
            Kind::Sentence => self.go_by_sentence(self.sentence_class(code_point)),
        }
        self.units += if code_point > 0xFFFF { 2 } else { 1 };
        Ok(None)
    }

    fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }

    fn set(&mut self, flag: u8, to: bool) {
        self.flags = if to {
            self.flags | flag
        } else {
            self.flags & !flag
        };
    }

    /// §3.1.1 Grapheme Cluster Boundary Rules.
    fn ends_character(&self, next: grapheme::Class) -> bool {
        use grapheme::Class::*;
        let holds = match (grapheme::of(self.last), next) {
            (CR, LF) => true,
            (CR | LF | Control, _) | (_, CR | LF | Control) => false,
            (L, L | V | LV | Lvt) | (LV | V, V | T) | (Lvt | T, T) => true,
            (_, Extend | Linker | Mark | Joiner | SpacingMark) | (Prepend, _) => true,
            (_, Consonant) if self.has(LINKED) => true,
            (Joiner, Pictographic) if self.has(PICTURE) => true,
            (RI, RI) => self.has(FLAG),
            _ => false,
        };
        !holds
    }

    fn go_by_character(&mut self, next: grapheme::Class) {
        use grapheme::Class::*;
        let is_joined = self.has(CONSONANT) && matches!(next, Extend | Linker | Joiner);
        self.set(LINKED, is_joined && (self.has(LINKED) || next == Linker));
        self.set(CONSONANT, is_joined || next == Consonant);
        let is_marked = self.has(PICTURE)
            && matches!(next, Extend | Linker | Mark | Joiner)
            && grapheme::of(self.last) != Joiner;
        self.set(PICTURE, is_marked || next == Pictographic);
        self.set(FLAG, next == RI && !self.has(FLAG));
        self.last = next as u8;
    }

    /// §4.1.1 Word Boundary Rules.
    fn ends_word(&self, next: word::Class) -> Result<bool, Dictionary> {
        use word::Class::*;
        let is_letter = |of| matches!(of, ALetter | HebrewLetter | Complex | PictographicLetter);
        let (last, raw) = (word::of(self.last), word::of(self.raw));
        if raw == CR && next == LF {
            return Ok(false);
        }
        if matches!(raw, CR | LF | Newline) || matches!(next, CR | LF | Newline) {
            return Ok(true);
        }
        if matches!(next, Extend | Format | Joiner) {
            return Ok(false);
        }
        let is_picture = matches!(next, Pictographic | PictographicLetter);
        if self.held.is_none() && raw == Joiner && is_picture {
            return Ok(false);
        }
        if self.before != 0 {
            let before = word::of(self.before);
            let holds = match last {
                SingleQuote | MidNumLet if is_letter(before) => is_letter(next),
                MidLetter => is_letter(next),
                DoubleQuote => next == HebrewLetter,
                _ => next == Numeric,
            };
            return Ok(!holds);
        }
        let is_kana = |of| matches!(of, Ideograph | Iteration | Katakana);
        if is_kana(last) && is_kana(next) || last == Complex && next == Complex {
            return Err(Dictionary);
        }
        let is_quote = matches!(next, SingleQuote | MidNumLet);
        let holds = match last {
            WSegSpace | Hangul => raw == last && next == last,
            HebrewLetter if next == DoubleQuote => true,
            _ if is_letter(last) => {
                is_letter(next) || matches!(next, Numeric | ExtendNumLet | MidLetter) || is_quote
            }
            Numeric => {
                is_letter(next) || matches!(next, Numeric | ExtendNumLet | MidNum) || is_quote
            }
            Katakana => next == ExtendNumLet,
            ExtendNumLet => is_letter(next) || matches!(next, Numeric | Katakana | ExtendNumLet),
            RI => next == RI && self.has(FLAG),
            _ => false,
        };
        Ok(!holds)
    }

    fn go_by_word(&mut self, next: word::Class) {
        use word::Class::*;
        self.raw = next as u8;
        let last = word::of(self.last);
        if self.units > 0 && matches!(next, Extend | Format | Joiner) {
            // To ICU what ends so is no word, nor what ends in a picture behind a joiner.
            let is_kept = match last {
                Hangul | ExtendNumLet => false,
                SingleQuote => self.held.is_some(),
                _ => true,
            };
            self.set(WORDLIKE, self.has(WORDLIKE) && is_kept);
            return;
        }
        self.before = 0;
        self.held = None;
        // Rules WB6, WB7b and WB12: what stands in the middle belongs to the word only where the same goes on behind it.
        if self.units > 0
            && matches!(
                next,
                SingleQuote | DoubleQuote | MidNumLet | MidLetter | MidNum
            )
        {
            self.before = self.last;
            // Rule WB7a.
            let is_kept = last == HebrewLetter && next == SingleQuote;
            self.held = (!is_kept).then_some(self.units);
        }
        if next == ExtendNumLet {
            let is_second = self.has(CONNECTED);
            self.set(WORDLIKE, is_second || self.has(WORDLIKE));
            self.set(CONNECTED, true);
        }
        if matches!(
            next,
            ALetter
                | HebrewLetter
                | Numeric
                | Katakana
                | Ideograph
                | Sign
                | Complex
                | PictographicLetter
                | Hangul
        ) {
            self.set(WORDLIKE, true);
        }
        if next == Pictographic {
            self.set(WORDLIKE, false);
        }
        self.set(FLAG, next == RI && !self.has(FLAG));
        self.last = next as u8;
    }

    fn sentence_class(&self, code_point: u32) -> sentence::Class {
        match code_point {
            0x3B | 0x37E if self.is_greek => sentence::Class::STerm,
            _ => sentence::class(code_point),
        }
    }

    /// §5.1 Sentence Boundary Rules.
    fn ends_sentence(&self, next: sentence::Class) -> bool {
        use sentence::Class::*;
        let last = sentence::of(self.last);
        if sentence::of(self.raw) == CR && next == LF {
            return false;
        }
        if matches!(sentence::of(self.raw), CR | LF | Sep) {
            return true;
        }
        if matches!(next, Extend | Format) {
            return false;
        }
        // Rule SB8: a small letter to come holds what ends in a full stop, unless another sentence begins before it.
        if self.held.is_some() {
            return matches!(next, OLetter | Upper | Sep | CR | LF | STerm | ATerm);
        }
        if !matches!(last, ATerm | STerm) {
            return false;
        }
        let is_bare = !self.has(CLOSED | SPACED);
        match next {
            Numeric | Lower if last == ATerm && is_bare => false,
            Upper if last == ATerm && is_bare && self.has(CASED) => false,
            SContinue | STerm | ATerm => false,
            Close => self.has(SPACED) && last == STerm,
            Sp | Sep | CR | LF => false,
            Lower => last == STerm,
            OLetter | Upper => true,
            _ => last == STerm,
        }
    }

    fn go_by_sentence(&mut self, next: sentence::Class) {
        use sentence::Class::*;
        self.raw = next as u8;
        if self.units > 0 && matches!(next, Extend | Format) {
            return;
        }
        let last = sentence::of(self.last);
        if self.held.is_some() {
            if next == Lower {
                self.held = None;
                self.last = next as u8;
                self.flags = 0;
            }
            return;
        }
        if matches!(last, ATerm | STerm) {
            match next {
                Close if !self.has(SPACED) => return self.set(CLOSED, true),
                Sp => return self.set(SPACED, true),
                ATerm | STerm | SContinue | Lower | Sep | CR | LF => {}
                Numeric | Upper if last == ATerm && !self.has(CLOSED | SPACED) => {}
                _ if last == ATerm => {
                    self.held = Some(self.units);
                    return;
                }
                _ => {}
            }
        }
        self.flags = if next == ATerm && matches!(last, Upper | Lower) {
            CASED
        } else {
            0
        };
        self.last = next as u8;
    }
}

/// ICU's words: a full stop and a colon hold no letters together, and the syllables of Hangul stand together with nothing else.
fn word_class(code_point: u32) -> word::Class {
    match code_point {
        0xAC00..=0xD7A3 => word::Class::Hangul,
        0x2E | 0xFF0E => word::Class::MidNum,
        0x3A | 0xFE55 | 0xFF1A => word::Class::Other,
        _ => word::class(code_point),
    }
}
