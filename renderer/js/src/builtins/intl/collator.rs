//! ECMA-402 §10 Collator Objects, and the methods of texts that a language changes: §20.1.

use super::settings::{Refused, Service, Setting, Settings};
use super::{Formats, bound_settings, remember, settle};
use crate::builtins::Call;
use crate::convert::Unary;
use crate::date::Person;
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, C, OWN, THIS};
use crate::machine::{Next, Step};
use crate::text;
use renderer_heap::{Mem, Value};
use renderer_locale::collate::{CaseFirst, Collator, Sensitivity, has_type, usual_type};
use renderer_locale::resolve::resolve;
use std::sync::Arc;
use unicode::normal::class;
use unicode::texts::{lowercase, uppercase};

/// §10.1.1 Intl.Collator ( [ locales [ , options ] ] ), steps 5 to 32, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let numeric = read
        .truth("numeric")
        .map(|numeric| if numeric { "true" } else { "false" });
    let keys = [
        ("co", read.word("collation")),
        ("kf", read.word("caseFirst")),
        ("kn", numeric),
    ];
    let of = resolve(tags, &person.language, &keys);
    let value = |i: usize| of.values[i].as_deref();
    let usage = read.word("usage").unwrap_or("sort");
    let own = Collator::new(&of.locale.tags(), usual_type(&of.locale.tags()));
    // Residual: `collation.mjs` leaves out `unihan`, which Chrome has for Japanese and Korean. The diff that writes it takes this away;
    // until then a page that asks for it ends its path here.
    if value(0).is_some_and(|kind| usage == "sort" && !has_type(&of.locale.tags(), kind)) {
        return Err(Refused::Gap(
            "an order of ideographs by their radicals, which collation.bin has not",
        ));
    }
    let mut tag = of.tag.clone();
    // V8 puts the collation that an option chose into the locale's own tag, but where that had one.
    let had_one = tags.iter().any(|tag| tag.contains("-co-"));
    let chosen = value(0).filter(|_| read.word("collation").is_some() && !had_one);
    if let Some(chosen) =
        chosen.filter(|chosen| usage == "sort" && !tag.contains(&format!("-co-{chosen}")))
    {
        let behind = tag.find("-u-").map(|at| tag.split_off(at + 2));
        let behind = behind.unwrap_or_default();
        let begin = if tag.ends_with("-u") { "" } else { "-u" };
        tag += &format!("{begin}-co-{chosen}{behind}");
    }
    let mut into = Settings::default();
    into.say("locale", &tag);
    into.say("usage", usage);
    into.say("sensitivity", read.word("sensitivity").unwrap_or("variant"));
    let ignores = read
        .truth("ignorePunctuation")
        .unwrap_or(own.ignores_punctuation);
    into.set("ignorePunctuation", Setting::Truth(ignores));
    into.say(
        "collation",
        value(0).filter(|_| usage == "sort").unwrap_or("default"),
    );
    into.set("numeric", Setting::Truth(value(2) == Some("true")));
    let first = match own.case_first {
        CaseFirst::Upper => "upper",
        CaseFirst::Lower => "lower",
        CaseFirst::Neither => "false",
    };
    into.say("caseFirst", value(1).unwrap_or(first));
    Ok(into)
}

fn made(settings: &Settings) -> Collator {
    let word = |name: &str| settings.word(name).expect("every collator has it");
    let tags = super::number::locale(settings).tags();
    let kind = match (word("usage"), word("collation")) {
        ("search", _) => "search",
        (_, "default") => usual_type(&tags),
        (_, kind) => kind,
    };
    let mut collator = Collator::new(&tags, kind);
    collator.sensitivity = match word("sensitivity") {
        "base" => Sensitivity::Base,
        "accent" => Sensitivity::Accent,
        "case" => Sensitivity::Case,
        _ => Sensitivity::Variant,
    };
    collator.case_first = match word("caseFirst") {
        "upper" => CaseFirst::Upper,
        "lower" => CaseFirst::Lower,
        _ => CaseFirst::Neither,
    };
    collator.is_numeric = settings.truth("numeric") == Some(true);
    collator.ignores_punctuation = settings.truth("ignorePunctuation") == Some(true);
    collator
}

impl Formats {
    pub fn collator(&mut self, settings: &str) -> Arc<Collator> {
        remember(&mut self.collators, settings, || {
            Arc::new(made(&Settings::of(settings)))
        })
    }
}

/// §10.3.3.2 CompareStrings ( collator, x, y ).
fn compared(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    settings: &str,
    [a, b]: [Value; 2],
) -> Value {
    let units = |v| text::units(interpreter.store, mem, v);
    let (a, b) = (units(a), units(b));
    let collator = interpreter.formats.collator(settings);
    Value::int(collator.compare(&a, &b) as i32)
}

/// §10.3.3.1 Collator Compare Functions.
pub fn compare(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.convert(Unary::Text, A, 1),
        1 => s.convert(Unary::Text, B, 2),
        _ => {
            let settings = bound_settings(s);
            let given = [s.at(A), s.at(B)];
            Next::Return(compared(s.interpreter, s.mem, &settings, given))
        }
    }
}

/// §20.1.1 String.prototype.localeCompare ( that [ , locales [ , options ] ] ) in the language of the person.
pub fn compare_here(call: &mut Call<'_, '_>) -> Value {
    let settings = super::usual(call.interpreter, Service::Collator);
    let given = [call.this, call.argument(0)];
    compared(call.interpreter, call.mem, &settings, given)
}

/// The same with locales or options, of two texts.
pub fn compare_in(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let given = [s.at(B), s.at(C)];
            settle(s, Service::Collator, given, OWN, 1)
        }
        _ => {
            let settings = s.string(OWN);
            let given = [s.at(THIS), s.at(A)];
            Next::Return(compared(s.interpreter, s.mem, &settings, given))
        }
    }
}

/// §20.1.2.1 TransformCase ( S, locales, targetCase ) of a text and locales that are given, to capital letters where `data` is 1.
pub fn cased_in(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return super::locales_of(s, A, OWN, 1);
    }
    let tags = s.string(OWN);
    let tag = tags
        .lines()
        .next()
        .unwrap_or(&s.interpreter.person.language)
        .to_owned();
    let is_upper = s.data() == 1;
    match transformed(s, &tag, is_upper) {
        Ok(text) => Next::Return(text),
        Err(next) => next,
    }
}

fn transformed(s: &mut Step<'_, '_>, tag: &str, is_upper: bool) -> Result<Value, Next> {
    let this = s.at(THIS);
    let units = text::units(s.interpreter.store, s.mem, this);
    match tag.split('-').next() {
        Some("tr" | "az") => {}
        // Residual: Greek capitals have no accents, and Lithuanian letters keep or lose the dot of an i. The diff that has ICU's
        // GreekUpper and the lines of SpecialCasing.txt for `lt` builds them; until then such a path stops here.
        Some("el") if is_upper => return Err(Next::Gap("the capital letters of a Greek text")),
        Some("lt") => return Err(Next::Gap("a letter case of Lithuanian")),
        _ => {
            return Ok(crate::builtins::text::cased_units(
                s.mem, this, &units, is_upper,
            ));
        }
    }
    // SpecialCasing.txt, the conditions of `tr` and `az`: an i has its dot in both cases or in none.
    let characters = char::decode_utf16(units.iter().copied());
    let mut characters: Vec<u32> = characters
        .map(|c| c.map_or_else(|error| error.unpaired_surrogate().into(), u32::from))
        .collect();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = characters.get(at) {
        at += 1;
        match (*c, is_upper) {
            (0x69, true) => out.push(0x130),
            (0x131, true) => out.push(0x49),
            (0x130, false) => out.push(0x69),
            (0x49, false) => {
                // The dot may stand behind marks that are not above the letter.
                let behind = &mut characters[at..];
                let dot = behind.iter().position(|c| *c == 0x307);
                let is_above = |c: &u32| matches!(class(*c), 0 | 230);
                match dot.filter(|dot| !behind[..*dot].iter().any(is_above)) {
                    Some(dot) => {
                        characters.remove(at + dot);
                        out.push(0x69);
                    }
                    None => out.push(0x131),
                }
            }
            (c, _) => {
                let mapped = if is_upper { uppercase(c) } else { lowercase(c) };
                match mapped {
                    Some(mapped) => out.extend_from_slice(mapped),
                    None => out.push(c),
                }
            }
        }
    }
    Ok(crate::builtins::text::of_code_points(s.mem, &out))
}
