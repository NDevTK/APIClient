//! The Linux backend: fontconfig, asked as Chrome 159.0.8154.112 asks it. Skia's SkFontConfigInterfaceDirect::matchFamilyName
//! answers a family, ui/gfx/font_fallback_linux.cc a character, and components/services/font/fontconfig_matching.cc a face's own
//! name. The library is the system's, found at run time; its types and functions are declared here (fontconfig.h).

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use crate::{Found, Style};

type Config = c_void;
type Pattern = c_void;
type CharSet = c_void;
type ObjectSet = c_void;
type StrList = c_void;

/// fontconfig.h's FcFontSet.
#[repr(C)]
struct FontSet {
    nfont: c_int,
    sfont: c_int,
    fonts: *mut *mut Pattern,
}

const TRUE: c_int = 1;
/// FcMatchKind's FcMatchPattern, FcResult's FcResultMatch, and FcSetName's FcSetSystem and FcSetApplication.
const MATCH_PATTERN: c_int = 0;
const RESULT_MATCH: c_int = 0;
const SETS: [c_int; 2] = [0, 1];

macro_rules! library {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// The functions of fontconfig.h this backend calls, as the system's library has them.
        #[allow(non_snake_case)]
        struct Fc { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl Fc {
            /// The library's, None where the system has none or one without a function this backend calls.
            #[allow(non_snake_case)]
            fn open() -> Option<Fc> {
                // SAFETY: dlopen takes a NUL-terminated name. The handle is never closed, so what dlsym finds in it lives as
                // long as the process.
                let lib = unsafe { libc::dlopen(c"libfontconfig.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
                if lib.is_null() {
                    return None;
                }
                $(
                    // SAFETY: the handle is dlopen's and the name NUL-terminated.
                    let at = unsafe { libc::dlsym(lib, concat!(stringify!($name), "\0").as_ptr().cast()) };
                    if at.is_null() {
                        return None;
                    }
                    // SAFETY: fontconfig.h declares the function with this type, and its ABI is stable under the soname.
                    let $name = unsafe {
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(at)
                    };
                )*
                Some(Fc { $($name,)* })
            }
        }
    };
}

library! {
    FcGetVersion: fn() -> c_int;
    FcInitLoadConfigAndFonts: fn() -> *mut Config;
    FcConfigGetFonts: fn(*mut Config, c_int) -> *mut FontSet;
    FcConfigGetConfigFiles: fn(*mut Config) -> *mut StrList;
    FcStrListNext: fn(*mut StrList) -> *const c_char;
    FcStrListDone: fn(*mut StrList);
    FcConfigGetSysRoot: fn(*const Config) -> *const c_char;
    FcConfigSubstitute: fn(*mut Config, *mut Pattern, c_int) -> c_int;
    FcDefaultSubstitute: fn(*mut Pattern);
    FcFontMatch: fn(*mut Config, *mut Pattern, *mut c_int) -> *mut Pattern;
    FcFontSort: fn(*mut Config, *mut Pattern, c_int, *mut *mut CharSet, *mut c_int) -> *mut FontSet;
    FcFontList: fn(*mut Config, *mut Pattern, *mut ObjectSet) -> *mut FontSet;
    FcFontSetDestroy: fn(*mut FontSet);
    FcObjectSetCreate: fn() -> *mut ObjectSet;
    FcObjectSetAdd: fn(*mut ObjectSet, *const c_char) -> c_int;
    FcObjectSetDestroy: fn(*mut ObjectSet);
    FcPatternCreate: fn() -> *mut Pattern;
    FcPatternDestroy: fn(*mut Pattern);
    FcPatternAddString: fn(*mut Pattern, *const c_char, *const c_char) -> c_int;
    FcPatternAddInteger: fn(*mut Pattern, *const c_char, c_int) -> c_int;
    FcPatternAddBool: fn(*mut Pattern, *const c_char, c_int) -> c_int;
    FcPatternDel: fn(*mut Pattern, *const c_char) -> c_int;
    FcPatternGetString: fn(*const Pattern, *const c_char, c_int, *mut *const c_char) -> c_int;
    FcPatternGetInteger: fn(*const Pattern, *const c_char, c_int, *mut c_int) -> c_int;
    FcPatternGetBool: fn(*const Pattern, *const c_char, c_int, *mut c_int) -> c_int;
    FcPatternGetCharSet: fn(*const Pattern, *const c_char, c_int, *mut *mut CharSet) -> c_int;
    FcCharSetHasChar: fn(*const CharSet, u32) -> c_int;
}

/// fontconfig's configuration and fonts as they were when the visit began, and what character fallback has sorted of them.
pub struct Machine {
    fc: Fc,
    config: *mut Config,
    /// The scalable fonts by how near they are to each locale, as CachedFontSet keeps them. The sets live as long as this.
    by_locale: HashMap<String, Vec<Candidate>>,
}

// SAFETY: a Machine is used by one thread at a time (the table's lock), and fontconfig ties nothing to a thread.
unsafe impl Send for Machine {}

struct Candidate {
    found: Found,
    chars: *mut CharSet,
}

/// The locales character fallback keeps sorted at once. A page names its languages, so past these they are sorted anew.
const LOCALES_KEPT: usize = 64;

/// Skia's weightRanges: fontconfig's FC_WEIGHT_* and the CSS weight of each.
const WEIGHTS: [(f32, f32); 12] = [
    (0.0, 100.0),
    (40.0, 200.0),
    (50.0, 300.0),
    (55.0, 350.0),
    (75.0, 380.0),
    (80.0, 400.0),
    (100.0, 500.0),
    (180.0, 600.0),
    (200.0, 700.0),
    (205.0, 800.0),
    (210.0, 900.0),
    (215.0, 1000.0),
];

/// Its widthRanges: FC_WIDTH_* and SkFontStyle's nine widths.
const WIDTHS: [(f32, f32); 9] = [
    (50.0, 1.0),
    (63.0, 2.0),
    (75.0, 3.0),
    (87.0, 4.0),
    (100.0, 5.0),
    (113.0, 6.0),
    (125.0, 7.0),
    (150.0, 8.0),
    (200.0, 9.0),
];

/// Its FC_SLANT_* of the three slants.
const SLANTS: [c_int; 3] = [0, 100, 110];

/// Skia's map_ranges, whose map_range answers an int: linear between two rows of `ranges`, and its ends past them.
fn map_ranges(v: f32, ranges: impl Iterator<Item = (f32, f32)>) -> i32 {
    let mut low: Option<(f32, f32)> = None;
    for (at, to) in ranges {
        if v < at {
            return match low {
                None => to as i32,
                Some((a, b)) => (b + (v - a) * (to - b) / (at - a)) as i32,
            };
        }
        low = Some((at, to));
    }
    low.expect("a range has rows").1 as i32
}

fn of_fontconfig(v: c_int, rows: &[(f32, f32)]) -> i32 {
    map_ranges(v as f32, rows.iter().copied())
}

fn to_fontconfig(v: i32, rows: &[(f32, f32)]) -> c_int {
    map_ranges(v as f32, rows.iter().map(|&(fc, css)| (css, fc)))
}

/// Skia's kFontEquivMap: the families whose metrics are each other's.
const EQUIVALENT: [&[&str]; 17] = [
    &["Arial", "Arimo", "Liberation Sans"],
    &["Times New Roman", "Tinos", "Liberation Serif"],
    &["Courier New", "Cousine", "Liberation Mono"],
    &["Symbol", "Symbol Neu"],
    &[
        "MS PGothic",
        "ＭＳ Ｐゴシック",
        "Noto Sans CJK JP",
        "IPAPGothic",
        "MotoyaG04Gothic",
    ],
    &[
        "MS Gothic",
        "ＭＳ ゴシック",
        "Noto Sans Mono CJK JP",
        "IPAGothic",
        "MotoyaG04GothicMono",
    ],
    &[
        "MS PMincho",
        "ＭＳ Ｐ明朝",
        "Noto Serif CJK JP",
        "IPAPMincho",
        "MotoyaG04Mincho",
    ],
    &[
        "MS Mincho",
        "ＭＳ 明朝",
        "Noto Serif CJK JP",
        "IPAMincho",
        "MotoyaG04MinchoMono",
    ],
    &[
        "Simsun",
        "宋体",
        "Noto Serif CJK SC",
        "MSung GB18030",
        "Song ASC",
    ],
    &[
        "NSimsun",
        "新宋体",
        "Noto Serif CJK SC",
        "MSung GB18030",
        "N Song ASC",
    ],
    &[
        "Simhei",
        "黑体",
        "Noto Sans CJK SC",
        "MYingHeiGB18030",
        "MYingHeiB5HK",
    ],
    &["PMingLiU", "新細明體", "Noto Serif CJK TC", "MSung B5HK"],
    &["MingLiU", "細明體", "Noto Serif CJK TC", "MSung B5HK"],
    &[
        "PMingLiU_HKSCS",
        "新細明體_HKSCS",
        "Noto Serif CJK TC",
        "MSung B5HK",
    ],
    &[
        "MingLiU_HKSCS",
        "細明體_HKSCS",
        "Noto Serif CJK TC",
        "MSung B5HK",
    ],
    &["Cambria", "Caladea"],
    &["Calibri", "Carlito"],
];

/// GetFontEquivClass: the first class that holds `name`, by strcasecmp.
fn equivalence_class(name: &str) -> Option<usize> {
    EQUIVALENT
        .iter()
        .position(|class| class.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

/// The font service's kSFNTExtensions.
const SFNT_EXTENSIONS: [&str; 6] = [".ttf", ".otc", ".TTF", ".ttc", ".otf", ".OTF"];

/// A pattern this owns.
struct Own<'a>(&'a Fc, *mut Pattern);

impl Drop for Own<'_> {
    fn drop(&mut self) {
        // SAFETY: the pattern is this value's alone (FcPatternCreate's or FcFontMatch's) and is not used again.
        unsafe { (self.0.FcPatternDestroy)(self.1) }
    }
}

/// A font set this owns, whose patterns live as long as it.
struct OwnSet<'a>(&'a Fc, *mut FontSet);

impl OwnSet<'_> {
    fn patterns(&self) -> &[*mut Pattern] {
        patterns_of(self.1)
    }
}

impl Drop for OwnSet<'_> {
    fn drop(&mut self) {
        // SAFETY: the set is this value's alone (FcFontSort's or FcFontList's) and is not used again.
        unsafe { (self.0.FcFontSetDestroy)(self.1) }
    }
}

fn patterns_of<'a>(set: *mut FontSet) -> &'a [*mut Pattern] {
    // SAFETY: a set is NULL or fontconfig's, and is not freed or grown while its patterns are read.
    let Some(set) = (unsafe { set.as_ref() }) else {
        return &[];
    };
    let n = usize::try_from(set.nfont).expect("a font set holds no fewer than no fonts");
    if n == 0 {
        return &[];
    }
    // SAFETY: `fonts` holds `nfont` patterns.
    unsafe { std::slice::from_raw_parts(set.fonts, n) }
}

impl Fc {
    fn string(&self, p: *const Pattern, object: &CStr, n: c_int) -> Option<&CStr> {
        let mut s = ptr::null();
        // SAFETY: `p` is a live pattern; the string it answers with is the pattern's own, which outlives the caller's use.
        unsafe {
            ((self.FcPatternGetString)(p, object.as_ptr(), n, &mut s) == RESULT_MATCH)
                .then(|| CStr::from_ptr(s))
        }
    }

    fn integer(&self, p: *const Pattern, object: &CStr) -> Option<c_int> {
        let mut v = 0;
        // SAFETY: `p` is a live pattern.
        (unsafe { (self.FcPatternGetInteger)(p, object.as_ptr(), 0, &mut v) } == RESULT_MATCH)
            .then_some(v)
    }

    fn pattern(&self) -> Own<'_> {
        // SAFETY: it takes nothing and answers a pattern the caller owns.
        let p = unsafe { (self.FcPatternCreate)() };
        assert!(!p.is_null(), "fontconfig is out of memory");
        Own(self, p)
    }

    fn add_string(&self, p: &Own, object: &CStr, value: &CStr) {
        // SAFETY: the pattern is live and copies both strings.
        let added = unsafe { (self.FcPatternAddString)(p.1, object.as_ptr(), value.as_ptr()) };
        assert_eq!(added, TRUE, "fontconfig is out of memory");
    }

    fn add_integer(&self, p: &Own, object: &CStr, value: c_int) {
        // SAFETY: the pattern is live.
        let added = unsafe { (self.FcPatternAddInteger)(p.1, object.as_ptr(), value) };
        assert_eq!(added, TRUE, "fontconfig is out of memory");
    }

    fn add_scalable(&self, p: &Own) {
        // SAFETY: the pattern is live.
        let added = unsafe { (self.FcPatternAddBool)(p.1, c"scalable".as_ptr(), TRUE) };
        assert_eq!(added, TRUE, "fontconfig is out of memory");
    }
}

fn c_string(s: &str) -> CString {
    CString::new(s).expect("a question's name holds no NUL")
}

impl Machine {
    /// The person's fontconfig, loaded; None where the system has no such library or no font.
    pub fn open() -> Option<Machine> {
        let fc = Fc::open()?;
        // SAFETY: it takes nothing and answers a configuration the caller owns, or NULL.
        let config = unsafe { (fc.FcInitLoadConfigAndFonts)() };
        if config.is_null() {
            return None;
        }
        let machine = Machine {
            fc,
            config,
            by_locale: HashMap::new(),
        };
        (!machine.fonts().is_empty()).then_some(machine)
    }

    fn fonts(&self) -> Vec<*mut Pattern> {
        SETS.iter()
            .flat_map(|&set| {
                // SAFETY: the configuration is live, and its sets are its own.
                let set = unsafe { (self.fc.FcConfigGetFonts)(self.config, set) };
                patterns_of(set).iter().copied()
            })
            .collect()
    }

    /// What its answers are a function of, in parts: the library, the language fontconfig falls to, each configuration file, and
    /// each font's file and place in it. A font's file is stated by its size and time, since the fonts may be gigabytes.
    pub fn state(&self, part: &mut dyn FnMut(&[u8])) {
        // SAFETY: it takes nothing.
        part(&unsafe { (self.fc.FcGetVersion)() }.to_le_bytes());
        for name in ["FC_LANG", "LC_ALL", "LC_CTYPE", "LANG"] {
            part(std::env::var_os(name).unwrap_or_default().as_bytes());
        }
        // SAFETY: the configuration is live; the list is freed after its last string is read.
        let list = unsafe { (self.fc.FcConfigGetConfigFiles)(self.config) };
        loop {
            // SAFETY: the list is live, and each string it answers with is the configuration's.
            let file = unsafe { (self.fc.FcStrListNext)(list) };
            if file.is_null() {
                break;
            }
            // SAFETY: it is NUL-terminated.
            let path = unsafe { CStr::from_ptr(file) }.to_bytes();
            part(path);
            part(&fs::read(Path::new(std::ffi::OsStr::from_bytes(path))).unwrap_or_default());
        }
        // SAFETY: the list is this function's and is not used again.
        unsafe { (self.fc.FcStrListDone)(list) };
        let mut rows: Vec<Vec<u8>> = self
            .fonts()
            .iter()
            .filter_map(|&p| {
                let file = self.file(p)?;
                let stat = fs::metadata(&file).ok()?;
                let mut row = file.as_os_str().as_bytes().to_vec();
                row.push(0);
                row.extend(self.fc.integer(p, c"index").unwrap_or(0).to_le_bytes());
                row.extend(stat.len().to_le_bytes());
                let changed = stat
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
                row.extend(changed.unwrap_or_default().as_nanos().to_le_bytes());
                Some(row)
            })
            .collect();
        rows.sort();
        for row in &rows {
            part(row);
        }
    }

    /// The file of `p`, under the configuration's root.
    fn file(&self, p: *const Pattern) -> Option<PathBuf> {
        let file = self.fc.string(p, c"file", 0)?;
        // SAFETY: the configuration is live, and the string is its own.
        let root = unsafe { (self.fc.FcConfigGetSysRoot)(self.config) };
        let mut path = if root.is_null() {
            Vec::new()
        } else {
            // SAFETY: it is NUL-terminated.
            unsafe { CStr::from_ptr(root) }.to_bytes().to_vec()
        };
        path.extend_from_slice(file.to_bytes());
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(&path)))
    }

    /// The face `p` is, where its file is an outline font that can be read: isValidPattern and IsValidFontFromPattern.
    fn found(&self, p: *const Pattern) -> Option<Found> {
        let format = self.fc.string(p, c"fontformat", 0)?.to_bytes();
        if format != b"TrueType" && format != b"CFF" {
            return None;
        }
        self.face(p)
    }

    fn face(&self, p: *const Pattern) -> Option<Found> {
        let file = self.file(p)?;
        fs::File::open(&file).ok()?;
        let slant = self.fc.integer(p, c"slant").unwrap_or(SLANTS[0]);
        Some(Found {
            file,
            index: u32::try_from(self.fc.integer(p, c"index").unwrap_or(0)).ok()?,
            style: Style {
                weight: of_fontconfig(self.fc.integer(p, c"weight").unwrap_or(80), &WEIGHTS)
                    .clamp(1, 1000),
                width: of_fontconfig(self.fc.integer(p, c"width").unwrap_or(100), &WIDTHS)
                    .clamp(1, 9),
                slant: SLANTS.iter().position(|&s| s == slant).unwrap_or(0) as i32,
            },
        })
    }

    /// The configuration's own pattern of the font `p` is, which FcFontMatch answered with. A rule on what is matched may state
    /// the weight or the slant asked for as the font's (fontconfig's 90-synthetic.conf), and Chrome takes those a font first came
    /// with, which is its upright regular text's: SkFontMgr_FCI keeps one typeface of a file and an index.
    fn of_configuration(&self, p: *const Pattern) -> *const Pattern {
        let key = |p| {
            (
                self.fc.string(p, c"file", 0),
                self.fc.integer(p, c"index").unwrap_or(0),
            )
        };
        let of = key(p);
        [0, 1]
            .into_iter()
            // SAFETY: the configuration is live, and its sets are not changed.
            .flat_map(|set| patterns_of(unsafe { (self.fc.FcConfigGetFonts)(self.config, set) }))
            .map(|&own| own.cast_const())
            .find(|&own| key(own) == of)
            .unwrap_or(p)
    }

    /// The configuration's rules and fontconfig's defaults on `p`.
    fn substitute(&self, p: &Own) {
        // SAFETY: the configuration and the pattern are live.
        unsafe {
            (self.fc.FcConfigSubstitute)(self.config, p.1, MATCH_PATTERN);
            (self.fc.FcDefaultSubstitute)(p.1);
        }
    }

    /// Skia's isAcceptableMatch: whether `p` is what the family `asked` names, which the configuration made `configured`, and not
    /// the nearest fontconfig has to a family it does not have.
    fn is_acceptable(&self, p: *const Pattern, asked: &str, configured: &str) -> bool {
        const ANY: [&str; 4] = ["", "sans", "serif", "monospace"];
        if ANY.iter().any(|n| n.eq_ignore_ascii_case(asked)) {
            return true;
        }
        let class = equivalence_class(asked);
        (0..255)
            .map_while(|n| self.fc.string(p, c"family", n))
            .any(|family| {
                let family = family.to_string_lossy();
                configured.eq_ignore_ascii_case(&family)
                    || asked.eq_ignore_ascii_case(&family)
                    || (class.is_some() && class == equivalence_class(&family))
            })
    }

    pub fn family(&self, name: &str, style: Style) -> Option<Found> {
        let fc = &self.fc;
        let p = fc.pattern();
        fc.add_string(&p, c"family", &c_string(name));
        fc.add_integer(&p, c"weight", to_fontconfig(style.weight, &WEIGHTS));
        fc.add_integer(&p, c"width", to_fontconfig(style.width, &WIDTHS));
        fc.add_integer(&p, c"slant", SLANTS[style.slant as usize]);
        fc.add_scalable(&p);
        fc.add_string(&p, c"fontwrapper", c"SFNT");
        self.substitute(&p);
        let configured = fc
            .string(p.1, c"family", 0)
            .map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let mut result = 0;
        // SAFETY: the configuration and the pattern are live; the match is the caller's.
        let direct = unsafe { (fc.FcFontMatch)(self.config, p.1, &mut result) };
        if !direct.is_null() {
            let direct = Own(fc, direct);
            if self.is_acceptable(direct.1, name, &configured) {
                return self.face(self.of_configuration(direct.1));
            }
        }
        // SAFETY: the configuration and the pattern are live, and no set of covered characters is asked for.
        let sorted = unsafe { (fc.FcFontSort)(self.config, p.1, 0, ptr::null_mut(), &mut result) };
        if sorted.is_null() {
            return None;
        }
        let sorted = OwnSet(fc, sorted);
        let (first, found) = sorted
            .patterns()
            .iter()
            .find_map(|&p| self.found(p).map(|f| (p, f)))?;
        self.is_acceptable(first, name, &configured)
            .then_some(found)
    }

    pub fn character(&mut self, c: u32, locale: &str) -> Option<Found> {
        if !self.by_locale.contains_key(locale) {
            if self.by_locale.len() == LOCALES_KEPT {
                self.by_locale.clear();
            }
            let sorted = self.sorted_for(locale);
            self.by_locale.insert(locale.to_owned(), sorted);
        }
        self.by_locale[locale]
            .iter()
            // SAFETY: a candidate's set is its font's own, which the configuration holds.
            .find(|f| unsafe { (self.fc.FcCharSetHasChar)(f.chars, c) } == TRUE)
            .map(|f| f.found.clone())
    }

    /// CachedFontSet::CreateForLocale and FillFallbackList. The patterns FcFontSort answers with are the configuration's, so what
    /// is kept of them outlives the set.
    fn sorted_for(&self, locale: &str) -> Vec<Candidate> {
        let fc = &self.fc;
        let p = fc.pattern();
        if !locale.is_empty() {
            fc.add_string(&p, c"lang", &c_string(locale));
        }
        fc.add_scalable(&p);
        self.substitute(&p);
        if locale.is_empty() {
            // SAFETY: the pattern is live.
            unsafe { (fc.FcPatternDel)(p.1, c"lang".as_ptr()) };
        }
        let mut result = 0;
        // SAFETY: as in `family`.
        let sorted = unsafe { (fc.FcFontSort)(self.config, p.1, 0, ptr::null_mut(), &mut result) };
        if sorted.is_null() {
            return Vec::new();
        }
        let sorted = OwnSet(fc, sorted);
        sorted
            .patterns()
            .iter()
            .filter_map(|&p| {
                let mut scalable = 0;
                let mut chars = ptr::null_mut();
                // SAFETY: the pattern is live, and the set of characters it answers with is its own.
                let has = unsafe {
                    (fc.FcPatternGetBool)(p, c"scalable".as_ptr(), 0, &mut scalable) == RESULT_MATCH
                        && scalable == TRUE
                        && (fc.FcPatternGetCharSet)(p, c"charset".as_ptr(), 0, &mut chars)
                            == RESULT_MATCH
                };
                has.then(|| self.found(p))
                    .flatten()
                    .map(|found| Candidate { found, chars })
            })
            .collect()
    }

    pub fn unique(&self, name: &str) -> Option<Found> {
        let fc = &self.fc;
        let name = c_string(name);
        [c"postscriptname", c"fullname"].iter().find_map(|object| {
            let p = fc.pattern();
            fc.add_string(&p, object, &name);
            fc.add_scalable(&p);
            // SAFETY: the set of objects is this closure's, and copies the names added to it.
            let listed = unsafe {
                let objects = (fc.FcObjectSetCreate)();
                assert!(!objects.is_null(), "fontconfig is out of memory");
                (fc.FcObjectSetAdd)(objects, c"file".as_ptr());
                (fc.FcObjectSetAdd)(objects, c"index".as_ptr());
                let listed = (fc.FcFontList)(self.config, p.1, objects);
                (fc.FcObjectSetDestroy)(objects);
                listed
            };
            if listed.is_null() {
                return None;
            }
            let listed = OwnSet(fc, listed);
            let found = self.face(*listed.patterns().first()?)?;
            let file = found.file.to_string_lossy().into_owned();
            SFNT_EXTENSIONS
                .iter()
                .any(|e| file.ends_with(e))
                .then_some(found)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skias_ranges() {
        assert_eq!(to_fontconfig(400, &WEIGHTS), 80);
        assert_eq!(to_fontconfig(549, &WEIGHTS), 139);
        assert_eq!(to_fontconfig(550, &WEIGHTS), 140);
        assert_eq!(to_fontconfig(1, &WEIGHTS), 0);
        assert_eq!(to_fontconfig(4, &WIDTHS), 87);
        assert_eq!(of_fontconfig(180, &WEIGHTS), 600);
        assert_eq!(of_fontconfig(300, &WEIGHTS), 1000);
        assert_eq!(of_fontconfig(100, &WIDTHS), 5);
    }

    #[test]
    fn a_family_is_its_metrics_twin_and_no_other() {
        assert_eq!(
            equivalence_class("arial"),
            equivalence_class("Liberation Sans")
        );
        assert_ne!(equivalence_class("Arial"), equivalence_class("Tinos"));
        assert_eq!(equivalence_class("DejaVu Sans"), None);
    }
}
