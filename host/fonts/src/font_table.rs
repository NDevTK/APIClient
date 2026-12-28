//! The host's one table of the machine's fonts: the renderers' questions are answered from the list of its fonts (font_list.rs) by its
//! settings (matching.rs), and the bytes of a file are handed to a renderer, whose sandbox is the one place a font is decoded for a
//! page. A file is taken as the list has it: one that has changed since or is gone answers no question.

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
/// The most files a table holds open, a part of the descriptors a process has by default (1,024). One more has the one closed that was asked
/// for longest ago, so that no page takes a font from another by how many it names, nor learns by that what another named.
const OPEN_MAX: usize = 256;

/// What the table was made of, for the session's record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Made {
    /// The files under the font directories, those of them read now, and those that hold no font this reads.
    pub files: usize,
    pub read: usize,
    pub skipped: usize,
    /// The fonts, a variable font's named instances each one, that the settings take.
    pub fonts: usize,
    /// What the settings state that is not read of them, with how often, and what was refused of them or of the files, with why.
    pub unread: Vec<(String, u32)>,
    pub refused: Vec<String>,
}

/// The files of the fonts that the table has named, each as it was listed. While one is open that an upgrade replaces, it is read as it was.
#[derive(Default)]
struct Files {
    all: Vec<Named>,
    /// How often one was asked for.
    asked: u64,
}

struct Named {
    path: PathBuf,
    stamp: Stamp,
    file: Option<FontFile>,
    /// When it was asked for last.
    asked: u64,
}

impl Files {
    /// The number of one more, unless it is gone or has changed since it was listed.
    fn adds(&mut self, path: &Path, stamp: Stamp) -> Option<usize> {
        self.all.push(Named {
            path: path.to_owned(),
            stamp,
            file: None,
            asked: 0,
        });
        let number = self.all.len() - 1;
        if self.of(number).is_none() {
            self.all.pop();
            return None;
        }
        Some(number)
    }

    /// The file of this number, open, unless it is gone or has changed since it was closed.
    fn of(&mut self, number: usize) -> Option<&FontFile> {
        self.asked += 1;
        self.all[number].asked = self.asked;
        if self.all[number].file.is_none() {
            let open = self.all.iter_mut().filter(|of| of.file.is_some());
            let open = Vec::from_iter(open);
            if open.len() >= OPEN_MAX {
                let last = open.into_iter().min_by_key(|of| of.asked);
                last.expect("there are some").file = None;
            }
            let of = &mut self.all[number];
            let file = FontFile::open(&of.path).ok();
            of.file = file.filter(|file| file.stamp == of.stamp);
        }
        self.all[number].file.as_ref()
    }
}

pub struct FontTable {
    pub made: Made,
    machine: Machine,
    /// Each file that has fonts, as it was listed.
    files: HashMap<PathBuf, (Stamp, Vec<FontFace>)>,
    /// The number of each font answered with, by its file and its place there, which is its place in `named`. None for one that is too large, or
    /// whose file is gone or has changed.
    numbers: HashMap<(PathBuf, u16), Option<File>>,
    /// As many as the machine has fonts at the most, and the files of these.
    named: Vec<FontFace>,
    open: Files,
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
        let faces = named.flat_map(|f| f.fonts.iter().map(|font| (f.path.as_path(), font)));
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
            open: Files::default(),
        })
    }

    /// The number of the font at this place of the file at `path`.
    fn number(&mut self, path: &Path, place: u16) -> Option<File> {
        let key = (path.to_owned(), place);
        if let Some(known) = self.numbers.get(&key) {
            return *known;
        }
        let (stamp, faces) = &self.files[path];
        let face = faces.iter().find(|face| face.place == place);
        let face = face.expect("a file has the fonts that were read of it");
        let size: u64 = face.tables.iter().map(|t| u64::from(t.length)).sum();
        let (face, stamp) = (face.clone(), *stamp);
        let number = match size <= FONT_MAX {
            true => self.open.adds(path, stamp),
            false => None,
        };
        let number = number.map(|number| {
            debug_assert_eq!(number, self.named.len(), "each has its file");
            self.named.push(face);
            File(number as u32)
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
    pub fn file(&mut self, file: File) -> Option<Vec<u8>> {
        let number = file.0 as usize;
        let (face, file) = (&self.named[number], self.open.of(number)?);
        face.alone(file.stamp.size(), |at, b| file.read(at, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page may name as many as there are, and takes none from the next.
    #[test]
    fn each_font_has_its_file_however_many_were_named() {
        let at = std::env::temp_dir().join(format!("fonts-{}", std::process::id()));
        std::fs::create_dir_all(&at).expect("a directory of the test's");
        let count = OPEN_MAX * 2 + 1;
        let paths = Vec::from_iter((0..count).map(|of| at.join(of.to_string())));
        let mut files = Files::default();
        for path in &paths {
            std::fs::write(path, path.to_str().expect("a text")).expect("it is ours");
            let stamp = FontFile::open(path).expect("just written").stamp;
            assert!(files.adds(path, stamp).is_some(), "{path:?}");
        }
        for (number, path) in paths.iter().enumerate() {
            let own = path.to_str().expect("a text").as_bytes();
            let mut read = vec![0; own.len()];
            let file = files.of(number).expect("it is as it was");
            assert!(file.read(0, &mut read) && read == own);
        }
        assert_eq!(
            files.all.iter().filter(|of| of.file.is_some()).count(),
            OPEN_MAX
        );
        // The first is closed by now, and is another than it was.
        std::fs::write(&paths[0], "more than that").expect("it is ours");
        assert!(files.of(0).is_none());
        std::fs::remove_dir_all(&at).expect("it is ours");
    }
}
