//! A visit's one table of the machine's fonts, in the zone: the instances' questions are answered from the list of its fonts
//! (font_list.rs) by its settings (matching.rs), and the bytes of a face are handed to an instance, whose sandbox is the one
//! place a font is decoded for a page. A file is taken as the list has it: once one has changed since or is gone, the fonts are no
//! longer the ones the table is named by, and from then on it answers that it is gone, on which an instance uses the engine's own.
//!
//! Named residual. Not covered: a font of colour glyphs, such as the system's emoji, which the engine cannot draw: it is left out
//! and counted, so that its characters show as missing and not as nothing. Next diff builds: its glyphs drawn, pictures decoded in a
//! sandbox and COLR's layers. Absence shows as: a box, or a text font's black sign, where Chrome draws an emoji.

use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use sha2::{Digest, Sha256};

use crate::font_list::{self, FontList, Stamp};
use crate::matching::Machine;
use crate::pattern::{Object, Value};
use crate::question::Question;
use crate::scanner::Scanner;
use crate::settings::{Settings, Surroundings};
use crate::{NO_FONTS, Refused};

/// font_platform.h's FONT_KEY_BYTES and FONT_REPLY_BYTES.
const KEY: usize = 64;
const REPLY: usize = 1 + KEY + 8 + 4 * 4;
/// A reply's first byte: no face, a face, and a table that is gone.
const NONE: u8 = 0;
const FACE: u8 = 1;
const GONE: u8 = 2;

/// The largest file handed over: twice macOS's Apple Color Emoji, the largest font a system comes with.
const FILE_MAX: u64 = 384 << 20;
/// The most files a table holds open, a part of the descriptors a process has by default (1,024). A page needs one more only
/// where it names hundreds of families, and has none for it.
const NAMED_MAX: usize = 256;

/// What the table was made of, for the visit's record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Made {
    /// The files under the font directories, those of them read now, and those that hold no font this reads.
    pub files: usize,
    pub read: usize,
    pub skipped: usize,
    /// The files whose fonts draw glyphs of colour outlines, which are left out. Named residual. Not covered: those of 'COLR', and an
    /// 'sbix' beside outlines. Next diff builds: 'COLR' in host/images's glyph.rs. Absence shows as: no emoji on a system whose only
    /// emoji font is one of 'COLR'.
    pub colored: usize,
    /// The fonts, a variable font's named instances each one, that the settings take.
    pub fonts: usize,
    /// What the settings state that is not read of them, with how often, and what was refused of them or of the files, with why.
    pub unread: Vec<(String, u32)>,
    pub refused: Vec<String>,
}

/// A file the table has named: open since then, so a font an upgrade replaces is read as it was.
struct Named {
    file: File,
    len: u64,
}

struct Asked {
    machine: Machine,
    /// Each file a font is in, as it was listed.
    stamps: HashMap<PathBuf, Stamp>,
    /// The key of each file answered with, None for one that is too large or one too many.
    keys: HashMap<PathBuf, Option<String>>,
    named: HashMap<String, Named>,
    gone: bool,
}

pub struct FontTable {
    name: String,
    pub made: Made,
    asked: Mutex<Asked>,
}

impl std::fmt::Debug for FontTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontTable({})", self.name)
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The first `len` bytes of `file`.
fn whole(file: &File, len: u64) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(len).expect("a font file is no larger than memory")];
    file.read_exact_at(&mut bytes, 0)?;
    Ok(bytes)
}

impl Asked {
    /// The key of the file at `path`, named on its first answer; None where the table names no more, and an error where the file is
    /// another than was listed.
    fn key(&mut self, path: &Path) -> Result<Option<String>, String> {
        if let Some(known) = self.keys.get(path) {
            return Ok(known.clone());
        }
        let changed = |why: &str| format!("{} {why}", path.display());
        let (file, stamp) = font_list::open(path).map_err(|e| changed(&e.to_string()))?;
        if stamp != self.stamps[path] {
            return Err(changed("changed since it was listed"));
        }
        let key = if stamp.len <= FILE_MAX && self.named.len() < NAMED_MAX {
            let bytes = whole(&file, stamp.len).map_err(|e| changed(&e.to_string()))?;
            let key = hex(&Sha256::digest(&bytes));
            let len = stamp.len;
            self.named.entry(key.clone()).or_insert(Named { file, len });
            Some(key)
        } else {
            None
        };
        self.keys.insert(path.to_owned(), key.clone());
        Ok(key)
    }

    /// The font the machine has for `question`, as FACE's reply states it; None where it has none.
    fn answer(&mut self, question: &Question<'_>) -> Result<Option<Vec<u8>>, String> {
        let font = match *question {
            Question::Family(name, style) => self.machine.family(name, style),
            Question::Character(c, locale) => self.machine.character(c, locale),
            Question::Unique(name) => self.machine.unique(name),
        };
        let Some(font) = font else {
            return Ok(None);
        };
        let style = self.machine.style(font);
        let of = &self.machine.fonts()[font];
        let path = of.first(Object::FILE).and_then(Value::as_str);
        let path = PathBuf::from(path.expect("a font has its file"));
        let index = of.first(Object::INDEX);
        let Some(&Value::Integer(index)) = index else {
            unreachable!("a font has its place in its file")
        };
        let Some(key) = self.key(&path)? else {
            return Ok(None);
        };
        let mut reply = vec![FACE];
        reply.extend_from_slice(key.as_bytes());
        reply.extend_from_slice(&self.named[&key].len.to_le_bytes());
        for v in [index, style.weight, style.width, style.slant] {
            reply.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(reply.len(), REPLY);
        Ok(Some(reply))
    }
}

impl FontTable {
    /// The machine's fonts as they are now, or why the visit has none of them. What is in each file is kept at `kept`.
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
        let mut hash = Sha256::new();
        hash.update(settings.hash);
        for f in &files {
            f.state(&mut hash);
        }
        let mut refused = std::mem::take(&mut settings.refused);
        refused.extend(trouble);
        let unread = std::mem::take(&mut settings.unread);
        // A file whose name is no text has no font here: a pattern names its file by one.
        let named = files.iter().filter(|f| f.path.to_str().is_some());
        let patterns = named.flat_map(|f| {
            let drawn = f.fonts.iter().filter(|font| !(font.color && font.outline));
            drawn.flat_map(|font| font.patterns(&f.path))
        });
        let machine = Machine::new(settings, patterns);
        if machine.fonts().is_empty() {
            return Err(match refused.first() {
                Some(why) => format!("{NO_FONTS}: {why}"),
                None => NO_FONTS.to_owned(),
            });
        }
        Ok(FontTable {
            name: hex(&hash.finalize()),
            made: Made {
                files: files.len(),
                read,
                skipped: files.iter().filter(|f| f.fonts.is_empty()).count(),
                colored: files
                    .iter()
                    .filter(|f| f.fonts.iter().any(|font| font.color && font.outline))
                    .count(),
                fonts: machine.fonts().len(),
                unread: unread.into_iter().collect(),
                refused,
            },
            asked: Mutex::new(Asked {
                machine,
                stamps: files.into_iter().map(|f| (f.path, f.stamp)).collect(),
                keys: HashMap::new(),
                named: HashMap::new(),
                gone: false,
            }),
        })
    }

    /// The hash of its fonts and settings, which the environment states.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked
            .lock()
            .expect("a panic ends the process, so no lock is poisoned")
    }

    /// The reply to an instance's question, in font_platform.c's form.
    pub fn ask(&self, question: &[u8]) -> Result<Vec<u8>, Refused> {
        let question = Question::of(question)?;
        let mut asked = self.asked();
        let mut reply = vec![NONE; REPLY];
        if !asked.gone {
            match asked.answer(&question) {
                Ok(Some(face)) => return Ok(face),
                Ok(None) => return Ok(reply),
                Err(why) => {
                    asked.gone = true;
                    apiclient_check::emit(&format!(
                        "@FONTTABLE {{\"name\":\"built-in\",\"why\":{why:?}}}\n"
                    ));
                }
            }
        }
        reply[0] = GONE;
        Ok(reply)
    }

    /// The bytes of the file an answer named `key`, whatever became of the table since.
    pub fn file(&self, key: &[u8]) -> Result<Vec<u8>, Refused> {
        let asked = self.asked();
        let named = std::str::from_utf8(key)
            .ok()
            .and_then(|k| asked.named.get(k))
            .ok_or(Refused("the key of a font file no answer named"))?;
        match whole(&named.file, named.len) {
            Ok(bytes) if hex(&Sha256::digest(&bytes)).as_bytes() == key => Ok(bytes),
            _ => Err(Refused(
                "the key of a font file that was written to since it was named",
            )),
        }
    }
}
