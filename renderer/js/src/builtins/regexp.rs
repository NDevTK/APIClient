//! ECMAScript §22.2 RegExp (Regular Expression) Objects on the store's patterns.

use crate::assumed::Assumed;
use crate::builtins::text::substitution;
use crate::builtins::{Call, ConstantOf, Home, Native, Role, Stop, now, quick, steps, tag};
use crate::convert::Unary;
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{self, Machine, Next, Step, flatten};
use crate::matching::{self, Matching};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row, function, tag};
use crate::operate;
use crate::origin::{Cutting, Grouped};
use crate::pattern;
use crate::property::{Got, Key, Put};
use crate::reads::piece;
use crate::realm::Intrinsic::*;
use crate::spot::Sort;
use crate::store::{Name, PLAIN, Store, WRITABLE};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_base::Text;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_regexp::{Flags, Outcome, Program};

pub const NATIVES: &[Native] = &[
    steps(Global, "RegExp", 2, 4, construct).constructor(RegexpConstructor, RegexpPrototype),
    now(RegexpConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    now(RegexpConstructor, "escape", 1, escape),
    steps(RegexpPrototype, "exec", 1, 1, |s| match s.stage() {
        0 if !is_regexp(s.mem, s.frame[THIS]) => incompatible(s, "exec"),
        0 => s.text_of(A, 1),
        1 => s.run(Machine::BuiltinExec, [s.at(THIS), s.at(A)], OWN, 2),
        _ => array_of(s, OWN),
    })
    .is(RegexpExec),
    quick(
        RegexpPrototype,
        "test",
        1,
        |call| {
            let r = regexp_of(call.mem, call.this)?;
            let found = call.interpreter.found_now(call.mem, r, call.argument(0))?;
            Some(Value::boolean(found != Value::NULL))
        },
        1,
        |s| match s.stage() {
            0 if s.at(THIS).as_object().is_none() => incompatible(s, "test"),
            0 => s.text_of(A, 1),
            1 => s.run(Machine::RegexpTest, [s.at(THIS), s.at(A)], OWN, 2),
            _ => Next::Return(s.at(OWN)),
        },
    ),
    steps(RegexpPrototype, "toString", 0, 2, |s| match s.stage() {
        0 if s.at(THIS).as_object().is_none() => incompatible(s, "toString"),
        0 => s.get_name(s.at(THIS), Name::SOURCE, OWN, 1),
        1 => s.convert(Unary::Text, OWN, 2),
        2 => s.get_name(s.at(THIS), Name::FLAGS, OWN + 1, 3),
        3 => s.convert(Unary::Text, OWN + 1, 4),
        _ => {
            let slash = text::of_str(s.mem, "/");
            let mut v = slash;
            for part in [s.at(OWN), slash, s.at(OWN + 1)] {
                v = need!(joined(s, v, part));
            }
            Next::Return(v)
        }
    }),
    // §B.2.4.1 RegExp.prototype.compile ( pattern, flags ).
    steps(RegexpPrototype, "compile", 2, 3, |s| match s.stage() {
        0 => {
            if !is_regexp(s.mem, s.frame[THIS]) {
                return incompatible(s, "compile");
            }
            if is_regexp(s.mem, s.frame[A]) {
                if s.at(B) != Value::UNDEFINED {
                    return s.type_error("Invalid flags supplied to RegExp.prototype.compile");
                }
                let of = s.object(A);
                let pattern = pattern_id(s.mem, of);
                let pattern = s.interpreter.store.pattern(pattern);
                let (source, flags) = (pattern.source, pattern.flags);
                s.set(A, Value::name(source.0));
                s.set(B, Value::name(flags.0));
            }
            let given = [s.at(THIS), s.at(A), s.at(B)];
            s.run(Machine::RegexpInitialize, given, OWN, 1)
        }
        _ => Next::Return(s.at(THIS)),
    }),
    flag("hasIndices", |call| {
        has(call, "hasIndices", Flags::HAS_INDICES)
    }),
    flag("global", |call| has(call, "global", Flags::GLOBAL)),
    flag("ignoreCase", |call| {
        has(call, "ignoreCase", Flags::IGNORE_CASE)
    }),
    flag("multiline", |call| has(call, "multiline", Flags::MULTILINE)),
    flag("dotAll", |call| has(call, "dotAll", Flags::DOT_ALL)),
    flag("unicode", |call| has(call, "unicode", Flags::UNICODE)),
    flag("unicodeSets", |call| {
        has(call, "unicodeSets", Flags::UNICODE_SETS)
    }),
    flag("sticky", |call| has(call, "sticky", Flags::STICKY)),
    // §22.2.6.4 get RegExp.prototype.flags.
    quick(RegexpPrototype, "flags", 0, flags_quickly, 2, flags).getter(),
    now(RegexpPrototype, "source", 0, |call| {
        if is_prototype(call) {
            return Ok(call.text("(?:)"));
        }
        let Some(r) = regexp_of(call.mem, call.this) else {
            return Err(
                call.type_error("RegExp.prototype.source getter called on non-RegExp object")
            );
        };
        let store = call.interpreter.store;
        let source = store.pattern(pattern_id(call.mem, r)).source;
        Ok(escaped(store, call.mem, source))
    })
    .getter(),
    steps(RegexpPrototype, "@@match", 1, 5, match_),
    steps(RegexpPrototype, "@@matchAll", 1, 4, match_all),
    steps(RegexpPrototype, "@@replace", 2, 15, replace),
    steps(RegexpPrototype, "@@search", 1, 3, search),
    steps(RegexpPrototype, "@@split", 2, 9, split),
    steps(RegexpTextIteratorPrototype, "next", 0, 2, next),
    last("$1", |call| last_group(call, 1)),
    last("$2", |call| last_group(call, 2)),
    last("$3", |call| last_group(call, 3)),
    last("$4", |call| last_group(call, 4)),
    last("$5", |call| last_group(call, 5)),
    last("$6", |call| last_group(call, 6)),
    last("$7", |call| last_group(call, 7)),
    last("$8", |call| last_group(call, 8)),
    last("$9", |call| last_group(call, 9)),
    last("input", last_input),
    last("$_", last_input),
    steps(RegexpConstructor, "input", 1, 0, write_input).role(Role::Setter),
    steps(RegexpConstructor, "$_", 1, 0, write_input).role(Role::Setter),
    last("lastMatch", |call| last_group(call, 0)),
    last("$&", |call| last_group(call, 0)),
    last("lastParen", last_paren),
    last("$+", last_paren),
    last("leftContext", |call| last_side(call, true)),
    last("$`", |call| last_side(call, true)),
    last("rightContext", |call| last_side(call, false)),
    last("$'", |call| last_side(call, false)),
    unmoved("lastMatch"),
    unmoved("$&"),
    unmoved("lastParen"),
    unmoved("$+"),
    unmoved("leftContext"),
    unmoved("$`"),
    unmoved("rightContext"),
    unmoved("$'"),
    unmoved("$1"),
    unmoved("$2"),
    unmoved("$3"),
    unmoved("$4"),
    unmoved("$5"),
    unmoved("$6"),
    unmoved("$7"),
    unmoved("$8"),
    unmoved("$9"),
];

pub const CONSTANTS: &[ConstantOf] = &[tag(RegexpTextIteratorPrototype, "RegExp String Iterator")];

const fn flag(name: &'static str, run: super::Now) -> Native {
    now(RegexpPrototype, name, 0, run).getter()
}

/// The properties of the constructor that say what matched last, which browsers keep from before the standard: Legacy RegExp
/// features in JavaScript, without its look at the receiver, which Chrome 159 does not take.
/// The setter of a property that a match sets: Chrome 159 has one that does nothing.
const fn unmoved(name: &'static str) -> Native {
    now(RegexpConstructor, name, 1, |_| Ok(Value::UNDEFINED)).role(Role::Setter)
}

const fn last(name: &'static str, run: super::Now) -> Native {
    now(RegexpConstructor, name, 0, run).getter()
}

/// The properties that `flags` reads in this order, by their names and what each says of a pattern.
const FLAGS: [(Name, &str, Flags, &str); 8] = [
    (Name::HAS_INDICES, "hasIndices", Flags::HAS_INDICES, "d"),
    (Name::GLOBAL, "global", Flags::GLOBAL, "g"),
    (Name::IGNORE_CASE, "ignoreCase", Flags::IGNORE_CASE, "i"),
    (Name::MULTILINE, "multiline", Flags::MULTILINE, "m"),
    (Name::DOT_ALL, "dotAll", Flags::DOT_ALL, "s"),
    (Name::UNICODE, "unicode", Flags::UNICODE, "u"),
    (Name::UNICODE_SETS, "unicodeSets", Flags::UNICODE_SETS, "v"),
    (Name::STICKY, "sticky", Flags::STICKY, "y"),
];

/// §22.2.6.4 get RegExp.prototype.flags.
fn flags(s: &mut Step<'_, '_>) -> Next {
    let stage = s.stage() as usize;
    if stage == 0 {
        if s.at(THIS).as_object().is_none() {
            return incompatible(s, "flags");
        }
        s.set(OWN, Value::name(Name::EMPTY.0));
    } else if need!(s.truth(s.at(OWN + 1))) {
        let letter = text::of_str(s.mem, FLAGS[stage - 1].3);
        let all = s.at(OWN);
        let all = need!(s.join(all, letter));
        s.set(OWN, all);
    }
    match FLAGS.get(stage) {
        Some((name, ..)) => s.get_name(s.at(THIS), *name, OWN + 1, stage as i32 + 1),
        None => Next::Return(s.at(OWN)),
    }
}

/// The same where each flag has the getter that the prototype was made with.
fn flags_quickly(call: &mut Call<'_, '_>) -> Option<Value> {
    let r = regexp_of(call.mem, call.this)?;
    let store = call.interpreter.store;
    let of = program(store, pattern_id(call.mem, r)).flags;
    let mut all = String::new();
    for (name, text, flag, letter) in FLAGS {
        let Got::Getter(getter) = call.interpreter.get(call.mem, r, Key::Name(name)) else {
            return None;
        };
        let getter = getter.as_object().map(|r| call.mem.get(r));
        let getter = getter.filter(|getter| getter.is(Class::Native))?;
        let number = getter.own_cell(function::CODE).as_int();
        let number = number.expect("a built-in has its number") as u32;
        let native = store.tables.native(number);
        if native.home != RegexpPrototype as Home || native.name != text {
            return None;
        }
        if of.has(flag) {
            all += letter;
        }
    }
    call.interpreter.spend(0).then(|| call.text(&all))
}

fn incompatible(s: &mut Step<'_, '_>, name: &str) -> Next {
    let v = s.show(s.at(THIS));
    s.type_error(&format!(
        "Method RegExp.prototype.{name} called on incompatible receiver {v}"
    ))
}

pub fn regexp_of(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    v.as_object().filter(|r| mem.get(*r).is(Class::Regexp))
}

fn is_regexp(mem: &Mem, v: Value) -> bool {
    regexp_of(mem, v).is_some()
}

/// The number of the pattern of a RegExp.
pub fn pattern_id(mem: &Mem, r: Ref<Object>) -> u32 {
    let id = mem.get(r).own_cell(0).as_int();
    id.expect("a RegExp is initialized before a page has it") as u32
}

fn program(store: &Store, pattern: u32) -> &Program {
    let made = store
        .pattern(pattern)
        .made()
        .expect("a RegExp's pattern is made");
    made.program.as_ref().expect("a RegExp has a program")
}

fn is_prototype(call: &Call<'_, '_>) -> bool {
    call.this == Value::object(call.interpreter.intrinsic(call.mem, RegexpPrototype))
}

/// §22.2.6.4.1 RegExpHasFlag ( R, codeUnit ).
fn has(call: &mut Call<'_, '_>, name: &str, flag: Flags) -> Result<Value, Stop> {
    if let Some(r) = regexp_of(call.mem, call.this) {
        let program = program(call.interpreter.store, pattern_id(call.mem, r));
        return Ok(Value::boolean(program.flags.has(flag)));
    }
    if is_prototype(call) {
        return Ok(Value::UNDEFINED);
    }
    Err(call.type_error(&format!(
        "RegExp.prototype.{name} getter called on non-RegExp object"
    )))
}

/// §22.2.6.13.1 EscapeRegExpPattern ( P, F ): what stands between the slashes of a literal.
fn escaped(store: &Store, mem: &mut Mem, source: Name) -> Value {
    let text = store.text(source);
    if text.is_empty() {
        return text::of_str(mem, "(?:)");
    }
    let mut out: Vec<u16> = Vec::with_capacity(text.len());
    let (mut in_class, mut behind_slash) = (false, false);
    for unit in text.units() {
        let ends = match unit {
            0x0A => Some("n"),
            0x0D => Some("r"),
            0x2028 => Some("u2028"),
            0x2029 => Some("u2029"),
            _ => None,
        };
        if let Some(ends) = ends {
            if !behind_slash {
                out.push(u16::from(b'\\'));
            }
            out.extend(ends.encode_utf16());
            behind_slash = false;
            continue;
        }
        if behind_slash {
            behind_slash = false;
        } else {
            match u8::try_from(unit).unwrap_or(0) {
                b'\\' => behind_slash = true,
                b'[' => in_class = true,
                b']' => in_class = false,
                b'/' if !in_class => out.push(u16::from(b'\\')),
                _ => {}
            }
        }
        out.push(unit);
    }
    if text.units().eq(out.iter().copied()) {
        return Value::name(source.0);
    }
    text::of_units(mem, &out)
}

fn is_space(c: char) -> bool {
    u16::try_from(c as u32).is_ok_and(crate::number::is_space)
}

/// §22.2.5.1 RegExp.escape ( S ).
fn escape(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = call.known(call.argument(0))?;
    if !text::is_text(v) {
        return Err(call.type_error("RegExp.escape requires that 'string' be a string"));
    }
    let units = call.units(v);
    let mut out = String::new();
    for (i, c) in char::decode_utf16(units.iter().copied()).enumerate() {
        use std::fmt::Write as _;
        let hex = |out: &mut String, unit: u32| {
            let wrote = if unit < 0x100 {
                write!(out, "\\x{unit:02x}")
            } else {
                write!(out, "\\u{unit:04x}")
            };
            wrote.expect("a string that grows");
        };
        match c {
            Err(lone) => hex(&mut out, lone.unpaired_surrogate().into()),
            Ok(c) if i == 0 && c.is_ascii_alphanumeric() => hex(&mut out, c.into()),
            Ok(c) if "^$\\.*+?()[]{}|/".contains(c) => {
                out.push('\\');
                out.push(c);
            }
            Ok('\t') => out.push_str("\\t"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\u{B}') => out.push_str("\\v"),
            Ok('\u{C}') => out.push_str("\\f"),
            Ok('\r') => out.push_str("\\r"),
            Ok(c) if ",-=<>#&!%:;@~'`\"".contains(c) || is_space(c) => {
                hex(&mut out, c.into());
            }
            Ok(c) => out.push(c),
        }
    }
    Ok(call.text(&out))
}

/// §22.2.4.1 RegExp ( pattern, flags ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    const PATTERN: usize = OWN + 1;
    const FLAGS: usize = OWN + 2;
    const MADE: usize = OWN + 3;
    let (pattern, flags) = (s.at(A), s.at(B));
    match s.stage() {
        // §22.2.7.6 IsRegExp ( argument ).
        0 if pattern.as_object().is_some() => s.get_name(pattern, Name::MATCH, NOW, 1),
        0 => s.give(NOW, Value::FALSE, 2),
        1 => {
            let is = match s.at(NOW) {
                Value::UNDEFINED => is_regexp(s.mem, pattern),
                v => need!(s.truth(v)),
            };
            s.give(NOW, Value::boolean(is), 2)
        }
        2 => {
            s.set(MADE, s.at(NOW));
            let called = s.at(NEW_TARGET) == Value::UNDEFINED;
            if called && s.at(NOW) == Value::TRUE && flags == Value::UNDEFINED {
                return s.get_name(pattern, Name::CONSTRUCTOR, NOW, 3);
            }
            s.to(4)
        }
        3 if s.at(NOW) == s.at(CALLEE) => Next::Return(pattern),
        3 => s.to(4),
        4 => {
            if let Some(r) = regexp_of(s.mem, pattern) {
                let of = s.interpreter.store.pattern(pattern_id(s.mem, r));
                let (source, own) = (Value::name(of.source.0), Value::name(of.flags.0));
                s.set(PATTERN, source);
                return s.give(
                    FLAGS,
                    if flags == Value::UNDEFINED {
                        own
                    } else {
                        flags
                    },
                    7,
                );
            }
            if s.at(MADE) == Value::TRUE {
                return s.get_name(pattern, Name::SOURCE, PATTERN, 5);
            }
            s.set(PATTERN, pattern);
            s.give(FLAGS, flags, 7)
        }
        5 if flags == Value::UNDEFINED => s.get_name(pattern, Name::FLAGS, FLAGS, 7),
        5 => s.give(FLAGS, flags, 7),
        // §22.2.3.1 RegExpAlloc ( newTarget ).
        7 => {
            let from = match s.at(NEW_TARGET) {
                Value::UNDEFINED => s.at(CALLEE),
                from => from,
            };
            s.get_name(from, Name::PROTOTYPE, NOW, 8)
        }
        8 => {
            let above = s.class_above(NOW);
            let r = s.interpreter.regexp_under(s.mem, above, Value::HOLE);
            s.set(MADE, Value::object(r));
            let given = [s.at(MADE), s.at(PATTERN), s.at(FLAGS)];
            s.run(Machine::RegexpInitialize, given, NOW, 9)
        }
        _ => Next::Return(s.at(MADE)),
    }
}

impl crate::interpret::Interpreter<'_> {
    /// A RegExp whose pattern has this number, or is not known yet.
    pub fn regexp_under(
        &mut self,
        mem: &mut Mem,
        above: Ref<Object>,
        pattern: Value,
    ) -> Ref<Object> {
        let r = self.object_of(mem, Class::Regexp, above, &[pattern]);
        let zero = Value::int(0);
        self.define_own(mem, r, Key::Name(Name::LAST_INDEX), zero, WRITABLE);
        r
    }
}

/// §22.2.3.3 RegExpInitialize ( obj, pattern, flags ): the object is the first cell's, and the other two are any values.
pub fn initialize(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, OWN};
    const PATTERN: usize = OWN;
    let empty = Value::name(Name::EMPTY.0);
    match s.stage() {
        0 if s.at(B) == Value::UNDEFINED => s.give(B, empty, 1),
        0 => s.text_of(B, 1),
        1 if s.at(C) == Value::UNDEFINED => s.give(C, empty, 2),
        1 => s.text_of(C, 2),
        2 => {
            // Residual: the pattern of an unknown text is its example's. The diff that asks of the path which characters a
            // pattern has gives worlds where it is another; until then a search page whose pattern comes from its address shows
            // one world for all patterns, and no SyntaxError unless the example is one.
            need!(s.take_examples(&[B, C], Assumed::Pattern));
            let store = s.interpreter.store;
            let [source, flags] = [B, C].map(|cell| text::name(store, s.mem, s.frame[cell]));
            let id = store.pattern_of(source, flags);
            s.set(PATTERN, Value::int(id as i32));
            s.enter(3);
            Next::Pattern(id)
        }
        3 => {
            let store = s.interpreter.store;
            let id = s.at(PATTERN).as_int().expect("its number") as u32;
            let pattern = store.pattern(id);
            let made = pattern.made().expect("the driver made it");
            s.interpreter.pays_for(s.mem, id, made.work, s.work);
            if let Err(error) = &made.program {
                let (source, flags) = (store.text(pattern.source), store.text(pattern.flags));
                let message = error.message(source, flags).to_string();
                return s.error(SyntaxErrorPrototype, &message);
            }
            let (r, id) = (s.object(A), s.at(PATTERN));
            s.mem.edit(r).set_own_cell(0, id);
            s.put(r, Key::Name(Name::LAST_INDEX), Value::int(0), 4)
        }
        _ => Next::Return(s.at(A)),
    }
}

/// Finds a pattern in a text from a place on: the pattern's number, the text and the place. The result is a `Row` of where
/// the match and each group begin and end, with holes for a group that took no part, or null.
///
/// Of an unknown text the path is asked first whether it matches. Where the groups lie is what the example says, and of a match that this
/// does not have the result is true.
pub fn find(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const MATCHING: usize = OWN;
    let store = s.interpreter.store;
    let id = s.at(A).as_int().expect("a pattern's number") as u32;
    let program = program(store, id);
    match s.stage() {
        0 => {
            let (v, at) = (s.at(B), s.number(C));
            let Some(example) = unknown::example(s.mem, v) else {
                let matches = need!(s.ask_whether(Question::Match(id, v, at as u32)));
                return Next::Return(if matches { Value::TRUE } else { Value::NULL });
            };
            if at > f64::from(text::len(store, s.mem, example)) {
                return Next::Return(Value::NULL);
            }
            if as_unknown(v).is_some() {
                let question = Question::Match(id, v, at as u32);
                match unknown::fixed(store, s.mem, question) {
                    None => return Next::Ask(question),
                    Some(false) => return Next::Return(Value::NULL),
                    Some(true) => {}
                }
            }
            s.set(D, example);
            s.expect(D, 1);
            flatten(s, D).unwrap_or(Next::More)
        }
        1 => {
            let matching = matching::begin(s.mem, s.number(C) as u32);
            s.give(MATCHING, Value::handle::<{ tag::STATE }, _>(matching), 2)
        }
        _ => {
            let matching = s.at(MATCHING).as_handle::<{ tag::STATE }, Matching>();
            let matching = matching.expect("the match in progress");
            match matching::step(store, s.mem, matching, program, s.frame[D], s.work) {
                Outcome::More => Next::More,
                Outcome::None if as_unknown(s.at(B)).is_some() => Next::Return(Value::TRUE),
                Outcome::None => Next::Return(Value::NULL),
                Outcome::Found => {
                    let mut bounds = Vec::with_capacity(2 + 2 * program.groups as usize);
                    for group in 0..=program.groups {
                        let of = matching::group(s.mem, matching, group);
                        bounds.extend(match of {
                            Some((from, to)) => [Value::int(from as i32), Value::int(to as i32)],
                            None => [Value::HOLE; 2],
                        });
                    }
                    let list = List::default().extend(s.mem, bounds);
                    Next::Return(Row::value(Row::of(s.mem, list)))
                }
            }
        }
    }
}

/// §22.2.7.2 RegExpBuiltinExec ( R, S ) up to the array: a RegExp and a text. The result is that of `find`, with the text and
/// the pattern's number behind it.
pub fn builtin_exec(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, OWN};
    const AT: usize = OWN;
    const FOUND: usize = OWN + 1;
    const LAST: Key = Key::Name(Name::LAST_INDEX);
    let r = s.object(A);
    let id = pattern_id(s.mem, r);
    let flags = program(s.interpreter.store, id).flags;
    let moves = flags.has(Flags::GLOBAL) || flags.has(Flags::STICKY);
    match s.stage() {
        0 => s.get(s.at(A), LAST, AT, 1),
        1 => s.convert(Unary::Length, AT, 2),
        2 => {
            if !moves {
                s.set(AT, Value::int(0));
            }
            let at = s.at(AT);
            let given = [Value::int(id as i32), s.at(B), at];
            s.run(Machine::Find, given, FOUND, 3)
        }
        3 => {
            if s.at(FOUND) == Value::NULL {
                if moves {
                    return s.put(r, LAST, Value::int(0), 4);
                }
                return s.to(4);
            }
            if s.at(FOUND) == Value::TRUE {
                let groups = program(s.interpreter.store, id).groups as usize;
                let cells = vec![Value::TRUE; 2 * groups + 2];
                let cells = List::default().extend(s.mem, cells);
                let row = Row::value(Row::of(s.mem, cells));
                s.set(FOUND, row);
            }
            let found = s.row(FOUND);
            let end = s.mem.get(found).cells.get(s.mem, 1).expect("where it ends");
            // The least that a match goes on by, where nobody knows its end.
            let least = s.number(AT) + 1.0;
            let end = if end == Value::TRUE {
                Value::number(least)
            } else {
                end
            };
            let text = s.at(B);
            s.interpreter.keep_match(s.mem, found, text, id);
            if moves {
                return s.put(r, LAST, end, 4);
            }
            s.to(4)
        }
        _ => Next::Return(s.at(FOUND)),
    }
}

impl Interpreter<'_> {
    /// A pattern was found so in the text, which the constructor's properties say until another is.
    fn keep_match(&mut self, mem: &mut Mem, found: Ref<Row>, text: Value, id: u32) {
        for v in [text, Value::int(id as i32)] {
            Row::push(mem, found, v);
        }
        let of = mem.edit(self.realm);
        (of.last_match, of.last_input) = (found, text);
    }

    /// `exec` in one step, where the RegExp has the engine's own, its place is an index that may be written, the text is known and in one piece and
    /// the look is short.
    fn found_now(&mut self, mem: &mut Mem, r: Ref<Object>, v: Value) -> Option<Value> {
        const MOST: i64 = 512;
        const LAST: Key = Key::Name(Name::LAST_INDEX);
        let store = self.store;
        if self.by_machines || !text::is_text(v) || text::in_pieces(store, mem, v).is_some() {
            return None;
        }
        let exec = self.get(mem, r, Key::Name(Name::EXEC));
        let last = self.own(mem, r, LAST)?;
        if !self.is_intrinsic(mem, exec, RegexpExec) || !last.has(WRITABLE) {
            return None;
        }
        let id = pattern_id(mem, r);
        let program = program(store, id);
        let moves = program.flags.has(Flags::GLOBAL) || program.flags.has(Flags::STICKY);
        let last = u32::try_from(last.value.as_int()?).ok()?;
        let at = if moves { last } else { 0 };
        let is_inside = at <= text::len(store, mem, v);
        let most = self.room.clamp(0, MOST) as u32;
        let (found, cost) = match is_inside {
            true => matching::in_step(store, mem, program, (v, at), most)?,
            false => (None, 0),
        };
        if !self.spend(cost) {
            return None;
        }
        let end = found.as_ref().map_or(Value::int(0), |found| found[1]);
        if moves {
            let put = self.put(mem, r, LAST, end, Value::object(r));
            debug_assert!(matches!(put, Put::Done), "a place that may be written");
        }
        let Some(found) = found else {
            return Some(Value::NULL);
        };
        let found = List::default().extend(mem, found);
        let found = Row::of(mem, found);
        self.keep_match(mem, found, v, id);
        Some(Row::value(found))
    }
}

/// §22.2.7.1 RegExpExec ( R, S ): null, what `builtin_exec` gives where `exec` is the engine's own, or the object that the
/// page's gave.
pub fn exec(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, OWN};
    const NOW: usize = OWN;
    let of = s.at(A);
    match s.stage() {
        0 => {
            let (r, text) = (regexp_of(s.mem, of), s.at(B));
            let found = s
                .interpreter
                .with_room(s.work, |interpreter| interpreter.found_now(s.mem, r?, text));
            if let Some(found) = found {
                return Next::Return(found);
            }
            s.get_name(of, Name::EXEC, NOW, 1)
        }
        1 => {
            let exec = s.at(NOW);
            let own = exec == Value::object(s.interpreter.intrinsic(s.mem, RegexpExec));
            if !own && operate::is_callable(s.mem, exec) {
                return s.call(exec, of, &[s.frame[B]], NOW, 2);
            }
            if !is_regexp(s.mem, of) {
                let v = s.show(of);
                return s.type_error(&format!(
                    "Method RegExp.prototype.exec called on incompatible receiver {v}"
                ));
            }
            Next::Become(Machine::BuiltinExec, machine::operands([of, s.at(B)]))
        }
        _ => {
            let v = s.at(NOW);
            if v == Value::NULL || v.as_object().is_some() {
                return Next::Return(v);
            }
            let v = s.show(v);
            s.type_error(&format!("object null is not a function: {v}"))
        }
    }
}

/// §22.2.6.16 RegExp.prototype.test ( S ), behind the conversion of its argument. A RegExp that keeps no place says of an
/// unknown text whether it matches without a fork: who asks for that answer forks.
pub fn test(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, OWN};
    const NOW: usize = OWN;
    match s.stage() {
        0 if as_unknown(s.at(B)).is_some() && is_regexp(s.mem, s.frame[A]) => {
            s.get_name(s.at(A), Name::EXEC, NOW, 1)
        }
        0 => s.to(2),
        1 => {
            let store = s.interpreter.store;
            let id = pattern_id(s.mem, s.object(A));
            let flags = program(store, id).flags;
            let moves = flags.has(Flags::GLOBAL) || flags.has(Flags::STICKY);
            let own = Value::object(s.interpreter.intrinsic(s.mem, RegexpExec));
            if moves || s.at(NOW) != own {
                return s.to(2);
            }
            let question = Question::Match(id, s.at(B), 0);
            Next::Return(unknown::answer(store, s.mem, question, false))
        }
        2 => s.run(Machine::RegexpExec, [s.at(A), s.at(B)], NOW, 3),
        _ => s.return_boolean(s.at(NOW) != Value::NULL),
    }
}

/// The text of a group of what `Machine::Find` found, or undefined, for a pattern of the browser's own.
pub fn group(
    s: &mut Step<'_, '_>,
    bounds: Value,
    text: Value,
    pattern: u32,
    group: u32,
) -> machine::Early<Value> {
    if bounds == Value::TRUE {
        return Ok(unknown::without_example(
            s.interpreter.store,
            s.mem,
            &[text],
            Sort::Text,
        ));
    }
    let cells = *s.mem.get(Row::at(bounds)).cells;
    let found = Found {
        cells,
        text,
        pattern,
    };
    match found.took_part(s, group) {
        Some(asks) if unknown::fixed(s.interpreter.store, s.mem, asks).is_none() => {
            Err(Next::Ask(asks))
        }
        _ => Ok(found.group(s, group)),
    }
}

/// A match as the engine's own `exec` found it, whose text and pattern stand behind the bounds.
#[derive(Clone, Copy)]
struct Found {
    cells: Cells,
    text: Value,
    pattern: u32,
}

impl Found {
    fn of(mem: &Mem, v: Value) -> Found {
        let cells = *mem.get(Row::at(v)).cells;
        let last = |i| cells.get(mem, cells.len() - i).expect("a match");
        Found {
            cells,
            text: last(2),
            pattern: last(1).as_int().expect("a pattern's number") as u32,
        }
    }

    /// Whether the path was given that there is a match, which the example does not have: true stands for each bound.
    fn is_nowhere(&self, mem: &Mem) -> bool {
        self.cells.get(mem, 0) == Some(Value::TRUE)
    }

    /// How many groups there are, the whole match not among them.
    fn groups(&self) -> u32 {
        self.cells.len() / 2 - 2
    }

    fn bounds(&self, mem: &Mem, group: u32) -> Option<(u32, u32)> {
        let at = |i| self.cells.get(mem, group * 2 + i).and_then(Value::as_int);
        Some((at(0)? as u32, at(1)? as u32))
    }

    /// The text of a group, or undefined.
    fn group(&self, s: &mut Step<'_, '_>, group: u32) -> Value {
        let store = s.interpreter.store;
        if let Some(asks) = self.took_part(s, group) {
            let answer = unknown::fixed(store, s.mem, asks);
            if answer != asks.likely(store, s.mem) {
                // The path was given an answer that its text does not have.
                return match answer {
                    Some(true) => unknown::without_example(store, s.mem, &[self.text], Sort::Text),
                    _ => Value::UNDEFINED,
                };
            }
        }
        if self.is_nowhere(s.mem) {
            return unknown::without_example(store, s.mem, &[self.text], Sort::Text);
        }
        match self.bounds(s.mem, group) {
            Some((from, to)) => self.cut(store, s.mem, group, (from, to)),
            None => Value::UNDEFINED,
        }
    }

    /// The units that a group has. Of an unknown's they say which group of which pattern it is, since another text has it at another place.
    fn cut(&self, store: &Store, mem: &mut Mem, group: u32, (from, to): (u32, u32)) -> Value {
        let (Ok(group), None) = (u16::try_from(group), unknown::known(mem, self.text)) else {
            return piece(store, mem, self.text, from, to);
        };
        let whole = unknown::example(mem, self.text).expect("a text that has a match");
        let cutting = Cutting::Group(Grouped {
            pattern: self.pattern,
            group,
            at: self.began(store, mem),
            from,
            count: to - from,
        });
        let v = text::cut_as(store, mem, whole, cutting);
        unknown::derived_text(mem, &[self.text], v)
    }

    /// The unit from which on this match is the first one, as far as the path has to know it: where a RegExp goes from match to match, that where it
    /// begins.
    fn began(&self, store: &Store, mem: &Mem) -> u32 {
        let flags = program(store, self.pattern).flags;
        let moves = flags.has(Flags::GLOBAL) || flags.has(Flags::STICKY);
        let bounds = self.bounds(mem, 0).filter(|_| moves);
        bounds.map_or(0, |(from, _)| from)
    }

    /// Of a group that a match may leave out, whether an unknown text has a match with it: as good as whether this one has,
    /// but where another way of the pattern comes first. Its value is the match's own in any case.
    fn took_part(&self, s: &Step<'_, '_>, group: u32) -> Option<Question> {
        let store = s.interpreter.store;
        let program = program(store, self.pattern);
        if unknown::known(s.mem, self.text).is_some() || !program.optional.contains(&group) {
            return None;
        }
        let from = self.began(store, s.mem);
        let pattern = pattern::made(store, store.pattern_taking(self.pattern, group));
        Some(Question::Match(pattern, self.text, from))
    }

    /// What the path has to be asked before the groups are given to the page.
    fn asks(&self, s: &Step<'_, '_>) -> Result<(), Next> {
        let mut all = (1..=self.groups()).filter_map(|group| self.took_part(s, group));
        let open = all.find(|asks| unknown::fixed(s.interpreter.store, s.mem, *asks).is_none());
        open.map_or(Ok(()), |asks| Err(Next::Ask(asks)))
    }

    /// The object of the named groups, each with what `value` gives of the group that has the name, or undefined.
    fn named(
        &self,
        s: &mut Step<'_, '_>,
        mut value: impl FnMut(&mut Step<'_, '_>, u32) -> Value,
    ) -> Value {
        let store = s.interpreter.store;
        let names = &program(store, self.pattern).names;
        if names.is_empty() {
            return Value::UNDEFINED;
        }
        let r = s.interpreter.new_object(s.mem, Ref::NONE);
        for (i, (name, group)) in names.iter().enumerate() {
            let known = names[..i].iter().any(|(other, _)| other == name);
            if known && self.bounds(s.mem, *group).is_none() && !self.is_nowhere(s.mem) {
                continue;
            }
            let v = value(s, *group);
            let key = Key::of(store, store.intern(name.clone()));
            s.interpreter.define_own(s.mem, r, key, v, PLAIN);
        }
        Value::object(r)
    }
}

/// Two texts as one, either of which may be an unknown's.
fn joined(s: &mut Step<'_, '_>, a: Value, b: Value) -> Result<Value, Next> {
    s.join(a, b)
}

/// Returns the array of the match in a cell, or null: §22.2.7.2 RegExpBuiltinExec, steps 18 to 34.
fn array_of(s: &mut Step<'_, '_>, cell: usize) -> Next {
    let v = s.at(cell);
    if v == Value::NULL || v.as_object().is_some() {
        return Next::Return(v);
    }
    need!(Found::of(s.mem, v).asks(s));
    Next::Return(array(s, v))
}

fn array(s: &mut Step<'_, '_>, found: Value) -> Value {
    let found = Found::of(s.mem, found);
    s.work.charge(u64::from(found.groups()));
    let mut list = List::with_room(s.mem, found.groups() + 1);
    for group in 0..=found.groups() {
        let v = found.group(s, group);
        list = list.push(s.mem, v);
    }
    let array = s.array(list);
    let r = array.as_object().expect("an array");
    let is_nowhere = found.is_nowhere(s.mem);
    let mut index = Value::HOLE;
    if let Some((from, _)) = found.bounds(s.mem, 0) {
        index = Value::int(from as i32);
    }
    if is_nowhere {
        index = unknown::without_example(s.interpreter.store, s.mem, &[found.text], Sort::Number);
    } else if unknown::known(s.mem, found.text).is_none() {
        index = unknown::derived(s.mem, &[found.text], index);
    }
    let groups = found.named(s, |s, group| found.group(s, group));
    let mut own = vec![
        (Name::INDEX, index),
        (Name::INPUT, found.text),
        (Name::GROUPS, groups),
    ];
    let flags = program(s.interpreter.store, found.pattern).flags;
    if flags.has(Flags::HAS_INDICES) {
        // §22.2.7.8 MakeMatchIndicesIndexPairArray ( S, indices, groupNames, hasGroups ).
        let pair = |s: &mut Step<'_, '_>, group: u32| match found.bounds(s.mem, group) {
            Some((from, to)) => {
                let pair = [from, to].map(|at| Value::int(at as i32));
                let pair = List::default().extend(s.mem, pair);
                s.array(pair)
            }
            None if is_nowhere => {
                let pair = [(); 2].map(|()| {
                    unknown::without_example(
                        s.interpreter.store,
                        s.mem,
                        &[found.text],
                        Sort::Number,
                    )
                });
                let pair = List::default().extend(s.mem, pair);
                s.array(pair)
            }
            None => Value::UNDEFINED,
        };
        let mut list = List::with_room(s.mem, found.groups() + 1);
        for group in 0..=found.groups() {
            let v = pair(s, group);
            list = list.push(s.mem, v);
        }
        let indices = s.array(list);
        let groups = found.named(s, pair);
        let of = indices.as_object().expect("an array");
        let key = Key::Name(Name::GROUPS);
        s.interpreter.define_own(s.mem, of, key, groups, PLAIN);
        own.push((Name::INDICES, indices));
    }
    for (name, v) in own {
        s.interpreter
            .define_own(s.mem, r, Key::Name(name), v, PLAIN);
    }
    array
}

/// §22.2.7.3 AdvanceStringIndex ( S, index, unicode ).
fn advance(s: &Step<'_, '_>, v: Value, at: f64, unicode: bool) -> f64 {
    let store = s.interpreter.store;
    let known = unknown::example(s.mem, v).filter(|_| unicode);
    match known {
        Some(v) if at < f64::from(text::len(store, s.mem, v)) => {
            at + f64::from(text::character(store, s.mem, v, at as u32).1)
        }
        _ => at + 1.0,
    }
}

/// Whether the flags in a cell, a text, have a letter.
fn has_letter(s: &Step<'_, '_>, cell: usize, letter: u8) -> bool {
    let units = text::units(s.interpreter.store, s.mem, s.at(cell));
    units.contains(&u16::from(letter))
}

const LAST_INDEX: Key = Key::Name(Name::LAST_INDEX);

/// What `exec` found in the cell as a text, on the way to the stage: the whole match, converted.
fn matched(s: &mut Step<'_, '_>, found: usize, into: usize, then: i32) -> Next {
    let v = s.at(found);
    if v.as_object().is_some() {
        return s.get(v, Key::Index(0), into, then);
    }
    let v = Found::of(s.mem, v).group(s, 0);
    s.give(into, v, then)
}

/// §22.2.6.8 RegExp.prototype [ %Symbol.match% ] ( string ).
fn match_(s: &mut Step<'_, '_>) -> Next {
    const FLAGS: usize = OWN;
    const FOUND: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const OUT: usize = OWN + 3;
    let this = s.at(THIS);
    match s.stage() {
        0 if this.as_object().is_none() => incompatible(s, "@@match"),
        0 => s.text_of(A, 1),
        1 => s.get_name(this, Name::FLAGS, FLAGS, 2),
        2 => s.convert(Unary::Text, FLAGS, 3),
        3 if !has_letter(s, FLAGS, b'g') => s.run(Machine::RegexpExec, [this, s.at(A)], FOUND, 4),
        3 => s.put(s.object(THIS), LAST_INDEX, Value::int(0), 5),
        4 => array_of(s, FOUND),
        5 => s.run(Machine::RegexpExec, [this, s.at(A)], FOUND, 6),
        6 if s.at(FOUND) == Value::NULL => Next::Return(match s.at(OUT) {
            Value::HOLE => Value::NULL,
            out => out,
        }),
        6 => matched(s, FOUND, NOW, 7),
        7 => s.text_of(NOW, 8),
        8 => {
            if s.at(OUT) == Value::HOLE {
                let out = s.array(List::default());
                s.set(OUT, out);
            }
            let (out, v) = (s.object(OUT), s.at(NOW));
            s.interpreter.push(s.mem, out, v);
            if is_empty(s, v) {
                return s.get(this, LAST_INDEX, NOW, 9);
            }
            s.to(5)
        }
        9 => s.convert(Unary::Length, NOW, 10),
        _ => {
            let unicode = has_letter(s, FLAGS, b'u') || has_letter(s, FLAGS, b'v');
            let at = advance(s, s.at(A), s.number(NOW), unicode);
            s.put(s.object(THIS), LAST_INDEX, Value::number(at), 5)
        }
    }
}

fn is_empty(s: &Step<'_, '_>, v: Value) -> bool {
    let known = unknown::example(s.mem, v);
    known.is_some_and(|v| text::len(s.interpreter.store, s.mem, v) == 0)
}

/// §22.2.6.9 RegExp.prototype [ %Symbol.matchAll% ] ( string ).
fn match_all(s: &mut Step<'_, '_>) -> Next {
    const CONSTRUCTOR: usize = OWN;
    const FLAGS: usize = OWN + 1;
    const MATCHER: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    let this = s.at(THIS);
    match s.stage() {
        0 if this.as_object().is_none() => incompatible(s, "@@matchAll"),
        0 => s.text_of(A, 1),
        1 => {
            let default = Value::object(s.interpreter.intrinsic(s.mem, RegexpConstructor));
            s.run(Machine::Species, [this, default], CONSTRUCTOR, 2)
        }
        2 => s.get_name(this, Name::FLAGS, FLAGS, 3),
        3 => s.convert(Unary::Text, FLAGS, 4),
        4 => {
            let given = [this, s.at(FLAGS)];
            s.construct(s.at(CONSTRUCTOR), &given, MATCHER, 5)
        }
        5 => s.get(this, LAST_INDEX, NOW, 6),
        6 => s.convert(Unary::Length, NOW, 7),
        7 => s.put(s.object(MATCHER), LAST_INDEX, s.at(NOW), 8),
        _ => {
            let global = has_letter(s, FLAGS, b'g');
            let unicode = has_letter(s, FLAGS, b'u') || has_letter(s, FLAGS, b'v');
            let how = Value::int(i32::from(global) | i32::from(unicode) << 1);
            let above = s.interpreter.intrinsic(s.mem, RegexpTextIteratorPrototype);
            let own = [s.at(MATCHER), s.at(A), how];
            let class = Class::RegexpTextIterator;
            Next::Return(Value::object(
                s.interpreter.object_of(s.mem, class, above, &own),
            ))
        }
    }
}

/// §22.2.9.2.1 %RegExpStringIteratorPrototype%.next ( ).
fn next(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    const NOW: usize = OWN + 1;
    let this = s.at(THIS).as_object();
    let Some(r) = this.filter(|r| s.mem.get(*r).is(Class::RegexpTextIterator)) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method RegExp String Iterator.prototype.next called on incompatible receiver {v}"
        ));
    };
    let of = |s: &Step<'_, '_>, i| s.mem.get(r).own_cell(i);
    let how = of(s, 2);
    let give = |s: &mut Step<'_, '_>| {
        let mut v = s.at(FOUND);
        if v.as_object().is_none() {
            need!(Found::of(s.mem, v).asks(s));
            v = array(s, v);
        }
        Next::Return(s.interpreter.iterator_result(s.mem, v, false))
    };
    match s.stage() {
        0 if how == Value::HOLE => {
            let done = s.interpreter.iterator_result(s.mem, Value::UNDEFINED, true);
            Next::Return(done)
        }
        0 => s.run(Machine::RegexpExec, [of(s, 0), of(s, 1)], FOUND, 1),
        1 => {
            let global = how.as_int().expect("its flags") & 1 != 0;
            let found = s.at(FOUND) != Value::NULL;
            if !found || !global {
                s.mem.edit(r).set_own_cell(2, Value::HOLE);
            }
            if !found {
                return s.to(0);
            }
            if !global {
                return give(s);
            }
            matched(s, FOUND, NOW, 2)
        }
        2 => s.text_of(NOW, 3),
        3 if is_empty(s, s.at(NOW)) => s.get(of(s, 0), LAST_INDEX, NOW, 4),
        3 => give(s),
        4 => s.convert(Unary::Length, NOW, 5),
        5 => {
            let unicode = how.as_int().expect("its flags") & 2 != 0;
            let at = advance(s, of(s, 1), s.number(NOW), unicode);
            let matcher = of(s, 0).as_object().expect("a matcher");
            s.put(matcher, LAST_INDEX, Value::number(at), 6)
        }
        _ => give(s),
    }
}

/// §22.2.6.12 RegExp.prototype [ %Symbol.search% ] ( string ).
fn search(s: &mut Step<'_, '_>) -> Next {
    const BEFORE: usize = OWN;
    const FOUND: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let this = s.at(THIS);
    match s.stage() {
        0 if this.as_object().is_none() => incompatible(s, "@@search"),
        0 => s.text_of(A, 1),
        1 => s.get(this, LAST_INDEX, BEFORE, 2),
        2 => {
            if operate::same_value(s.interpreter.store, s.mem, s.at(BEFORE), Value::int(0)) {
                return s.to(3);
            }
            s.put(s.object(THIS), LAST_INDEX, Value::int(0), 3)
        }
        3 => s.run(Machine::RegexpExec, [this, s.at(A)], FOUND, 4),
        4 => s.get(this, LAST_INDEX, NOW, 5),
        5 => {
            let (now, before) = (s.at(NOW), s.at(BEFORE));
            if operate::same_value(s.interpreter.store, s.mem, now, before) {
                return s.to(6);
            }
            s.put(s.object(THIS), LAST_INDEX, before, 6)
        }
        6 => match s.at(FOUND) {
            Value::NULL => Next::Return(Value::int(-1)),
            found if found.as_object().is_some() => s.get_name(found, Name::INDEX, NOW, 7),
            found => {
                let array = array(s, found);
                s.get_name(array, Name::INDEX, NOW, 7)
            }
        },
        _ => Next::Return(s.at(NOW)),
    }
}

/// §22.2.6.11 RegExp.prototype [ %Symbol.replace% ] ( string, replaceValue ).
fn replace(s: &mut Step<'_, '_>) -> Next {
    const FLAGS: usize = OWN;
    const FOUND: usize = OWN + 1;
    const RESULTS: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const OUT: usize = OWN + 4;
    /// How much of the text the result has.
    const DONE: usize = OWN + 5;
    /// Which of the results is next, and which of its groups.
    const I: usize = OWN + 6;
    const GROUP: usize = OWN + 7;
    const COUNT: usize = OWN + 8;
    /// A `Row` of the match and its groups as texts.
    const GROUPS: usize = OWN + 9;
    const PLACE: usize = OWN + 10;
    const NAMED: usize = OWN + 11;
    /// A `Row` of the names the replacement asks for, and one of their values.
    const NAMES: usize = OWN + 12;
    const VALUES: usize = OWN + 13;
    const ONCE: usize = OWN + 14;
    let (this, with) = (s.at(THIS), s.at(B));
    let store = s.interpreter.store;
    match s.stage() {
        0 if this.as_object().is_none() => incompatible(s, "@@replace"),
        0 => s.text_of(A, 1),
        1 if operate::is_callable(s.mem, with) => s.to(2),
        1 => s.text_of(B, 2),
        2 => s.get_name(this, Name::FLAGS, FLAGS, 3),
        3 => s.convert(Unary::Text, FLAGS, 4),
        4 => {
            let results = Row::of(s.mem, List::default());
            s.set(RESULTS, Row::value(results));
            let global = has_letter(s, FLAGS, b'g');
            s.set(ONCE, Value::boolean(!global));
            if global {
                return s.put(s.object(THIS), LAST_INDEX, Value::int(0), 5);
            }
            s.to(5)
        }
        5 => s.run(Machine::RegexpExec, [this, s.at(A)], FOUND, 6),
        6 => {
            let found = s.at(FOUND);
            if found == Value::NULL {
                return s.to(10);
            }
            let results = s.row(RESULTS);
            Row::push(s.mem, results, found);
            if s.at(ONCE) == Value::TRUE {
                return s.to(10);
            }
            matched(s, FOUND, NOW, 7)
        }
        7 => s.text_of(NOW, 8),
        8 if is_empty(s, s.at(NOW)) => s.get(this, LAST_INDEX, NOW, 9),
        8 => s.to(5),
        9 => s.convert(Unary::Length, NOW, 19),
        19 => {
            let unicode = has_letter(s, FLAGS, b'u') || has_letter(s, FLAGS, b'v');
            let at = advance(s, s.at(A), s.number(NOW), unicode);
            s.put(s.object(THIS), LAST_INDEX, Value::number(at), 5)
        }
        // The results are there: each replaces its place in the text.
        // Nothing is replaced: the text itself, of which more may be known than of one put together from its parts.
        10 if s.mem.get(s.row(RESULTS)).cells.is_empty() => Next::Return(s.at(A)),
        10 => {
            s.set(OUT, Value::name(Name::EMPTY.0));
            s.set(DONE, Value::int(0));
            s.set(I, Value::int(0));
            if !operate::is_callable(s.mem, with) {
                let names = names_in(s, with);
                let names = List::default().extend(s.mem, names);
                let names = Row::value(Row::of(s.mem, names));
                s.set(NAMES, names);
            }
            s.to(11)
        }
        11 => {
            let results = *s.mem.get(s.row(RESULTS)).cells;
            let i = s.number(I) as u32;
            let Some(found) = results.get(s.mem, i) else {
                let v = s.at(A);
                let rest = if s.at(DONE) == Value::HOLE {
                    unknown::without_example(s.interpreter.store, s.mem, &[v], Sort::Text)
                } else {
                    let (done, length) = (s.number(DONE) as u32, length_of(s, v));
                    if done >= length {
                        return Next::Return(s.at(OUT));
                    }
                    piece(store, s.mem, v, done, length)
                };
                let out = s.at(OUT);
                return Next::Return(need!(joined(s, out, rest)));
            };
            if found.as_object().is_none() && names_groups(s, with) {
                need!(Found::of(s.mem, found).asks(s));
            }
            s.set_number(I, f64::from(i) + 1.0);
            s.set(FOUND, found);
            let groups = Row::of(s.mem, List::default());
            s.set(GROUPS, Row::value(groups));
            if found.as_object().is_some() {
                return s.get_name(found, Name::LENGTH, COUNT, 12);
            }
            let found = Found::of(s.mem, found);
            s.work.charge(1 + u64::from(found.groups()));
            for group in 0..=found.groups() {
                let v = found.group(s, group);
                Row::push(s.mem, groups, v);
            }
            let place = match found.bounds(s.mem, 0) {
                Some((place, _)) => Value::int(place as i32),
                None => unknown::without_example(
                    s.interpreter.store,
                    s.mem,
                    &[s.frame[A]],
                    Sort::Number,
                ),
            };
            s.set(PLACE, place);
            let named = found.named(s, |s, group| found.group(s, group));
            s.give(NAMED, named, 20)
        }
        // An object that the page's own `exec` gave.
        12 => s.convert(Unary::Length, COUNT, 13),
        13 => {
            s.set(GROUP, Value::int(0));
            s.to(14)
        }
        14 => {
            let group = s.number(GROUP);
            if group >= s.number(COUNT).max(1.0) {
                return s.get_name(s.at(FOUND), Name::GROUPS, NAMED, 20);
            }
            let key = s.interpreter.key(s.mem, s.frame[GROUP]);
            s.get(s.at(FOUND), key, NOW, 15)
        }
        15 if s.at(NOW) == Value::UNDEFINED && s.number(GROUP) > 0.0 => s.to(16),
        15 => s.text_of(NOW, 16),
        16 => {
            let (groups, v) = (s.row(GROUPS), s.at(NOW));
            Row::push(s.mem, groups, v);
            let group = s.number(GROUP);
            s.set_number(GROUP, group + 1.0);
            if group == 0.0 {
                return s.get_name(s.at(FOUND), Name::INDEX, PLACE, 17);
            }
            s.to(14)
        }
        17 => s.convert(Unary::Integer, PLACE, 18),
        18 => {
            let length = f64::from(length_of(s, s.at(A)));
            let place = s.number(PLACE).clamp(0.0, length);
            s.set_number(PLACE, place);
            s.to(14)
        }
        20 if operate::is_callable(s.mem, with) => {
            let given = s.row(GROUPS);
            Row::push(s.mem, given, s.frame[PLACE]);
            Row::push(s.mem, given, s.frame[A]);
            if s.at(NAMED) != Value::UNDEFINED {
                Row::push(s.mem, given, s.frame[NAMED]);
            }
            let given = crate::call::Args::of_row(s.mem, s.frame[GROUPS]);
            s.call_with(with, Value::UNDEFINED, given, NOW, 21)
        }
        21 => s.text_of(NOW, 30),
        20 => {
            let values = Row::of(s.mem, List::default());
            s.set(VALUES, Row::value(values));
            s.set(GROUP, Value::int(0));
            if s.at(NAMED) == Value::UNDEFINED {
                return s.to(25);
            }
            let named = need!(s.to_object(s.frame[NAMED]));
            s.give(NAMED, Value::object(named), 22)
        }
        22 => {
            let names = *s.mem.get(s.row(NAMES)).cells;
            match names.get(s.mem, s.number(GROUP) as u32) {
                Some(name) => {
                    let key = s.interpreter.key(s.mem, name);
                    s.get(s.at(NAMED), key, NOW, 23)
                }
                None => s.to(25),
            }
        }
        23 if s.at(NOW) == Value::UNDEFINED => s.give(NOW, Value::name(Name::EMPTY.0), 24),
        23 => s.text_of(NOW, 24),
        24 => {
            let (values, v) = (s.row(VALUES), s.at(NOW));
            Row::push(s.mem, values, v);
            let next = s.number(GROUP) + 1.0;
            s.set_number(GROUP, next);
            s.to(22)
        }
        25 => {
            let v = need!(replacement(s, [B, A, PLACE, GROUPS, NAMES, VALUES]));
            s.give(NOW, v, 30)
        }
        _ => {
            let v = s.at(A);
            // Nobody knows where the match lies, nor what is behind it: a page that compared the place knows no more of the end.
            let is_nowhere = s.at(DONE) == Value::HOLE || as_unknown(s.frame[PLACE]).is_some();
            if !is_nowhere && s.number(PLACE) < s.number(DONE) {
                return s.to(11);
            }
            let (place, done) = match is_nowhere {
                true => (0.0, 0.0),
                false => (s.number(PLACE), s.number(DONE)),
            };
            let before = if is_nowhere {
                unknown::without_example(s.interpreter.store, s.mem, &[v], Sort::Text)
            } else if place == done {
                // Nothing of the text, and no place in it for more: what stands there is the match.
                Value::name(Name::EMPTY.0)
            } else {
                piece(store, s.mem, v, done as u32, place as u32)
            };
            let out = s.at(OUT);
            let out = need!(joined(s, out, before));
            let out = need!(joined(s, out, s.frame[NOW]));
            s.set(OUT, out);
            if is_nowhere {
                return s.give(DONE, Value::HOLE, 11);
            }
            let place = s.number(PLACE);
            let groups = *s.mem.get(s.row(GROUPS)).cells;
            let matched = groups.get(s.mem, 0).expect("the match itself");
            let end = place + f64::from(length_of(s, matched));
            s.set_number(DONE, end.min(f64::from(length_of(s, v))));
            s.to(11)
        }
    }
}

/// The length of a text that is matched, or the least of one with something in it where there is no example.
fn length_of(s: &Step<'_, '_>, v: Value) -> u32 {
    unknown::example(s.mem, v).map_or(1, |v| text::len(s.interpreter.store, s.mem, v))
}

/// Whether what stands for a match depends on more of it than its place: a function gets its groups, and `$` may name one.
fn names_groups(s: &Step<'_, '_>, with: Value) -> bool {
    let store = s.interpreter.store;
    let example = unknown::example(s.mem, with).filter(|v| text::is_text(*v));
    example.is_none_or(|v| text::units(store, s.mem, v).contains(&u16::from(b'$')))
}

/// The names of groups that a replacement asks for with `$<name>`, in its order.
fn names_in(s: &Step<'_, '_>, with: Value) -> Vec<Value> {
    let store = s.interpreter.store;
    let Some(with) = unknown::example(s.mem, with) else {
        return Vec::new();
    };
    let units = text::units(store, s.mem, with);
    let (mut names, mut at) = (Vec::new(), 0);
    while let Some(dollar) = units[at..].iter().position(|unit| *unit == u16::from(b'$')) {
        at += dollar + 1;
        match units.get(at) {
            Some(unit) if *unit == u16::from(b'<') => {
                let rest = &units[at + 1..];
                let Some(end) = rest.iter().position(|unit| *unit == u16::from(b'>')) else {
                    break;
                };
                names.push(Value::name(store.intern(Text::from_units(&rest[..end])).0));
                at += end + 2;
            }
            Some(_) => at += 1,
            None => break,
        }
    }
    names
}

fn cells_of(mem: &Mem, row: Value) -> Vec<Value> {
    let cells = *mem.get(Row::at(row)).cells;
    (0..cells.len()).filter_map(|i| cells.get(mem, i)).collect()
}

/// ECMAScript §22.1.3.19.1 GetSubstitution of the cells: the replacement, the text, the place, the match with its groups, and
/// the named groups' names and values.
fn replacement(s: &mut Step<'_, '_>, cells: [usize; 6]) -> Result<Value, Next> {
    let store = s.interpreter.store;
    let [with, this, place, groups, names, values] = cells.map(|cell| s.at(cell));
    // A template that names nothing of the match is itself, whatever matched.
    if !names_groups(s, with) {
        return Ok(with);
    }
    let of: Vec<Value> = {
        let captures = *s.mem.get(Row::at(groups)).cells;
        let captures = (0..captures.len()).filter_map(|i| captures.get(s.mem, i));
        [with, this].into_iter().chain(captures).collect()
    };
    let has_none = |v: &Value| unknown::example(s.mem, *v).is_none();
    if place.as_number().is_none()
        || of.iter().any(has_none)
        || cells_of(s.mem, values).iter().any(has_none)
    {
        return Ok(unknown::without_example(store, s.mem, &[this], Sort::Text));
    }
    let known = |mem: &Mem, v| unknown::example(mem, v).expect("just asked");
    let captures: Vec<Value> = of[2..].iter().map(|v| known(s.mem, *v)).collect();
    let named: Vec<Value> = {
        let values = *s.mem.get(Row::at(values)).cells;
        let values = (0..values.len()).filter_map(|i| values.get(s.mem, i));
        values.map(|v| known(s.mem, v)).collect()
    };
    let named = (names != Value::HOLE && !named.is_empty()).then_some(&named[..]);
    let place = place.as_number().expect("a place") as u32;
    let (template, whole) = (known(s.mem, with), known(s.mem, this));
    s.work
        .charge(1 + u64::from(text::len(store, s.mem, template) / 16));
    let made = substitution(store, s.mem, template, whole, place, &captures, named);
    let made = made.map_err(|fault| s.fault(fault))?;
    if of.iter().all(|v| unknown::known(s.mem, *v).is_some()) {
        return Ok(made);
    }
    Ok(unknown::derived_text(s.mem, &of, made))
}

/// §22.2.6.14 RegExp.prototype [ %Symbol.split% ] ( string, limit ).
///
/// The text is asked at each place whether the pattern stands there. Where nothing of the page's can tell, the pattern without
/// its `y` finds the next place in one go.
fn split(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    const FLAGS: usize = OWN + 1;
    const SPLITTER: usize = OWN + 2;
    const LIMIT: usize = OWN + 3;
    const OUT: usize = OWN + 4;
    /// Where the piece begins that is being looked for, and where the pattern is asked for next.
    const FROM: usize = OWN + 5;
    const AT: usize = OWN + 6;
    const FOUND: usize = OWN + 7;
    const GROUP: usize = OWN + 8;
    let (this, v) = (s.at(THIS), s.at(A));
    let store = s.interpreter.store;
    let push = |s: &mut Step<'_, '_>, v: Value| -> bool {
        let out = s.object(OUT);
        s.interpreter.push(s.mem, out, v);
        let elements = crate::property::array_elements(s.mem.get(out));
        f64::from(s.mem.get(elements).length) == s.number(LIMIT)
    };
    match s.stage() {
        0 if this.as_object().is_none() => incompatible(s, "@@split"),
        0 => s.text_of(A, 1),
        1 => {
            let default = Value::object(s.interpreter.intrinsic(s.mem, RegexpConstructor));
            s.run(Machine::Species, [this, default], NOW, 2)
        }
        2 => s.get_name(this, Name::FLAGS, FLAGS, 3),
        3 => s.convert(Unary::Text, FLAGS, 4),
        4 => {
            let mut flags = s.at(FLAGS);
            if !has_letter(s, FLAGS, b'y') {
                let y = text::of_str(s.mem, "y");
                flags = need!(s.join(flags, y));
            }
            s.construct(s.at(NOW), &[this, flags], SPLITTER, 5)
        }
        5 if s.at(B) == Value::UNDEFINED => s.give(LIMIT, Value::double(4294967295.0), 6),
        5 => {
            s.set(LIMIT, s.at(B));
            s.convert(Unary::Number, LIMIT, 6)
        }
        6 => {
            let limit = operate::int32(s.number(LIMIT)) as u32;
            s.set_number(LIMIT, f64::from(limit));
            let out = s.array(List::default());
            s.set(OUT, out);
            if limit == 0 {
                return Next::Return(out);
            }
            s.set(FROM, Value::int(0));
            s.set(AT, Value::int(0));
            if length_of(s, v) == 0 {
                return s.run(Machine::RegexpExec, [s.at(SPLITTER), v], FOUND, 20);
            }
            // Whether the engine's own `exec` is what runs at each place.
            let splitter = s.object(SPLITTER);
            let own = s.mem.get(splitter).is(Class::Regexp) && {
                let exec = s
                    .interpreter
                    .get_now(s.mem, splitter, Key::Name(Name::EXEC));
                exec == Value::object(s.interpreter.intrinsic(s.mem, RegexpExec))
            };
            if !own {
                return s.to(10);
            }
            let pattern = store.pattern(pattern_id(s.mem, splitter));
            let flags = store.text(pattern.flags).to_string().replace('y', "");
            let id = store.pattern_of(pattern.source, store.name(&flags));
            s.set(NOW, Value::int(id as i32));
            s.enter(7);
            Next::Pattern(id)
        }
        20 => {
            if s.at(FOUND) == Value::NULL {
                push(s, v);
            }
            Next::Return(s.at(OUT))
        }
        7 => {
            if s.number(AT) >= f64::from(length_of(s, v)) {
                return s.to(15);
            }
            s.run(Machine::Find, [s.at(NOW), v, s.at(AT)], FOUND, 8)
        }
        8 if s.at(FOUND) == Value::NULL => s.to(15),
        8 if s.at(FOUND) == Value::TRUE => {
            let id = s.at(NOW).as_int().expect("its number") as u32;
            let groups = program(store, id).groups;
            for _ in 0..groups + 2 {
                let part = unknown::without_example(s.interpreter.store, s.mem, &[v], Sort::Text);
                if push(s, part) {
                    break;
                }
            }
            Next::Return(s.at(OUT))
        }
        8 => {
            let cells = *s.mem.get(s.row(FOUND)).cells;
            let at = |i| cells.get(s.mem, i).and_then(Value::as_int).expect("bounds") as u32;
            let (begin, end) = (at(0), at(1));
            let from = s.number(FROM);
            if begin >= length_of(s, v) {
                return s.to(15);
            }
            if f64::from(end) == from {
                let next = advance(s, v, s.number(AT), unicode(s, FLAGS));
                s.set_number(AT, next);
                return s.to(7);
            }
            let found = s.row(FOUND);
            for value in [v, s.at(NOW)] {
                Row::push(s.mem, found, value);
            }
            let piece = piece(store, s.mem, v, from as u32, begin);
            if push(s, piece) {
                return Next::Return(s.at(OUT));
            }
            let found = Found::of(s.mem, s.frame[FOUND]);
            for group in 1..=found.groups() {
                let v = found.group(s, group);
                if push(s, v) {
                    return Next::Return(s.at(OUT));
                }
            }
            let end = f64::from(end);
            s.set_number(FROM, end);
            s.set_number(AT, end);
            s.to(7)
        }
        // By the page's own `exec`.
        10 => {
            if s.number(AT) >= f64::from(length_of(s, v)) {
                return s.to(15);
            }
            s.put(s.object(SPLITTER), LAST_INDEX, s.at(AT), 11)
        }
        11 => s.run(Machine::RegexpExec, [s.at(SPLITTER), v], FOUND, 12),
        12 if s.at(FOUND) == Value::NULL => s.to(18),
        12 => s.get(s.at(SPLITTER), LAST_INDEX, NOW, 13),
        18 => {
            let next = advance(s, v, s.number(AT), unicode(s, FLAGS));
            s.set_number(AT, next);
            s.to(10)
        }
        13 => s.convert(Unary::Length, NOW, 14),
        14 => {
            let end = s.number(NOW).min(f64::from(length_of(s, v)));
            if end == s.number(FROM) {
                return s.to(18);
            }
            let piece = piece(store, s.mem, v, s.number(FROM) as u32, s.number(AT) as u32);
            if push(s, piece) {
                return Next::Return(s.at(OUT));
            }
            s.set_number(FROM, end);
            s.set_number(AT, end);
            s.set(GROUP, Value::int(0));
            if s.at(FOUND).as_object().is_none() {
                let array = array(s, s.frame[FOUND]);
                s.set(FOUND, array);
            }
            s.get_name(s.at(FOUND), Name::LENGTH, NOW, 16)
        }
        16 => s.convert(Unary::Length, NOW, 17),
        17 => {
            let group = s.number(GROUP) + 1.0;
            if group >= s.number(NOW) {
                return s.to(10);
            }
            s.set_number(GROUP, group);
            let (found, key) = (s.at(FOUND), s.interpreter.key(s.mem, s.frame[GROUP]));
            s.get(found, key, CALLEE, 19)
        }
        19 => {
            let v = s.at(CALLEE);
            if push(s, v) {
                return Next::Return(s.at(OUT));
            }
            s.to(17)
        }
        _ => {
            let last = piece(store, s.mem, v, s.number(FROM) as u32, length_of(s, v));
            push(s, last);
            Next::Return(s.at(OUT))
        }
    }
}

fn unicode(s: &Step<'_, '_>, flags: usize) -> bool {
    has_letter(s, flags, b'u') || has_letter(s, flags, b'v')
}

/// The text of the last match and that match, or an empty one.
fn last_match(call: &mut Call<'_, '_>) -> Result<(Value, Option<Found>), Stop> {
    let found = call.mem.get(call.interpreter.realm).last_match;
    Ok(match found.some() {
        Some(found) => {
            let found = Found::of(call.mem, Row::value(found));
            if found.is_nowhere(call.mem) {
                return Err(Stop::Gap(
                    "the last match, of which the unknown's example has none",
                ));
            }
            (found.text, Some(found))
        }
        None => (Value::name(Name::EMPTY.0), None),
    })
}

fn last_input(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = call.mem.get(call.interpreter.realm).last_input;
    Ok(if v == Value::HOLE {
        Value::name(Name::EMPTY.0)
    } else {
        v
    })
}

fn write_input(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.convert(Unary::Text, A, 1),
        _ => {
            let (realm, v) = (s.interpreter.realm, s.at(A));
            s.mem.edit(realm).last_input = v;
            Next::Return(Value::UNDEFINED)
        }
    }
}

fn last_piece(
    call: &mut Call<'_, '_>,
    bounds: impl Fn(&Mem, &Found, u32) -> Option<(u32, u32)>,
) -> Result<Value, Stop> {
    let empty = Value::name(Name::EMPTY.0);
    let (v, Some(found)) = last_match(call)? else {
        return Ok(empty);
    };
    let store = call.interpreter.store;
    let example = unknown::example(call.mem, v).expect("a text that was matched");
    let length = text::len(store, call.mem, example);
    Ok(match bounds(call.mem, &found, length) {
        Some((from, to)) => piece(store, call.mem, v, from, to),
        None => empty,
    })
}

fn last_group(call: &mut Call<'_, '_>, group: u32) -> Result<Value, Stop> {
    last_piece(call, |mem, found, _| {
        found.bounds(mem, group).filter(|_| group <= found.groups())
    })
}

fn last_paren(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    last_piece(call, |mem, found, _| {
        let last = found.groups();
        found.bounds(mem, last).filter(|_| last > 0)
    })
}

fn last_side(call: &mut Call<'_, '_>, left: bool) -> Result<Value, Stop> {
    last_piece(call, |mem, found, length| {
        let (from, to) = found.bounds(mem, 0)?;
        Some(if left { (0, from) } else { (to, length) })
    })
}
