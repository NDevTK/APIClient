//! ECMA-402, the ECMAScript Internationalization API: §8 The Intl Object and what its objects share.

pub mod collator;
pub mod date;
pub mod duration;
pub mod list;
pub mod locale;
pub mod names;
pub mod number;
pub mod plural;
pub mod relative;
pub mod segmenter;
pub mod settings;
pub mod temporal;

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps, tag};
use crate::convert::Hint;
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::realm::Intrinsic::{self, *};
use crate::realm::key_of;
use crate::store::{HIDDEN, Name, PLAIN};
use crate::text;
use crate::unknown::known;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_locale::info;
use renderer_locale::number::Part;
use renderer_locale::range::Source;
use renderer_locale::resolve;
use renderer_temporal::zone::TimeZone;
use settings::{Service, Setting, Settings};
use std::collections::HashMap;
use std::sync::Arc;

/// The cells of an object of `Class::Intl`: the `Service` that it is of, the text of its `Settings`, and the function that its `format`
/// gives, once it was asked for.
const SERVICE: u32 = 0;
const SETTINGS: u32 = 1;
const FORMAT: u32 = 2;

pub const NATIVES: &[Native] = &[
    steps(Global, "intl locales", 1, 5, settings::locales).role(Role::Loose),
    steps(Global, "intl settings", 3, 9, settings::settings).role(Role::Loose),
    // §8.3.1 Intl.getCanonicalLocales ( locales ).
    steps(Intl, "getCanonicalLocales", 1, 1, |s| match s.stage() {
        0 => locales_of(s, A, OWN, 1),
        _ => {
            let tags = s.string(OWN);
            listed(s, tags.lines())
        }
    }),
    // §8.3.2 Intl.supportedValuesOf ( key ).
    steps(Intl, "supportedValuesOf", 1, 0, |s| match s.stage() {
        0 => s.convert(crate::convert::Unary::Text, A, 1),
        _ => {
            let key = s.string(A);
            let name = match &key[..] {
                "calendar" => "calendars",
                "collation" => "collations",
                "currency" => "currencies",
                "numberingSystem" => "systems",
                "timeZone" => "zones",
                "unit" => "units",
                _ => return s.range_error(&format!("Invalid key : {key}")),
            };
            listed(s, resolve::list(name))
        }
    }),
    constructor("DateTimeFormat", Service::DateTimeFormat)
        .constructor(DateTimeFormatConstructor, DateTimeFormatPrototype),
    constructor("NumberFormat", Service::NumberFormat)
        .constructor(NumberFormatConstructor, NumberFormatPrototype),
    constructor("PluralRules", Service::PluralRules)
        .constructor(PluralRulesConstructor, PluralRulesPrototype),
    constructor("Collator", Service::Collator).constructor(CollatorConstructor, CollatorPrototype),
    constructor("ListFormat", Service::ListFormat)
        .constructor(ListFormatConstructor, ListFormatPrototype),
    constructor("RelativeTimeFormat", Service::RelativeTimeFormat)
        .constructor(RelativeTimeFormatConstructor, RelativeTimeFormatPrototype),
    steps(Intl, "Locale", 1, 2, locale::construct).constructor(LocaleConstructor, LocalePrototype),
    now(LocalePrototype, "toString", 0, |call| {
        locale::part(call, "toString", |tag| Some(tag.to_string()))
    }),
    now(LocalePrototype, "maximize", 0, |call| {
        locale::changed(call, "maximize", |of| of.maximized())
    }),
    now(LocalePrototype, "minimize", 0, |call| {
        locale::changed(call, "minimize", |of| Some(of.minimized()))
    }),
    now(LocalePrototype, "language", 0, |call| {
        locale::part(call, "language", |tag| Some(tag.language.language.clone()))
    })
    .getter(),
    now(LocalePrototype, "script", 0, |call| {
        locale::part(call, "script", |tag| locale::filled(&tag.language.script))
    })
    .getter(),
    now(LocalePrototype, "region", 0, |call| {
        locale::part(call, "region", |tag| locale::filled(&tag.language.region))
    })
    .getter(),
    now(LocalePrototype, "variants", 0, |call| {
        locale::part(call, "variants", |tag| {
            locale::filled(&tag.language.variants.join("-"))
        })
    })
    .getter(),
    now(LocalePrototype, "baseName", 0, |call| {
        locale::part(call, "baseName", |tag| Some(tag.language.to_string()))
    })
    .getter(),
    now(LocalePrototype, "calendar", 0, |call| {
        locale::part(call, "calendar", |tag| locale::keyword(tag, "ca"))
    })
    .getter(),
    now(LocalePrototype, "caseFirst", 0, |call| {
        locale::part(call, "caseFirst", |tag| {
            tag.keyword("kf").map(str::to_owned)
        })
    })
    .getter(),
    now(LocalePrototype, "collation", 0, |call| {
        locale::part(call, "collation", |tag| locale::keyword(tag, "co"))
    })
    .getter(),
    now(LocalePrototype, "firstDayOfWeek", 0, |call| {
        locale::part(call, "firstDayOfWeek", |tag| locale::keyword(tag, "fw"))
    })
    .getter(),
    now(LocalePrototype, "hourCycle", 0, |call| {
        locale::part(call, "hourCycle", |tag| locale::keyword(tag, "hc"))
    })
    .getter(),
    now(LocalePrototype, "numeric", 0, locale::numeric).getter(),
    now(LocalePrototype, "numberingSystem", 0, |call| {
        locale::part(call, "numberingSystem", |tag| locale::keyword(tag, "nu"))
    })
    .getter(),
    now(LocalePrototype, "getCalendars", 0, |call| {
        locale::listed(call, "getCalendars", |tag| Ok(Some(info::calendars(tag))))
    }),
    now(LocalePrototype, "getCollations", 0, |call| {
        locale::listed(call, "getCollations", |tag| Ok(Some(info::collations(tag))))
    }),
    now(LocalePrototype, "getHourCycles", 0, |call| {
        locale::listed(call, "getHourCycles", |tag| {
            info::hour_cycles(tag)
                .map(Some)
                .ok_or("Internal error. Icu error.")
        })
    }),
    now(LocalePrototype, "getNumberingSystems", 0, |call| {
        locale::listed(call, "getNumberingSystems", |tag| {
            Ok(Some(info::numbering_systems(tag)))
        })
    }),
    now(LocalePrototype, "getTimeZones", 0, |call| {
        locale::listed(call, "getTimeZones", |tag| Ok(info::time_zones(tag)))
    }),
    now(LocalePrototype, "getTextInfo", 0, locale::text_info),
    now(LocalePrototype, "getWeekInfo", 0, locale::week_info),
    steps(Intl, "DisplayNames", 2, 2, construct)
        .data(Service::DisplayNames as u16)
        .constructor(DisplayNamesConstructor, DisplayNamesPrototype),
    supported(DisplayNamesConstructor, Service::DisplayNames),
    now(DisplayNamesPrototype, "resolvedOptions", 0, resolved).data(Service::DisplayNames as u16),
    steps(DisplayNamesPrototype, "of", 1, 0, names::of),
    constructor("Segmenter", Service::Segmenter)
        .constructor(SegmenterConstructor, SegmenterPrototype),
    supported(SegmenterConstructor, Service::Segmenter),
    now(SegmenterPrototype, "resolvedOptions", 0, resolved).data(Service::Segmenter as u16),
    steps(SegmenterPrototype, "segment", 1, 0, segmenter::segment),
    steps(SegmentsPrototype, "containing", 1, 2, segmenter::containing),
    now(SegmentsPrototype, "@@iterator", 0, segmenter::iterator),
    steps(SegmentIteratorPrototype, "next", 0, 1, segmenter::next),
    steps(Global, "intl segment", 3, 3, segmenter::segment_at).role(Role::Loose),
    supported(DateTimeFormatConstructor, Service::DateTimeFormat),
    supported(NumberFormatConstructor, Service::NumberFormat),
    supported(PluralRulesConstructor, Service::PluralRules),
    supported(CollatorConstructor, Service::Collator),
    supported(ListFormatConstructor, Service::ListFormat),
    supported(RelativeTimeFormatConstructor, Service::RelativeTimeFormat),
    now(DateTimeFormatPrototype, "resolvedOptions", 0, resolved)
        .data(Service::DateTimeFormat as u16),
    now(NumberFormatPrototype, "resolvedOptions", 0, resolved).data(Service::NumberFormat as u16),
    now(PluralRulesPrototype, "resolvedOptions", 0, resolved).data(Service::PluralRules as u16),
    now(CollatorPrototype, "resolvedOptions", 0, resolved).data(Service::Collator as u16),
    now(ListFormatPrototype, "resolvedOptions", 0, resolved).data(Service::ListFormat as u16),
    now(RelativeTimeFormatPrototype, "resolvedOptions", 0, resolved)
        .data(Service::RelativeTimeFormat as u16),
    now(CollatorPrototype, "compare", 0, |call| {
        bound(call, Service::Collator, "intl order")
    })
    .getter(),
    steps(Global, "intl order", 2, 0, collator::compare).role(Role::Loose),
    steps(Global, "intl compare", 3, 1, collator::compare_in).role(Role::Loose),
    steps(Global, "intl small", 1, 1, collator::cased_in).role(Role::Loose),
    steps(Global, "intl capital", 1, 1, collator::cased_in)
        .role(Role::Loose)
        .data(1),
    steps(ListFormatPrototype, "format", 1, 4, list::format),
    steps(ListFormatPrototype, "formatToParts", 1, 4, list::format).data(1),
    steps(
        RelativeTimeFormatPrototype,
        "format",
        2,
        0,
        relative::format,
    ),
    steps(
        RelativeTimeFormatPrototype,
        "formatToParts",
        2,
        0,
        relative::format,
    )
    .data(1),
    steps(DateTimeFormatPrototype, "formatToParts", 1, 1, date::parts),
    steps(NumberFormatPrototype, "formatToParts", 1, 1, number::parts),
    now(DateTimeFormatPrototype, "format", 0, |call| {
        bound(call, Service::DateTimeFormat, "intl date")
    })
    .getter(),
    now(NumberFormatPrototype, "format", 0, |call| {
        bound(call, Service::NumberFormat, "intl number")
    })
    .getter(),
    steps(Global, "intl date", 1, 1, date::format).role(Role::Loose),
    steps(Global, "intl number", 1, 1, number::format).role(Role::Loose),
    constructor("DurationFormat", Service::DurationFormat)
        .constructor(DurationFormatConstructor, DurationFormatPrototype),
    supported(DurationFormatConstructor, Service::DurationFormat),
    now(DurationFormatPrototype, "resolvedOptions", 0, resolved)
        .data(Service::DurationFormat as u16),
    steps(DurationFormatPrototype, "format", 1, 1, duration::format),
    steps(
        DurationFormatPrototype,
        "formatToParts",
        1,
        1,
        duration::format,
    )
    .data(1),
    steps(DateTimeFormatPrototype, "formatRange", 2, 0, date::range),
    steps(
        DateTimeFormatPrototype,
        "formatRangeToParts",
        2,
        0,
        date::range,
    )
    .data(1),
    range(NumberFormatPrototype, "formatRange"),
    range(NumberFormatPrototype, "formatRangeToParts"),
    steps(PluralRulesPrototype, "select", 1, 1, plural::select),
    range(PluralRulesPrototype, "selectRange"),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (Global, "Intl", Constant::Object(Intl), HIDDEN),
    tag(Intl, "Intl"),
    tag(DateTimeFormatPrototype, "Intl.DateTimeFormat"),
    tag(NumberFormatPrototype, "Intl.NumberFormat"),
    tag(PluralRulesPrototype, "Intl.PluralRules"),
    tag(CollatorPrototype, "Intl.Collator"),
    tag(ListFormatPrototype, "Intl.ListFormat"),
    tag(RelativeTimeFormatPrototype, "Intl.RelativeTimeFormat"),
    tag(LocalePrototype, "Intl.Locale"),
    tag(SegmenterPrototype, "Intl.Segmenter"),
    tag(DisplayNamesPrototype, "Intl.DisplayNames"),
    tag(DurationFormatPrototype, "Intl.DurationFormat"),
    tag(SegmentIteratorPrototype, "Segmenter String Iterator"),
];

const fn constructor(name: &'static str, service: Service) -> Native {
    steps(Intl, name, 0, 2, construct).data(service as u16)
}

const fn supported(home: Intrinsic, service: Service) -> Native {
    steps(home, "supportedLocalesOf", 1, 2, supported_locales).data(service as u16)
}

/// Residual: no range of numbers is formatted. The diff that has the ranges of UTS #35 Part 3 §3.7 builds these; until then a path that asks for a range goes on no further, for this reason.
const fn range(home: Intrinsic, name: &'static str) -> Native {
    now(home, name, 2, |_| {
        Err(Stop::Gap("a range of numbers in a format of Intl"))
    })
}

/// What the interpreter keeps of settings that it has seen: each follows from its text alone.
#[derive(Default)]
pub struct Formats {
    numbers: HashMap<String, Arc<renderer_locale::number::NumberFormat>>,
    dates: HashMap<String, Arc<renderer_locale::date::DateTimeFormat>>,
    collators: HashMap<String, Arc<renderer_locale::collate::Collator>>,
    settled: HashMap<String, String>,
    zones: HashMap<String, Arc<TimeZone>>,
}

/// How many of a kind are kept.
const KEPT: usize = 64;

fn remember<T: Clone>(all: &mut HashMap<String, T>, key: &str, make: impl FnOnce() -> T) -> T {
    if let Some(found) = all.get(key) {
        return found.clone();
    }
    if all.len() == KEPT {
        all.clear();
    }
    let made = make();
    all.insert(key.to_owned(), made.clone());
    made
}

impl Interpreter<'_> {
    /// An object with these properties.
    fn record(&mut self, mem: &mut Mem, of: &[(&str, Value)]) -> Value {
        let above = mem.get(self.realm).object_prototype;
        let r = self.object_of(mem, Class::Ordinary, above, &[]);
        for (name, value) in of {
            let name = key_of(self.store, name);
            self.add_name(mem, r, name, *value, PLAIN);
        }
        Value::object(r)
    }

    fn texts(&mut self, mem: &mut Mem, texts: impl Iterator<Item = impl AsRef<str>>) -> Value {
        let texts: Vec<Value> = texts.map(|text| text::of_str(mem, text.as_ref())).collect();
        let list = List::default().extend(mem, texts);
        self.array(mem, list)
    }

    /// What `formatToParts` gives: ECMA-402 §11.5.7 and §16.5.6.
    fn parts(&mut self, mem: &mut Mem, parts: &[Part]) -> Value {
        let parts: Vec<Value> = parts
            .iter()
            .map(|part| {
                let (kind, value) = (text::of_str(mem, part.kind), text::of_str(mem, &part.text));
                self.record(mem, &[("type", kind), ("value", value)])
            })
            .collect();
        let list = List::default().extend(mem, parts);
        self.array(mem, list)
    }
}

/// The text of the parts.
fn joined(s: &mut Step<'_, '_>, parts: &[Part]) -> Next {
    let text: String = parts.iter().map(|part| &part.text[..]).collect();
    s.work.charge(text.len() as u64);
    Next::Return(text::of_str(s.mem, &text))
}

/// What formatRange gives, or formatRangeToParts.
fn ranged(s: &mut Step<'_, '_>, parts: Vec<(Part, Source)>, has_parts: bool) -> Next {
    if !has_parts {
        let parts: Vec<Part> = parts.into_iter().map(|(part, _)| part).collect();
        return joined(s, &parts);
    }
    let mut all = List::default();
    for (part, source) in parts {
        let mut text = |of: &str| text::of_str(s.mem, of);
        let of = [
            ("type", text(part.kind)),
            ("value", text(&part.text)),
            ("source", text(source.name())),
        ];
        let part = s.interpreter.record(s.mem, &of);
        all = all.push(s.mem, part);
    }
    Next::Return(s.array(all))
}

fn listed(s: &mut Step<'_, '_>, texts: impl Iterator<Item = impl AsRef<str>>) -> Next {
    Next::Return(s.interpreter.texts(s.mem, texts))
}

fn locales_of(s: &mut Step<'_, '_>, from: usize, into: usize, then: i32) -> Next {
    let locales = s.interpreter.loose(s.mem, "intl locales", Value::UNDEFINED);
    let given = [s.at(from)];
    s.call(locales, Value::UNDEFINED, &given, into, then)
}

/// The settings of a service without locales and options.
pub fn usual(interpreter: &mut Interpreter<'_>, service: Service) -> String {
    let (person, formats) = (&interpreter.person, &mut interpreter.formats);
    remember(&mut formats.settled, &format!("{service:?}"), || {
        let settings = settings::settled(service, &[], person, &Settings::default());
        let Ok(settings) = settings else {
            unreachable!("a service that is asked for nothing refuses nothing");
        };
        settings.text()
    })
}

/// Settles what is given for locales and options into the text of `Settings`.
pub fn settle(
    s: &mut Step<'_, '_>,
    service: Service,
    given: [Value; 2],
    into: usize,
    then: i32,
) -> Next {
    if given == [Value::UNDEFINED; 2] && service != Service::DisplayNames {
        let usual = usual(s.interpreter, service);
        s.set_string(into, &usual);
        return s.to(then);
    }
    let settings = s
        .interpreter
        .loose(s.mem, "intl settings", Value::UNDEFINED);
    let given = [given[0], given[1], service.value()];
    s.call(settings, Value::UNDEFINED, &given, into, then)
}

/// §11.1.1 Intl.DateTimeFormat ( [ locales [ , options ] ] ), §16.1.1 Intl.NumberFormat and §17.1.1 Intl.PluralRules.
fn construct(s: &mut Step<'_, '_>) -> Next {
    const PROTOTYPE: usize = OWN;
    const TEXT: usize = OWN + 1;
    let service = Service::of(Value::int(s.data().into()));
    let prototype = match service {
        Service::NumberFormat => NumberFormatPrototype,
        Service::PluralRules => PluralRulesPrototype,
        Service::Collator => CollatorPrototype,
        Service::ListFormat => ListFormatPrototype,
        Service::Segmenter => SegmenterPrototype,
        Service::DisplayNames => DisplayNamesPrototype,
        Service::RelativeTimeFormat => RelativeTimeFormatPrototype,
        Service::DurationFormat => DurationFormatPrototype,
        _ => DateTimeFormatPrototype,
    };
    match s.stage() {
        0 if s.at(NEW_TARGET) != Value::UNDEFINED => {
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, PROTOTYPE, 1)
        }
        0 if matches!(
            service,
            Service::PluralRules
                | Service::ListFormat
                | Service::RelativeTimeFormat
                | Service::Segmenter
                | Service::DisplayNames
                | Service::DurationFormat
        ) =>
        {
            s.type_error(&format!("Constructor {} requires 'new'", service.name()))
        }
        0 => {
            // §11.1.1.1 ChainDateTimeFormat ( dateTimeFormat, newTarget, this ).
            let own = s.interpreter.intrinsic(s.mem, prototype);
            if inherits(s, s.at(THIS), own) {
                return Next::Gap("a constructor of Intl called as a method of one of its objects");
            }
            s.give(PROTOTYPE, Value::object(own), 1)
        }
        1 => {
            let given = [s.at(A), s.at(B)];
            settle(s, service, given, TEXT, 2)
        }
        _ => {
            let above = s.class_above(PROTOTYPE);
            let own = [service.value(), s.at(TEXT), Value::UNDEFINED];
            let r = s.interpreter.object_of(s.mem, Class::Intl, above, &own);
            Next::Return(Value::object(r))
        }
    }
}

/// Whether the prototype is above a value.
fn inherits(s: &Step<'_, '_>, v: Value, prototype: Ref<Object>) -> bool {
    let mut at = v.as_object();
    while let Some(r) = at {
        at = s.mem.get(r).prototype.some();
        if at == Some(prototype) {
            return true;
        }
    }
    false
}

/// §11.2.2 Intl.DateTimeFormat.supportedLocalesOf ( locales [ , options ] ) and the like.
fn supported_locales(s: &mut Step<'_, '_>) -> Next {
    const TAGS: usize = OWN;
    const MATCHER: usize = OWN + 1;
    match s.stage() {
        0 => locales_of(s, A, TAGS, 1),
        1 if s.at(B) == Value::UNDEFINED => s.to(4),
        1 => {
            let of = need!(s.to_object(s.at(B), "Intl"));
            let name = key_of(s.interpreter.store, "localeMatcher");
            s.get_name(Value::object(of), name, MATCHER, 2)
        }
        2 if s.at(MATCHER) == Value::UNDEFINED => s.to(4),
        2 => s.convert(crate::convert::Unary::Text, MATCHER, 3),
        3 => {
            let given = s.string(MATCHER);
            if ["lookup", "best fit"].contains(&&given[..]) {
                return s.to(4);
            }
            let service = Service::of(Value::int(s.data().into())).name();
            let text = format!(
                "Value {given} out of range for {service}.supportedLocalesOf options property localeMatcher"
            );
            s.range_error(&text)
        }
        _ => {
            let tags = s.string(TAGS);
            listed(s, tags.lines().filter(|tag| resolve::is_supported(tag)))
        }
    }
}

/// The object of a service that a method is called on.
fn this_of(mem: &Mem, this: Value, service: Service) -> Option<Ref<Object>> {
    let r = known(mem, this)?.as_object()?;
    let object = mem.get(r);
    let is_it = object.is(Class::Intl) && object.own_cell(SERVICE) == service.value();
    is_it.then_some(r)
}

/// The text of the tag of an `Intl.Locale`.
fn tag_of(mem: &Mem, v: Value) -> Option<Value> {
    let r = this_of(mem, v, Service::Locale)?;
    Some(mem.get(r).own_cell(SETTINGS))
}

/// What Chrome calls the method in the error of a `this` that is none of the service's.
fn incompatible(service: Service, method: &str, shown: &str) -> String {
    let method = match service {
        Service::NumberFormat => "UnwrapNumberFormat".to_owned(),
        Service::Collator if method == "format" => "get Intl.Collator.prototype.compare".to_owned(),
        _ => format!("{}.prototype.{method}", service.name()),
    };
    format!("Method {method} called on incompatible receiver {shown}")
}

/// The text of the settings of `this`.
fn own_settings(s: &mut Step<'_, '_>, service: Service, method: &str) -> Result<String, Next> {
    let this = s.at(THIS);
    let Some(r) = this_of(s.mem, this, service) else {
        let text = incompatible(service, method, &s.show(this));
        return Err(s.type_error(&text));
    };
    let cell = s.mem.get(r).own_cell(SETTINGS);
    let units = text::units(s.interpreter.store, s.mem, cell);
    Ok(String::from_utf16_lossy(&units))
}

/// §11.3.3 get Intl.DateTimeFormat.prototype.format and §16.3.3 get Intl.NumberFormat.prototype.format.
fn bound(call: &mut Call<'_, '_>, service: Service, name: &str) -> Result<Value, Stop> {
    let Some(r) = this_of(call.mem, call.this, service) else {
        let shown = call.interpreter.show(call.mem, call.this);
        return Err(call.type_error(&incompatible(service, "format", &shown)));
    };
    let own = call.mem.get(r).own_cell(FORMAT);
    if own != Value::UNDEFINED {
        return Ok(own);
    }
    let format = call.interpreter.loose(call.mem, name, Value::object(r));
    call.mem.edit(r).set_own_cell(FORMAT, format);
    Ok(format)
}

/// The text of the settings of the object that a function of `bound` was made with.
fn bound_settings(s: &Step<'_, '_>) -> String {
    let callee = s.object(crate::machine::native::CALLEE);
    let of = s.mem.get(callee).own_cell(1).as_object();
    let cell = s.mem.get(of.expect("an object of Intl")).own_cell(SETTINGS);
    String::from_utf16_lossy(&text::units(s.interpreter.store, s.mem, cell))
}

/// §11.3.2 Intl.DateTimeFormat.prototype.resolvedOptions ( ) and the like. A setting whose name begins with `#` is the engine's own.
fn resolved(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let service = Service::of(Value::int(call.data().into()));
    let Some(r) = this_of(call.mem, call.this, service) else {
        let shown = call.interpreter.show(call.mem, call.this);
        return Err(call.type_error(&incompatible(service, "resolvedOptions", &shown)));
    };
    let cell = call.mem.get(r).own_cell(SETTINGS);
    let units = text::units(call.interpreter.store, call.mem, cell);
    let settings = Settings::of(&String::from_utf16_lossy(&units));
    let strips = settings.word("trailingZeroDisplay") == Some("stripIfInteger");
    // V8 names of a PluralRules either the significant digits or those behind the point.
    let is_short =
        service == Service::PluralRules && settings.count("minimumSignificantDigits").is_some();
    let mut all = Vec::new();
    for (name, value) in settings.iter().filter(|(name, _)| !name.starts_with('#')) {
        if is_short && name.ends_with("FractionDigits") {
            continue;
        }
        if name == "roundingIncrement" && service == Service::PluralRules {
            let forms = plural::forms(&settings);
            all.push((
                "pluralCategories",
                call.interpreter.texts(call.mem, forms.into_iter()),
            ));
        }
        let value = match value {
            // V8 reads the priority from ICU's skeleton, which says none beside this.
            Setting::Word(_) if name == "roundingPriority" && strips => call.text("auto"),
            Setting::Word(word) => call.text(word),
            Setting::Count(count) => Value::int(*count),
            Setting::Truth(truth) => Value::boolean(*truth),
        };
        all.push((name, value));
    }
    Ok(call.interpreter.record(call.mem, &all))
}

/// The argument of a format as a primitive value: ECMAScript §7.1.1 ToPrimitive with the hint number.
fn to_primitive(s: &mut Step<'_, '_>, from: usize, then: i32) -> Next {
    let given = [s.at(from), Value::int(Hint::Number as i32)];
    s.run(Machine::ToPrimitive, given, from, then)
}

impl Formats {
    /// The time zone of an identifier that there is.
    pub fn zone(&mut self, id: &str) -> Arc<TimeZone> {
        remember(&mut self.zones, id, || {
            let of = renderer_temporal::parse::identifier(id).and_then(Result::ok);
            Arc::new(of.expect("an identifier of a time zone"))
        })
    }
}
