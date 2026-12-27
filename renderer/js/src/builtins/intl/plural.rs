//! ECMA-402 §17 PluralRules Objects.

use super::number::{digits, locale, notation, numeral, to_numeral};
use super::own_settings;
use super::settings::{Refused, Service, Settings, settle_digits};
use crate::date::Person;
use crate::machine::native::A;
use crate::machine::{Next, Step};
use crate::need;
use crate::text;
use renderer_locale::number::{Grouping, NumberFormat, Sign, Style};
use renderer_locale::plural;
use renderer_locale::resolve::resolve;

/// §17.1.1 Intl.PluralRules ( [ locales [ , options ] ] ), steps 5 to 15, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(tags, &person.language, &[]);
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say("type", read.word("type").unwrap_or("cardinal"));
    let notation = read.word("notation").unwrap_or("standard");
    into.say("notation", notation);
    if notation == "compact" {
        into.say(
            "compactDisplay",
            read.word("compactDisplay").unwrap_or("short"),
        );
    }
    let behind = settle_digits(&mut into, read, (0, 3))?;
    into.append(behind);
    Ok(into)
}

pub fn forms(settings: &Settings) -> Vec<&'static str> {
    plural::forms(locale(settings), is_ordinal(settings))
}

fn is_ordinal(settings: &Settings) -> bool {
    settings.word("type") == Some("ordinal")
}

/// §17.3.3 Intl.PluralRules.prototype.select ( value ).
pub fn select(s: &mut Step<'_, '_>) -> Next {
    let settings = need!(own_settings(s, Service::PluralRules, "select"));
    if s.stage() < 2 {
        return to_numeral(s, A);
    }
    let settings = Settings::of(&settings);
    let format = NumberFormat {
        locale: locale(&settings),
        system: "latn".to_owned(),
        style: Style::Decimal,
        digits: digits(&settings),
        notation: notation(&settings),
        grouping: Grouping::Never,
        sign: Sign::Auto,
    };
    let form = format.form(&numeral(s, s.at(A)), is_ordinal(&settings));
    Next::Return(text::of_str(s.mem, form))
}
