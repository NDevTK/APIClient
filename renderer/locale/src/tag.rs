//! Unicode locale identifiers: UTS #35 §3.2 Unicode Locale Identifier, its canonical form by Annex C, LocaleId Canonicalization, and
//! §4.3 Likely Subtags.

use crate::data::ALL;
use std::fmt::{self, Display, Formatter};

/// A unicode_language_id.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Language {
    pub language: String,
    /// Empty where there is none, as the region.
    pub script: String,
    pub region: String,
    pub variants: Vec<String>,
}

/// Keys with their types or values.
type Fields = Vec<(String, String)>;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tag {
    pub language: Language,
    pub attributes: Vec<String>,
    /// The keywords of the `u` extension: a key and its type, which is empty for `true`.
    pub keywords: Fields,
    /// The `t` extension: its language and its fields.
    transformed: Option<(Option<Language>, Fields)>,
    /// The other extensions by their letters, and `x` as the last.
    others: Vec<(char, String)>,
}

fn is_alpha(part: &str, lengths: &[usize]) -> bool {
    lengths.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Between two lengths, of letters and digits.
fn is_mixed(part: &str, least: usize, most: usize) -> bool {
    (least..=most).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn is_language(part: &str) -> bool {
    is_alpha(part, &[2, 3, 5, 6, 7, 8])
}

pub fn is_script(part: &str) -> bool {
    is_alpha(part, &[4])
}

pub fn is_region(part: &str) -> bool {
    is_alpha(part, &[2]) || part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_variant(part: &str) -> bool {
    is_mixed(part, 5, 8) || is_mixed(part, 4, 4) && part.as_bytes()[0].is_ascii_digit()
}

/// Whether it is one `type` of UTS #35: parts of three to eight letters and digits.
pub fn is_type(text: &str) -> bool {
    text.split('-').all(|part| is_mixed(part, 3, 8))
}

fn is_field_key(part: &str) -> bool {
    let part = part.as_bytes();
    matches!(part, [a, b] if a.is_ascii_alphabetic() && b.is_ascii_digit())
}

fn title(part: &str) -> String {
    let (first, rest) = part.split_at(1);
    first.to_ascii_uppercase() + &rest.to_ascii_lowercase()
}

/// The parts of a tag that are left, in lower case.
struct Parts<'t>(std::iter::Peekable<std::str::Split<'t, char>>);

impl<'t> Parts<'t> {
    fn next_if(&mut self, is: impl Fn(&str) -> bool) -> Option<&'t str> {
        self.0.next_if(|part| is(part))
    }

    /// As many as are such, joined, and none for an empty text.
    fn joined(&mut self, is: impl Fn(&str) -> bool) -> String {
        let mut out = String::new();
        while let Some(part) = self.next_if(&is) {
            out.push_str(if out.is_empty() { "" } else { "-" });
            out.push_str(part);
        }
        out
    }

    fn language(&mut self) -> Option<Language> {
        let language = self.next_if(is_language)?.to_owned();
        let script = self.next_if(is_script).map(title).unwrap_or_default();
        let region = self
            .next_if(is_region)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let mut variants: Vec<String> = Vec::new();
        while let Some(variant) = self.next_if(is_variant) {
            if variants.iter().any(|other| other == variant) {
                return None;
            }
            variants.push(variant.to_owned());
        }
        Some(Language {
            language,
            script,
            region,
            variants,
        })
    }
}

/// Appends one whose key none has yet.
fn push_new(all: &mut Vec<(String, String)>, key: &str, value: String) {
    if !all.iter().any(|(other, _)| other == key) {
        all.push((key.to_owned(), value));
    }
}

impl Tag {
    /// ECMA-402 §6.2.1 IsStructurallyValidLanguageTag ( locale ), with what the tag says.
    pub fn parse(text: &str) -> Option<Tag> {
        if !text.is_ascii() {
            return None;
        }
        let text = text.to_ascii_lowercase();
        let mut parts = Parts(text.split('-').peekable());
        let mut tag = Tag {
            language: parts.language()?,
            ..Tag::default()
        };
        let mut seen = Vec::new();
        while let Some(letter) = parts.next_if(|part| is_mixed(part, 1, 1)) {
            if seen.contains(&letter) {
                return None;
            }
            seen.push(letter);
            match letter {
                "u" => {
                    while let Some(attribute) = parts.next_if(|part| is_mixed(part, 3, 8)) {
                        if !tag.attributes.iter().any(|other| other == attribute) {
                            tag.attributes.push(attribute.to_owned());
                        }
                    }
                    while let Some(key) = parts.next_if(is_key) {
                        let value = parts.joined(|part| is_mixed(part, 3, 8));
                        push_new(&mut tag.keywords, key, value);
                    }
                    if tag.attributes.is_empty() && tag.keywords.is_empty() {
                        return None;
                    }
                }
                "t" => {
                    let language = match parts.0.peek().is_some_and(|part| is_language(part)) {
                        true => Some(parts.language()?),
                        false => None,
                    };
                    let mut fields = Vec::new();
                    while let Some(key) = parts.next_if(is_field_key) {
                        let value = parts.joined(|part| is_mixed(part, 3, 8));
                        if value.is_empty() {
                            return None;
                        }
                        push_new(&mut fields, key, value);
                    }
                    if language.is_none() && fields.is_empty() {
                        return None;
                    }
                    tag.transformed = Some((language, fields));
                }
                _ => {
                    let least = if letter == "x" { 1 } else { 2 };
                    let value = parts.joined(|part| is_mixed(part, least, 8));
                    if value.is_empty() {
                        return None;
                    }
                    let letter = letter.chars().next().expect("one");
                    tag.others.push((letter, value));
                }
            }
        }
        parts.0.next().is_none().then_some(tag)
    }

    /// Annex C: the tag that all with the same meaning have.
    pub fn canonical(mut self) -> Tag {
        self.language.canonicalize();
        self.attributes.sort();
        self.keywords.sort();
        for (key, value) in &mut self.keywords {
            *value = canonical_type(key, value);
        }
        if let Some((language, fields)) = &mut self.transformed {
            language.iter_mut().for_each(Language::canonicalize);
            fields.sort();
            for (key, value) in fields {
                if let Some(other) = ALL.text(&format!("alias/{key}/{value}")) {
                    *value = other.to_owned();
                }
            }
        }
        // `x` ends the tag and has no letter behind it.
        self.others
            .sort_by_key(|(letter, _)| (*letter == 'x', *letter));
        self
    }

    pub fn keyword(&self, key: &str) -> Option<&str> {
        let found = self.keywords.iter().find(|(other, _)| other == key);
        found.map(|(_, value)| &value[..])
    }

    /// Sets it, or takes it away.
    pub fn set_keyword(&mut self, key: &str, value: Option<&str>) {
        self.keywords.retain(|(other, _)| other != key);
        if let Some(value) = value {
            self.keywords
                .push((key.to_owned(), canonical_type(key, value)));
            self.keywords.sort();
        }
    }
}

pub fn is_key(part: &str) -> bool {
    is_mixed(part, 2, 2) && part.as_bytes()[1].is_ascii_alphabetic()
}

/// The type of a keyword under its own name.
pub fn canonical_type(key: &str, value: &str) -> String {
    let value = value.to_ascii_lowercase();
    let other = match key {
        "rg" | "sd" => ALL
            .text(&format!("alias/subdivision/{value}"))
            .map(|other| {
                let other = other
                    .split(' ')
                    .next()
                    .expect("a first")
                    .to_ascii_lowercase();
                // A region alone stands for the whole of it.
                if other.len() == 2 {
                    other + "zzzz"
                } else {
                    other
                }
            }),
        "tz" => ALL.text(&format!("alias/tz/{value}")).map(str::to_owned),
        _ => ALL.text(&format!("alias/{key}/{value}")).map(str::to_owned),
    };
    let value = other.unwrap_or(value);
    // UTS #35 has `yes` for `true` with some keys, Chrome 159 with all.
    if matches!(&value[..], "true" | "yes") {
        String::new()
    } else {
        value
    }
}

impl Language {
    fn canonicalize(&mut self) {
        while let Some(rule) = self.rule() {
            self.replace(&rule.0, rule.1);
        }
        if let Some(script) = ALL.text(&format!(
            "alias/script/{}",
            self.script.to_ascii_lowercase()
        )) {
            self.script = script.to_owned();
        }
        if let Some(regions) = ALL.text(&format!(
            "alias/territory/{}",
            self.region.to_ascii_lowercase()
        )) {
            self.region = self.one_of(regions);
        }
        for variant in &mut self.variants {
            if let Some(other) = ALL.text(&format!("alias/variant/{variant}")) {
                *variant = other.to_owned();
            }
        }
        self.variants.sort();
        self.variants.dedup();
    }

    /// Of the regions that took the place of one, the one where the language is likely spoken, or the first.
    fn one_of(&self, regions: &str) -> String {
        let likely = Language {
            region: String::new(),
            variants: Vec::new(),
            ..self.clone()
        };
        let likely = likely.maximized().map(|likely| likely.region);
        let found = regions
            .split(' ')
            .find(|region| likely.as_deref() == Some(*region));
        let first = regions.split(' ').next().expect("a first");
        found.unwrap_or(first).to_owned()
    }

    /// The alias of a language that applies: what it is an alias of, and what is written in its place.
    fn rule(&self) -> Option<(String, &'static str)> {
        let mut names = Vec::new();
        for language in [&self.language[..], "und"] {
            for (i, one) in self.variants.iter().enumerate() {
                names.extend(
                    self.variants[i + 1..]
                        .iter()
                        .map(|two| format!("{language}-{one}-{two}")),
                );
            }
            names.extend(
                self.variants
                    .iter()
                    .map(|variant| format!("{language}-{variant}")),
            );
        }
        if !self.region.is_empty() {
            names.push(format!(
                "{}-{}",
                self.language,
                self.region.to_ascii_lowercase()
            ));
        }
        names.push(self.language.clone());
        names.into_iter().find_map(|name| {
            let to = ALL.text(&format!("alias/language/{name}"))?;
            Some((name, to))
        })
    }

    fn replace(&mut self, from: &str, to: &str) {
        let mut parts = Parts(from.split('-').peekable());
        let from = parts.language().expect("an alias is a language");
        let to = to.to_ascii_lowercase();
        let to = Parts(to.split('-').peekable())
            .language()
            .expect("an alias of a language");
        if to.language != "und" {
            self.language = to.language;
        }
        if !from.region.is_empty() || self.region.is_empty() {
            self.region = to.region;
        }
        if self.script.is_empty() {
            self.script = to.script;
        }
        self.variants
            .retain(|variant| !from.variants.contains(variant));
        self.variants.extend(to.variants);
        self.variants.sort();
    }

    /// Of a language, a script and a region, each empty where it is not said.
    fn likely(&self) -> Option<Language> {
        let Language {
            language,
            script,
            region,
            ..
        } = self;
        let of = |parts: [&str; 3]| {
            let said: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
            let found = ALL.text(&format!("likely/{}", said.join("-")))?;
            let found = found.to_ascii_lowercase();
            Parts(found.split('-').peekable()).language()
        };
        let all = [
            [&language[..], &script[..], &region[..]],
            [language, script, ""],
            [language, "", region],
            [language, "", ""],
        ];
        let found = all
            .into_iter()
            .filter(|parts| parts == &all[0] || parts[1..] != all[0][1..]);
        found.into_iter().find_map(of).or_else(|| {
            (language != "und" && !script.is_empty()).then(|| of(["und", script, ""]))?
        })
    }

    /// Without a script or a region of an unknown one, as step 1 of the algorithm has it.
    fn said(&self) -> Language {
        let mut said = self.clone();
        if said.script == "Zzzz" {
            said.script.clear();
        }
        if said.region == "ZZ" {
            said.region.clear();
        }
        said
    }

    /// §4.3 Add Likely Subtags, or none where nothing is known of the language.
    pub fn maximized(&self) -> Option<Language> {
        if self.language != "und" && !self.script.is_empty() && !self.region.is_empty() {
            return Some(self.clone());
        }
        let said = self.said();
        let likely = said.likely()?;
        let or = |own: &String, likely: String| match own.is_empty() {
            true => likely,
            false => own.clone(),
        };
        Some(Language {
            language: match &self.language[..] {
                "und" => likely.language,
                language => language.to_owned(),
            },
            script: or(&said.script, likely.script),
            region: or(&said.region, likely.region),
            variants: self.variants.clone(),
        })
    }

    /// §4.3 Remove Likely Subtags.
    pub fn minimized(&self) -> Language {
        let Some(most) = self.said().maximized() else {
            return self.clone();
        };
        let with = |script: &str, region: &str| Language {
            language: most.language.clone(),
            script: script.to_owned(),
            region: region.to_owned(),
            variants: most.variants.clone(),
        };
        let less = [with("", ""), with("", &most.region), with(&most.script, "")];
        let is_same = |less: &Language| less.maximized().as_ref() == Some(&most);
        less.into_iter().find(is_same).unwrap_or(most)
    }
}

impl Display for Language {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.language)?;
        let parts = [&self.script, &self.region]
            .into_iter()
            .chain(&self.variants);
        for part in parts.filter(|part| !part.is_empty()) {
            write!(f, "-{part}")?;
        }
        Ok(())
    }
}

fn write_fields(f: &mut Formatter<'_>, fields: &[(String, String)]) -> fmt::Result {
    for (key, value) in fields {
        write!(f, "-{key}")?;
        if !value.is_empty() {
            write!(f, "-{value}")?;
        }
    }
    Ok(())
}

impl Display for Tag {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.language.fmt(f)?;
        let mut others = self.others.iter().peekable();
        for letter in ['t', 'u', 'z'] {
            // Those of other letters stand among the two by their letters.
            while let Some((other, value)) =
                others.next_if(|other| other.0 < letter && other.0 != 'x' || letter == 'z')
            {
                write!(f, "-{other}-{value}")?;
            }
            match letter {
                't' => {
                    if let Some((language, fields)) = &self.transformed {
                        f.write_str("-t")?;
                        if let Some(language) = language {
                            write!(f, "-{}", language.to_string().to_ascii_lowercase())?;
                        }
                        write_fields(f, fields)?;
                    }
                }
                'u' if !self.attributes.is_empty() || !self.keywords.is_empty() => {
                    f.write_str("-u")?;
                    for attribute in &self.attributes {
                        write!(f, "-{attribute}")?;
                    }
                    write_fields(f, &self.keywords)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
