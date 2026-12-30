//! What a renderer asks of the machine's fonts, as Blink asks Skia's font manager for them (css-fonts-4 §5 Font Matching Algorithm),
//! and what it is given: which font, and its bytes, which are read in the renderer's sandbox alone. And how the zone has the font
//! process read what is in a file: it is given a number and a size, and asks for ranges.

use crate::field::{choice, record};
use crate::{Bytes, Field, Piece, Str, Wrong};

record! {
    /// How a face looks, of a question or an answer.
    #[derive(Copy, Hash)]
    pub struct Look {
        /// From 1 to 1000, with 400 for a regular one.
        pub weight: u32,
        /// `font-stretch` by its nine steps, with 5 for a normal one.
        pub width: u32,
        pub slant: Slant,
    }
}

choice! {
    #[derive(Copy, Hash)]
    pub enum Slant {
        Upright = 1,
        Italic = 2,
        Oblique = 3,
    }
}

choice! {
    #[derive(Hash)]
    pub enum Question {
        /// What the machine has by a family's name, or by one that its settings have in that one's place.
        Family { name: Str<{ Question::NAME }>, look: Look, } = 1,
        /// A font that has a character which no family of the text's has, for a text in this language, empty for one that says none, or
        /// `EMOJI`.
        Character { character: u32, language: Str<64>, } = 2,
        /// css-fonts-4 §4.3 `local()`: a face by its own full name or its PostScript name.
        Face { name: Str<{ Question::NAME }>, } = 3,
        /// What the browser has on this system for a generic family.
        Generic { kind: Generic, look: Look, } = 4,
    }
}

choice! {
    /// css-fonts-4 §2.1.3 `<generic-family>`.
    #[derive(Copy, Hash)]
    pub enum Generic {
        /// What a text has that names no family there is.
        Standard = 1,
        Serif = 2,
        SansSerif = 3,
        Monospace = 4,
        Cursive = 5,
        Fantasy = 6,
        Math = 7,
        SystemUi = 8,
    }
}

impl Question {
    /// Skia's `kMaxFontFamilyLength`.
    pub const NAME: usize = 2048;
    /// Blink's kColorEmojiLocale: the character is to have the glyph of an emoji.
    pub const EMOJI: &str = "und-Zsye";
}

record! {
    /// A font of the machine's.
    #[derive(Copy, Hash)]
    pub struct Font {
        pub file: File,
        /// The named instance of a variable font from 1 on, or 0 for the font as it is.
        pub instance: u32,
        pub look: Look,
    }
}

record! {
    /// Memory that comes beside the message, which nobody can write (apiclient_sandbox::read_only) where nothing else is said: so many bytes, and what stands for its
    /// handle where the system moves none beside the bytes.
    pub struct Shared {
        pub length: u32,
        pub handle: Bytes<8>,
    }
}

/// The host's number of a font file. To a renderer that is one font alone, taken out of its collection where it is in one. Each names
/// one that it was given.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct File(pub u32);

choice! {
    /// What the zone says to the font process.
    pub enum ToFontProcess {
        /// The next file, of so many bytes. The one before it is done with.
        File { file: File, size: u64, } = 1,
        /// The bytes that were asked for, none where the file cannot be read there.
        Range { file: File, bytes: Option<Bytes<{ ToFontProcess::RANGE }>>, } = 2,
    }
}

impl ToFontProcess {
    /// The most bytes of one range.
    pub const RANGE: usize = 60 * 1024;
}

choice! {
    /// What the font process says to the zone, which does not trust it.
    pub enum ToZone {
        /// It asks for so many bytes of the file from there on, at most `RANGE`, and goes on once it has them.
        Ask { file: File, at: u64, length: u32, } = 1,
        /// The next bytes of the record of what is in the file, and whether they are its last.
        Record { file: File, bytes: Bytes<{ ToFontProcess::RANGE }>, last: bool, } = 2,
    }
}

impl Field for File {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<File, Wrong> {
        u32::read(from).map(File)
    }
}
