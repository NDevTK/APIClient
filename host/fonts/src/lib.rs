//! The fonts of the machine a visit runs on, asked by the visit's engine instances (engine/host/browser/core/fonts/
//! font_platform.h). A visit has one table: the person's instance and its solvers ask the same one, and it is named by the hash
//! of its fonts and their configuration, which a recipe and a park state (environment.rs's `font-table`).
//!
//! The zone finds a font and reads its file; it never decodes one. An engine instance is untrusted, so a question is input, and
//! an instance reads only files the table has named in an answer, which is what any page can tell of the machine's fonts.
//!
//! Named residual. Not covered: Windows and macOS, whose instances use the engine's own fonts. Next diff builds: DirectWrite's
//! system collection and CoreText's behind `Machine`. Absence shows as: Segoe UI drawn in DejaVu Sans on Windows.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use sha2::{Digest, Sha256};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod machine;
#[cfg(not(target_os = "linux"))]
#[path = "none.rs"]
mod machine;

use machine::Machine;

/// SkFontStyle: a CSS weight of 1 to 1000, a width of 1 to 9 and a slant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Style {
    weight: i32,
    width: i32,
    slant: i32,
}

/// A face the machine has: the file, the face's place in it (fontconfig's FC_INDEX) and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    file: PathBuf,
    index: u32,
    style: Style,
}

enum Question<'a> {
    /// SkFontMgr::matchFamilyStyle.
    Family(&'a str, Style),
    /// gfx::GetFallbackFontForChar.
    Character(u32, &'a str),
    /// The font service's MatchFontByPostscriptNameOrFullFontName.
    Unique(&'a str),
}

/// A question or a key no engine this codebase built sends.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed(pub &'static str);

/// The longest name a question holds: Skia's kMaxFontFamilyLength.
const NAME_MAX: usize = 2048;
/// font_platform.c's question: five words, then the name.
const QUESTION_HEAD: usize = 20;
/// font_platform.h's FONT_KEY_BYTES and FONT_REPLY_BYTES.
const KEY: usize = 64;
const REPLY: usize = 1 + KEY + 8 + 4 * 4;

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

impl Question<'_> {
    fn of(b: &[u8]) -> Result<Question<'_>, Malformed> {
        if b.len() < QUESTION_HEAD || b.len() > QUESTION_HEAD + NAME_MAX {
            return Err(Malformed("a font question of no question's length"));
        }
        let name = std::str::from_utf8(&b[QUESTION_HEAD..])
            .map_err(|_| Malformed("a font question whose name is not UTF-8"))?;
        if name.contains('\0') {
            return Err(Malformed("a font question whose name holds a NUL"));
        }
        let style = Style {
            weight: word(b, 4) as i32,
            width: word(b, 8) as i32,
            slant: word(b, 12) as i32,
        };
        if !(1..=1000).contains(&style.weight)
            || !(1..=9).contains(&style.width)
            || !(0..=2).contains(&style.slant)
        {
            return Err(Malformed("a font question of a style that is none"));
        }
        match word(b, 0) {
            0 => Ok(Question::Family(name, style)),
            1 if word(b, 16) <= 0x10_FFFF => Ok(Question::Character(word(b, 16), name)),
            2 => Ok(Question::Unique(name)),
            _ => Err(Malformed("a font question of no kind")),
        }
    }
}

/// A file the table has named: open since then, so a font an upgrade replaces is read as it was.
struct Named {
    file: File,
    len: u64,
}

struct Asked {
    machine: Machine,
    /// The key of each file asked about, None for one that cannot be read.
    keys: HashMap<PathBuf, Option<String>>,
    named: HashMap<String, Named>,
}

pub struct FontTable {
    name: String,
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

fn whole(file: &File) -> std::io::Result<Vec<u8>> {
    use std::io::{Seek, SeekFrom};

    let mut f = file;
    let mut bytes = Vec::new();
    f.seek(SeekFrom::Start(0))?;
    f.read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Asked {
    /// The key of the file at `path`, opened and named on its first answer.
    fn key(&mut self, path: &Path) -> Option<String> {
        if let Some(known) = self.keys.get(path) {
            return known.clone();
        }
        let key = File::open(path).ok().and_then(|file| {
            let bytes = whole(&file).ok()?;
            let key = hex(&Sha256::digest(&bytes));
            let len = bytes.len() as u64;
            if len == 0 {
                return None;
            }
            self.named.entry(key.clone()).or_insert(Named { file, len });
            Some(key)
        });
        self.keys.insert(path.to_path_buf(), key.clone());
        key
    }
}

impl FontTable {
    /// The machine's fonts as they are now, None where this OS has no backend or the machine has no fonts.
    pub fn of_the_machine() -> Option<FontTable> {
        let machine = Machine::open()?;
        let mut hash = Sha256::new();

        machine.state(&mut |part| {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        });
        Some(FontTable {
            name: hex(&hash.finalize()),
            asked: Mutex::new(Asked {
                machine,
                keys: HashMap::new(),
                named: HashMap::new(),
            }),
        })
    }

    /// The hash of its fonts and configuration, which the environment states.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked
            .lock()
            .expect("a panic ends the process, so no lock is poisoned")
    }

    /// The reply to an instance's question, in font_platform.c's form.
    pub fn ask(&self, question: &[u8]) -> Result<Vec<u8>, Malformed> {
        let q = Question::of(question)?;
        let mut asked = self.asked();
        let found = match q {
            Question::Family(name, style) => asked.machine.family(name, style),
            Question::Character(c, locale) => asked.machine.character(c, locale),
            Question::Unique(name) => asked.machine.unique(name),
        };
        let mut reply = vec![0u8; REPLY];
        let Some(found) = found else {
            return Ok(reply);
        };
        let Some(key) = asked.key(&found.file) else {
            return Ok(reply);
        };
        let len = asked.named[&key].len;
        reply[0] = 1;
        reply[1..1 + KEY].copy_from_slice(key.as_bytes());
        reply[1 + KEY..9 + KEY].copy_from_slice(&len.to_le_bytes());
        for (i, v) in [
            found.index,
            found.style.weight as u32,
            found.style.width as u32,
            found.style.slant as u32,
        ]
        .into_iter()
        .enumerate()
        {
            reply[9 + KEY + 4 * i..13 + KEY + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        Ok(reply)
    }

    /// The bytes of the file an answer named `key`.
    pub fn file(&self, key: &[u8]) -> Result<Vec<u8>, Malformed> {
        let asked = self.asked();
        let named = std::str::from_utf8(key)
            .ok()
            .and_then(|k| asked.named.get(k))
            .ok_or(Malformed("a font file no answer named"))?;
        let bytes = whole(&named.file).expect("a font file that was read is read again");
        assert_eq!(
            bytes.len() as u64,
            named.len,
            "a font file of the machine's was written to while it was in use"
        );
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(kind: u32, style: Style, c: u32, name: &str) -> Vec<u8> {
        let mut q = Vec::new();
        for v in [
            kind,
            style.weight as u32,
            style.width as u32,
            style.slant as u32,
            c,
        ] {
            q.extend_from_slice(&v.to_le_bytes());
        }
        q.extend_from_slice(name.as_bytes());
        q
    }

    const REGULAR: Style = Style {
        weight: 400,
        width: 5,
        slant: 0,
    };

    #[test]
    fn a_question_is_input() {
        for (q, why) in [
            (vec![0; 19], "length"),
            (vec![0; QUESTION_HEAD + NAME_MAX + 1], "length"),
            (question(3, REGULAR, 0, "a"), "kind"),
            (question(1, REGULAR, 0x11_0000, ""), "kind"),
            (question(0, REGULAR, 0, "a\0b"), "NUL"),
            (
                question(
                    0,
                    Style {
                        weight: 0,
                        ..REGULAR
                    },
                    0,
                    "a",
                ),
                "style",
            ),
        ] {
            let Err(m) = Question::of(&q) else {
                panic!("a malformed question was taken")
            };
            assert!(m.0.contains(why), "{} for {why}", m.0);
        }
    }

    /// The table of a machine with fonts answers a name it takes any answer for, and hands over that file alone.
    #[test]
    fn the_machine_answers() {
        let Some(table) = FontTable::of_the_machine() else {
            eprintln!("this machine has no font backend");
            return;
        };
        assert_eq!(table.name().len(), KEY);
        let r = table
            .ask(&question(0, REGULAR, 0, "serif"))
            .expect("a question");
        assert_eq!(
            (r.len(), r[0]),
            (REPLY, 1),
            "a machine with fonts has a serif"
        );
        let bytes = table.file(&r[1..1 + KEY]).expect("the file it named");
        assert_eq!(
            bytes.len() as u64,
            u64::from_le_bytes(r[1 + KEY..9 + KEY].try_into().unwrap())
        );
        assert_eq!(hex(&Sha256::digest(&bytes)).as_bytes(), &r[1..1 + KEY]);
        assert!(table.file(&[b'0'; KEY]).is_err());
        let none = table
            .ask(&question(0, REGULAR, 0, "No Such Family At All"))
            .expect("a question");
        assert_eq!(none[0], 0, "a family it has not is no family");
        assert_eq!(
            FontTable::of_the_machine().expect("again").name(),
            table.name(),
            "one machine is one table"
        );
    }
}
