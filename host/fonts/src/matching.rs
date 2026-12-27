//! Which of the machine's fonts a pattern is (fcmatch.c): each font is scored by how far it is from the pattern, the pattern's
//! first objects before its last, and the nearest one is it. Over that, Chrome 159.0.8154.112's three questions: Skia's
//! SkFontConfigInterfaceDirect::matchFamilyName for a family, ui/gfx/font_fallback_linux.cc for a character, and
//! components/services/font/fontconfig_matching.cc for a face's own name.

use std::collections::HashMap;
use std::path::Path;

use apiclient_messages::fonts::{Generic, Question};

use crate::face::FontFace;
use crate::pattern::{Item, Object, Pattern, Truth, Value};
use crate::rules::{add_languages, language_distance, substitute};
use crate::settings::{Settings, lists};
use crate::style::{SLANTS, Style, WEIGHTS, WIDTHS, map_ranges};
use crate::text::glob;

/// What a font is compared by, the first before all behind it (fcmatch.c's FcMatcherPriority). A family asked for weakly stands
/// behind the language, and so does a PostScript name.
const PRIORITIES: [(Object, Bound); 29] = [
    (Object::FILE, Bound::Either),
    (Object::FONT_WRAPPER, Bound::Either),
    (Object::FONTFORMAT, Bound::Either),
    (Object::VARIABLE, Bound::Either),
    (Object::NAMED_INSTANCE, Bound::Either),
    (Object::SCALABLE, Bound::Either),
    (Object::COLOR, Bound::Either),
    (Object::FOUNDRY, Bound::Either),
    (Object::CHARSET, Bound::Either),
    (Object::FAMILY, Bound::Strongly),
    (Object::POSTSCRIPT_NAME, Bound::Strongly),
    (Object::LANG, Bound::Either),
    (Object::FAMILY, Bound::Weakly),
    (Object::POSTSCRIPT_NAME, Bound::Weakly),
    (Object::SYMBOL, Bound::Either),
    (Object::SPACING, Bound::Either),
    (Object::SIZE, Bound::Either),
    (Object::PIXEL_SIZE, Bound::Either),
    (Object::STYLE, Bound::Either),
    (Object::SLANT, Bound::Either),
    (Object::WEIGHT, Bound::Either),
    (Object::WIDTH, Bound::Either),
    (Object::FONT_HAS_HINT, Bound::Either),
    (Object::DECORATIVE, Bound::Either),
    (Object::ANTIALIAS, Bound::Either),
    (Object::RASTERIZER, Bound::Either),
    (Object::OUTLINE, Bound::Either),
    (Object::ORDER, Bound::Either),
    (Object::FONTVERSION, Bound::Either),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    Either,
    Strongly,
    Weakly,
}

/// The place of the language among the priorities.
const LANG: usize = 11;

/// How far a font is, by each priority.
type Score = [f64; PRIORITIES.len()];

/// The distance of a list with nothing in it to be near.
const FARTHEST: f64 = 1e99;

/// The distance between two ranges of `object`, 0 where they meet (FcCompareRange). Of sizes, one that ends where the other
/// begins is a hair away (FcCompareSize).
fn range_distance(object: Object, a: (f64, f64), b: (f64, f64)) -> f64 {
    if a.1 < b.0 || b.1 < a.0 {
        return (b.0 - a.1).abs().min((a.0 - b.1).abs());
    }
    if object == Object::SIZE && b.0 != b.1 && a.0 == b.1 {
        return 1e-15;
    }
    0.0
}

/// fcobjs.h's comparison of `object`: how far a font's value is from one asked for. The two have the object's type.
fn distance(object: Object, asked: &Value, font: &Value) -> f64 {
    let differ = |d: bool| f64::from(u8::from(d));
    match (asked, font) {
        (Value::Text(a), Value::Text(b)) if object == Object::FILE => {
            if a.as_str() == b.as_str() {
                0.0
            } else if a.folded() == b.folded() {
                1.0
            } else {
                3.0 - differ(glob(a.as_str().as_bytes(), b.as_str().as_bytes()))
            }
        }
        (Value::Text(a), Value::Text(b)) if object == Object::POSTSCRIPT_NAME => {
            // How much of the longer name the two do not begin with alike.
            let (a, b) = (a.tight().replace('-', ""), b.tight().replace('-', ""));
            let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            let longest = a.len().max(b.len());
            (longest - same) as f64 / longest.max(1) as f64
        }
        (Value::Text(a), Value::Text(b)) if object != Object::LANG => {
            differ(a.folded() != b.folded())
        }
        // `1` of the two exclusive, which a "do not care" is of neither.
        (Value::Bool(a), Value::Bool(b)) => {
            differ(a != b && *a != Truth::DontCare && *b != Truth::DontCare)
        }
        (Value::Coverage(a), Value::Coverage(b)) => f64::from(a.without(b).count()),
        _ if object == Object::LANG => {
            language_distance(asked, font).expect("a language's value is one")
        }
        _ => {
            let (a, b) = (asked.ends(), font.ends());
            let (Some(a), Some(b)) = (a, b) else {
                panic!("two values of one object are of two types: {asked:?} and {font:?}");
            };
            range_distance(object, a, b)
        }
    }
}

/// FcCompareValueList: the nearest two of two lists, an earlier value before a later one. Answers the best of the strong values
/// asked for and of the weak ones; where the two are `one` priority, no value past the first that is hardly any distance away.
fn list_distance(object: Object, asked: &[Item], font: &[Item], one: bool) -> (f64, f64) {
    let (mut strong, mut weak) = (FARTHEST, FARTHEST);
    for (j, a) in asked.iter().enumerate() {
        for (k, f) in font.iter().enumerate() {
            let later = match f.value {
                Value::Text(_) => k as f64,
                _ => 0.0,
            };
            let d = distance(object, &a.value, &f.value) * 1000.0 + j as f64 * 100.0 + later;
            let best = if a.strong { &mut strong } else { &mut weak };
            *best = best.min(d);
            if one && strong.min(weak) < 1000.0 {
                return (strong, weak);
            }
        }
    }
    (strong, weak)
}

/// A pattern as fonts are compared with it.
struct Asked<'a> {
    pattern: &'a Pattern,
    /// Where each family is asked for, strongly and weakly.
    families: HashMap<&'a str, (f64, f64)>,
}

impl<'a> Asked<'a> {
    fn new(pattern: &'a Pattern) -> Asked<'a> {
        let mut families: HashMap<&str, (f64, f64)> = HashMap::new();
        for (i, item) in pattern.values(Object::FAMILY).iter().enumerate() {
            let Value::Text(name) = &item.value else {
                unreachable!("a family is a text")
            };
            let at = families.entry(name.tight()).or_insert((FARTHEST, FARTHEST));
            let at = if item.strong { &mut at.0 } else { &mut at.1 };
            *at = at.min(i as f64);
        }
        Asked { pattern, families }
    }

    /// FcCompare.
    fn score(&self, font: &Pattern) -> Score {
        std::array::from_fn(|i| {
            let (object, bound) = PRIORITIES[i];
            let (asked, has) = (self.pattern.values(object), font.values(object));
            if asked.is_empty() || has.is_empty() {
                return 0.0;
            }
            let (strong, weak) = if object == Object::FAMILY {
                has.iter()
                    .filter_map(|f| match &f.value {
                        Value::Text(name) => self.families.get(name.tight()),
                        _ => None,
                    })
                    .fold((FARTHEST, FARTHEST), |a, b| (a.0.min(b.0), a.1.min(b.1)))
            } else {
                list_distance(object, asked, has, bound == Bound::Either)
            };
            match bound {
                Bound::Either => strong.min(weak),
                Bound::Strongly => strong,
                Bound::Weakly => weak,
            }
        })
    }
}

fn nearer(a: &Score, b: &Score) -> std::cmp::Ordering {
    a.partial_cmp(b).expect("a distance is a number")
}

/// A machine's fonts and its settings, answering Chrome's questions.
pub struct Machine {
    settings: Settings,
    fonts: Vec<Pattern>,
    /// The fonts character fallback asks for each locale, nearest first.
    by_locale: HashMap<String, Vec<usize>>,
}

/// The locales character fallback keeps sorted at once. A page names its languages, so past these they are sorted anew.
const LOCALES_KEPT: usize = 64;

/// Fontconfig's number of a CSS weight or width.
fn to_fontconfig(v: i32, rows: &[(f32, f32)]) -> i32 {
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

impl Machine {
    /// The machine of the fonts in these files.
    pub fn new<'a>(
        settings: Settings,
        faces: impl Iterator<Item = (&'a Path, &'a FontFace)>,
    ) -> Machine {
        Machine::of(settings, faces.flat_map(|(path, face)| face.patterns(path)))
    }

    /// The fonts `patterns` are, of what the settings take: each as it is after the settings' rules on fonts (FcConfigAddCache).
    pub fn of(settings: Settings, patterns: impl Iterator<Item = Pattern>) -> Machine {
        let fonts = patterns
            .map(|mut p| {
                substitute(&settings.scanned, &mut p);
                p
            })
            .filter(|p| settings.accepts_font(p))
            .collect();
        Machine {
            settings,
            fonts,
            by_locale: HashMap::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.fonts.len()
    }

    /// The file a font is in, its place there, and its named instance or 0.
    pub fn at(&self, font: usize) -> (&Path, u16, u32) {
        let of = &self.fonts[font];
        let path = of.first(Object::FILE).and_then(Value::as_str);
        let Some(&Value::Integer(index)) = of.first(Object::INDEX) else {
            unreachable!("a font has its place in its file")
        };
        let path = Path::new(path.expect("a font has its file"));
        (path, index as u16, index as u32 >> 16)
    }

    /// The font that Chrome 159 has for a generic family on Linux (chrome/app/resources/locale_settings_linux.grd), and for the
    /// system's own what the settings give for no name at all.
    pub fn generic(&self, kind: Generic, style: Style) -> Option<usize> {
        let name = match kind {
            Generic::Standard | Generic::Serif => "Times New Roman",
            Generic::SansSerif => "Arial",
            Generic::Monospace => "Monospace",
            Generic::Cursive => "Comic Sans MS",
            Generic::Fantasy => "Impact",
            Generic::Math => "Latin Modern Math",
            Generic::SystemUi => "sans",
        };
        self.family(name, style)
    }

    #[cfg(test)]
    pub fn fonts(&self) -> &[Pattern] {
        &self.fonts
    }

    /// The settings' rules and fontconfig's defaults on what is asked for.
    fn substituted(&self, mut p: Pattern) -> Pattern {
        add_languages(&mut p, &self.settings.languages);
        substitute(&self.settings.asked, &mut p);
        p.default_substitute();
        p
    }

    /// FcFontMatch: the nearest font to `p`, the first of those as near.
    fn nearest(&self, p: &Pattern) -> Option<usize> {
        let asked = Asked::new(p);
        let scores = self.fonts.iter().map(|f| asked.score(f)).enumerate();
        scores
            .min_by(|a, b| nearer(&a.1, &b.1))
            .map(|(font, _)| font)
    }

    /// FcFontSort, untrimmed: every font, nearest first. A language asked for draws only the nearest font that has it to the
    /// front; the fonts behind it are as near as those without.
    fn sorted(&self, p: &Pattern) -> Vec<usize> {
        let asked = Asked::new(p);
        let scores = self.fonts.iter().map(|f| asked.score(f)).enumerate();
        let mut all: Vec<(usize, Score)> = scores.collect();
        all.sort_by(|a, b| nearer(&a.1, &b.1));
        let mut wanted: Vec<&Value> = p.values(Object::LANG).iter().map(|i| &i.value).collect();
        for (font, score) in &mut all {
            let has = self.fonts[*font].first(Object::LANG);
            let met = has.filter(|_| score[LANG] < 2000.0).and_then(|has| {
                wanted
                    .iter()
                    .position(|w| language_distance(w, has).is_some_and(|d| d < 2.0))
            });
            match met {
                Some(i) => {
                    wanted.remove(i);
                }
                None => score[LANG] = 10_000.0,
            }
        }
        all.sort_by(|a, b| nearer(&a.1, &b.1));
        all.into_iter().map(|(font, _)| font).collect()
    }

    /// The font fc-match answers for `p`, and every one in the order `fc-match -a` states them.
    #[cfg(test)]
    pub fn nearest_to(&self, p: Pattern) -> Option<usize> {
        self.nearest(&self.substituted(p))
    }

    #[cfg(test)]
    pub fn all_nearest_to(&self, p: Pattern) -> Vec<usize> {
        self.sorted(&self.substituted(p))
    }

    /// Skia's isAcceptableMatch: whether `font` is what the family `asked` names, which the settings made `configured`, and not
    /// the nearest there is to a family the machine does not have.
    fn is_acceptable(&self, font: usize, asked: &str, configured: &str) -> bool {
        const ANY: [&str; 4] = ["", "sans", "serif", "monospace"];
        if ANY.iter().any(|n| n.eq_ignore_ascii_case(asked)) {
            return true;
        }
        let class = equivalence_class(asked);
        let families = self.fonts[font].values(Object::FAMILY).iter();
        families.filter_map(|f| f.value.as_str()).any(|family| {
            configured.eq_ignore_ascii_case(family)
                || asked.eq_ignore_ascii_case(family)
                || (class.is_some() && class == equivalence_class(family))
        })
    }

    /// SkFontMgr::matchFamilyStyle.
    pub fn family(&self, name: &str, style: Style) -> Option<usize> {
        let mut p = Pattern::default();
        p.add(Object::FAMILY, Value::text(name));
        p.add(
            Object::WEIGHT,
            Value::Integer(to_fontconfig(style.weight, &WEIGHTS)),
        );
        p.add(
            Object::WIDTH,
            Value::Integer(to_fontconfig(style.width, &WIDTHS)),
        );
        let slant = SLANTS[style.slant as usize];
        p.add(Object::SLANT, Value::Integer(slant));
        p.add(Object::SCALABLE, Value::Bool(Truth::True));
        p.add(Object::FONT_WRAPPER, Value::text("SFNT"));
        let p = self.substituted(p);
        let configured = p.first(Object::FAMILY).and_then(Value::as_str);
        let configured = configured.unwrap_or_default();
        let direct = self.nearest(&p)?;
        if self.is_acceptable(direct, name, configured) {
            return Some(direct);
        }
        // Every font here is one an instance can be handed, so the first sorted is the one looked at.
        let first = *self.sorted(&p).first()?;
        self.is_acceptable(first, name, configured).then_some(first)
    }

    /// gfx::GetFallbackFontForChar, which FontCache asks for U+1F46A in place of any emoji (font_cache_linux.cc).
    pub fn character(&mut self, c: u32, locale: &str) -> Option<usize> {
        const FAMILY: u32 = 0x1_F46A;
        let c = if locale == Question::EMOJI { FAMILY } else { c };
        if !self.by_locale.contains_key(locale) {
            if self.by_locale.len() == LOCALES_KEPT {
                self.by_locale.clear();
            }
            let sorted = self.sorted_for(locale);
            self.by_locale.insert(locale.to_owned(), sorted);
        }
        let has = |font: &&usize| {
            let chars = self.fonts[**font].first(Object::CHARSET);
            matches!(chars, Some(Value::Coverage(chars)) if chars.has(c))
        };
        self.by_locale[locale].iter().find(has).copied()
    }

    /// CachedFontSet::CreateForLocale and FillFallbackList.
    fn sorted_for(&self, locale: &str) -> Vec<usize> {
        let mut p = Pattern::default();
        if !locale.is_empty() {
            p.add(Object::LANG, Value::text(locale));
        }
        p.add(Object::SCALABLE, Value::Bool(Truth::True));
        let mut p = self.substituted(p);
        if locale.is_empty() {
            p.change(Object::LANG, Vec::clear);
        }
        let mut sorted = self.sorted(&p);
        sorted.retain(|&f| self.fonts[f].is(Object::SCALABLE));
        sorted
    }

    /// The font service's MatchFontByPostscriptNameOrFullFontName. Of two faces of one name the first listed is answered, where
    /// fontconfig's FcFontList has the first of its hash table.
    pub fn unique(&self, name: &str) -> Option<usize> {
        [Object::POSTSCRIPT_NAME, Object::FULLNAME]
            .into_iter()
            .find_map(|object| {
                let mut p = Pattern::default();
                p.add(object, Value::text(name));
                p.add(Object::SCALABLE, Value::Bool(Truth::True));
                self.fonts.iter().position(|f| lists(&p, f))
            })
            .filter(|&font| {
                let file = self.fonts[font].first(Object::FILE);
                let file = file.and_then(Value::as_str).unwrap_or_default();
                SFNT_EXTENSIONS.iter().any(|e| file.ends_with(e))
            })
    }

    /// SkFontStyle of a font.
    pub fn style(&self, font: usize) -> Style {
        let font = &self.fonts[font];
        let slant = font.number(Object::SLANT).unwrap_or(0.0) as i32;
        let (weight, width) = (font.number(Object::WEIGHT), font.number(Object::WIDTH));
        Style::of_fontconfig(weight, width, slant)
    }
}
