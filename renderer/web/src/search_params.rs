//! URL §6.2 URLSearchParams class.
//!
//! A query from outside is kept as it is: which value a name has is one question about the whole text. It is taken apart, which
//! asks at each `&` whether there is another, only where a member needs the list.

use crate::member::{Act, Built, NEW, does, web};
use crate::platform;
use crate::url as object;
use crate::url_record::{Part, answer, encodes, is_known, string, text_of};
use encoding::Encoding;
use renderer_content::code::Compare;
use renderer_content::store::Name;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop, regexp};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::measure::{self, Negative};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::pattern;
use renderer_js::property::Key;
use renderer_js::reads;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::{self, Question};
use url::form;

record! {
    /// What a URLSearchParams object keeps.
    pub struct Params = 72 {
        /// Whether `whole` may begin with a `?` that is no part of it.
        marked: u16,
        gap: u32,
        /// "List": the names and the values by turns, texts or unknowns.
        list: List,
        /// The unknown text that has not been taken apart yet, or a hole where the list stands.
        whole: Value,
        /// "URL object", or null.
        url: Value,
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Params> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a URLSearchParams has its state")
}

/// The names and the values of a known text: URL §5.1 application/x-www-form-urlencoded parsing.
fn parsed(mem: &mut Mem, text: &str) -> List {
    let mut list = Vec::new();
    for (name, value) in form::parsed(text) {
        list.extend([text::of_str(mem, &name), text::of_str(mem, &value)]);
    }
    List::default().extend(mem, list)
}

/// Gives the state the list of a text, or the text itself where it is from outside.
fn read(store: &Store, mem: &mut Mem, r: Ref<Params>, v: Value, marked: bool) {
    if is_known(mem, v) {
        let text = string(store, mem, v);
        let text = text.strip_prefix('?').filter(|_| marked).unwrap_or(&text);
        let list = parsed(mem, text);
        let new = mem.edit(r);
        (new.list, new.whole) = (list, Value::HOLE);
    } else {
        let new = mem.edit(r);
        (new.list, new.whole, new.marked) = (List::default(), v, marked.into());
    }
}

/// The object for the query of a URL object with its mark, a text or an unknown.
pub fn of_query(call: &mut Call<'_, '_>, query: Value, url: Value) -> Value {
    let (r, new) = call.mem.make::<Params>(0);
    (new.url, new.whole) = (url, Value::HOLE);
    read(call.interpreter.store, call.mem, r, query, true);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    Value::object(platform::make(
        call.interpreter,
        call.mem,
        Home::URLSearchParams,
        state,
    ))
}

/// Has the object show the query that its URL was given.
pub fn renew(store: &Store, mem: &mut Mem, params: Ref<Object>, query: Value) {
    let r = of(mem, params);
    let new = mem.edit(r);
    (new.list, new.whole) = (List::default(), Value::HOLE);
    read(store, mem, r, query, true);
}

const fn steps(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: Act::Steps(own, run),
        sets: None,
    }
}

pub const PARAMS: &[Built] = &[
    does(NEW, new),
    steps("size", 2, |s| {
        with_list(s, |s, r| {
            Ok(Made::Is(Value::int(s.mem.get(r).list.len() as i32 / 2)))
        })
    }),
    steps("append", 2, |s| {
        with_list(s, |s, r| {
            let (name, value) = (argument(s, 0), argument(s, 1));
            let list = std::mem::take(&mut s.mem.edit(r).list).extend(s.mem, [name, value]);
            Ok(Made::Changed(list))
        })
    }),
    steps("delete", 2, |s| {
        with_list(s, |s, r| {
            let found = found(s, r, argument(s, 0), argument(s, 1))?;
            let list = pairs(s.mem, r);
            let left = list.zip(found).filter(|(_, found)| !found);
            let left: Vec<Value> = left.flat_map(|(pair, _)| pair).collect();
            Ok(Made::Changed(List::default().extend(s.mem, left)))
        })
    }),
    steps("get", 2, get),
    steps("getAll", 2, |s| {
        with_list(s, |s, r| {
            let found = found(s, r, argument(s, 0), Value::HOLE)?;
            let list = pairs(s.mem, r);
            let all: Vec<Value> = list
                .zip(found)
                .filter_map(|([_, value], found)| found.then_some(value))
                .collect();
            let all = List::default().extend(s.mem, all);
            Ok(Made::Is(s.array(all)))
        })
    }),
    steps("has", 2, has),
    steps("set", 2, |s| {
        with_list(s, |s, r| {
            let found = found(s, r, argument(s, 0), Value::HOLE)?;
            let (name, value) = (argument(s, 0), argument(s, 1));
            let mut is_set = false;
            let mut list = Vec::new();
            for (pair, found) in pairs(s.mem, r).zip(found) {
                if !found {
                    list.extend(pair);
                } else if !is_set {
                    is_set = true;
                    list.extend([pair[0], value]);
                }
            }
            if !is_set {
                list.extend([name, value]);
            }
            Ok(Made::Changed(List::default().extend(s.mem, list)))
        })
    }),
    steps("sort", 2, |s| {
        with_list(s, |s, r| {
            let mut list: Vec<[Value; 2]> = pairs(s.mem, r).collect();
            if list.iter().any(|pair| !is_known(s.mem, pair[0])) {
                return Err(Next::Gap("URLSearchParams.sort() of unknown names"));
            }
            let store = s.interpreter.store;
            list.sort_by_cached_key(|pair| {
                let name = unknown::known(s.mem, pair[0]).expect("asked just now");
                text::units(store, s.mem, name)
            });
            Ok(Made::Changed(List::default().extend(s.mem, list.concat())))
        })
    }),
    steps("toString", 2, |s| match s.stage() {
        2 => Next::Return(s.at(OWN)),
        stage => {
            if stage == 0 {
                return listed(s);
            }
            let row = row(s.mem, s.object(B));
            s.run(web(s.interpreter.store).write_form, [row], OWN, 2)
        }
    }),
];

fn new(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (r, new) = call.mem.make::<Params>(0);
    (new.url, new.whole) = (Value::NULL, Value::HOLE);
    let given = call.arguments[0];
    let store = call.interpreter.store;
    if text::is_text(given) {
        let whole = unknown::whole(store, call.mem, given);
        read(store, call.mem, r, whole, true);
    } else {
        // A record's names and values by turns, or a sequence of sequences.
        let given = *call.mem.get(Row::at(given)).cells;
        let mut list = Vec::new();
        for v in (0..given.len()).filter_map(|i| given.get(call.mem, i)) {
            if text::is_text(v) {
                list.push(v);
                continue;
            }
            let pair = *call.mem.get(Row::at(v)).cells;
            if pair.len() != 2 {
                let why = "Failed to construct 'URLSearchParams': Failed to construct 'URLSearchParams': Sequence initializer must only contain pair elements";
                return Err(call.type_error(why));
            }
            list.extend((0..2).filter_map(|i| pair.get(call.mem, i)));
        }
        for v in &mut list {
            *v = unknown::whole(store, call.mem, *v);
        }
        let list = List::default().extend(call.mem, list);
        call.mem.edit(r).list = list;
    }
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let r = platform::make(call.interpreter, call.mem, Home::URLSearchParams, state);
    platform::made(call, r)
}

/// An argument of a member, a text or an unknown, or a hole.
fn argument(s: &Step<'_, '_>, i: u32) -> Value {
    let given = *s.mem.get(s.row(C)).cells;
    given.get(s.mem, i).unwrap_or(Value::HOLE)
}

/// Makes unknowns of the arguments that are from outside, once, so that each question is about the same one.
fn take_arguments(s: &mut Step<'_, '_>) {
    let given = *s.mem.get(s.row(C)).cells;
    let mut list: Vec<Value> = (0..given.len())
        .filter_map(|i| given.get(s.mem, i))
        .collect();
    for v in list.iter_mut().filter(|v| text::is_text(**v)) {
        *v = unknown::whole(s.interpreter.store, s.mem, *v);
    }
    let list = List::default().extend(s.mem, list);
    let list = Row::value(Row::of(s.mem, list));
    s.set(C, list);
}

fn pairs(mem: &Mem, r: Ref<Params>) -> impl Iterator<Item = [Value; 2]> {
    let list = *mem.get(r).list;
    (0..list.len() / 2).map(move |i| pair(mem, list, i).expect("inside of the list"))
}

fn pair(mem: &Mem, list: Cells, i: u32) -> Option<[Value; 2]> {
    Some([list.get(mem, i * 2)?, list.get(mem, i * 2 + 1)?])
}

/// What a member did with the list.
enum Made {
    Is(Value),
    Changed(List),
}

/// The first step of what needs the list of `this`: it is made if it is not there. The next stage is 1.
fn listed(s: &mut Step<'_, '_>) -> Next {
    take_arguments(s);
    let this = s.at(B);
    if s.mem.get(of(s.mem, s.object(B))).whole == Value::HOLE {
        return s.to(1);
    }
    s.run(web(s.interpreter.store).divide, [this], OWN, 1)
}

/// A member that asks whatever it asks of the path before it changes anything.
fn with_list(
    s: &mut Step<'_, '_>,
    does: fn(&mut Step<'_, '_>, Ref<Params>) -> Result<Made, Next>,
) -> Next {
    let r = of(s.mem, s.object(B));
    match s.stage() {
        0 => listed(s),
        1 => {
            s.work.charge(s.mem.get(r).list.len().into());
            match need!(does(s, r)) {
                Made::Is(v) => Next::Return(v),
                Made::Changed(list) => {
                    let now = *list;
                    s.mem.edit(r).list = list;
                    if s.mem.get(r).url == Value::NULL {
                        return Next::Return(Value::UNDEFINED);
                    }
                    // URL §6.2 "update a URLSearchParams object".
                    let row = now.copied(s.mem);
                    let row = Row::value(Row::of(s.mem, row));
                    s.run(web(s.interpreter.store).write_form, [row], OWN, 2)
                }
            }
        }
        _ => {
            let (store, url, query) = (s.interpreter.store, s.mem.get(r).url, s.at(OWN));
            let is_none = is_known(s.mem, query) && string(store, s.mem, query).is_empty();
            let query = match is_none {
                true => query,
                false => {
                    let query = text_of(store, s.mem, query);
                    need!(s.join(Value::name(store.name("?").0), query))
                }
            };
            let query = unknown::whole(store, s.mem, query);
            object::take_query(s.mem, url, query);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Which pairs of the list have the name, and the value unless it is a hole.
fn found(s: &Step<'_, '_>, r: Ref<Params>, name: Value, value: Value) -> Result<Vec<bool>, Next> {
    let all: Vec<[Value; 2]> = pairs(s.mem, r).collect();
    let mut found = Vec::with_capacity(all.len());
    for [of, with] in all {
        let mut is_one = answer(s, Question::Compare(Compare::StrictEqual, of, name))?;
        if is_one && value != Value::HOLE {
            is_one = answer(s, Question::Compare(Compare::StrictEqual, with, value))?;
        }
        found.push(is_one);
    }
    Ok(found)
}

/// The value of the first pair with the name, or null.
fn get(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    let (store, r) = (s.interpreter.store, of(s.mem, s.object(B)));
    match s.stage() {
        0 => match need!(names(s, r)) {
            None => listed(s),
            Some(false) => Next::Return(Value::NULL),
            Some(true) => s.to(3),
        },
        1 => {
            let found = need!(found(s, r, argument(s, 0), Value::HOLE));
            let mut found = pairs(s.mem, r).zip(found).filter(|(_, found)| *found);
            Next::Return(found.next().map_or(Value::NULL, |([_, value], _)| value))
        }
        3 => {
            let given = [
                Value::int(first_named(s, r)),
                s.mem.get(r).whole,
                Value::int(0),
            ];
            s.run(Machine::Find, given, FOUND, 4)
        }
        _ => {
            let (pattern, whole) = (first_named(s, r) as u32, s.mem.get(r).whole);
            let value = need!(regexp::group(s, s.at(FOUND), whole, pattern, 1));
            if value == Value::UNDEFINED {
                return Next::Return(Value::name(Name::EMPTY.0));
            }
            Next::Return(reads::form(store, s.mem, value))
        }
    }
}

fn has(s: &mut Step<'_, '_>) -> Next {
    let r = of(s.mem, s.object(B));
    match s.stage() {
        0 if argument(s, 1) == Value::HOLE => match need!(names(s, r)) {
            None => listed(s),
            Some(found) => s.return_boolean(found),
        },
        0 => listed(s),
        _ => {
            let found = need!(found(s, r, argument(s, 0), argument(s, 1)));
            s.return_boolean(found.contains(&true))
        }
    }
}

/// Whether a text that was not taken apart has a pair with the name in the first argument. None where that is not known without the
/// list.
fn names(s: &Step<'_, '_>, r: Ref<Params>) -> Result<Option<bool>, Next> {
    let whole = s.mem.get(r).whole;
    if whole == Value::HOLE || text::has_parts(s.interpreter.store, s.mem, argument(s, 0)) {
        return Ok(None);
    }
    let named = Question::Match(first_named(s, r) as u32, whole, 0);
    answer(s, named).map(Some)
}

/// The number of `spelled` for the name in the first argument.
fn first_named(s: &Step<'_, '_>, r: Ref<Params>) -> i32 {
    let store = s.interpreter.store;
    let name = text::whole(store, s.mem, argument(s, 0)).to_string();
    pattern::ready(store, &spelled(&name, s.mem.get(r).marked != 0), "") as i32
}

/// The pattern of the queries that have a pair with the name, whose first group is the value of the first such pair.
fn spelled(name: &str, marked: bool) -> String {
    let hex = |digit: u8| match char::from_digit(digit.into(), 16).expect("four bits") {
        digit @ '0'..='9' => digit.to_string(),
        digit => format!("[{digit}{}]", digit.to_ascii_uppercase()),
    };
    let mut units = String::new();
    for c in name.chars() {
        let escaped: String = c
            .encode_utf8(&mut [0; 4])
            .bytes()
            .map(|byte| format!("%{}{}", hex(byte >> 4), hex(byte & 15)))
            .collect();
        let plain: String = c
            .encode_utf16(&mut [0; 2])
            .iter()
            .map(|unit| format!("\\u{unit:04x}"))
            .collect();
        units.push_str(&match c {
            '&' | '+' | '%' | '=' => escaped,
            ' ' => format!("(?:\\+|{plain}|{escaped})"),
            _ => format!("(?:{plain}|{escaped})"),
        });
    }
    let begin = match (marked, name.starts_with('?')) {
        (false, _) => "^(?:[^&]*&)*?",
        (true, false) => "^\\??(?:[^&]*&)*?",
        // The mark is none of the name.
        (true, true) => "^(?:\\?|[^&]*&(?:[^&]*&)*?)",
    };
    // A pair without a name and without a `=` is none.
    let value = if name.is_empty() {
        "=([^&]*)"
    } else {
        "(?:=([^&]*))?"
    };
    format!("{begin}{units}{value}(?:&|$)")
}

/// The name in a pattern that [`spelled`] wrote, or none for any other.
pub fn name_in(pattern: &str) -> Option<String> {
    let mut left = [
        "^(?:[^&]*&)*?",
        "^\\??(?:[^&]*&)*?",
        "^(?:\\?|[^&]*&(?:[^&]*&)*?)",
    ]
    .iter()
    .find_map(|begin| pattern.strip_prefix(begin))?;
    let mut units: Vec<u16> = Vec::new();
    // One of the four that stand escaped alone, or the units of any other behind the parenthesis.
    while let Some(at) = left.find(['%', '\\']).filter(|at| *at <= "(?:\\+|".len()) {
        let escaped = ["%2[bB]", "%26", "%25", "%3[dD]"]
            .into_iter()
            .zip("+&%=".encode_utf16());
        if let Some((spelled, unit)) = { escaped }.find(|(spelled, _)| left.starts_with(spelled)) {
            units.push(unit);
            left = &left[spelled.len()..];
            continue;
        }
        let (own, behind) = left[at..].split_once(')')?;
        let plain = own.trim_start_matches("\\+|").split('|').next()?;
        let each = plain.split("\\u").skip(1);
        units.extend(each.filter_map(|unit| u16::from_str_radix(unit, 16).ok()));
        left = behind;
    }
    let name = String::from_utf16(&units).ok()?;
    [false, true]
        .into_iter()
        .any(|marked| spelled(&name, marked) == pattern)
        .then_some(name)
}

/// Makes the list of the object in `A`, whose text is from outside: URL §5.1 application/x-www-form-urlencoded parsing, where the
/// path is asked whether another pair follows, whether one is empty, and whether it has a value.
pub fn divide(s: &mut Step<'_, '_>) -> Next {
    const PIECES: usize = OWN;
    const AT: usize = OWN + 1;
    const LIST: usize = OWN + 2;
    const PLACE: usize = OWN + 3;
    let (store, r) = (s.interpreter.store, of(s.mem, s.object(A)));
    match s.stage() {
        0 => {
            let mut whole = s.mem.get(r).whole;
            if s.mem.get(r).marked != 0 {
                let mark = pattern::ready(store, "^\\?", "");
                if need!(answer(s, Question::Match(mark, whole, 0))) {
                    let places = [Value::int(1), Value::double(f64::INFINITY)];
                    whole = measure::cut(store, s.mem, whole, places, Negative::FromEnd);
                }
            }
            s.set_number(AT, 0.0);
            let list = Row::value(Row::of(s.mem, List::default()));
            s.set(LIST, list);
            let separator = Value::name(store.name("&").0);
            s.run(Machine::Split, [whole, separator], PIECES, 1)
        }
        _ => {
            let (pieces, at) = (s.object(PIECES), s.number(AT) as u32);
            let piece = s.interpreter.own(s.mem, pieces, Key::Index(at));
            let Some(piece) = piece.map(|piece| piece.value) else {
                let list = s.row(LIST);
                let list = std::mem::take(&mut s.mem.edit(list).cells);
                let new = s.mem.edit(r);
                (new.list, new.whole) = (list, Value::HOLE);
                return Next::Return(Value::UNDEFINED);
            };
            let empty = Value::name(Name::EMPTY.0);
            if !need!(answer(
                s,
                Question::Compare(Compare::StrictEqual, piece, empty)
            )) {
                let equals = Value::name(store.name("=").0);
                let [name, value] = match need!(reads::parted(s, piece, equals, PLACE)) {
                    Some(pair) => pair,
                    None => [piece, empty],
                };
                let pair = [name, value].map(|v| reads::form(store, s.mem, v));
                let list = s.row(LIST);
                let cells = std::mem::take(&mut s.mem.edit(list).cells).extend(s.mem, pair);
                s.mem.edit(list).cells = cells;
            }
            s.set_number(AT, f64::from(at + 1));
            Next::More
        }
    }
}

/// URL §5.2 application/x-www-form-urlencoded serializing of the list whose `Row` is in `A`, in the encoding whose number is in `B`, or
/// in UTF-8.
///
/// Residual. Not covered: an unknown in a form of another encoding, which is written in UTF-8: that is the same for all of its values in
/// ASCII. The next diff builds: an encoder of each among the ways that a text is made. Absence shows as: an endpoint whose example has
/// letters beyond ASCII in UTF-8 on a page that is not.
pub fn write(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const AT: usize = OWN + 1;
    const PART: usize = OWN + 2;
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            s.set(OUT, Value::name(Name::EMPTY.0));
            s.set_number(AT, 0.0);
            s.to(1)
        }
        1 => {
            let (list, at) = (*s.mem.get(s.row(A)).cells, s.number(AT) as u32);
            match list.get(s.mem, at) {
                Some(v) if is_known(s.mem, v) && s.at(B).as_int().unwrap_or(0) != 0 => {
                    let of = Encoding::of_number(s.at(B).as_int().unwrap_or(0) as u8);
                    let written = form::encoded_in(&string(store, s.mem, v), of);
                    let written = text::of_str(s.mem, &written);
                    s.give(PART, written, 2)
                }
                Some(v) => {
                    let (machine, given) = encodes(store, v, Part::Form);
                    s.run(machine, given, PART, 2)
                }
                None => {
                    let out = s.at(OUT);
                    Next::Return(unknown::whole(store, s.mem, out))
                }
            }
        }
        _ => {
            let at = s.number(AT) as u32;
            let mark = match at {
                0 => "",
                at if at % 2 == 1 => "=",
                _ => "&",
            };
            let part = s.at(PART);
            let part = text_of(store, s.mem, part);
            let out = need!(s.join(s.at(OUT), Value::name(store.name(mark).0)));
            let out = need!(s.join(out, part));
            s.set(OUT, out);
            s.set_number(AT, f64::from(at + 1));
            s.to(1)
        }
    }
}

/// For the iterators of a URLSearchParams: the machine that has to run before its pairs are there, and what it is given.
pub fn ready(store: &Store, mem: &Mem, params: Ref<Object>) -> Option<(Machine, Value)> {
    let is_ready = mem.get(of(mem, params)).whole == Value::HOLE;
    (!is_ready).then(|| (web(store).divide, Value::object(params)))
}

/// The list as `write` takes it.
pub fn row(mem: &mut Mem, params: Ref<Object>) -> Value {
    let list = mem.get(of(mem, params)).list.copied(mem);
    Row::value(Row::of(mem, list))
}

/// What `write` makes of a URLSearchParams whose texts are all known.
pub fn known(store: &Store, mem: &mut Mem, r: Ref<Object>) -> Option<Value> {
    let is_one = platform::implements(store, mem, r, Home::URLSearchParams);
    let r = is_one.then(|| of(mem, r))?;
    let (list, whole) = (*mem.get(r).list, mem.get(r).whole);
    let mut out = String::new();
    let mut texts = Vec::new();
    for i in 0..list.len() {
        let v = list.get(mem, i).expect("inside the list");
        texts.push(is_known(mem, v).then(|| string(store, mem, v))?);
    }
    texts
        .chunks(2)
        .for_each(|pair| form::write(&pair[0], &pair[1], &mut out));
    (whole == Value::HOLE).then(|| text::of_str(mem, &out))
}

pub fn pair_at(mem: &Mem, params: Ref<Object>, i: u32) -> Option<[Value; 2]> {
    pair(mem, *mem.get(of(mem, params)).list, i)
}

#[cfg(test)]
mod tests {
    use super::{name_in, spelled};

    #[test]
    fn a_pattern_says_its_name() {
        for name in ["", "invite", "?q", "a b", "a+b=c&d%", "\u{e9}\u{1f600}/(x)"] {
            for marked in [false, true] {
                assert_eq!(name_in(&spelled(name, marked)).as_deref(), Some(name));
            }
        }
        assert_eq!(name_in("^(?:[^&]*&)*?invite(?:&|$)"), None);
    }
}
