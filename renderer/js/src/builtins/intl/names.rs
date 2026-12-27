//! ECMA-402 §12 DisplayNames Objects.

use super::number::locale;
use super::own_settings;
use super::settings::{Refused, Service, Settings};
use crate::convert::Unary;
use crate::date::Person;
use crate::machine::native::A;
use crate::machine::{Next, Step};
use crate::need;
use crate::text;
use renderer_heap::Value;
use renderer_locale::names::{FIELDS, Names};
use renderer_locale::resolve::resolve;
use renderer_locale::tag::{Tag, is_region, is_script, is_type};

/// §12.1.1 Intl.DisplayNames ( locales, options ), steps 5 to 24, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(tags, &person.language, &[]);
    let kind = read.word("type").expect("one without it was refused");
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say("style", read.word("style").unwrap_or("long"));
    into.say("type", kind);
    into.say("fallback", read.word("fallback").unwrap_or("code"));
    if kind == "language" {
        let display = read.word("languageDisplay").unwrap_or("dialect");
        into.say("languageDisplay", display);
    }
    Ok(into)
}

/// §12.3.3 Intl.DisplayNames.prototype.of ( code ), with §12.5.1 CanonicalCodeForDisplayNames ( type, code ), but that Chrome 159
/// looks for a region, a script and a calendar by the code as it is given, and takes an empty one for a script.
pub fn of(s: &mut Step<'_, '_>) -> Next {
    let settings = need!(own_settings(s, Service::DisplayNames, "of"));
    if s.stage() == 0 {
        return s.convert(Unary::Text, A, 1);
    }
    let code = s.string(A);
    let settings = Settings::of(&settings);
    let word = |name: &str| settings.word(name).expect("every DisplayNames has it");
    let names = Names {
        locale: locale(&settings),
        is_short: word("style") != "long",
    };
    let stands = word("fallback") == "code";
    s.work.charge(1 + code.len() as u64);
    let found = match word("type") {
        "language" => {
            let Some(tag) = Tag::parse(&code) else {
                return refuse(s);
            };
            // It is a language alone, without extensions.
            if tag.language.to_string().len() != code.len() {
                return refuse(s);
            }
            let is_dialect = word("languageDisplay") == "dialect";
            let language = tag.canonical().language;
            let name = names.language(&language, is_dialect, stands);
            return said(s, name.as_deref());
        }
        "region" if is_region(&code) => names.region(&code),
        "script" if is_script(&code) || code.is_empty() => names.script(&code),
        "calendar" if is_type(&code) => names.calendar(&code),
        "currency" if code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphabetic()) => {
            let code = code.to_ascii_uppercase();
            let name = names.currency(&code).map(str::to_owned);
            return said(s, name.or(stands.then_some(code)).as_deref());
        }
        "dateTimeField" if FIELDS.iter().any(|(name, _)| *name == code) => {
            names.field(&code, word("style"))
        }
        _ => return refuse(s),
    };
    said(s, found.or(stands.then_some(&code[..])))
}

fn refuse(s: &mut Step<'_, '_>) -> Next {
    s.range_error("invalid_argument")
}

fn said(s: &mut Step<'_, '_>, name: Option<&str>) -> Next {
    Next::Return(name.map_or(Value::UNDEFINED, |name| text::of_str(s.mem, name)))
}
