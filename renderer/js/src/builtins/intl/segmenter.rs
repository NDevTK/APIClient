//! ECMA-402 §19 Segmenter Objects.

use super::own_settings;
use super::settings::{Refused, Service, Settings};
use crate::builtins::{Call, Stop};
use crate::convert::Unary;
use crate::date::Person;
use crate::machine::native::{A, B, C, OWN, THIS};
use crate::machine::{Next, Step, flatten};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::realm::Intrinsic::{SegmentIteratorPrototype, SegmentsPrototype};
use crate::text;
use renderer_heap::{Ref, Value};
use renderer_locale::resolve::resolve;
use unicode::segment::{Kind, Segment};

/// The own cells of a Segments and of its iterator: the number of a granularity and a language, and the text.
const HOW: u32 = 0;
const TEXT: u32 = 1;
/// Where the next segment of an iterator begins.
const AT: u32 = 2;

const KINDS: [(&str, Kind); 3] = [
    ("grapheme", Kind::Grapheme),
    ("word", Kind::Word),
    ("sentence", Kind::Sentence),
];
/// Beside the place among `KINDS`: a Greek question mark ends a sentence.
const GREEK: i32 = 4;

/// §19.1.1 Intl.Segmenter ( [ locales [ , options ] ] ), steps 5 to 12, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(tags, &person.language, &[]);
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say(
        "granularity",
        read.word("granularity").unwrap_or("grapheme"),
    );
    Ok(into)
}

fn begin(how: Value) -> Segment {
    let how = how.as_int().expect("the number of a granularity");
    let (_, kind) = KINDS[(how & 3) as usize];
    Segment::new(kind, how & GREEK != 0)
}

/// §19.3.3 Intl.Segmenter.prototype.segment ( string ).
pub fn segment(s: &mut Step<'_, '_>) -> Next {
    let settings = need!(own_settings(s, Service::Segmenter, "segment"));
    match s.stage() {
        0 => s.convert(Unary::Text, A, 1),
        1 => {
            s.expect(A, 2);
            flatten(s, A).unwrap_or(Next::More)
        }
        _ => {
            let settings = Settings::of(&settings);
            let word = |name: &str| settings.word(name).expect("every Segmenter has it");
            let kind = KINDS
                .iter()
                .position(|(name, _)| *name == word("granularity"));
            let is_greek = word("locale").split('-').next() == Some("el");
            let how = kind.expect("one of the three") as i32 | if is_greek { GREEK } else { 0 };
            let above = s.interpreter.intrinsic(s.mem, SegmentsPrototype);
            let own = [Value::int(how), s.at(A)];
            let r = s.interpreter.object_of(s.mem, Class::Segments, above, &own);
            Next::Return(Value::object(r))
        }
    }
}

/// §19.8.1 FindBoundary ( segmenter, string, startIndex, direction ) for the end of a segment. It is given the cells `HOW` and `TEXT` and
/// where the segment begins, and gives twice the place where it ends, and one more for one like a word.
///
/// Residual: words of Chinese, Japanese, Thai, Lao, Khmer and Burmese are not found, for which ICU has dictionaries. The diff that has
/// these gives them to `unicode::segment`; until then such a text of more than one letter ends the path for this reason.
pub fn segment_at(s: &mut Step<'_, '_>) -> Next {
    const STATE: usize = OWN;
    if s.stage() == 0 {
        for i in 0..3 {
            s.set(STATE + i, Value::int(0));
        }
        return s.to(1);
    }
    let from = s.number(C) as u32;
    let length = text::len(s.interpreter.store, s.mem, s.at(B));
    let state = [0, 1, 2].map(|i| s.number(STATE + i) as u32);
    let mut segment = begin(s.at(A)).restore(state);
    let mut end = None;
    for _ in 0..text::PIECE {
        let at = from + segment.units();
        s.work.charge(1);
        if at == length {
            end = Some(segment.end());
            break;
        }
        let (c, _) = text::character(s.interpreter.store, s.mem, s.at(B), at);
        end = match segment.push(c) {
            Ok(end) => end,
            Err(_) => return Next::Gap("a word that Intl.Segmenter finds in a dictionary"),
        };
        if end.is_some() {
            break;
        }
    }
    let Some(end) = end else {
        for (i, word) in segment.save().into_iter().enumerate() {
            s.set_number(STATE + i, f64::from(word));
        }
        return s.to(1);
    };
    let end = f64::from(from + end) * 2.0;
    Next::Return(Value::number(end + f64::from(segment.is_wordlike())))
}

fn find(s: &mut Step<'_, '_>, of: Ref<Object>, from: f64, into: usize, then: i32) -> Next {
    let native = s.interpreter.loose(s.mem, "intl segment", Value::UNDEFINED);
    let cell = |i| s.mem.get(of).own_cell(i);
    let given = [cell(HOW), cell(TEXT), Value::number(from)];
    s.call(native, Value::UNDEFINED, &given, into, then)
}

/// §19.7.1 CreateSegmentDataObject ( segmenter, string, startIndex, endIndex ), with where it ends.
fn data(s: &mut Step<'_, '_>, of: Ref<Object>, from: f64, found: f64) -> (Value, f64) {
    let whole = s.mem.get(of).own_cell(TEXT);
    let end = (found / 2.0).floor();
    let part = text::cut(
        s.interpreter.store,
        s.mem,
        whole,
        from as u32,
        (end - from) as u32,
    );
    let mut all = vec![
        ("segment", part),
        ("index", Value::number(from)),
        ("input", whole),
    ];
    let how = s.mem.get(of).own_cell(HOW).as_int().expect("its number");
    if KINDS[(how & 3) as usize].1 == Kind::Word {
        all.push(("isWordLike", Value::boolean(found % 2.0 == 1.0)));
    }
    (s.interpreter.record(s.mem, &all), end)
}

/// The object of the class that a method is called on.
fn this_of(s: &mut Step<'_, '_>, class: Class, method: &str) -> Result<Ref<Object>, Next> {
    let this = s.at(THIS).as_object();
    this.filter(|r| s.mem.get(*r).is(class)).ok_or_else(|| {
        let shown = s.show(s.at(THIS));
        s.type_error(&format!(
            "Method {method} called on incompatible receiver {shown}"
        ))
    })
}

/// Whether a segment is sure to begin between two units, whatever stands before them.
fn is_sure(kind: Kind, before: u16, behind: u16) -> bool {
    let is_plain = |unit| (0x20..0x7F).contains(&unit);
    match kind {
        Kind::Grapheme => is_plain(before) && is_plain(behind),
        Kind::Word => before == 0x20 && (behind as u8).is_ascii_alphanumeric() && is_plain(behind),
        Kind::Sentence => before == 0x0A,
    }
}

/// §19.5.2.1 %IntlSegmentsPrototype%.containing ( index ): the segments from a sure beginning on, until one goes past the index.
pub fn containing(s: &mut Step<'_, '_>) -> Next {
    const FROM: usize = OWN;
    const FOUND: usize = OWN + 1;
    let of = need!(this_of(
        s,
        Class::Segments,
        "%Segments.prototype%.containing"
    ));
    let whole = s.mem.get(of).own_cell(TEXT);
    match s.stage() {
        0 => s.convert(Unary::Integer, A, 1),
        1 => {
            let index = s.number(A);
            let length = text::len(s.interpreter.store, s.mem, whole);
            if index < 0.0 || index >= f64::from(length) {
                return Next::Return(Value::UNDEFINED);
            }
            s.give(FROM, Value::number(index), 2)
        }
        2 => {
            let how = s.mem.get(of).own_cell(HOW).as_int().expect("its number");
            let kind = KINDS[(how & 3) as usize].1;
            let from = s.number(FROM) as u32;
            let begin = from.saturating_sub(text::PIECE as u32 - 1);
            let mut units = [0; text::PIECE];
            let units = &mut units[..(from + 1 - begin) as usize];
            s.work.charge(units.len() as u64);
            text::read(s.interpreter.store, s.mem, whole, begin, units);
            let mut pairs = units.windows(2);
            let sure = pairs.rposition(|pair| is_sure(kind, pair[0], pair[1]));
            let (at, then) = match sure {
                Some(at) => (begin + at as u32 + 1, 3),
                None => (begin, if begin == 0 { 3 } else { 2 }),
            };
            s.give(FROM, Value::number(f64::from(at)), then)
        }
        3 => {
            let from = s.number(FROM);
            find(s, of, from, FOUND, 4)
        }
        _ => {
            let (from, found) = (s.number(FROM), s.number(FOUND));
            let end = (found / 2.0).floor();
            if end <= s.number(A) {
                return s.give(FROM, Value::number(end), 3);
            }
            Next::Return(data(s, of, from, found).0)
        }
    }
}

/// §19.5.2.2 %IntlSegmentsPrototype% [ %Symbol.iterator% ] ( ).
pub fn iterator(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let of = call.this_of(Class::Segments, "%SegmentIsPrototype%[@@iterator]")?;
    let cell = |i| call.mem.get(of).own_cell(i);
    let own = [cell(HOW), cell(TEXT), Value::int(0)];
    let above = call
        .interpreter
        .intrinsic(call.mem, SegmentIteratorPrototype);
    let class = Class::SegmentIterator;
    let r = call.interpreter.object_of(call.mem, class, above, &own);
    Ok(Value::object(r))
}

/// §19.6.2.1 %IntlSegmentIteratorPrototype%.next ( ).
pub fn next(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    const METHOD: &str = "%SegmentIterator.prototype%.next";
    let of = need!(this_of(s, Class::SegmentIterator, METHOD));
    let from = s.mem.get(of).own_cell(AT);
    let from = from.as_number().expect("a place in the text");
    let whole = s.mem.get(of).own_cell(TEXT);
    if s.stage() == 0 {
        if from == f64::from(text::len(s.interpreter.store, s.mem, whole)) {
            let done = s.interpreter.iterator_result(s.mem, Value::UNDEFINED, true);
            return Next::Return(done);
        }
        return find(s, of, from, FOUND, 1);
    }
    let found = s.number(FOUND);
    let (made, end) = data(s, of, from, found);
    s.mem.edit(of).set_own_cell(AT, Value::number(end));
    Next::Return(s.interpreter.iterator_result(s.mem, made, false))
}
