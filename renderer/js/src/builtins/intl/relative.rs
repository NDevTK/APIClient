//! ECMA-402 §18 RelativeTimeFormat Objects.

use super::number::{locale, of_double};
use super::own_settings;
use super::settings::{Refused, Service, Settings};
use crate::convert::Unary;
use crate::date::Person;
use crate::machine::native::{A, B};
use crate::machine::{Next, Step};
use crate::need;
use crate::text;
use renderer_heap::{List, Value};
use renderer_locale::decimal::Mode;
use renderer_locale::list::{UNITS, relative};
use renderer_locale::number::{Digits, Grouping, Notation, NumberFormat, Priority, Sign, Style};
use renderer_locale::resolve::resolve;

/// §18.1.1 Intl.RelativeTimeFormat ( [ locales [ , options ] ] ), steps 4 to 17, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(
        tags,
        &person.language,
        &[("nu", read.word("numberingSystem"))],
    );
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say("style", read.word("style").unwrap_or("long"));
    into.say("numeric", read.word("numeric").unwrap_or("always"));
    into.say(
        "numberingSystem",
        of.values[0].as_deref().expect("every locale has digits"),
    );
    Ok(into)
}

/// §18.3.3 Intl.RelativeTimeFormat.prototype.format ( value, unit ), and formatToParts where `data` is 1.
pub fn format(s: &mut Step<'_, '_>) -> Next {
    let has_parts = s.data() == 1;
    let name = if has_parts { "formatToParts" } else { "format" };
    let settings = need!(own_settings(s, Service::RelativeTimeFormat, name));
    match s.stage() {
        0 => return s.convert(Unary::Number, A, 1),
        1 => return s.convert(Unary::Text, B, 2),
        _ => {}
    }
    let method = format!("{}.prototype.{name}()", Service::RelativeTimeFormat.name());
    let (value, given) = (s.number(A), s.string(B));
    // §18.5.1 SingularRelativeTimeUnit ( unit ).
    let unit = UNITS
        .iter()
        .find(|unit| given.strip_suffix('s').unwrap_or(&given) == **unit);
    let Some(unit) = unit else {
        return s.range_error(&format!("Invalid unit argument for {method} '{given}'"));
    };
    if !value.is_finite() {
        return s.range_error(&format!("Value need to be finite number for {method}"));
    }
    let settings = Settings::of(&settings);
    let word = |name: &str| {
        settings
            .word(name)
            .expect("every RelativeTimeFormat has it")
    };
    let numbers = NumberFormat {
        locale: locale(&settings),
        system: word("numberingSystem").to_owned(),
        style: Style::Decimal,
        digits: Digits {
            least_whole: 1,
            fraction: Some((0, 3)),
            significant: None,
            priority: Priority::Auto,
            increment: 1,
            mode: Mode::HalfExpand,
            strips: false,
        },
        notation: Notation::Standard,
        grouping: Grouping::Auto,
        sign: Sign::Auto,
    };
    let style = match word("style") {
        "long" => String::new(),
        style => format!("-{style}"),
    };
    let is_auto = word("numeric") == "auto";
    let parts = relative(&numbers, &style, is_auto, &of_double(value), unit);
    if !has_parts {
        let parts: Vec<_> = parts.into_iter().map(|(part, _)| part).collect();
        return super::joined(s, &parts);
    }
    let unit = text::of_str(s.mem, unit);
    let mut all = List::default();
    for (part, is_number) in parts {
        let (kind, value) = (
            text::of_str(s.mem, part.kind),
            text::of_str(s.mem, &part.text),
        );
        let of = [("type", kind), ("value", value), ("unit", unit)];
        let of = if is_number { &of[..] } else { &of[..2] };
        let part: Value = s.interpreter.record(s.mem, of);
        all = all.push(s.mem, part);
    }
    Next::Return(s.array(all))
}
