//! Languages: which a font's characters are enough for, and how near one language is to another (fontconfig's fclang.c). A
//! language is a row of orthographies.txt, made from fontconfig's fc-lang by orthographies.mjs.

use std::sync::LazyLock;

use crate::coverage::Coverage;

/// The rows, whose bytes a kept list of faces is named by.
pub const ORTHOGRAPHIES: &str = include_str!("orthographies.txt");
/// How many rows there are.
pub const COUNT: usize = 279;
const WORDS: usize = COUNT.div_ceil(64);

/// The name of each row, in the rows' order.
static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let names: Vec<&str> = ORTHOGRAPHIES
        .lines()
        .map(|row| {
            row.split_once(' ')
                .expect("a language and its characters")
                .0
        })
        .collect();
    assert_eq!(names.len(), COUNT, "orthographies.txt has another count");
    names
});

/// Rows by their index, a font's (FcLangSet's map).
pub type Rows = [u64; WORDS];

/// FcLangResult, nearest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Near {
    Equal,
    OtherTerritory,
    OtherLanguage,
}

/// The languages a font is for, or a rule names. One with no row is held by its name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LangSet {
    rows: Rows,
    others: Vec<String>,
}

fn row_of(lang: &str) -> Option<usize> {
    NAMES.iter().position(|n| n.eq_ignore_ascii_case(lang))
}

/// FcLangCompare: `und` is near nothing, itself included.
pub fn compare(a: &str, b: &str) -> Near {
    let mut near = Near::OtherLanguage;
    let mut undetermined = {
        let b = a.as_bytes();
        b.len() >= 3 && b[..3].eq_ignore_ascii_case(b"und") && matches!(b.get(3), None | Some(b'-'))
    };
    let at = |s: &str, i: usize| s.as_bytes().get(i).map_or(0, u8::to_ascii_lowercase);
    let ends = |c: u8| c == 0 || c == b'-';
    for i in 0.. {
        let (x, y) = (at(a, i), at(b, i));
        if x != y {
            if !undetermined && ends(x) && ends(y) {
                near = Near::OtherTerritory;
            }
            return near;
        }
        if x == 0 {
            return if undetermined { near } else { Near::Equal };
        }
        if x == b'-' && !undetermined {
            near = Near::OtherTerritory;
        }
        // Past `und-` something is said after all.
        if i == 3 {
            undetermined = false;
        }
    }
    unreachable!("both languages end")
}

/// FcLangContains: the same language, and the same territory or one that names none.
fn contains(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b
        || a.strip_prefix(&b).is_some_and(|r| r.starts_with('-'))
        || b.strip_prefix(&a).is_some_and(|r| r.starts_with('-'))
}

/// FcLangNormalize: the language a locale's name (`language[_territory][.codeset][@modifier]`) or a tag states, with as much of
/// its territory and modifier as a row has; None for what is no language.
pub fn normalized(locale: &str) -> Option<String> {
    let none = ["C", "C.UTF-8", "C.utf8", "POSIX"];
    if none.iter().any(|n| n.eq_ignore_ascii_case(locale)) {
        return Some("en".to_owned());
    }
    let (rest, modifier) = locale
        .split_once('@')
        .map_or((locale, None), |(l, m)| (l, Some(m)));
    let rest = rest.split_once('.').map_or(rest, |(l, _)| l);
    let (language, territory) = rest
        .split_once('_')
        .or_else(|| rest.split_once('-'))
        .map_or((rest, None), |(l, t)| (l, Some(t)));
    let is_territory = |t: &str| (2..=3).contains(&t.len()) || (t.starts_with('z') && t.len() < 5);
    if !(2..=3).contains(&language.len()) || !territory.is_none_or(is_territory) {
        return None;
    }
    let mark = |c: char, s: Option<&str>| s.map(|s| format!("{c}{s}")).unwrap_or_default();
    let (territory, modifier) = (mark('-', territory), mark('@', modifier));
    [
        format!("{language}{territory}{modifier}"),
        format!("{language}{modifier}"),
        language.to_owned(),
    ]
    .into_iter()
    .find(|l| row_of(l).is_some())
    .or_else(|| Some(format!("{language}{territory}{modifier}").to_lowercase()))
}

impl LangSet {
    pub fn of_rows(rows: Rows) -> LangSet {
        LangSet {
            rows,
            others: Vec::new(),
        }
    }

    pub fn of(lang: &str) -> LangSet {
        let mut set = LangSet::default();
        set.add(lang);
        set
    }

    pub fn add(&mut self, lang: &str) {
        match row_of(lang) {
            Some(i) => self.rows[i / 64] |= 1 << (i % 64),
            None if !self.others.iter().any(|o| o == lang) => self.others.push(lang.to_owned()),
            None => {}
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        rows_in(&self.rows)
            .map(|i| NAMES[i])
            .chain(self.others.iter().map(String::as_str))
    }

    /// FcLangSetHasLang: how near the nearest of these is to `lang`.
    pub fn near(&self, lang: &str) -> Near {
        if row_of(lang).is_some_and(|i| self.rows[i / 64] & (1 << (i % 64)) != 0) {
            return Near::Equal;
        }
        self.names()
            .map(|n| compare(lang, n))
            .min()
            .unwrap_or(Near::OtherLanguage)
    }

    /// FcLangSetCompare: how near the nearest two of the two sets are.
    pub fn near_set(&self, other: &LangSet) -> Near {
        if self.rows.iter().zip(&other.rows).any(|(a, b)| a & b != 0) {
            return Near::Equal;
        }
        // Of rows, only territories of one language are near: fcLangCountrySets, whose rows all name one.
        let families = |s: &LangSet| {
            rows_in(&s.rows)
                .filter_map(|i| NAMES[i].split_once('-'))
                .map(|(language, _)| language)
                .collect::<Vec<_>>()
        };
        let theirs = families(other);
        let mut best = if families(self).iter().any(|f| theirs.contains(f)) {
            Near::OtherTerritory
        } else {
            Near::OtherLanguage
        };
        for (names, of) in [(&self.others, other), (&other.others, self)] {
            for n in names {
                best = best.min(of.near(n));
            }
        }
        best
    }

    /// FcLangSetContains: whether each language of `other` is one of these, or one whose territory only one of the two names.
    pub fn holds(&self, other: &LangSet) -> bool {
        other
            .names()
            .all(|lang| self.names().any(|n| contains(n, lang)))
    }

    pub fn with(&self, other: &LangSet) -> LangSet {
        let mut set = self.clone();
        other.names().for_each(|n| set.add(n));
        set
    }

    pub fn without(&self, other: &LangSet) -> LangSet {
        let mut set = self.clone();
        for (a, b) in set.rows.iter_mut().zip(&other.rows) {
            *a &= !b;
        }
        set.others.retain(|n| !other.others.contains(n));
        set
    }
}

fn rows_in(rows: &Rows) -> impl Iterator<Item = usize> + use<> {
    let rows = *rows;
    (0..COUNT).filter(move |i| rows[i / 64] & (1 << (i % 64)) != 0)
}

/// Whether `rows` names no row past the last.
pub fn are_rows(rows: &Rows) -> bool {
    rows[WORDS - 1] >> (COUNT % 64) == 0
}

/// The characters of each row, for the process that reads fonts alone.
pub struct Orthographies(Vec<Coverage>);

/// fcfreetype.c's FcCodePageRange: OS/2's ulCodePageRange1 bits of the languages a font of one of them alone is not taken for
/// another of.
const EXCLUSIVE: [(u32, &str); 4] = [(17, "ja"), (18, "zh-cn"), (19, "ko"), (20, "zh-tw")];

impl Orthographies {
    pub fn read() -> Orthographies {
        let mut all: Vec<Coverage> = Vec::with_capacity(COUNT);
        for row in ORTHOGRAPHIES.lines() {
            let (_, chars) = row.split_once(' ').expect("a language and its characters");
            if let Some(same) = chars.strip_prefix('=') {
                all.push(all[row_of(same).expect("an earlier row")].clone());
                continue;
            }
            let hex = |s| u32::from_str_radix(s, 16).expect("a hexadecimal number");
            let mut end = 0;
            let ranges = chars.split(' ').map(|r| {
                let (gap, more) = r.split_once('.').unwrap_or((r, "0"));
                let from = end + hex(gap);
                end = from + hex(more);
                (from, end)
            });
            all.push(Coverage::of(ranges.collect()));
        }
        assert_eq!(all.len(), COUNT);
        Orthographies(all)
    }

    /// FcFreeTypeLangSet: the languages every character of which is in `chars`. A font whose code pages name one Han language
    /// alone is for no other, which fontconfig tells by how many blocks the two languages' characters are in.
    pub fn covered_by(&self, chars: &Coverage, code_pages: u32) -> Rows {
        let mut named = EXCLUSIVE
            .iter()
            .filter(|(bit, _)| code_pages & (1 << bit) != 0);
        let only = match (named.next(), named.next()) {
            (Some((_, lang)), None) => row_of(lang).map(|i| self.0[i].pages()),
            _ => None,
        };
        let mut rows = Rows::default();
        for (i, orthography) in self.0.iter().enumerate() {
            let excluded = only.is_some_and(|pages| {
                EXCLUSIVE.iter().any(|(_, lang)| *lang == NAMES[i]) && orthography.pages() != pages
            });
            if !excluded && chars.holds(orthography) {
                rows[i / 64] |= 1 << (i % 64);
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparing() {
        use Near::*;
        for (a, b, want) in [
            ("en", "EN", Equal),
            ("en", "en-us", OtherTerritory),
            ("zh-tw", "zh-hk", OtherTerritory),
            ("en", "eno", OtherLanguage),
            ("en", "fr", OtherLanguage),
            ("und", "und", OtherLanguage),
            ("und-zsye", "und-zsye", Equal),
            ("und", "en", OtherLanguage),
        ] {
            assert_eq!(compare(a, b), want, "{a} {b}");
        }
    }

    #[test]
    fn sets() {
        let mut s = LangSet::of("zh-tw");
        s.add("tlh");
        assert_eq!(s.near("zh-tw"), Near::Equal);
        assert_eq!(s.near("zh-hk"), Near::OtherTerritory);
        assert_eq!(s.near("tlh-xx"), Near::OtherTerritory);
        assert_eq!(s.near("ja"), Near::OtherLanguage);
        assert_eq!(s.near_set(&LangSet::of("zh-cn")), Near::OtherTerritory);
        assert_eq!(s.near_set(&LangSet::of("tlh")), Near::Equal);
        assert!(s.holds(&LangSet::of("zh")));
        assert!(!s.holds(&LangSet::of("zh-cn")));
        assert_eq!(s.without(&LangSet::of("tlh")), LangSet::of("zh-tw"));
        assert!(are_rows(&s.rows) && !are_rows(&[u64::MAX; WORDS]));
    }

    #[test]
    fn locales() {
        for (locale, want) in [
            ("C", Some("en")),
            ("en_US.UTF-8", Some("en")),
            ("pt-BR", Some("pt")),
            ("zh_TW.Big5", Some("zh-TW")),
            ("ca_ES@valencia", Some("ca")),
            ("xx_YY", Some("xx-yy")),
            ("english", None),
            ("en_LONG", None),
        ] {
            assert_eq!(normalized(locale).as_deref(), want, "{locale}");
        }
    }

    #[test]
    fn orthographies() {
        let o = Orthographies::read();
        let latin = Coverage::of(vec![(0x20, 0x17f), (0x2010, 0x2030)]);
        let set = LangSet::of_rows(o.covered_by(&latin, 0));
        assert_eq!(set.near("en"), Near::Equal);
        assert_eq!(set.near("de"), Near::Equal);
        assert_eq!(set.near("ru"), Near::OtherLanguage);
        let all = Coverage::of(vec![(0, crate::coverage::LAST)]);
        let ko = LangSet::of_rows(o.covered_by(&all, 1 << 19));
        assert_eq!(ko.near("ko"), Near::Equal);
        assert_eq!(ko.near("ja"), Near::OtherLanguage);
        let both = LangSet::of_rows(o.covered_by(&all, 1 << 19 | 1 << 17));
        assert_eq!(both.near("ja"), Near::Equal);
    }
}
