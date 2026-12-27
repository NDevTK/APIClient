//! ECMA-402 §9.2 Abstract Operations: which locale of the table a request gets, and what its keywords choose.

use crate::calendar;
use crate::collate;
use crate::data::{ALL, Locale};
use crate::tag::{Tag, canonical_type};

/// ECMA-402 §9.2.6 ResolveLocale ( availableLocales, requestedLocales, options, relevantExtensionKeys, localeData ): the result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Resolved {
    pub locale: Locale,
    /// With the keywords that hold.
    pub tag: String,
    /// Of each key that was asked for.
    pub values: Vec<Option<String>>,
}

/// ECMA-402 §9.2.2 LookupMatchingLocaleByPrefix ( availableLocales, requestedLocales ) of one tag without extensions.
pub fn by_prefix(tag: &str) -> Option<Locale> {
    let mut prefix = tag;
    loop {
        if let Some(locale) =
            Locale::of(prefix).filter(|locale| !prefix.is_empty() && locale.is_available())
        {
            return Some(locale);
        }
        let mut end = prefix.rfind('-')?;
        // A letter that begins an extension goes with it.
        if end >= 2 && prefix.as_bytes()[end - 2] == b'-' {
            end -= 2;
        }
        prefix = &prefix[..end];
    }
}

/// Whether a request of the canonical tag is supported: ECMA-402 §9.2.7 FilterLocales ( availableLocales, requestedLocales, options ).
pub fn is_supported(tag: &str) -> bool {
    Tag::parse(tag).is_some_and(|tag| by_prefix(&tag.language.to_string()).is_some())
}

/// The names in a list of the table.
pub fn list(name: &str) -> impl Iterator<Item = &'static str> {
    ALL.say(&format!("has/{name}")).split('|')
}

/// The orders of texts that Chrome says a locale has, by its canonical tag without extensions.
pub fn collations(tag: &str) -> std::str::Split<'static, char> {
    let mut name = tag;
    let all = loop {
        if let Some(all) = ALL.text(&format!("orders/{name}")) {
            break all;
        }
        name = name.rfind('-').map_or("und", |end| &name[..end]);
    };
    all.split('|')
}

/// The region that a locale is of, or that its language likely is.
pub fn region(locale: Locale) -> String {
    let tag = Tag::parse(locale.tag()).expect("the table's tags are tags");
    let of = tag.language.maximized();
    of.map_or(tag.language.region, |of| of.region)
}

/// What a locale has for a key without being asked: UTS #35 Part 6 §5 "Calendar Preference Data" for a calendar.
fn own(locale: Locale, key: &str) -> Option<String> {
    match key {
        "nu" => Some(locale.say("nu").to_owned()),
        "ca" => {
            let of = ALL.text(&format!("calendars/{}", region(locale)));
            let first = of
                .unwrap_or("gregorian")
                .split('|')
                .next()
                .expect("a first");
            Some(canonical_type("ca", first))
        }
        "co" => Some(collate::usual_type(&locale.tags()))
            .filter(|usual| *usual != "standard")
            .map(str::to_owned),
        _ => None,
    }
}

fn is_allowed(locale: Locale, key: &str, value: &str) -> bool {
    match key {
        "nu" => list("systems").any(|system| system == value),
        "ca" => list("calendars").any(|calendar| calendar == value),
        "co" => collations(locale.tag()).any(|kind| kind == value),
        "hc" => calendar::HOUR_CYCLES.contains(&value),
        "kn" => matches!(value, "true" | "false"),
        "kf" => matches!(value, "upper" | "lower" | "false"),
        _ => false,
    }
}

/// `requested` has canonical tags, of which the first that the table has wins, or else the one of `default`. A key comes with what an
/// option says of it.
pub fn resolve(requested: &[&str], default: &str, keys: &[(&str, Option<&str>)]) -> Resolved {
    let find = |tag: &str| {
        let tag = Tag::parse(tag)?;
        Some((by_prefix(&tag.language.to_string())?, tag))
    };
    let found = requested.iter().find_map(|tag| find(tag));
    let (locale, asked) = found
        .or_else(|| find(default))
        .unwrap_or_else(|| find("en-US").expect("the table has it"));
    let mut said = String::new();
    let mut keys_in_order: Vec<_> = keys.iter().enumerate().collect();
    keys_in_order.sort_by_key(|(_, (key, _))| *key);
    let mut values = vec![None; keys.len()];
    for (i, (key, option)) in keys_in_order {
        let keyword = asked
            .keyword(key)
            .map(|value| if value.is_empty() { "true" } else { value });
        let keyword = keyword.filter(|value| is_allowed(locale, key, value));
        let option = option.map(|value| canonical_type(key, value));
        let option = option.map(|value| {
            if value.is_empty() {
                "true".to_owned()
            } else {
                value
            }
        });
        let option = option.filter(|value| is_allowed(locale, key, value));
        let holds =
            keyword.is_some_and(|value| option.as_deref().is_none_or(|option| option == value));
        if let Some(value) = keyword.filter(|_| holds) {
            said += &format!("-{key}");
            if value != "true" {
                said += &format!("-{value}");
            }
        }
        values[i] = option
            .or_else(|| keyword.map(str::to_owned))
            .or_else(|| own(locale, key));
    }
    let mut tag = locale.tag().to_owned();
    if !said.is_empty() {
        tag += "-u";
        tag += &said;
    }
    Resolved {
        locale,
        tag,
        values,
    }
}
