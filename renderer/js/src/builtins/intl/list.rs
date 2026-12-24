//! ECMA-402 §13 ListFormat Objects.

use super::settings::{Refused, Service, Settings};
use super::{joined, own_settings};
use crate::assumed::Assumed;
use crate::date::Person;
use crate::machine::native::{A, OWN};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::store::Name;
use crate::text;
use renderer_heap::{List, Value};
use renderer_locale::list;
use renderer_locale::resolve::resolve;

/// §13.1.1 Intl.ListFormat ( [ locales [ , options ] ] ), steps 5 to 12, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(tags, &person.language, &[]);
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say("type", read.word("type").unwrap_or("conjunction"));
    into.say("style", read.word("style").unwrap_or("long"));
    Ok(into)
}

/// §13.3.3 Intl.ListFormat.prototype.format ( list ), and formatToParts where `data` is 1.
pub fn format(s: &mut Step<'_, '_>) -> Next {
    const ITERATOR: usize = OWN;
    const NEXT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const ALL: usize = OWN + 3;
    let has_parts = s.data() == 1;
    let name = if has_parts { "formatToParts" } else { "format" };
    let settings = need!(own_settings(s, Service::ListFormat, name));
    // §13.5.5 StringListFromIterable ( iterable ).
    match s.stage() {
        0 => {
            let all = s.array(List::default());
            s.set(ALL, all);
            match s.at(A) == Value::UNDEFINED {
                true => s.to(6),
                false => s.run(Machine::GetIterator, [s.at(A), Value::FALSE], ITERATOR, 1),
            }
        }
        1 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 2),
        2 => s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], NOW, 3),
        3 if s.at(NOW) == Value::HOLE => s.to(6),
        3 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            if text::is_text(v) {
                let all = s.object(ALL);
                s.interpreter.push(s.mem, all, v);
                return s.to(2);
            }
            s.run(
                Machine::CloseIterator,
                [s.at(ITERATOR), Value::TRUE],
                ITERATOR,
                5,
            )
        }
        5 => {
            let shown = s.show(s.at(NOW));
            s.type_error(&format!("Iterable yielded {shown} which is not a string"))
        }
        _ => {
            let all = s.interpreter.list_of(s.mem, s.object(ALL));
            let all: Vec<String> = (0..all.len())
                .map(|i| {
                    let v = all.get(s.mem, i).expect("an element of the list");
                    String::from_utf16_lossy(&text::units(s.interpreter.store, s.mem, v))
                })
                .collect();
            s.work
                .charge(all.iter().map(|text| text.len() as u64).sum());
            let settings = Settings::of(&settings);
            let word = |name: &str| settings.word(name).expect("every ListFormat has it");
            let kind = match word("type") {
                "conjunction" => "standard",
                "disjunction" => "or",
                kind => kind,
            };
            let kind = match word("style") {
                "long" => kind.to_owned(),
                style => format!("{kind}-{style}"),
            };
            let parts = list::list(super::number::locale(&settings), &kind, &all);
            match has_parts {
                true => Next::Return(s.interpreter.parts(s.mem, &parts)),
                false => joined(s, &parts),
            }
        }
    }
}
