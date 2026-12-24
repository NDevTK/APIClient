//! What a font is and what is asked for, as fontconfig states both (FcPattern): for each of its objects a list of values, each
//! bound strongly or weakly. A pattern is asked of the settings' rules (rules.rs) and then compared with each font (matching.rs).

use std::path::Path;
use std::sync::Arc;

use crate::coverage::Coverage;
use crate::face::{FontFace, postscript_of};
use crate::languages::LangSet;
use crate::text::Text;

/// An object of a pattern: a place in OBJECTS, or past them one a settings file made up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Object(pub u16);

/// The type an object's values have (FcObjectValidType).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    Range,
    Bool,
    Coverage,
    Languages,
    Matrix,
}

macro_rules! objects {
    ($($id:ident $name:literal $kind:ident,)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u16)]
        enum Place { $($id,)* }

        impl Object {
            $(pub const $id: Object = Object(Place::$id as u16);)*
        }

        /// fcobjs.h: each object's name and the type of its values.
        const OBJECTS: &[(&str, Kind)] = &[$(($name, Kind::$kind),)*];
    };
}

objects! {
    FAMILY "family" Text,
    FAMILYLANG "familylang" Text,
    STYLE "style" Text,
    STYLELANG "stylelang" Text,
    FULLNAME "fullname" Text,
    FULLNAMELANG "fullnamelang" Text,
    SLANT "slant" Number,
    WEIGHT "weight" Range,
    WIDTH "width" Range,
    SIZE "size" Range,
    ASPECT "aspect" Number,
    PIXEL_SIZE "pixelsize" Number,
    SPACING "spacing" Number,
    FOUNDRY "foundry" Text,
    ANTIALIAS "antialias" Bool,
    HINT_STYLE "hintstyle" Number,
    HINTING "hinting" Bool,
    VERTICAL_LAYOUT "verticallayout" Bool,
    AUTOHINT "autohint" Bool,
    GLOBAL_ADVANCE "globaladvance" Bool,
    FILE "file" Text,
    INDEX "index" Number,
    RASTERIZER "rasterizer" Text,
    OUTLINE "outline" Bool,
    SCALABLE "scalable" Bool,
    DPI "dpi" Number,
    RGBA "rgba" Number,
    SCALE "scale" Number,
    MINSPACE "minspace" Bool,
    CHARWIDTH "charwidth" Number,
    CHAR_HEIGHT "charheight" Number,
    MATRIX "matrix" Matrix,
    CHARSET "charset" Coverage,
    LANG "lang" Languages,
    FONTVERSION "fontversion" Number,
    CAPABILITY "capability" Text,
    FONTFORMAT "fontformat" Text,
    EMBOLDEN "embolden" Bool,
    EMBEDDED_BITMAP "embeddedbitmap" Bool,
    DECORATIVE "decorative" Bool,
    LCD_FILTER "lcdfilter" Number,
    NAMELANG "namelang" Text,
    FONT_FEATURES "fontfeatures" Text,
    PRGNAME "prgname" Text,
    HASH "hash" Text,
    POSTSCRIPT_NAME "postscriptname" Text,
    COLOR "color" Bool,
    SYMBOL "symbol" Bool,
    FONT_VARIATIONS "fontvariations" Text,
    VARIABLE "variable" Bool,
    FONT_HAS_HINT "fonthashint" Bool,
    ORDER "order" Number,
    DESKTOP_NAME "desktop" Text,
    NAMED_INSTANCE "namedinstance" Bool,
    FONT_WRAPPER "fontwrapper" Text,
}

impl Object {
    /// The object `name` is, a new one of `made_up` where fontconfig has none.
    pub fn named(name: &str, made_up: &mut Vec<String>) -> Object {
        let builtin = OBJECTS.iter().position(|(n, _)| *n == name);
        let at = builtin.unwrap_or_else(|| {
            let known = made_up.iter().position(|n| n == name);
            OBJECTS.len()
                + known.unwrap_or_else(|| {
                    made_up.push(name.to_owned());
                    made_up.len() - 1
                })
        });
        Object(u16::try_from(at).expect("settings name fewer objects than a file has room for"))
    }

    pub fn is_builtin(self) -> bool {
        usize::from(self.0) < OBJECTS.len()
    }

    /// FcObjectValidType: whether a value like `v` can be this object's.
    pub fn takes(self, v: &Value) -> bool {
        let Some((_, kind)) = OBJECTS.get(usize::from(self.0)) else {
            return true;
        };
        match v {
            Value::Integer(_) | Value::Double(_) => matches!(kind, Kind::Number | Kind::Range),
            Value::Range(..) => *kind == Kind::Range,
            Value::Text(_) => matches!(kind, Kind::Text | Kind::Languages),
            Value::Bool(_) => *kind == Kind::Bool,
            Value::Coverage(_) => *kind == Kind::Coverage,
            Value::Languages(_) => *kind == Kind::Languages,
            Value::Void => false,
        }
    }
}

/// FcBool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    False,
    True,
    DontCare,
}

impl From<bool> for Truth {
    fn from(b: bool) -> Truth {
        if b { Truth::True } else { Truth::False }
    }
}

/// FcValue. A matrix, which no rule that chooses a font reads, is Void.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Void,
    Integer(i32),
    Double(f64),
    Range(f64, f64),
    Text(Text),
    Bool(Truth),
    Coverage(Arc<Coverage>),
    Languages(Arc<LangSet>),
}

impl Value {
    pub fn text(s: &str) -> Value {
        Value::Text(Text::new(s))
    }

    /// An integer or a double, as the double it is.
    pub fn number(&self) -> Option<f64> {
        match *self {
            Value::Integer(i) => Some(f64::from(i)),
            Value::Double(d) => Some(d),
            _ => None,
        }
    }

    /// A number or a range, as its two ends.
    pub fn ends(&self) -> Option<(f64, f64)> {
        match *self {
            Value::Range(a, b) => Some((a, b)),
            _ => self.number().map(|n| (n, n)),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t.as_str()),
            _ => None,
        }
    }
}

/// FcValueBinding: a strong value is what was asked for, a weak one stands behind the language asked for; `Same` is what the
/// value it is put beside has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Weak,
    Strong,
    Same,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub value: Value,
    pub strong: bool,
}

/// FcPattern: its objects in their order, none without a value.
#[derive(Clone, Debug, Default)]
pub struct Pattern(Vec<(Object, Vec<Item>)>);

impl Pattern {
    fn place(&self, object: Object) -> Result<usize, usize> {
        self.0.binary_search_by_key(&object, |(o, _)| *o)
    }

    pub fn fields(&self) -> &[(Object, Vec<Item>)] {
        &self.0
    }

    pub fn has(&self, object: Object) -> bool {
        self.place(object).is_ok()
    }

    /// The object's values, none where it has none.
    pub fn values(&self, object: Object) -> &[Item] {
        self.place(object).map_or(&[], |i| &self.0[i].1)
    }

    pub fn first(&self, object: Object) -> Option<&Value> {
        self.values(object).first().map(|i| &i.value)
    }

    /// Whether the object's first value is a true one.
    pub fn is(&self, object: Object) -> bool {
        self.first(object) == Some(&Value::Bool(Truth::True))
    }

    pub fn number(&self, object: Object) -> Option<f64> {
        self.first(object).and_then(Value::number)
    }

    /// Adds a value that was asked for, behind those there are.
    pub fn add(&mut self, object: Object, value: Value) {
        self.change(object, |v| {
            v.push(Item {
                value,
                strong: true,
            });
        });
    }

    /// Changes the object's values, and drops an object left with none.
    pub fn change(&mut self, object: Object, change: impl FnOnce(&mut Vec<Item>)) {
        let at = self.place(object).unwrap_or_else(|at| {
            self.0.insert(at, (object, Vec::new()));
            at
        });
        change(&mut self.0[at].1);
        debug_assert!(self.0[at].1.iter().all(|i| object.takes(&i.value)));
        if self.0[at].1.is_empty() {
            self.0.remove(at);
        }
    }

    /// FcDefaultSubstitute, of what fonts are compared by.
    pub fn default_substitute(&mut self) {
        let mut absent = |object, value| {
            if !self.has(object) {
                self.add(object, value);
            }
        };
        absent(Object::WEIGHT, Value::Integer(80));
        absent(Object::SLANT, Value::Integer(0));
        absent(Object::WIDTH, Value::Integer(100));
        for object in [Object::DECORATIVE, Object::SYMBOL, Object::VARIABLE] {
            absent(object, Value::Bool(Truth::False));
        }
        absent(Object::FONTVERSION, Value::Integer(i32::MAX));
        absent(Object::ORDER, Value::Integer(0));
        let size = self.first(Object::SIZE).and_then(Value::ends);
        let mut size = size.map_or(12.0, |(a, b)| (a + b) * 0.5);
        let scale = self.number(Object::SCALE).unwrap_or(1.0);
        let dpi = self.number(Object::DPI).unwrap_or(75.0);
        match self.number(Object::PIXEL_SIZE) {
            Some(pixels) => size = pixels / dpi * 72.0 / scale,
            None => self.add(Object::PIXEL_SIZE, Value::Double(size * scale * dpi / 72.0)),
        }
        self.change(Object::SIZE, Vec::clear);
        self.add(Object::SIZE, Value::Double(size));
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::tests::face;

    #[test]
    fn objects() {
        let mut made_up = Vec::new();
        assert_eq!(Object::named("family", &mut made_up), Object::FAMILY);
        assert_eq!(
            Object::named("fontwrapper", &mut made_up),
            Object::FONT_WRAPPER
        );
        let a = Object::named("pixelsizefixupfactor", &mut made_up);
        assert!(!a.is_builtin() && a.takes(&Value::Integer(1)));
        assert_eq!(Object::named("pixelsizefixupfactor", &mut made_up), a);
        assert_ne!(Object::named("other", &mut made_up), a);
        assert!(Object::WEIGHT.takes(&Value::Range(1.0, 2.0)));
        assert!(!Object::WEIGHT.takes(&Value::text("bold")));
        assert!(Object::LANG.takes(&Value::text("en")));
    }

    #[test]
    fn defaults() {
        let mut p = Pattern::default();
        p.add(Object::WEIGHT, Value::Integer(200));
        p.default_substitute();
        assert_eq!(p.number(Object::WEIGHT), Some(200.0));
        assert_eq!(p.number(Object::PIXEL_SIZE), Some(12.5));
        assert_eq!(p.number(Object::SIZE), Some(12.0));
        p.change(Object::WEIGHT, Vec::clear);
        assert!(!p.has(Object::WEIGHT));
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
