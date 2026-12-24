//! What a locale says of itself: ECMA-402 §15.5 Abstract Operations for Locale Objects.

use crate::data::ALL;
use crate::date::HourCycle;
use crate::resolve::{by_prefix, list};
use crate::tag::{Tag, canonical_type};

/// The days of a week from Monday, as `firstDay` of UTS #35 names them.
pub const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn split(text: &'static str) -> Vec<String> {
    let of = text.split('|').filter(|part| !part.is_empty());
    of.map(str::to_owned).collect()
}

/// The number of a day from Monday, which is 1.
fn number(day: &str) -> Option<u32> {
    let at = DAYS.iter().position(|name| *name == day)?;
    Some(at as u32 + 1)
}

/// The type of a keyword, or none where the tag has not the key or no type for it.
fn said<'t>(tag: &'t Tag, key: &str) -> Option<&'t str> {
    tag.keyword(key).filter(|value| !value.is_empty())
}

/// UTS #35 §3.6.1: the region whose customs `rg` asks for, or else `sd`.
fn asked_region(tag: &Tag) -> Option<String> {
    let mut keys = ["rg", "sd"].into_iter();
    let own = keys.find_map(|key| said(tag, key)?.get(..2));
    own.map(str::to_ascii_uppercase)
}

/// The region whose customs hold: that of the tag, or the one where the language is likely spoken, unless it asks for another's.
fn region(tag: &Tag) -> String {
    asked_region(tag).unwrap_or_else(|| match &tag.language.region[..] {
        "" => tag.language.maximized().unwrap_or_default().region,
        region => region.to_owned(),
    })
}

/// The type of a keyword as the only one of its kind, where ICU reads a key without a type as `yes`.
fn only(tag: &Tag, key: &str) -> Option<Vec<String>> {
    let own = tag.keyword(key)?;
    let own = if own.is_empty() { "yes" } else { own };
    Some(vec![own.to_owned()])
}

/// §15.5.9 CalendarsOfLocale ( loc ).
pub fn calendars(tag: &Tag) -> Vec<String> {
    if let Some(own) = only(tag, "ca") {
        return own;
    }
    let of = ALL.text(&format!("calendars/{}", region(tag)));
    let of = split(of.unwrap_or("gregorian"));
    of.iter().map(|name| canonical_type("ca", name)).collect()
}

/// §15.5.10 CollationsOfLocale ( loc ).
pub fn collations(tag: &Tag) -> Vec<String> {
    if let Some(own) = only(tag, "co") {
        return own;
    }
    let mut name = tag.language.to_string();
    loop {
        if let Some(of) = ALL.text(&format!("orders/{name}")) {
            return split(of);
        }
        match name.rfind('-') {
            Some(end) => name.truncate(end),
            None => "und".clone_into(&mut name),
        }
    }
}

/// §15.5.11 HourCyclesOfLocale ( loc ): Chrome 159 says the preferred one alone, and none where the tag names digits that it has not.
pub fn hour_cycles(tag: &Tag) -> Option<Vec<String>> {
    let is_known = |own: &str| list("systems").any(|system| system == own);
    only(tag, "hc").or_else(|| {
        let language = &tag.language;
        // Of an unknown language the region is the likely one too, whatever the tag says.
        let of = match &language.language[..] {
            "und" => {
                asked_region(tag).unwrap_or_else(|| language.maximized().unwrap_or_default().region)
            }
            _ => region(tag),
        };
        let of = HourCycle::of_locale(&language.language, &of);
        let has_digits = tag.keyword("nu").is_none_or(is_known);
        has_digits.then(|| vec![of.name().to_owned()])
    })
}

/// §15.5.12 NumberingSystemsOfLocale ( loc ).
pub fn numbering_systems(tag: &Tag) -> Vec<String> {
    only(tag, "nu").unwrap_or_else(|| {
        let of = by_prefix(&tag.language.to_string());
        vec![of.map_or("latn", |of| of.say("nu")).to_owned()]
    })
}

/// §15.5.13 TimeZonesOfLocale ( loc ): none where the tag says no region.
pub fn time_zones(tag: &Tag) -> Option<Vec<String>> {
    let region = &tag.language.region;
    let of = ALL.text(&format!("zones/{region}")).unwrap_or_default();
    (!region.is_empty()).then(|| split(of))
}

/// §15.5.14 TextDirectionOfLocale ( loc ): by the script of the tag, or that which its language is likely written in.
pub fn is_right_to_left(tag: &Tag) -> bool {
    let script = match &tag.language.script[..] {
        "" => tag.language.maximized().unwrap_or_default().script,
        script => script.to_owned(),
    };
    ALL.text(&format!("rtl/{script}")).is_some()
}

/// §15.5.17 WeekInfoOfLocale ( loc ): the first day of a week and those of its end, Monday being 1.
pub fn week(tag: &Tag) -> (u32, Vec<u32>) {
    let region = region(tag);
    let day = |name: &str| {
        let own = ALL.text(&format!("week/{name}/{region}"));
        let day = own.unwrap_or_else(|| ALL.say(&format!("week/{name}/001")));
        number(day).expect("the table names days")
    };
    let first = said(tag, "fw").and_then(number);
    let (start, end) = (day("weekendStart"), day("weekendEnd"));
    let days = (start..start + 7).take_while(|day| *day <= end || start > end && *day <= end + 7);
    (
        first.unwrap_or_else(|| day("firstDay")),
        days.map(|day| (day - 1) % 7 + 1).collect(),
    )
}
