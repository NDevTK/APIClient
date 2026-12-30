//! ECMAScript §25.5 The JSON Object, with JSON.parse source text access. A text is read and written a piece at a time: what
//! is open lies in rows of the world.

use crate::builtins::{ConstantOf, Native, now, steps, tag};
use crate::convert::Unary;
use crate::keys::{TEXTS, VISIBLE};
use crate::machine::native::{A, B, C, OWN};
use crate::machine::{self, Early, Machine, Next, Step, flatten};
use crate::map::Map;
use crate::need;
use crate::number;
use crate::object::{Class, Object, ObjectValue, Row, tag as tags};
use crate::operate::{self, Kind};
use crate::pattern;
use crate::property::{Descriptor, Key, array_elements};
use crate::realm::Intrinsic::*;
use crate::spot::{self, Sort, Spot};
use crate::store::{Name, PLAIN, Store};
use crate::text::{self, Flat, View};
use crate::unknown::{self, Question, as_unknown};
use renderer_heap::{List, Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    steps(Json, "parse", 2, 5, parse),
    steps(Json, "stringify", 3, 13, stringify),
    // JSON.rawJSON ( text ) and JSON.isRawJSON ( O ).
    steps(Json, "rawJSON", 1, 1, |s| match s.stage() {
        0 => s.convert(Unary::Text, A, 1),
        1 => {
            let units = text::units(s.interpreter.store, s.mem, s.at(A));
            let edge = |unit: Option<&u16>| {
                unit.is_none_or(|unit| matches!(unit, 0x09 | 0x0A | 0x0D | 0x20 | 0x5B | 0x7B))
            };
            if edge(units.first()) || edge(units.last()) {
                return s.error(SyntaxErrorPrototype, "Invalid value for JSON.rawJSON");
            }
            s.run(Machine::ReadJson, [s.at(A)], OWN, 2)
        }
        _ => {
            let r = s
                .interpreter
                .object_of(s.mem, Class::RawJson, Ref::NONE, &[]);
            let (key, v) = (Key::Name(Name::RAW_JSON), s.at(A));
            s.interpreter.define_own(s.mem, r, key, v, PLAIN);
            s.interpreter.restrict(s.mem, r, true);
            Next::Return(Value::object(r))
        }
    }),
    now(Json, "isRawJSON", 1, |call| {
        let r = call.argument(0).as_object();
        let is = r.is_some_and(|r| call.mem.get(r).is(Class::RawJson));
        Ok(Value::boolean(is))
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[tag(Json, "JSON")];

/// What is read next.
const ANY: i32 = 0;
/// A value, or the end of an array that has none yet.
const FIRST_ELEMENT: i32 = 1;
/// A key, or the end of an object that has none yet.
const FIRST_KEY: i32 = 2;
const KEY: i32 = 3;
/// A comma or an end, behind a value.
const BEHIND: i32 = 4;

/// What stands beside a value that was read, for a reviver: a `Row` of its kind and, of a primitive value, its text and
/// itself, of an array those beside its elements, and of an object one object with those beside its properties.
const OF_PRIMITIVE: i32 = 0;
const OF_ARRAY: i32 = 1;
const OF_OBJECT: i32 = 2;

/// §25.5.1 JSON.parse ( text [ , reviver ] ).
fn parse(s: &mut Step<'_, '_>) -> Next {
    const READ: usize = OWN;
    let revives = operate::is_callable(s.mem, s.at(B));
    match s.stage() {
        0 => s.text_of(A, 1),
        1 => {
            let (store, v) = (s.interpreter.store, s.at(A));
            let mut text = v;
            if unknown::known(s.mem, v).is_none() {
                let asks = Question::Json(v);
                let answer = unknown::fixed(store, s.mem, asks);
                let Some(answer) = answer else {
                    return Next::Ask(asks);
                };
                let likely = asks.likely(store, s.mem);
                if likely != Some(answer) {
                    // The path was given an answer that the text at hand does not have.
                    return match answer {
                        true => Next::Return(spot::root(s.mem, v)),
                        false => s.error(SyntaxErrorPrototype, "Unexpected token in JSON"),
                    };
                }
                if !answer {
                    text = unknown::example(s.mem, v).expect("a text that has the answer");
                }
            }
            let given = [text, Value::boolean(revives)];
            s.run(Machine::ReadJson, given, READ, 2)
        }
        _ if !revives => Next::Return(s.at(READ)),
        _ => {
            let read = *s.mem.get(s.row(READ)).cells;
            let part = |i| {
                read.get(s.mem, i)
                    .expect("the value and what stands beside it")
            };
            let (value, beside) = (part(0), part(1));
            let above = s.mem.get(s.interpreter.realm).object_prototype;
            let holder = s.interpreter.new_object(s.mem, above);
            let key = Key::Name(Name::EMPTY);
            s.interpreter.define_own(s.mem, holder, key, value, PLAIN);
            let given = [Value::object(holder), key.kept(), beside, s.at(B)];
            s.run_last(Machine::Revive, given)
        }
    }
}

/// Reads a JSON text. With a second cell that is true the result is a `Row` of the value and what stands beside it.
pub fn read(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, E, OWN};
    /// Where it reads, and what comes next.
    const AT: usize = C;
    const NEXT: usize = D;
    /// A `Row` of what is open, in fours: the container, the key the next value is for, what stands beside, and its `Spot`.
    const OPEN: usize = E;
    /// Whether each is an array, by its class.
    const DONE: usize = OWN;
    /// The unknown whose example is read, or a hole.
    const OF: usize = OWN + 1;
    match s.stage() {
        0 => {
            let v = s.at(A);
            if as_unknown(v).is_some() {
                let example = unknown::example(s.mem, v);
                s.set(OF, v);
                s.set(A, example.expect("a text that was asked about"));
            }
            s.expect(DONE, 1);
            flatten(s, A).unwrap_or(Next::More)
        }
        1 => {
            s.set(AT, Value::int(0));
            s.set(NEXT, Value::int(ANY));
            let open = Row::of(s.mem, List::default());
            s.set(OPEN, Row::value(open));
            s.to(2)
        }
        _ => {
            let store = s.interpreter.store;
            let v = s.at(A);
            let mut reader = Reader {
                text: text::view(store, s.mem, v),
                length: text::len(store, s.mem, v),
                at: s.number(AT) as u32,
                next: s.at(NEXT).as_int().expect("what is read next"),
                whole: v,
                open: s.row(OPEN),
                beside: s.at(B) == Value::TRUE,
                of: Some(s.at(OF)).filter(|of| *of != Value::HOLE),
            };
            loop {
                match reader.token(s) {
                    Err(text) => return s.error(SyntaxErrorPrototype, &text),
                    Ok(Some(value)) => return Next::Return(value),
                    Ok(None) => {}
                }
                if s.work.is_done() || s.mem.full() {
                    break;
                }
            }
            let (at, next) = (reader.at, reader.next);
            s.set(AT, Value::int(at as i32));
            s.set(NEXT, Value::int(next));
            Next::More
        }
    }
}

struct Reader<'t> {
    text: View<'t>,
    length: u32,
    at: u32,
    next: i32,
    whole: Value,
    open: Ref<Row>,
    beside: bool,
    /// The unknown whose example this text is, if it is one's.
    of: Option<Value>,
}

impl Reader<'_> {
    fn unit(&self, mem: &Mem, at: u32) -> Option<u16> {
        (at < self.length).then(|| self.text.unit(mem, at))
    }

    fn byte(&self, mem: &Mem, at: u32) -> u8 {
        let unit = self.unit(mem, at).unwrap_or(0);
        u8::try_from(unit).unwrap_or(0)
    }

    /// Reads one token and what it completes. The value once the text is whole, or the message of the SyntaxError.
    fn token(&mut self, s: &mut Step<'_, '_>) -> Result<Option<Value>, String> {
        s.work.charge(1);
        while matches!(self.byte(s.mem, self.at), b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
        let byte = self.byte(s.mem, self.at);
        match self.next {
            BEHIND => {
                let depth = s.mem.get(self.open).cells.len();
                if depth == 0 {
                    unreachable!("a text whose value is whole has ended");
                }
                let array = self.is_array(s.mem);
                match byte {
                    b',' => self.next = if array { ANY } else { KEY },
                    b']' if array => return self.close(s),
                    b'}' if !array => return self.close(s),
                    _ => {
                        let what = if array {
                            "',' or ']' after array element"
                        } else {
                            "',' or '}' after property value"
                        };
                        return Err(self.expected(s, what));
                    }
                }
                self.at += 1;
                Ok(None)
            }
            FIRST_KEY if byte == b'}' => self.close(s),
            FIRST_KEY | KEY => {
                if byte != b'"' {
                    let what = if self.next == KEY {
                        "double-quoted property name"
                    } else {
                        "property name or '}'"
                    };
                    return Err(self.expected(s, what));
                }
                let key = self.string(s)?;
                while matches!(self.byte(s.mem, self.at), b' ' | b'\n' | b'\r' | b'\t') {
                    self.at += 1;
                }
                if self.byte(s.mem, self.at) != b':' {
                    return Err(self.expected(s, "':' after property name"));
                }
                self.at += 1;
                let key = s.interpreter.key(s.mem, key).kept();
                let open = *s.mem.get(self.open).cells;
                open.set(s.mem, open.len() - 3, key);
                self.next = ANY;
                Ok(None)
            }
            FIRST_ELEMENT if byte == b']' => self.close(s),
            _ => self.value(s, byte),
        }
    }

    fn value(&mut self, s: &mut Step<'_, '_>, byte: u8) -> Result<Option<Value>, String> {
        let from = self.at;
        let spot = self.spot(s.mem);
        let value = match byte {
            b'"' => self.string(s)?,
            b'[' | b'{' => {
                let array = byte == b'[';
                let value = if array {
                    s.array(List::default())
                } else {
                    let above = s.mem.get(s.interpreter.realm).object_prototype;
                    let object = match spot {
                        Value::HOLE => s.interpreter.new_object(s.mem, above),
                        spot => s.interpreter.object_of(s.mem, Class::Json, above, &[spot]),
                    };
                    Value::object(object)
                };
                let beside = self.beside.then(|| {
                    let mut cells = vec![Value::int(if array { OF_ARRAY } else { OF_OBJECT })];
                    if !array {
                        let named = s.interpreter.new_object(s.mem, Ref::NONE);
                        cells.push(Value::object(named));
                    }
                    let list = List::default().extend(s.mem, cells);
                    Row::value(Row::of(s.mem, list))
                });
                for cell in [value, Value::HOLE, beside.unwrap_or(Value::HOLE), spot] {
                    Row::push(s.mem, self.open, cell);
                }
                self.at += 1;
                self.next = if array { FIRST_ELEMENT } else { FIRST_KEY };
                return Ok(None);
            }
            b'-' | b'0'..=b'9' => self.number(s)?,
            _ => {
                let word = [
                    ("true", Value::TRUE),
                    ("false", Value::FALSE),
                    ("null", Value::NULL),
                ];
                let word = word
                    .into_iter()
                    .find(|(word, _)| word.as_bytes()[0] == byte);
                let Some((word, value)) = word else {
                    return Err(self.unexpected(s));
                };
                for expected in word.bytes() {
                    if self.byte(s.mem, self.at) != expected {
                        return Err(self.unexpected(s));
                    }
                    self.at += 1;
                }
                value
            }
        };
        let value = match spot.as_handle::<{ tags::STATE }, Spot>() {
            None => value,
            Some(spot) if text::is_text(value) => {
                spot::held_text(s.interpreter.store, s.mem, spot, value)
            }
            Some(spot) => spot::held(s.mem, spot, value),
        };
        let beside = if self.beside {
            let text = text::cut(s.interpreter.store, s.mem, self.whole, from, self.at - from);
            let cells = [Value::int(OF_PRIMITIVE), text, value];
            let list = List::default().extend(s.mem, cells);
            Row::value(Row::of(s.mem, list))
        } else {
            Value::HOLE
        };
        self.finish(s, value, beside)
    }

    /// The place of the value that is read next, where an unknown holds the text, or a hole.
    ///
    /// Residual: an object or an array of the text at hand is never taken to be absent or another value, and an object's keys are the
    /// example's where a page goes through them. The diff that asks that gives the container an unknown of its own; until then a page
    /// shows no path that it takes without the object, and says that it assumed the members of a JSON text.
    fn spot(&self, mem: &mut Mem) -> Value {
        let Some(of) = self.of else {
            return Value::HOLE;
        };
        let open = *mem.get(self.open).cells;
        let spot = if open.is_empty() {
            Spot::whole(mem, of)
        } else {
            let part = |i| open.get(mem, open.len() - i).expect("four for each");
            let (container, key, above) = (part(4), part(3), part(1));
            let container = container.as_object().expect("what is open");
            let key = match mem.get(container).is(Class::Array) {
                true => {
                    let elements = array_elements(mem.get(container));
                    Value::number(f64::from(mem.get(elements).length))
                }
                false => key,
            };
            let above = above.as_handle::<{ tags::STATE }, Spot>();
            Spot::member(mem, above.expect("a place for each"), key)
        };
        Value::handle::<{ tags::STATE }, _>(spot)
    }

    fn is_array(&self, mem: &Mem) -> bool {
        let open = *mem.get(self.open).cells;
        let container = open.get(mem, open.len() - 4).and_then(|v| v.as_object());
        mem.get(container.expect("what is open")).is(Class::Array)
    }

    /// The innermost container is whole.
    fn close(&mut self, s: &mut Step<'_, '_>) -> Result<Option<Value>, String> {
        self.at += 1;
        let open = *s.mem.get(self.open).cells;
        let last = open.len() - 4;
        let part = |i| open.get(s.mem, last + i).expect("four for each");
        let (value, beside, spot) = (part(0), part(2), part(3));
        if let Some(spot) = spot.as_handle::<{ tags::STATE }, Spot>()
            && let Some(r) = value.as_object().filter(|r| s.mem.get(*r).is(Class::Array))
        {
            let of = array_elements(s.mem.get(r));
            s.mem.edit(spot).length = s.mem.get(of).length;
            s.mem.edit(of).spot = spot;
        }
        let cut = std::mem::take(&mut s.mem.edit(self.open).cells).cut(s.mem, last);
        s.mem.edit(self.open).cells = cut;
        self.finish(s, value, beside)
    }

    /// Puts a value that is whole where it belongs.
    fn finish(
        &mut self,
        s: &mut Step<'_, '_>,
        value: Value,
        beside: Value,
    ) -> Result<Option<Value>, String> {
        self.next = BEHIND;
        let open = *s.mem.get(self.open).cells;
        let depth = open.len();
        if depth == 0 {
            while matches!(self.byte(s.mem, self.at), b' ' | b'\n' | b'\r' | b'\t') {
                self.at += 1;
            }
            if self.at < self.length {
                let (text, at) = ("Unexpected non-whitespace character after JSON", self.at);
                return Err(self.placed(s.mem, text, at));
            }
            if !self.beside {
                return Ok(Some(value));
            }
            let list = List::default().extend(s.mem, [value, beside]);
            return Ok(Some(Row::value(Row::of(s.mem, list))));
        }
        let part = |i| open.get(s.mem, depth - i).expect("four for each");
        let (container, key, around) = (part(4), part(3), part(2));
        let r = container.as_object().expect("what is open");
        if s.mem.get(r).is(Class::Array) {
            s.interpreter.push(s.mem, r, value);
            if self.beside {
                Row::push(s.mem, Row::at(around), beside);
            }
            return Ok(None);
        }
        let key = Key::from_kept(key);
        s.interpreter.define_own(s.mem, r, key, value, PLAIN);
        if self.beside {
            let named = s.mem.get(Row::at(around)).cells.get(s.mem, 1);
            let named = named
                .and_then(|v| v.as_object())
                .expect("what stands beside");
            s.interpreter.define_own(s.mem, named, key, beside, PLAIN);
        }
        Ok(None)
    }

    /// Reads the string that begins here.
    ///
    /// Residual: it is read in one go. The diff that keeps the units read so far in a cell rests inside of it; until then a
    /// string of megabytes takes one step.
    fn string(&mut self, s: &mut Step<'_, '_>) -> Result<Value, String> {
        self.at += 1;
        let from = self.at;
        let mut made: Option<Vec<u16>> = None;
        loop {
            let Some(unit) = self.unit(s.mem, self.at) else {
                return Err(self.placed(s.mem, "Unterminated string in JSON", self.at));
            };
            match unit {
                0x22 => break,
                0x5C => {
                    let read = |i| self.text.unit(s.mem, i);
                    let made = made.get_or_insert_with(|| (from..self.at).map(read).collect());
                    self.at += 1;
                    let unit = match self.byte(s.mem, self.at) {
                        b @ (b'"' | b'\\' | b'/') => u16::from(b),
                        b'b' => 8,
                        b'f' => 12,
                        b'n' => 10,
                        b'r' => 13,
                        b't' => 9,
                        b'u' => {
                            let mut unit = 0;
                            for _ in 0..4 {
                                self.at += 1;
                                let digit = char::from(self.byte(s.mem, self.at)).to_digit(16);
                                let Some(digit) = digit else {
                                    let text = if self.at >= self.length {
                                        "Unterminated string in JSON"
                                    } else {
                                        "Bad Unicode escape in JSON"
                                    };
                                    return Err(self.placed(s.mem, text, self.at));
                                };
                                unit = unit << 4 | digit as u16;
                            }
                            unit
                        }
                        _ => {
                            let text = if self.at >= self.length {
                                "Unterminated string in JSON"
                            } else {
                                "Bad escaped character in JSON"
                            };
                            return Err(self.placed(s.mem, text, self.at));
                        }
                    };
                    made.push(unit);
                }
                0..=0x1F => {
                    let text = "Bad control character in string literal in JSON";
                    return Err(self.placed(s.mem, text, self.at));
                }
                unit => {
                    if let Some(made) = &mut made {
                        made.push(unit);
                    }
                }
            }
            self.at += 1;
        }
        let count = self.at - from;
        self.at += 1;
        s.work.charge(u64::from(count / 16));
        Ok(match made {
            Some(units) => text::of_units(s.mem, &units),
            None => text::cut(s.interpreter.store, s.mem, self.whole, from, count),
        })
    }

    fn number(&mut self, s: &mut Step<'_, '_>) -> Result<Value, String> {
        let from = self.at;
        let negative = self.byte(s.mem, self.at) == b'-';
        self.at += u32::from(negative);
        let digits = |reader: &mut Self, mem: &Mem| {
            let from = reader.at;
            while reader.byte(mem, reader.at).is_ascii_digit() {
                reader.at += 1;
            }
            reader.at > from
        };
        let first = self.byte(s.mem, self.at);
        if !first.is_ascii_digit() {
            let text = "No number after minus sign in JSON";
            return Err(self.placed(s.mem, text, self.at));
        }
        if first == b'0' {
            self.at += 1;
            if self.byte(s.mem, self.at).is_ascii_digit() {
                return Err(self.placed(s.mem, "Unexpected number in JSON", self.at));
            }
        } else {
            digits(self, s.mem);
        }
        let mut whole = true;
        if self.byte(s.mem, self.at) == b'.' {
            (self.at, whole) = (self.at + 1, false);
            if !digits(self, s.mem) {
                let text = "Unterminated fractional number in JSON";
                return Err(self.placed(s.mem, text, self.at));
            }
        }
        if matches!(self.byte(s.mem, self.at), b'e' | b'E') {
            (self.at, whole) = (self.at + 1, false);
            self.at += u32::from(matches!(self.byte(s.mem, self.at), b'+' | b'-'));
            if !digits(self, s.mem) {
                let text = "Exponent part is missing a number in JSON";
                return Err(self.placed(s.mem, text, self.at));
            }
        }
        if whole && !negative && self.at - from <= 9 {
            let digit = |i| i32::from(self.byte(s.mem, i) - b'0');
            let v = (from..self.at).fold(0, |v, i| v * 10 + digit(i));
            return Ok(Value::int(v));
        }
        let units: Vec<u16> = (from..self.at).map(|i| self.text.unit(s.mem, i)).collect();
        Ok(Value::number(number::of_units(&units)))
    }

    /// Chrome 159's words for what stands where something else should.
    fn expected(&self, s: &Step<'_, '_>, what: &str) -> String {
        self.placed(s.mem, &format!("Expected {what} in JSON"), self.at)
    }

    fn placed(&self, mem: &Mem, text: &str, at: u32) -> String {
        let (mut line, mut column) = (1, 1);
        for i in 0..at.min(self.length) {
            let unit = self.text.unit(mem, i);
            if unit == 0x0A || unit == 0x0D && self.unit(mem, i + 1) != Some(0x0A) {
                (line, column) = (line + 1, 1);
            } else {
                column += 1;
            }
        }
        format!("{text} at position {at} (line {line} column {column})")
    }

    fn unexpected(&self, s: &Step<'_, '_>) -> String {
        /// Units of the text shown on each side of the place.
        const SHOWN: u32 = 10;
        let Some(unit) = self.unit(s.mem, self.at) else {
            return "Unexpected end of JSON input".to_owned();
        };
        let shown = |from: u32, to: u32| {
            let units: Vec<u16> = (from..to).map(|i| self.text.unit(s.mem, i)).collect();
            String::from_utf16_lossy(&units)
        };
        if self.length <= 15 {
            let whole = shown(0, self.length);
            if matches!(
                &whole[..],
                "NaN" | "Infinity" | "undefined" | "[object Object]"
            ) {
                return format!("\"{whole}\" is not valid JSON");
            }
        }
        match u8::try_from(unit).unwrap_or(0) {
            b'"' => return self.placed(s.mem, "Unexpected string in JSON", self.at),
            b'0'..=b'9' | b'-' => {
                return self.placed(s.mem, "Unexpected number in JSON", self.at);
            }
            _ => {}
        }
        let token = shown(self.at, self.at + 1);
        let (mut from, mut to) = (0, self.length);
        if self.length > 2 * SHOWN {
            from = self.at.saturating_sub(SHOWN);
            to = self.length.min(self.at + SHOWN);
        }
        let before = if from > 0 || self.length > 2 * SHOWN && self.at >= SHOWN {
            "..."
        } else {
            ""
        };
        let behind = if to < self.length { "..." } else { "" };
        let part = shown(from, to);
        format!("Unexpected token '{token}', {before}\"{part}\"{behind} is not valid JSON")
    }
}

/// §25.5.1.1 InternalizeJSONProperty ( holder, name, reviver ): the holder, the key, what stands beside the value, and the
/// reviver.
pub fn revive(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, E, OWN};
    const VALUE: usize = E;
    const KEYS: usize = OWN;
    const LENGTH: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    let key = s.key(B);
    match s.stage() {
        0 => s.get(s.at(A), key, VALUE, 1),
        1 => {
            // What the reviver changed on the way is no more what was read.
            let beside = s.at(C);
            if beside != Value::HOLE {
                let kind = s.mem.get(Row::at(beside)).cells.get(s.mem, 0);
                let array = |r: Ref<Object>| s.mem.get(r).is(Class::Array);
                let stands = match (s.at(VALUE).as_object(), kind.and_then(Value::as_int)) {
                    (Some(r), Some(OF_ARRAY)) => array(r),
                    (Some(r), Some(OF_OBJECT)) => !array(r),
                    (None, Some(OF_PRIMITIVE)) => {
                        let was = s.mem.get(Row::at(beside)).cells.get(s.mem, 2);
                        let was = was.expect("the value that was read");
                        operate::same_value(s.interpreter.store, s.mem, was, s.at(VALUE))
                    }
                    _ => false,
                };
                if !stands {
                    s.set(C, Value::HOLE);
                }
            }
            if s.at(VALUE).as_object().is_none() {
                return s.to(10);
            }
            s.set(AT, Value::int(0));
            s.run(Machine::IsArray, [s.at(VALUE)], NOW, 2)
        }
        2 if s.at(NOW) == Value::TRUE => s.get_name(s.at(VALUE), Name::LENGTH, LENGTH, 3),
        2 => {
            let which = Value::int(i32::from(TEXTS | VISIBLE));
            s.run(Machine::Keys, [s.at(VALUE), which], KEYS, 4)
        }
        3 => s.convert(Unary::Length, LENGTH, 5),
        4 => {
            let count = s.mem.get(s.row(KEYS)).cells.len();
            s.set_number(LENGTH, f64::from(count));
            s.to(5)
        }
        5 => {
            if s.number(AT) >= s.number(LENGTH) {
                return s.to(10);
            }
            let at = s.number(AT) as u32;
            let key = if s.at(KEYS) == Value::HOLE {
                s.interpreter.key(s.mem, s.frame[AT])
            } else {
                let keys = *s.mem.get(s.row(KEYS)).cells;
                Key::from_kept(keys.get(s.mem, at).expect("a key"))
            };
            let mut beside = Value::HOLE;
            if s.at(C) != Value::HOLE {
                let cells = *s.mem.get(s.row(C)).cells;
                beside = if s.at(KEYS) == Value::HOLE {
                    cells.get(s.mem, at + 1).unwrap_or(Value::HOLE)
                } else {
                    let named = cells.get(s.mem, 1).and_then(|v| v.as_object());
                    let named = named.expect("what stands beside the properties");
                    let own = s.interpreter.own(s.mem, named, key);
                    own.map_or(Value::HOLE, |own| own.value)
                };
            }
            let given = [s.at(VALUE), key.kept(), beside, s.at(D)];
            s.run(Machine::Revive, given, NOW, 6)
        }
        6 => {
            let key = if s.at(KEYS) == Value::HOLE {
                s.interpreter.key(s.mem, s.frame[AT])
            } else {
                let keys = *s.mem.get(s.row(KEYS)).cells;
                let key = keys.get(s.mem, s.number(AT) as u32);
                Key::from_kept(key.expect("a key"))
            };
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            let v = s.at(NOW);
            if v == Value::UNDEFINED {
                let given = [s.at(VALUE), key.kept(), Value::FALSE];
                return s.run(Machine::Delete, given, NOW, 5);
            }
            // A property that refuses the value is left as it is.
            let to = crate::convert::descriptor_row(s.mem, &Descriptor::data(v, PLAIN));
            let given = [s.at(VALUE), key.kept(), to, Value::TRUE];
            s.run(Machine::Define, given, NOW, 5)
        }
        _ => {
            let above = s.mem.get(s.interpreter.realm).object_prototype;
            let context = s.interpreter.new_object(s.mem, above);
            if s.at(C) != Value::HOLE && s.at(VALUE).as_object().is_none() {
                let source = s.mem.get(s.row(C)).cells.get(s.mem, 1);
                let source = source.expect("the text of the value");
                let key = Key::Name(Name::SOURCE);
                s.interpreter.define_own(s.mem, context, key, source, PLAIN);
            }
            let name = key.value(s.mem);
            let given = [name, s.at(VALUE), Value::object(context)];
            let given = crate::call::Args::of_slice(s.mem, &given);
            super::tail(s.at(D), s.at(A), given)
        }
    }
}

/// §25.5.2 JSON.stringify ( value [ , replacer [ , space ] ] ).
fn stringify(s: &mut Step<'_, '_>) -> Next {
    /// The property that is written: its holder, its key and its value.
    const HOLDER: usize = OWN;
    const KEY: usize = OWN + 1;
    const VALUE: usize = A;
    const REPLACER: usize = B;
    /// The text of one level, or undefined for none.
    const GAP: usize = C;
    /// The text so far, a `Flat`.
    const OUT: usize = OWN + 2;
    /// A `Row` of what is open, in fours: the object, its keys or a hole for an array, how many, and which is next.
    const OPEN: usize = OWN + 3;
    /// A `Map` of what is open, to find a circle.
    const INSIDE: usize = OWN + 4;
    /// The keys that a replacer names, as a `Row`, and a `Map` of them.
    const KEYS: usize = OWN + 5;
    const NOW: usize = OWN + 6;
    const AT: usize = OWN + 7;
    const LENGTH: usize = OWN + 8;
    /// Whether the innermost has a member already.
    const ANY: usize = OWN + 9;
    const SEEN: usize = OWN + 10;
    /// The text up to the last unknown, which the one in `OUT` goes on.
    const BEFORE: usize = OWN + 11;
    /// What the replacer is given in the place of the value, or a hole.
    const STANDS: usize = OWN + 12;
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            let replacer = s.at(REPLACER);
            if replacer.as_object().is_none() || operate::is_callable(s.mem, replacer) {
                return s.to(6);
            }
            s.run(Machine::IsArray, [replacer], NOW, 1)
        }
        1 if s.at(NOW) != Value::TRUE => s.to(6),
        1 => {
            let keys = Row::of(s.mem, List::default());
            s.set(KEYS, Row::value(keys));
            let seen = Map::new(s.mem);
            s.set(SEEN, Value::handle::<{ tags::STATE }, _>(seen));
            s.set(AT, Value::int(0));
            s.get_name(s.at(REPLACER), Name::LENGTH, LENGTH, 2)
        }
        2 => s.convert(Unary::Length, LENGTH, 3),
        3 => {
            if s.number(AT) >= s.number(LENGTH) {
                return s.to(6);
            }
            let key = s.interpreter.key(s.mem, s.frame[AT]);
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.get(s.at(REPLACER), key, NOW, 4)
        }
        4 => {
            let v = s.at(NOW);
            let names = v.as_number().is_some()
                || text::is_text(v)
                || primitive(s.mem, v).is_some_and(|v| v.as_number().is_some() || text::is_text(v));
            if names {
                s.convert(Unary::Text, NOW, 5)
            } else {
                s.to(3)
            }
        }
        5 => {
            let key = s.interpreter.key(s.mem, s.frame[NOW]).kept();
            let seen = s
                .at(SEEN)
                .as_handle::<{ tags::STATE }, Map>()
                .expect("the keys");
            if Map::find(store, s.mem, seen, key).is_none() {
                Map::add(store, s.mem, seen, key, Value::TRUE, Value::HOLE);
                let keys = s.row(KEYS);
                Row::push(s.mem, keys, key);
            }
            s.to(3)
        }
        6 => match primitive(s.mem, s.at(GAP)) {
            Some(v) if v.as_number().is_some() => s.convert(Unary::Number, GAP, 7),
            Some(v) if text::is_text(v) => s.convert(Unary::Text, GAP, 7),
            _ => s.to(7),
        },
        7 => {
            let gap = s.at(GAP);
            let gap = if let Some(count) = gap.as_number() {
                let count = crate::convert::integer(count).clamp(0.0, 10.0);
                vec![0x20; count as usize]
            } else if text::is_text(gap) {
                let mut units = text::units(store, s.mem, gap);
                units.truncate(10);
                units
            } else {
                Vec::new()
            };
            let gap = if gap.is_empty() {
                Value::UNDEFINED
            } else {
                text::of_units(s.mem, &gap)
            };
            s.set(GAP, gap);
            let out = Flat::begin(s.mem);
            s.set(OUT, Value::handle::<{ tags::STATE }, _>(out));
            let open = Row::of(s.mem, List::default());
            s.set(OPEN, Row::value(open));
            let inside = Map::new(s.mem);
            s.set(INSIDE, Value::handle::<{ tags::STATE }, _>(inside));
            if !operate::is_callable(s.mem, s.at(REPLACER)) {
                s.set(REPLACER, Value::UNDEFINED);
            }
            let above = s.mem.get(s.interpreter.realm).object_prototype;
            let holder = s.interpreter.new_object(s.mem, above);
            let (key, v) = (Key::Name(Name::EMPTY), s.at(VALUE));
            s.interpreter.define_own(s.mem, holder, key, v, PLAIN);
            s.set(HOLDER, Value::object(holder));
            s.set(KEY, key.kept());
            s.to(10)
        }
        // §25.5.2.2 SerializeJSONProperty ( state, key, holder ).
        10 => {
            let v = s.at(VALUE);
            let is_open = matches!(unknown::example(s.mem, v), None | Some(Value::UNDEFINED));
            if spot::of(s.mem, v).is_some() && unknown::known(s.mem, v).is_none() && is_open {
                if unknown::sort(s.mem, v).is_none() {
                    // Whatever is there has a text, and which members it has is not asked for that.
                    //
                    // Residual: what a page reads from that text again is not known to be what is there. The next diff keeps the place
                    // beside the text. Absence shows as: a page that copies its state by JSON asks for the members under another name.
                    if need!(s.ask_whether(Question::Is(v, Sort::Nothing))) {
                        return s.give(VALUE, Value::UNDEFINED, 10);
                    }
                    return s.to(12);
                }
                return match unknown::known(s.mem, v) {
                    Some(known) => s.give(VALUE, known, 10),
                    // One of a primitive sort, which has no `toJSON`.
                    None => s.to(12),
                };
            }
            match operate::kind(v) {
                // One that is read from JSON has no function of its own, so another text says nothing else here.
                Kind::Object(r)
                    if s.mem.get(r).is(Class::Json)
                        && s.interpreter
                            .own(s.mem, r, Key::Name(Name::TO_JSON))
                            .is_none() =>
                {
                    let above = s.mem.get(r).prototype.some();
                    let above = above.map_or(Value::UNDEFINED, Value::object);
                    match above {
                        Value::UNDEFINED => s.to(12),
                        above => s.get_name(above, Name::TO_JSON, NOW, 11),
                    }
                }
                Kind::Object(_) | Kind::BigInt(_) => s.get_name(v, Name::TO_JSON, NOW, 11),
                _ => s.to(12),
            }
        }
        11 if operate::is_callable(s.mem, s.at(NOW)) => {
            let key = s.key(KEY).value(s.mem);
            s.call(s.at(NOW), s.at(VALUE), &[key], VALUE, 12)
        }
        11 => s.to(12),
        12 if s.at(REPLACER) != Value::UNDEFINED => {
            let key = s.key(KEY).value(s.mem);
            let v = s.at(VALUE);
            // JSON has a text for what nobody gave, of which nothing is known, whatever a replacer would take that for: one that writes "$WINDOW" for a window
            // looks for members, and each would be one of the value from then on. It has the text to look at.
            let is_open = spot::of(s.mem, v).is_some() && unknown::known(s.mem, v).is_none();
            let is_nobodys = is_open && spot::may_be_function(store, s.mem, v)
                || spot::is_given_object(store, s.mem, v);
            if !is_nobodys {
                return s.call(s.at(REPLACER), s.at(HOLDER), &[key, v], VALUE, 13);
            }
            let stands = unknown::without_example(store, s.mem, &[v], Sort::Text);
            s.set(STANDS, stands);
            s.call(s.at(REPLACER), s.at(HOLDER), &[key, stands], NOW, 19)
        }
        19 => {
            let new = s.at(NOW);
            if new != s.at(STANDS) {
                s.set(VALUE, new);
            }
            s.to(13)
        }
        12 => s.to(13),
        13 => {
            let v = s.at(VALUE);
            match v.as_object().and_then(|_| primitive(s.mem, v)) {
                Some(of) if of.as_number().is_some() => s.convert(Unary::Number, VALUE, 14),
                Some(of) if text::is_text(of) => s.convert(Unary::Text, VALUE, 14),
                Some(of) if of.as_symbol().is_none() => s.give(VALUE, of, 14),
                _ => s.to(14),
            }
        }
        14 => {
            let v = s.at(VALUE);
            let raw = |mem: &Mem| v.as_object().filter(|r| mem.get(*r).is(Class::RawJson));
            let mut units: Vec<u16> = Vec::new();
            let mut opens = false;
            // What an unknown is written as, behind the units.
            let mut piece = None;
            let mut say = |text: &str| units.extend(text.bytes().map(u16::from));
            let written;
            let nothing = match operate::kind(v) {
                Kind::Undefined | Kind::Symbol(_) => true,
                Kind::Null => {
                    say("null");
                    false
                }
                Kind::Boolean(v) => {
                    say(if v { "true" } else { "false" });
                    false
                }
                Kind::Number(v) => {
                    written = number::text(v);
                    say(if v.is_finite() { &written } else { "null" });
                    false
                }
                Kind::Text(v) if text::has_parts(store, s.mem, v) => {
                    piece = Some(need!(quoted(s, v, v)));
                    false
                }
                Kind::Text(v) => {
                    quote(&text::units(store, s.mem, v), &mut units);
                    false
                }
                Kind::BigInt(_) => return s.type_error("Do not know how to serialize a BigInt"),
                Kind::Unknown(_) => {
                    piece = need!(of_unknown(s, v));
                    piece.is_none()
                }
                Kind::Object(r) => match raw(s.mem) {
                    Some(r) => {
                        let v = s.interpreter.get_now(s.mem, r, Key::Name(Name::RAW_JSON));
                        units = text::units(store, s.mem, v);
                        false
                    }
                    None if s.mem.get(r).is_callable() => true,
                    None => {
                        opens = true;
                        false
                    }
                },
            };
            let open = *s.mem.get(s.row(OPEN)).cells;
            let depth = open.len() / 4;
            let in_array = depth > 0 && open.get(s.mem, open.len() - 3) == Some(Value::HOLE);
            if nothing && depth == 0 {
                return Next::Return(Value::UNDEFINED);
            }
            if nothing && !in_array {
                return s.to(20);
            }
            if nothing {
                units.extend("null".bytes().map(u16::from));
            }
            let key = (!in_array && depth > 0).then(|| s.at(KEY));
            let open_key = key.filter(|key| as_unknown(*key).is_some());
            let quoted_key = match open_key {
                Some(key) => need!(of_unknown(s, key)),
                None => None,
            };
            if depth > 0 {
                let mut before = Vec::with_capacity(units.len() + 32);
                if s.at(ANY) == Value::TRUE {
                    before.push(u16::from(b','));
                }
                s.set(ANY, Value::TRUE);
                line(s, GAP, depth as usize, &mut before);
                if let Some(key) = key {
                    if let Some(quoted) = quoted_key {
                        write(s, OUT, &before);
                        need!(append(s, OUT, BEFORE, quoted));
                        before.clear();
                    } else {
                        let key = s.interpreter.key(s.mem, key).value(s.mem);
                        quote(&text::units(store, s.mem, key), &mut before);
                    }
                    before.push(u16::from(b':'));
                    if s.at(GAP) != Value::UNDEFINED {
                        before.push(0x20);
                    }
                }
                before.extend_from_slice(&units);
                units = before;
            }
            write(s, OUT, &units);
            if let Some(piece) = piece {
                need!(append(s, OUT, BEFORE, piece));
            }
            if !opens {
                return s.to(20);
            }
            let inside = s
                .at(INSIDE)
                .as_handle::<{ tags::STATE }, Map>()
                .expect("what is open");
            if Map::find(store, s.mem, inside, v).is_some() {
                let text = circle(s, OPEN, KEY, v);
                return s.type_error(&text);
            }
            Map::add(store, s.mem, inside, v, Value::TRUE, Value::HOLE);
            s.run(Machine::IsArray, [v], NOW, 15)
        }
        15 if s.at(NOW) == Value::TRUE => {
            s.set(NOW, Value::HOLE);
            s.get_name(s.at(VALUE), Name::LENGTH, LENGTH, 16)
        }
        15 => match s.at(KEYS) {
            Value::HOLE => {
                let which = Value::int(i32::from(TEXTS | VISIBLE));
                s.run(Machine::Keys, [s.at(VALUE), which], NOW, 17)
            }
            keys => s.give(NOW, keys, 17),
        },
        16 => s.convert(Unary::Length, LENGTH, 18),
        17 => {
            let count = s.mem.get(s.row(NOW)).cells.len();
            s.set_number(LENGTH, f64::from(count));
            s.to(18)
        }
        18 => {
            let open = s.row(OPEN);
            let array = s.at(NOW) == Value::HOLE;
            if s.at(LENGTH).as_number() == Some(0.0)
                && let Some(of) = nobodys(store, s.mem, s.at(VALUE))
            {
                // The brackets are of what nobody has, and none of the page's own.
                let brackets = text::of_str(s.mem, if array { "[]" } else { "{}" });
                let piece = unknown::derived_text(s.mem, &[of], brackets);
                need!(append(s, OUT, BEFORE, piece));
                let inside = s.at(INSIDE).as_handle::<{ tags::STATE }, Map>();
                let inside = inside.expect("what is open");
                let position = Map::find(store, s.mem, inside, s.at(VALUE));
                Map::remove(store, s.mem, inside, position.expect("it was put there"));
                s.set(ANY, Value::TRUE);
                return s.to(20);
            }
            for v in [s.at(VALUE), s.at(NOW), s.at(LENGTH), Value::int(0)] {
                Row::push(s.mem, open, v);
            }
            write(s, OUT, &[u16::from(if array { b'[' } else { b'{' })]);
            s.set(ANY, Value::FALSE);
            s.to(20)
        }
        // The next member of the innermost, or its end.
        _ => {
            let row = s.row(OPEN);
            let open = *s.mem.get(row).cells;
            let depth = open.len() / 4;
            if depth == 0 {
                let text = need!(so_far(s, OUT, BEFORE));
                // Whatever is unknown of it, it is not the empty text.
                unknown::is_never_empty(s.mem, text);
                return Next::Return(text);
            }
            let part = |i| open.get(s.mem, (depth - 1) * 4 + i).expect("four for each");
            let (of, keys, count, at) = (part(0), part(1), part(2), part(3));
            let at = at.as_number().expect("which is next");
            let array = keys == Value::HOLE;
            if at < count.as_number().expect("how many there are") {
                open.set(s.mem, (depth - 1) * 4 + 3, Value::number(at + 1.0));
                let key = if array {
                    s.interpreter.key(s.mem, Value::number(at))
                } else {
                    let keys = *s.mem.get(Row::at(keys)).cells;
                    Key::from_kept(keys.get(s.mem, at as u32).expect("a key"))
                };
                s.set(HOLDER, of);
                s.set(KEY, key.kept());
                return s.get(of, key, VALUE, 10);
            }
            let cut = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, (depth - 1) * 4);
            s.mem.edit(row).cells = cut;
            let inside = s
                .at(INSIDE)
                .as_handle::<{ tags::STATE }, Map>()
                .expect("what is open");
            let position = Map::find(store, s.mem, inside, of).expect("it was open");
            Map::remove(store, s.mem, inside, position);
            let mut units = Vec::new();
            if s.at(ANY) == Value::TRUE {
                line(s, GAP, depth as usize - 1, &mut units);
            }
            units.push(u16::from(if array { b']' } else { b'}' }));
            write(s, OUT, &units);
            s.set(ANY, Value::TRUE);
            s.to(20)
        }
    }
}

/// The value as an unknown that stands where it does, of an object or an array which a path goes on with in the place of one that nobody gave.
fn nobodys(store: &Store, mem: &mut Mem, v: Value) -> Option<Value> {
    let of = spot::stands_at(mem, v).or_else(|| spot::elements_at(mem, v))?;
    let of = spot::held(mem, of, Value::HOLE);
    spot::may_be_function(store, mem, of).then_some(of)
}

/// The text up to here: what stands in the cell `before`, if anything does, and the units in `out`.
fn so_far(s: &mut Step<'_, '_>, out: usize, before: usize) -> Result<Value, Next> {
    let out = s.at(out).as_handle::<{ tags::STATE }, Flat>();
    let text = Flat::end(s.mem, out.expect("the text"));
    match s.at(before) {
        Value::HOLE => Ok(text),
        before => s.join(before, text),
    }
}

/// Adds a text that an unknown has part in behind what is written.
fn append(s: &mut Step<'_, '_>, out: usize, before: usize, piece: Value) -> Early<()> {
    let so_far = so_far(s, out, before)?;
    let joined = s.join(so_far, piece)?;
    s.set(before, joined);
    let begun = Flat::begin(s.mem);
    s.set(out, Value::handle::<{ tags::STATE }, _>(begun));
    Ok(())
}

/// The texts whose quoted form is themselves between two quotes.
const UNESCAPED: &str = r#"^[^"\\\x00-\x1f\ud800-\udfff]*$"#;

/// §25.5.2.2 SerializeJSONProperty of an unknown primitive, `None` where nothing is written for it.
///
/// A text is written as its units where none has to be escaped, which is asked of the path: whatever text it is, it stands
/// between the quotes then. Of another text, and of a value that is none, the quoted form is the example's.
fn of_unknown(s: &mut Step<'_, '_>, v: Value) -> Result<Option<Value>, Next> {
    let store = s.interpreter.store;
    let Some(example) = unknown::example(s.mem, v) else {
        return Ok(Some(unknown::without_example(
            store,
            s.mem,
            &[v],
            Sort::Text,
        )));
    };
    if unknown::known(s.mem, v).is_none() && text::is_text(example) {
        let plain = Question::Match(pattern::ready(store, UNESCAPED, ""), v, 0);
        match unknown::fixed(store, s.mem, plain) {
            None => return Err(Next::Ask(plain)),
            Some(_) => return quoted(s, v, example).map(Some),
        }
    }
    let mut units: Vec<u16> = Vec::new();
    match operate::kind(example) {
        Kind::Undefined | Kind::Symbol(_) => return Ok(None),
        Kind::Text(v) => quote(&text::units(store, s.mem, v), &mut units),
        Kind::Object(_) | Kind::Unknown(_) | Kind::BigInt(_) => {
            return Err(Next::Gap("JSON.stringify of an unknown object"));
        }
        kind => {
            let finite = !matches!(kind, Kind::Number(v) if !v.is_finite());
            let text = operate::text_of(s.mem, example).ok().filter(|_| finite);
            match text {
                Some(text) => units = text::units(store, s.mem, text),
                None => units.extend("null".bytes().map(u16::from)),
            }
        }
    }
    let text = text::of_units(s.mem, &units);
    Ok(Some(unknown::derived_text(s.mem, &[v], text)))
}

/// The quoted form of `v`, whose units are those of `text`: `v` itself between the quotes where none of them has to be escaped.
fn quoted(s: &mut Step<'_, '_>, v: Value, text: Value) -> Result<Value, Next> {
    let store = s.interpreter.store;
    let mut units = Vec::new();
    quote(&text::units(store, s.mem, text), &mut units);
    let mark = text::of_str(s.mem, "\"");
    let inside = if units.len() as u32 == text::len(store, s.mem, text) + 2 {
        v
    } else {
        let escaped = text::of_units(s.mem, &units[1..units.len() - 1]);
        unknown::derived_text(s.mem, &[v], escaped)
    };
    let text = s.join(mark, inside)?;
    s.join(text, mark)
}

/// The primitive value of a Number, String, Boolean or BigInt object, or the value itself where it is no object.
fn primitive(mem: &Mem, v: Value) -> Option<Value> {
    match v.as_object() {
        None => Some(v),
        Some(r) => {
            let object = mem.get(r);
            let wraps = matches!(object.class(), Class::Primitive | Class::Text);
            wraps.then(|| object.own_cell(0))
        }
    }
}

/// A new line and as many levels, where there is a text for one.
fn line(s: &Step<'_, '_>, gap: usize, depth: usize, units: &mut Vec<u16>) {
    if s.at(gap) != Value::UNDEFINED {
        units.push(0x0A);
        let gap = text::units(s.interpreter.store, s.mem, s.at(gap));
        for _ in 0..depth {
            units.extend_from_slice(&gap);
        }
    }
}

fn write(s: &mut Step<'_, '_>, out: usize, units: &[u16]) {
    s.work.charge(1 + (units.len() / 16) as u64);
    let out = s.at(out).as_handle::<{ tags::STATE }, Flat>();
    Flat::write(s.mem, out.expect("the text"), units);
}

/// §25.5.2.3 QuoteJSONString ( value ).
pub fn quote(units: &[u16], out: &mut Vec<u16>) {
    let quote = u16::from(b'"');
    out.reserve(units.len() + 2);
    out.push(quote);
    let ends = |unit: &u16| matches!(*unit, 0..=0x1F | 0x22 | 0x5C | 0xD800..=0xDFFF);
    let mut at = 0;
    while at < units.len() {
        let rest = &units[at..];
        let run = rest.iter().position(ends).unwrap_or(rest.len());
        out.extend_from_slice(&rest[..run]);
        at += run;
        let mut say = |text: &str| out.extend(text.bytes().map(u16::from));
        match units.get(at..) {
            None | Some([]) => {}
            // A surrogate pair stands as it is.
            Some([lead @ 0xD800..=0xDBFF, trail @ 0xDC00..=0xDFFF, ..]) => {
                out.extend([*lead, *trail]);
                at += 2;
            }
            Some([unit, ..]) => {
                match *unit {
                    0x08 => say("\\b"),
                    0x09 => say("\\t"),
                    0x0A => say("\\n"),
                    0x0C => say("\\f"),
                    0x0D => say("\\r"),
                    0x22 => say("\\\""),
                    0x5C => say("\\\\"),
                    unit => say(&format!("\\u{unit:04x}")),
                }
                at += 1;
            }
        }
    }
    out.push(quote);
}

/// Chrome's words for a circle: where it begins, what leads on, and what closes it.
fn circle(s: &mut Step<'_, '_>, open: usize, key: usize, to: Value) -> String {
    let open = *s.mem.get(s.row(open)).cells;
    let count = open.len() / 4;
    let of = |mem: &Mem, i: u32| open.get(mem, i * 4).expect("four for each");
    let first = (0..count)
        .find(|i| of(s.mem, *i) == to)
        .expect("it is open");
    let named = |s: &mut Step<'_, '_>, v: Value| {
        let mut name = String::from("Object");
        if let Some(r) = v.as_object() {
            let constructor = s
                .interpreter
                .get_now(s.mem, r, Key::Name(Name::CONSTRUCTOR));
            if let Some(constructor) = constructor.as_object() {
                let v = s
                    .interpreter
                    .get_now(s.mem, constructor, Key::Name(Name::NAME));
                if text::is_text(v) {
                    name = s.show(v);
                }
            }
        }
        format!("object with constructor '{name}'")
    };
    let step = |s: &mut Step<'_, '_>, key: Value| match Key::from_kept(key) {
        Key::Index(i) => format!("index {i}"),
        key => {
            let key = key.value(s.mem);
            format!("property '{}'", s.show(key))
        }
    };
    let mut text = String::from("Converting circular structure to JSON\n    --> starting at ");
    text += &named(s, to);
    // The key by which each leads on is the one before its next.
    let led = |s: &mut Step<'_, '_>, i: u32| {
        let at = open.get(s.mem, i * 4 + 3).and_then(Value::as_number);
        let at = at.expect("which is next") - 1.0;
        match open.get(s.mem, i * 4 + 1).expect("its keys") {
            Value::HOLE => Key::Index(at as u32).kept(),
            keys => {
                let keys = *s.mem.get(Row::at(keys)).cells;
                keys.get(s.mem, at as u32).expect("a key")
            }
        }
    };
    let between = first + 1..count;
    let inner = between.len();
    for (n, i) in between.enumerate() {
        // Chrome shows the first two and the last.
        if inner > 3 && n > 1 && n + 1 < inner {
            if n == 2 {
                text += "\n    |     ...";
            }
            continue;
        }
        let key = led(s, i - 1);
        let (step, v) = (step(s, key), of(s.mem, i));
        text += &format!("\n    |     {step} -> {}", named(s, v));
    }
    let step = step(s, s.frame[key]);
    text + &format!("\n    --- {step} closes the circle")
}
