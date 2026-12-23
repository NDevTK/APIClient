//! What a font file has, as the font process reads it (sfnt.rs) and as the zone takes it: records of a fixed form, which the kept
//! list of a machine's fonts holds too (machine.rs). The zone takes them as input, since a font file wrote them: a record that is
//! not of the form is none.

use std::path::Path;
use std::sync::Arc;

use crate::coverage::{Coverage, LAST};
use crate::languages::{LangSet, Rows, are_rows};
use crate::pattern::{Object, Pattern, Truth, Value};

/// One font of a file: its only one, or one of a collection's.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    /// Its place in the collection.
    pub place: u16,
    pub coverage: Coverage,
    pub languages: Rows,
    /// OS/2's achVendID, empty where it has none.
    pub foundry: String,
    /// head's fontRevision, a 16.16 number.
    pub revision: i32,
    pub outline: bool,
    /// Whether its outlines are CFF's, in place of TrueType's.
    pub cff: bool,
    pub color: bool,
    /// Whether its characters are a symbol font's own.
    pub symbol: bool,
    /// The sizes in pixels of a font with bitmaps alone.
    pub pixel_sizes: Vec<f64>,
    /// Its default instance, and then the named ones of a variable font.
    pub instances: Vec<Instance>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// The named instance's number from 1, or 0 for the default.
    pub number: u16,
    /// Its names, in the order fontconfig finds them, each once.
    pub families: Vec<String>,
    pub styles: Vec<String>,
    pub full_names: Vec<String>,
    pub postscript: String,
    /// Fontconfig's FC_WEIGHT_*, FC_WIDTH_* and FC_SLANT_*, a weight or a width between two of them too.
    pub weight: f64,
    pub width: f64,
    pub slant: i32,
    /// The sizes in points it is drawn for.
    pub size: Option<(f64, f64)>,
    pub decorative: bool,
}

/// The form's own version: a list kept in another one is read anew.
pub const FORM: u32 = 1;

struct Writer(Vec<u8>);

impl Writer {
    fn n(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn text(&mut self, s: &str) {
        self.n(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn list<T>(&mut self, all: &[T], mut each: impl FnMut(&mut Writer, &T)) {
        self.n(all.len() as u32);
        for one in all {
            each(self, one);
        }
    }
}

/// The records of one file's fonts.
pub fn write(faces: &[FontFace]) -> Vec<u8> {
    let mut w = Writer(Vec::new());
    w.list(faces, |w, f| {
        w.n(u32::from(f.place));
        w.list(f.coverage.ranges(), |w, &(a, b)| {
            w.n(a);
            w.n(b);
        });
        for row in f.languages {
            w.0.extend_from_slice(&row.to_le_bytes());
        }
        w.text(&f.foundry);
        w.n(f.revision as u32);
        let flags = [f.outline, f.cff, f.color, f.symbol];
        w.0.extend(flags.map(u8::from));
        w.list(&f.pixel_sizes, |w, &s| w.f(s));
        w.list(&f.instances, |w, i| {
            w.n(u32::from(i.number));
            for names in [&i.families, &i.styles, &i.full_names] {
                w.list(names, |w, s| w.text(s));
            }
            w.text(&i.postscript);
            w.f(i.weight);
            w.f(i.width);
            w.n(i.slant as u32);
            w.0.push(u8::from(i.size.is_some()));
            let (a, b) = i.size.unwrap_or_default();
            w.f(a);
            w.f(b);
            w.0.push(u8::from(i.decorative));
        });
    });
    w.0
}

struct Reader<'a>(&'a [u8]);

/// The most entries of any list in a record: a collection's fonts, a variable font's instances and a table's names are counted in
/// 16 bits; a coverage has fewer ranges than half of Unicode's characters.
const LIST_MAX: usize = 1 << 16;
const RANGES_MAX: usize = (LAST as usize + 2) / 2;
/// The longest text: two names of a name table, each counted there in 16 bits, as UTF-8 and a blank between them.
const TEXT_MAX: usize = 2 * (3 << 16) + 1;

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*head)
    }
    fn n(&mut self) -> Option<u32> {
        self.bytes().map(u32::from_le_bytes)
    }
    fn short(&mut self) -> Option<u16> {
        self.n()?.try_into().ok()
    }
    /// A finite number: whatever a font states, its record's are compared.
    fn f(&mut self) -> Option<f64> {
        self.bytes()
            .map(f64::from_le_bytes)
            .filter(|v| v.is_finite())
    }
    fn flag(&mut self) -> Option<bool> {
        match self.bytes()? {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }
    fn text(&mut self) -> Option<String> {
        let n = self.n()? as usize;
        if n > TEXT_MAX || n > self.0.len() {
            return None;
        }
        let (s, rest) = self.0.split_at(n);
        self.0 = rest;
        let s = std::str::from_utf8(s).ok()?;
        (!s.contains('\0')).then(|| s.to_owned())
    }
    /// A list of at most `most` entries. Nothing is reserved by its count, which is the font's word.
    fn list<T>(
        &mut self,
        most: usize,
        mut each: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let n = self.n()? as usize;
        (n <= most)
            .then(|| (0..n).map(|_| each(self)).collect())
            .flatten()
    }
}

/// The fonts `record` states; None where it is not of the form.
pub fn read(record: &[u8]) -> Option<Vec<FontFace>> {
    let mut r = Reader(record);
    let faces = r.list(LIST_MAX, |r| {
        let face = FontFace {
            place: r.short()?,
            coverage: Coverage::checked(r.list(RANGES_MAX, |r| Some((r.n()?, r.n()?)))?)?,
            languages: {
                let mut rows = Rows::default();
                for row in &mut rows {
                    *row = u64::from_le_bytes(r.bytes()?);
                }
                are_rows(&rows).then_some(rows)?
            },
            foundry: r.text()?,
            revision: r.n()? as i32,
            outline: r.flag()?,
            cff: r.flag()?,
            color: r.flag()?,
            symbol: r.flag()?,
            pixel_sizes: r.list(LIST_MAX, Reader::f)?,
            instances: r.list(LIST_MAX, |r| {
                Some(Instance {
                    number: r.short()?,
                    families: r.list(LIST_MAX, Reader::text)?,
                    styles: r.list(LIST_MAX, Reader::text)?,
                    full_names: r.list(LIST_MAX, Reader::text)?,
                    postscript: r.text()?,
                    weight: r.f()?,
                    width: r.f()?,
                    slant: r.n()? as i32,
                    size: {
                        let has = r.flag()?;
                        let (a, b) = (r.f()?, r.f()?);
                        has.then_some((a, b))
                    },
                    decorative: r.flag()?,
                })
            })?,
        };
        Some(face)
    })?;
    r.0.is_empty().then_some(faces)
}

impl FontFace {
    /// The pattern of each instance (FcFreeTypeQueryFaceInternal), of the font in the file at `path`. A font that names no family
    /// is known by its file's name.
    pub fn patterns(&self, path: &Path) -> impl Iterator<Item = Pattern> {
        let file = Value::text(&path.to_string_lossy());
        let coverage = Value::Coverage(Arc::new(self.coverage.clone()));
        let languages = Value::Languages(Arc::new(LangSet::of_rows(self.languages)));
        let flag = |b: bool| Value::Bool(Truth::from(b));
        self.instances.iter().map(move |i| {
            let mut p = Pattern::default();
            let mut texts = |object, all: &[String]| {
                for s in all {
                    p.add(object, Value::text(s));
                }
            };
            texts(Object::STYLE, &i.styles);
            if i.families.is_empty() {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                let style = i.styles.first().map_or("Regular", String::as_str);
                texts(Object::FULLNAME, &[format!("{name} {style}")]);
                texts(Object::POSTSCRIPT_NAME, &[postscript_of(&name)]);
                texts(Object::FAMILY, &[name.into_owned()]);
            } else {
                texts(Object::FAMILY, &i.families);
                texts(Object::FULLNAME, &i.full_names);
                texts(Object::POSTSCRIPT_NAME, std::slice::from_ref(&i.postscript));
            }
            p.add(Object::FILE, file.clone());
            let index = i32::from(self.place) | i32::from(i.number) << 16;
            p.add(Object::INDEX, Value::Integer(index));
            p.add(Object::SLANT, Value::Integer(i.slant));
            p.add(Object::WEIGHT, Value::Double(i.weight));
            p.add(Object::WIDTH, Value::Double(i.width));
            match i.size {
                Some((a, b)) if a == b => p.add(Object::SIZE, Value::Double(a)),
                Some((a, b)) => p.add(Object::SIZE, Value::Range(a, b)),
                None => {}
            }
            for s in &self.pixel_sizes {
                p.add(Object::PIXEL_SIZE, Value::Double(*s));
            }
            let foundry = match self.foundry.as_str() {
                "" => "unknown",
                foundry => foundry,
            };
            p.add(Object::FOUNDRY, Value::text(foundry));
            p.add(
                Object::FONTFORMAT,
                Value::text(if self.cff { "CFF" } else { "TrueType" }),
            );
            p.add(Object::FONT_WRAPPER, Value::text("SFNT"));
            p.add(Object::FONTVERSION, Value::Integer(self.revision));
            p.add(Object::ORDER, Value::Integer(0));
            p.add(Object::OUTLINE, flag(self.outline));
            p.add(Object::SCALABLE, flag(self.outline || self.color));
            p.add(Object::COLOR, flag(self.color));
            p.add(Object::SYMBOL, flag(self.symbol));
            p.add(Object::DECORATIVE, flag(i.decorative));
            p.add(Object::VARIABLE, flag(false));
            p.add(Object::NAMED_INSTANCE, flag(i.number > 0));
            if !self.outline {
                p.add(Object::ANTIALIAS, flag(false));
            }
            p.add(Object::CHARSET, coverage.clone());
            p.add(Object::LANG, languages.clone());
            p
        })
    }
}

/// The PostScript name fontconfig makes of a family where the font has none.
pub fn postscript_of(family: &str) -> String {
    let refused = |c: char| "\x04()/<>[]{}\t\x0c\r\n ".contains(c);
    family
        .chars()
        .map(|c| if refused(c) { '-' } else { c })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn face(families: &[&str], style: &str, chars: (u32, u32)) -> FontFace {
        FontFace {
            place: 0,
            coverage: Coverage::of(vec![chars]),
            languages: Rows::default(),
            foundry: "TEST".to_owned(),
            revision: 1 << 16,
            outline: true,
            cff: false,
            color: false,
            symbol: false,
            pixel_sizes: Vec::new(),
            instances: vec![Instance {
                number: 0,
                families: families.iter().map(|s| (*s).to_owned()).collect(),
                styles: vec![style.to_owned()],
                full_names: vec![format!("{} {style}", families.first().unwrap_or(&""))],
                postscript: "Test".to_owned(),
                weight: 80.0,
                width: 100.0,
                slant: 0,
                size: Some((8.0, 12.0)),
                decorative: false,
            }],
        }
    }

    #[test]
    fn a_record_is_read_as_it_was_written() {
        let mut two = vec![face(&["A", "Б"], "Bold", (32, 126)), face(&[], "x", (0, 1))];
        two[1].pixel_sizes = vec![16.0];
        two[1].instances[0].size = None;
        assert_eq!(read(&write(&two)), Some(two));
        assert_eq!(read(&write(&[])), Some(Vec::new()));
    }

    /// Every byte of a record made each of a few others, and every shorter record: refused or read, and never taken past what it
    /// states.
    #[test]
    fn a_record_is_input() {
        let good = write(&[face(&["A"], "Bold", (32, 126))]);
        for n in 0..good.len() {
            assert_eq!(read(&good[..n]), None, "{n} bytes");
        }
        assert_eq!(read(&[good.as_slice(), &[0]].concat()), None);
        let mut refused = 0;
        for at in 0..good.len() {
            for v in [0, 1, 0x7f, 0x80, 0xff] {
                let mut b = good.clone();
                b[at] = v;
                refused += usize::from(read(&b).is_none());
            }
        }
        assert!(refused > good.len(), "{refused}");
    }

    #[test]
    fn a_font_with_no_family_is_its_file() {
        let f = face(&[], "Bold", (32, 126));
        let p = f.patterns(Path::new("/a/My Font.ttf")).next().expect("one");
        assert_eq!(p.first(Object::FAMILY), Some(&Value::text("My Font")));
        assert_eq!(
            p.first(Object::FULLNAME),
            Some(&Value::text("My Font Bold"))
        );
        assert_eq!(
            p.first(Object::POSTSCRIPT_NAME),
            Some(&Value::text("My-Font"))
        );
    }
}
