//! ECMA-402 §15 Locale Objects. The settings of such an object are its canonical tag alone.

use super::settings::{Refused, Service, Settings};
use super::{incompatible, settle, tag_of};
use crate::assumed::Assumed;
use crate::builtins::{Call, Stop};
use crate::convert::Unary;
use crate::machine::native::{A, B, NEW_TARGET, OWN};
use crate::machine::{Next, Step};
use crate::need;
use crate::object::{Class, ObjectValue};
use crate::realm::Intrinsic::LocalePrototype;
use crate::store::Name;
use crate::text;
use renderer_heap::{List, Value};
use renderer_locale::info;
use renderer_locale::tag::{Language, Tag};

/// The error of a tag, or a part of one, that is none.
pub fn refused() -> Refused {
    Refused::Range("Incorrect locale information provided".to_owned())
}

/// The keywords with the options that set them, but for `kn`.
const KEYWORDS: [(&str, &str); 6] = [
    ("ca", "calendar"),
    ("co", "collation"),
    ("fw", "firstDayOfWeek"),
    ("hc", "hourCycle"),
    ("kf", "caseFirst"),
    ("nu", "numberingSystem"),
];

/// §15.1.2 UpdateLanguageId ( tag, options ) and §15.1.3 MakeLocaleRecord ( tag, options, localeExtensionKeys ), of what was read:
/// the tag, which is all that there is to settle.
pub fn settled(tag: &str, read: &Settings) -> Result<Settings, Refused> {
    let mut tag = Tag::parse(tag).expect("a canonical tag is one");
    let own = &tag.language;
    let variants = own.variants.join("-");
    let parts = [
        ("language", &own.language),
        ("script", &own.script),
        ("region", &own.region),
        ("variants", &variants),
    ];
    let parts = parts.map(|(name, own)| read.word(name).unwrap_or(own));
    let said: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    tag.language = Tag::parse(&said.join("-")).ok_or_else(refused)?.language;
    for (key, name) in KEYWORDS {
        if let Some(value) = read.word(name) {
            tag.set_keyword(key, Some(value));
        }
    }
    if let Some(is_numeric) = read.truth("numeric") {
        tag.set_keyword("kn", Some(if is_numeric { "true" } else { "false" }));
    }
    let mut into = Settings::default();
    into.say("tag", &tag.canonical().to_string());
    Ok(into)
}

/// §15.1.1 Intl.Locale ( tag [ , options ] ).
pub fn construct(s: &mut Step<'_, '_>) -> Next {
    const PROTOTYPE: usize = OWN;
    const TEXT: usize = OWN + 1;
    const EMPTY: &str = "First argument to Intl.Locale constructor can't be empty or missing";
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            s.type_error("Constructor Intl.Locale requires 'new'")
        }
        0 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, PROTOTYPE, 1),
        1 => {
            let given = need!(s.assume(s.at(A), Assumed::Looked));
            if let Some(own) = tag_of(s.mem, given) {
                return s.give(A, own, 2);
            }
            if !text::is_text(given) && given.as_object().is_none() {
                return s.type_error(EMPTY);
            }
            s.convert(Unary::Text, A, 2)
        }
        2 => {
            let given = s.string(A);
            if given.is_empty() {
                return s.range_error(EMPTY);
            }
            if Tag::parse(&given).is_none() {
                return s.refused(refused());
            }
            let given = [s.at(A), s.at(B)];
            settle(s, Service::Locale, given, TEXT, 3)
        }
        _ => {
            let settings = Settings::of(&s.string(TEXT));
            let tag = settings.word("tag").expect("what a Locale has");
            let tag = text::of_str(s.mem, tag);
            let default = s.interpreter.intrinsic(s.mem, LocalePrototype);
            let above = s.at(PROTOTYPE).as_object().unwrap_or(default);
            let own = [Service::Locale.value(), tag, Value::UNDEFINED];
            let r = s.interpreter.object_of(s.mem, Class::Intl, above, &own);
            Next::Return(Value::object(r))
        }
    }
}

/// The tag of `this`.
fn own(call: &mut Call<'_, '_>, method: &str) -> Result<Tag, Stop> {
    let Some(own) = tag_of(call.mem, call.this) else {
        let shown = call.interpreter.show(call.mem, call.this);
        return Err(call.type_error(&incompatible(Service::Locale, method, &shown)));
    };
    let units = text::units(call.interpreter.store, call.mem, own);
    let tag = Tag::parse(&String::from_utf16_lossy(&units));
    Ok(tag.expect("a canonical tag is one"))
}

/// A part of the tag that is no empty one.
pub fn filled(part: &str) -> Option<String> {
    (!part.is_empty()).then(|| part.to_owned())
}

/// The type of a keyword, where ICU writes `true` for none.
pub fn keyword(tag: &Tag, key: &str) -> Option<String> {
    let value = tag.keyword(key)?;
    Some(filled(value).unwrap_or_else(|| "true".to_owned()))
}

/// What a getter says of the tag as a text.
pub fn part(
    call: &mut Call<'_, '_>,
    name: &str,
    of: fn(&Tag) -> Option<String>,
) -> Result<Value, Stop> {
    let part = of(&own(call, name)?);
    Ok(part.map_or(Value::UNDEFINED, |part| call.text(&part)))
}

/// §15.3.12 get Intl.Locale.prototype.numeric.
pub fn numeric(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let tag = own(call, "numeric")?;
    Ok(Value::boolean(tag.keyword("kn") == Some("")))
}

/// §15.3.9 Intl.Locale.prototype.maximize ( ) and §15.3.10 Intl.Locale.prototype.minimize ( ): one with another language, or with
/// its own where nothing is known of it.
pub fn changed(
    call: &mut Call<'_, '_>,
    name: &str,
    to: fn(&Language) -> Option<Language>,
) -> Result<Value, Stop> {
    let mut tag = own(call, name)?;
    tag.language = to(&tag.language).unwrap_or(tag.language);
    let tag = call.text(&tag.to_string());
    let above = call.interpreter.intrinsic(call.mem, LocalePrototype);
    let own = [Service::Locale.value(), tag, Value::UNDEFINED];
    let r = call
        .interpreter
        .object_of(call.mem, Class::Intl, above, &own);
    Ok(Value::object(r))
}

/// A list of texts, or undefined; the error is the text of a RangeError.
pub fn listed(
    call: &mut Call<'_, '_>,
    name: &str,
    of: fn(&Tag) -> Result<Option<Vec<String>>, &'static str>,
) -> Result<Value, Stop> {
    match of(&own(call, name)?) {
        Ok(all) => Ok(all.map_or(Value::UNDEFINED, |all| {
            call.interpreter.texts(call.mem, all.into_iter())
        })),
        Err(why) => Err(call.range_error(why)),
    }
}

/// §15.3.21 Intl.Locale.prototype.getTextInfo ( ).
pub fn text_info(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let is_right_to_left = info::is_right_to_left(&own(call, "getTextInfo")?);
    let direction = call.text(if is_right_to_left { "rtl" } else { "ltr" });
    Ok(call
        .interpreter
        .record(call.mem, &[("direction", direction)]))
}

/// §15.3.22 Intl.Locale.prototype.getWeekInfo ( ).
pub fn week_info(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (first, weekend) = info::week(&own(call, "getWeekInfo")?);
    let number = |day: u32| Value::int(day as i32);
    let list = List::default().extend(call.mem, weekend.into_iter().map(number));
    let weekend = call.interpreter.array(call.mem, list);
    let of = [("firstDay", number(first)), ("weekend", weekend)];
    Ok(call.interpreter.record(call.mem, &of))
}
