//! The host's one table of the machine's fonts: the renderers' questions are answered from the list of its fonts (font_list.rs) by its
//! settings (matching.rs), and the bytes of a file are handed to a renderer, whose sandbox is the one place a font is decoded for a
//! page. A file is taken as the list has it: one that has changed since or is gone answers no question.
//!
//! Named residual. Not covered: a font of colour glyphs, such as the system's emoji, which the renderer cannot draw: it is left out
//! and counted, so that its characters show as missing and not as nothing. Next diff builds: its glyphs drawn, pictures decoded in a
//! sandbox and COLR's layers. Absence shows as: a box, or a text font's black sign, where Chrome draws an emoji.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use apiclient_messages::fonts::{File, Font, Look, Question, Slant};

use crate::face::FontFace;
use crate::font_file::{FontFile, Stamp};
use crate::font_list::{self, FontList};
use crate::matching::Machine;
use crate::scanner::Scanner;
use crate::settings::{Settings, Surroundings};
use crate::style::Style;
use crate::{NO_FONTS, Refused};

/// The largest font handed over: twice macOS's Apple Color Emoji, the largest one a system comes with.
const FONT_MAX: u64 = 384 << 20;
/// The most files a table holds open, a part of the descriptors a process has by default (1,024). A page needs one more only
/// where it names hundreds of families, and has none for it.
const NAMED_MAX: usize = 256;

/// What the table was made of, for the session's record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Made {
    /// The files under the font directories, those of them read now, and those that hold no font this reads.
    pub files: usize,
    pub read: usize,
    pub skipped: usize,
    /// The files whose fonts draw coloured glyphs beside their outlines, which are left out (this file's residual).
    pub colored: usize,
    /// The fonts, a variable font's named instances each one, that the settings take.
    pub fonts: usize,
    /// What the settings state that is not read of them, with how often, and what was refused of them or of the files, with why.
    pub unread: Vec<(String, u32)>,
    pub refused: Vec<String>,
}

/// A font the table has named, and its file, open since then: one that an upgrade replaces is read as it was.
struct Named {
    file: FontFile,
    face: FontFace,
}

pub struct FontTable {
    pub made: Made,
    machine: Machine,
    /// Each file that has fonts, as it was listed.
    files: HashMap<PathBuf, (Stamp, Vec<FontFace>)>,
    /// The number of each font answered with, by its file and its place there, which is its place in `named`. None for one whose file
    /// has changed, that is too large or is one too many.
    numbers: HashMap<(PathBuf, u16), Option<File>>,
    named: Vec<Named>,
}

/// SkFontStyle of a question, whose look the renderer states.
fn style_of(look: Look) -> Option<Style> {
    let is_one = (1..=1000).contains(&look.weight) && (1..=9).contains(&look.width);
    is_one.then_some(Style {
        weight: look.weight as i32,
        width: look.width as i32,
        slant: match look.slant {
            Slant::Upright => 0,
            Slant::Italic => 1,
            Slant::Oblique => 2,
        },
    })
}

fn look_of(style: Style) -> Look {
    Look {
        weight: style.weight as u32,
        width: style.width as u32,
        slant: match style.slant {
            1 => Slant::Italic,
            2 => Slant::Oblique,
            _ => Slant::Upright,
        },
    }
}

impl FontTable {
    /// The machine's fonts as they are now, or why there are none. What is in each file is kept at `kept`.
    pub fn of_the_machine(kept: Option<&Path>) -> Result<FontTable, String> {
        let around = Surroundings::of_the_process();
        FontTable::of(&around, kept, &mut Scanner::of_this_program())
    }

    /// The table of the fonts `around` leads to, read by `scanner`.
    pub fn of(
        around: &Surroundings,
        kept: Option<&Path>,
        scanner: &mut Scanner,
    ) -> Result<FontTable, String> {
        let mut settings = Settings::read(around);
        let FontList {
            files,
            read,
            trouble,
        } = font_list::list(&settings, kept, scanner);
        let mut refused = std::mem::take(&mut settings.refused);
        refused.extend(trouble);
        let unread = std::mem::take(&mut settings.unread);
        // A file whose name is no text has no font here: a pattern names its file by one.
        let named = files.iter().filter(|f| f.path.to_str().is_some());
        let faces = named.flat_map(|f| {
            let drawn = f.fonts.iter().filter(|font| !(font.color && font.outline));
            drawn.map(|font| (f.path.as_path(), font))
        });
        let machine = Machine::new(settings, faces);
        if machine.count() == 0 {
            return Err(match refused.first() {
                Some(why) => format!("{NO_FONTS}: {why}"),
                None => NO_FONTS.to_owned(),
            });
        }
        Ok(FontTable {
            made: Made {
                files: files.len(),
                read,
                skipped: files.iter().filter(|f| f.fonts.is_empty()).count(),
                colored: files
                    .iter()
                    .filter(|f| f.fonts.iter().any(|font| font.color && font.outline))
                    .count(),
                fonts: machine.count(),
                unread: unread.into_iter().collect(),
                refused,
            },
            machine,
            files: files
                .into_iter()
                .map(|f| (f.path, (f.stamp, f.fonts)))
                .collect(),
            numbers: HashMap::new(),
            named: Vec::new(),
        })
    }

    /// The number of the font at this place of the file at `path`, which stays open from its first answer on.
    fn number(&mut self, path: &Path, place: u16) -> Option<File> {
        let key = (path.to_owned(), place);
        if let Some(known) = self.numbers.get(&key) {
            return *known;
        }
        let (stamp, faces) = &self.files[path];
        let face = faces.iter().find(|face| face.place == place);
        let face = face.expect("a file has the fonts that were read of it");
        let size: u64 = face.tables.iter().map(|t| u64::from(t.length)).sum();
        let has_room = size <= FONT_MAX && self.named.len() < NAMED_MAX;
        let file = has_room.then(|| FontFile::open(path).ok()).flatten();
        let file = file.filter(|file| file.stamp == *stamp);
        let number = file.map(|file| {
            let face = face.clone();
            self.named.push(Named { file, face });
            File(self.named.len() as u32 - 1)
        });
        self.numbers.insert(key, number);
        number
    }

    /// The font the machine has for a question, none where it has none.
    pub fn ask(&mut self, question: &Question) -> Result<Option<Font>, Refused> {
        let font = match question {
            Question::Family { name, look } => {
                let style = style_of(*look).ok_or(Refused("a font of a look that is none"))?;
                self.machine.family(name, style)
            }
            Question::Character {
                character,
                language,
            } => self.machine.character(*character, language),
            Question::Face { name } => self.machine.unique(name),
            Question::Generic { kind, look } => {
                let style = style_of(*look).ok_or(Refused("a font of a look that is none"))?;
                self.machine.generic(*kind, style)
            }
        };
        let Some(font) = font else {
            return Ok(None);
        };
        let look = look_of(self.machine.style(font));
        let (path, place, instance) = self.machine.at(font);
        let path = path.to_owned();
        let file = self.number(&path, place);
        Ok(file.map(|file| Font {
            file,
            instance,
            look,
        }))
    }

    /// The bytes of a font that an answer named, without the others of its collection. None where they cannot be read any more: its
    /// file was changed in its place since it was named.
    ///
    /// Residual. Not covered: a font's outlines apart from what a text is measured by, so a renderer that only solves is given both. The
    /// next diff builds: two parts of a font, of which painting asks for the second. Absence shows as: a renderer that holds 55 MB for a
    /// Chinese page on macOS, whose PingFang has outlines of that size.
    pub fn file(&self, file: File) -> Option<Vec<u8>> {
        let Named { file, face } = &self.named[file.0 as usize];
        face.alone(file.stamp.size(), |at, b| file.read(at, b))
    }
}
