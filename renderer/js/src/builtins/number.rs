//! ECMAScript §21.1 Number Objects, §21.2 BigInt Objects, §21.3 The Math Object, and §19.2 Function Properties of the
//! Global Object.

use crate::assumed::Assumed;
use crate::bigint;
use crate::builtins::symbol::{primitive_of, this_primitive};
use crate::builtins::text::push_character;
use crate::builtins::{
    Call, Constant, ConstantOf, Native, Now, Stop, intl, now, quick, steps, tag,
};
use crate::convert::{To, Unary};
use crate::interpret::Interpreter;
use crate::machine::native::{A, NEW_TARGET, OWN, THIS};
use crate::machine::{Early, Machine, Next, Step};
use crate::need;
use crate::number;
use crate::object::{Class, ObjectValue};
use crate::operate::{self, Kind};
use crate::realm::Intrinsic::*;
use crate::spot::{self, Sort};
use crate::store::{HIDDEN, Name};
use crate::text;
use crate::unknown::{self, Question};
use renderer_base::decode;
use renderer_heap::{Mem, Value};

const fn of_number(name: &'static str, run: Now) -> Native {
    now(Math, name, 1, run)
        .takes(To::Any, &[To::Number])
        .gives(Sort::Number)
}

macro_rules! approximate {
    ($name:literal, $of:path) => {
        of_number($name, |call| Ok(Value::number($of(call.number(0)))))
    };
}

impl Interpreter<'_> {
    /// The next 64 bits that a page has by chance. The draws are the path's: a step of SplitMix64 (Steele, Lea and Flood, 2014)
    /// each.
    pub fn draw(&self, mem: &mut Mem) -> u64 {
        let path = mem.edit(self.path);
        path.draws = path.draws.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut v = path.draws;
        v = (v ^ v >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        v = (v ^ v >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        v ^ v >> 31
    }

    /// The next 64 bits for `crypto`, which nothing that a page has by chance says before: a block of ChaCha20 each, RFC 8439
    /// §2.3 The ChaCha20 Block Function, by the path's own key.
    pub fn draw_secret(&self, mem: &mut Mem) -> u64 {
        let path = mem.edit(self.path);
        let (key, count) = (path.secret, path.secrets);
        path.secrets += 1;
        let half = |of: u64, high| (if high { of >> 32 } else { of }) as u32;
        let mut first = [0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574].to_vec();
        first.extend(
            key.iter()
                .flat_map(|part| [half(*part, false), half(*part, true)]),
        );
        first.extend([half(count, false), half(count, true), 0, 0]);
        let mut block = first.clone();
        let mut turn = |[a, b, c, d]: [usize; 4]| {
            for (to, from, by, turned) in [(a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)]
            {
                block[to] = block[to].wrapping_add(block[from]);
                block[by] = (block[by] ^ block[to]).rotate_left(turned);
            }
        };
        for _ in 0..10 {
            for i in 0..4 {
                turn([i, i + 4, i + 8, i + 12]);
            }
            for i in 0..4 {
                turn([i, (i + 1) % 4 + 4, (i + 2) % 4 + 8, (i + 3) % 4 + 12]);
            }
        }
        let word = |i: usize| u64::from(block[i].wrapping_add(first[i]));
        word(0) | word(1) << 32
    }
}

pub const NATIVES: &[Native] = &[
    quick(
        Global,
        "Number",
        1,
        |call| {
            let is_simple = !call.constructs() && call.interpreter.spend(0);
            let v = is_simple.then(|| call.argument(0))?;
            v.as_number().map(|_| v).or_else(|| {
                let v = match call.arguments.is_empty() {
                    true => Value::int(0),
                    false => v,
                };
                let v = call.convert(Unary::Number, v);
                v.filter(|_| !matches!(operate::kind(call.argument(0)), Kind::BigInt(_)))
            })
        },
        1,
        construct,
    )
    .constructor(NumberConstructor, NumberPrototype),
    quick(
        NumberConstructor,
        "isFinite",
        1,
        |call| is_quickly(call, f64::is_finite),
        0,
        |s| is(s, f64::is_finite),
    ),
    quick(
        NumberConstructor,
        "isInteger",
        1,
        |call| is_quickly(call, is_integer),
        0,
        |s| is(s, is_integer),
    ),
    quick(
        NumberConstructor,
        "isNaN",
        1,
        |call| is_quickly(call, f64::is_nan),
        0,
        |s| is(s, f64::is_nan),
    ),
    quick(
        NumberConstructor,
        "isSafeInteger",
        1,
        |call| is_quickly(call, is_safe),
        0,
        |s| is(s, is_safe),
    ),
    now(Global, "parseFloat", 1, |call| {
        let units = text::units(call.interpreter.store, call.mem, call.argument(0));
        let units = number::trimmed(&units);
        Ok(Value::number(
            number::decimal(units).map_or(f64::NAN, |found| found.0),
        ))
    })
    .takes(To::Any, &[To::Text])
    .gives(Sort::Number),
    now(Global, "parseInt", 2, parse_int)
        .takes(To::Any, &[To::Text, To::Number])
        .gives(Sort::Number),
    quick(
        Global,
        "isFinite",
        1,
        |call| is_quickly(call, f64::is_finite).filter(|_| call.argument(0).as_number().is_some()),
        0,
        |s| is_as_number(s, f64::is_finite),
    ),
    quick(
        Global,
        "isNaN",
        1,
        |call| is_quickly(call, f64::is_nan).filter(|_| call.argument(0).as_number().is_some()),
        0,
        |s| is_as_number(s, f64::is_nan),
    ),
    now(Global, "decodeURI", 1, |call| decode(call, b";/?:@&=+$,#"))
        .takes(To::Any, &[To::Text])
        .gives(Sort::Text),
    quick(
        Global,
        "decodeURIComponent",
        1,
        |call| {
            let v = call.argument(0);
            text::is_text(v).then(|| decode(call, b"").ok())?
        },
        0,
        decode_component,
    ),
    now(Global, "encodeURI", 1, |call| {
        encode(call, b";/?:@&=+$,#-_.!~*'()")
    })
    .takes(To::Any, &[To::Text])
    .gives(Sort::Text),
    now(Global, "encodeURIComponent", 1, |call| {
        encode(call, b"-_.!~*'()")
    })
    .takes(To::Any, &[To::Text])
    .gives(Sort::Text),
    // §B.2.1.1 escape ( string ).
    now(Global, "escape", 1, |call| {
        let units = text::units(call.interpreter.store, call.mem, call.argument(0));
        let mut out = String::new();
        for unit in units {
            match u8::try_from(unit) {
                Ok(c) if c.is_ascii_alphanumeric() || b"@*_+-./".contains(&c) => out.push(c.into()),
                Ok(c) => out.push_str(&format!("%{c:02X}")),
                Err(_) => out.push_str(&format!("%u{unit:04X}")),
            }
        }
        Ok(call.text(&out))
    })
    .takes(To::Any, &[To::Text])
    .gives(Sort::Text),
    // §B.2.1.2 unescape ( string ).
    //
    // Residual: what it makes of `%u` and a character that decodeURIComponent reads as one of several escapes is not known to come from the
    // text. The diff that gives a text its own decoding for this ends that; until then no attack goes through one.
    now(Global, "unescape", 1, |call| {
        let units = text::units(call.interpreter.store, call.mem, call.argument(0));
        let hex = |from: usize, count: usize| -> Option<u16> {
            let digits = units.get(from..from + count)?;
            let digit = |unit: &u16| char::from_u32(u32::from(*unit))?.to_digit(16);
            digits
                .iter()
                .try_fold(0, |v, unit| Some(v * 16 + digit(unit)? as u16))
        };
        let (mut out, mut at) = (Vec::new(), 0);
        while let Some(&unit) = units.get(at) {
            let long = units.get(at + 1) == Some(&u16::from(b'u'));
            let found = match unit == u16::from(b'%') {
                true if long => hex(at + 2, 4).map(|v| (v, 6)),
                true => hex(at + 1, 2).map(|v| (v, 3)),
                false => None,
            };
            let (v, count) = found.unwrap_or((unit, 1));
            out.push(v);
            at += count;
        }
        let (store, given) = (call.interpreter.store, call.argument(0));
        if text::has_parts(store, call.mem, given)
            && let Some(same) = text::decode(store, call.mem, given, false)
            && text::units(store, call.mem, same) == out
        {
            return Ok(same);
        }
        Ok(text::of_units(call.mem, &out))
    })
    .takes(To::Any, &[To::Text])
    .gives(Sort::Text),
    now(NumberPrototype, "toExponential", 1, |call| {
        let (v, digits) = this_and_digits(call, "toExponential")?;
        if !v.is_finite() {
            return Ok(call.text(&number::text(v)));
        }
        check_digits(call, digits, 0.0, "toExponential() argument")?;
        let given = call.argument(0) != Value::UNDEFINED;
        let text = match given {
            true => exponential(v, digits as usize),
            false => shortest_exponential(v),
        };
        Ok(call.text(&text))
    })
    .takes(To::Any, &[To::MaybeInteger])
    .gives(Sort::Text),
    now(NumberPrototype, "toFixed", 1, |call| {
        let (v, digits) = this_and_digits(call, "toFixed")?;
        check_digits(call, digits, 0.0, "toFixed() digits argument")?;
        if v.abs() >= 1e21 || !v.is_finite() {
            return Ok(call.text(&number::text(v)));
        }
        Ok(call.text(&fixed(v, digits as usize)))
    })
    .takes(To::Any, &[To::MaybeInteger])
    .gives(Sort::Text),
    steps(NumberPrototype, "toLocaleString", 0, 1, |s| {
        let this = need!(s.assume(s.at(THIS), Assumed::This));
        let v = primitive_of(s.mem, this);
        match v.as_number() {
            Some(_) => intl::number::to_locale_text(s, v),
            None => {
                s.type_error("Number.prototype.toLocaleString requires that 'this' be a Number")
            }
        }
    }),
    now(NumberPrototype, "toPrecision", 1, |call| {
        let (v, digits) = this_and_digits(call, "toPrecision")?;
        if call.argument(0) == Value::UNDEFINED || !v.is_finite() {
            return Ok(call.text(&number::text(v)));
        }
        check_digits(call, digits, 1.0, "toPrecision() argument")?;
        let p = digits as usize;
        let text = exponential(v, p - 1);
        let e = text
            .split_once('e')
            .map_or(0, |(_, e)| e.parse::<i32>().unwrap_or(0));
        if (-6..p as i32).contains(&e) {
            let digits = (p as i32 - 1 - e) as usize;
            return Ok(call.text(&fixed(v, digits)));
        }
        Ok(call.text(&text))
    })
    .takes(To::Any, &[To::MaybeInteger])
    .gives(Sort::Text),
    now(NumberPrototype, "toString", 1, |call| {
        let (v, radix) = this_and_digits(call, "toString")?;
        let radix = if call.argument(0) == Value::UNDEFINED {
            10.0
        } else {
            radix
        };
        if !(2.0..=36.0).contains(&radix) {
            return Err(call.range_error("toString() radix argument must be between 2 and 36"));
        }
        let text = if radix == 10.0 {
            number::text(v)
        } else {
            in_radix(v, radix as u32)
        };
        Ok(call.text(&text))
    })
    .takes(To::Any, &[To::MaybeInteger])
    .gives(Sort::Text),
    now(NumberPrototype, "valueOf", 0, |call| {
        Ok(Value::number(this_and_digits(call, "valueOf")?.0))
    }),
    // §21.2.1.1 BigInt ( value ).
    now(Global, "BigInt", 1, |call| {
        if call.constructs() {
            return Err(call.type_error("BigInt is not a constructor"));
        }
        let v = call.argument(0);
        let v = match v.as_number() {
            Some(v) => bigint::of_number(call.mem, v),
            None => bigint::of_value(call.interpreter.store, call.mem, v),
        };
        v.map_err(|fault| call.fault(fault))
    })
    .takes(To::Any, &[To::Primitive])
    .constructor(BigIntConstructor, BigIntPrototype),
    now(BigIntConstructor, "asIntN", 2, |call| wrapped(call, true))
        .takes(To::Any, &[To::Index, To::BigInt]),
    now(BigIntConstructor, "asUintN", 2, |call| wrapped(call, false))
        .takes(To::Any, &[To::Index, To::BigInt]),
    steps(BigIntPrototype, "toLocaleString", 0, 1, |s| {
        let this = need!(s.assume(s.at(THIS), Assumed::This));
        let v = primitive_of(s.mem, this);
        match operate::kind(v) {
            Kind::BigInt(_) => intl::number::to_locale_text(s, v),
            _ => s.type_error("BigInt.prototype.toLocaleString requires that 'this' be a BigInt"),
        }
    }),
    now(BigIntPrototype, "toString", 0, |call| {
        let r = this_bigint(call, "toString")?;
        let radix = call.argument(0).as_number().unwrap_or(10.0);
        if !(2.0..=36.0).contains(&radix) {
            return Err(call.range_error("toString() radix argument must be between 2 and 36"));
        }
        let text = bigint::text(call.mem, r, radix as u32);
        Ok(call.text(&text))
    })
    .takes(To::Any, &[To::MaybeInteger])
    .gives(Sort::Text),
    now(BigIntPrototype, "valueOf", 0, |call| {
        this_bigint(call, "valueOf")?;
        this_primitive(call)
    }),
    of_number("abs", |call| Ok(Value::number(call.number(0).abs()))),
    approximate!("acos", math::acos),
    approximate!("acosh", math::acosh),
    approximate!("asin", math::asin),
    approximate!("asinh", math::asinh),
    approximate!("atan", math::atan),
    approximate!("atanh", math::atanh),
    now(Math, "atan2", 2, |call| {
        Ok(Value::number(math::atan2(call.number(0), call.number(1))))
    })
    .takes(To::Any, &[To::Number, To::Number])
    .gives(Sort::Number),
    of_number("ceil", |call| Ok(Value::number(call.number(0).ceil()))),
    approximate!("cbrt", math::cbrt),
    approximate!("expm1", math::expm1),
    now(Math, "clz32", 1, |call| {
        let v = operate::int32(call.number(0)) as u32;
        Ok(Value::int(v.leading_zeros() as i32))
    })
    .takes(To::Any, &[To::Number])
    .gives(Sort::Number),
    approximate!("cos", math::cos),
    approximate!("cosh", math::cosh),
    approximate!("exp", math::exp),
    of_number("floor", |call| Ok(Value::number(call.number(0).floor()))),
    of_number("fround", |call| {
        Ok(Value::number(f64::from(call.number(0) as f32)))
    }),
    of_number("f16round", |call| Ok(Value::number(half(call.number(0))))),
    // §21.3.2.18 Math.hypot ( ...args ).
    now(Math, "hypot", 2, |call| {
        let all: Vec<f64> = call
            .arguments
            .iter()
            .filter_map(|v| v.as_number())
            .collect();
        if all.iter().any(|v| v.is_infinite()) {
            return Ok(Value::number(f64::INFINITY));
        }
        // As V8: each by the greatest, summed with Kahan's compensation.
        let most = all.iter().fold(0.0, |m: f64, v| {
            if v.is_nan() || m.is_nan() {
                f64::NAN
            } else {
                m.max(v.abs())
            }
        });
        if most == 0.0 || most.is_nan() {
            return Ok(Value::number(most));
        }
        let (mut sum, mut lost) = (0.0, 0.0);
        for v in all {
            let n = v.abs() / most;
            let summand = n * n - lost;
            let next = sum + summand;
            lost = (next - sum) - summand;
            sum = next;
        }
        Ok(Value::number(sum.sqrt() * most))
    })
    .rest(To::Number)
    .gives(Sort::Number),
    now(Math, "imul", 2, |call| {
        let (a, b) = (
            operate::int32(call.number(0)),
            operate::int32(call.number(1)),
        );
        Ok(Value::int(a.wrapping_mul(b)))
    })
    .takes(To::Any, &[To::Number, To::Number])
    .gives(Sort::Number)
    .short(|_, _, _, given| match given {
        [a, b] => Value::ints(*a, *b).map(|(a, b)| Value::int(a.wrapping_mul(b))),
        _ => None,
    }),
    approximate!("log", math::log),
    approximate!("log1p", math::log1p),
    approximate!("log2", math::log2),
    approximate!("log10", math::log10),
    now(Math, "max", 2, |call| {
        Ok(greatest(call, f64::NEG_INFINITY, |a, b| {
            a > b || b == 0.0 && a == 0.0 && b.is_sign_negative()
        }))
    })
    .rest(To::Number)
    .gives(Sort::Number),
    now(Math, "min", 2, |call| {
        Ok(greatest(call, f64::INFINITY, |a, b| {
            a < b || b == 0.0 && a == 0.0 && a.is_sign_negative()
        }))
    })
    .rest(To::Number)
    .gives(Sort::Number),
    now(Math, "pow", 2, |call| {
        Ok(Value::number(math::pow(call.number(0), call.number(1))))
    })
    .takes(To::Any, &[To::Number, To::Number])
    .gives(Sort::Number),
    // §21.3.2.27 Math.random ( ): the upper bits of a draw are a multiple of 2^-53.
    //
    // Residual: a draw is a number and no unknown, so of what a page does by chance only one side is seen. The diff that lets
    // the built-ins take an unknown number names each draw as a source; until then a page that shows a part of itself to one
    // visitor in ten shows it in all of its paths or in none.
    now(Math, "random", 0, |call| {
        let v = call.interpreter.draw(call.mem);
        Ok(Value::number((v >> 11) as f64 * math::power_of_two(-53)))
    }),
    of_number("round", |call| {
        let v = call.number(0);
        // Halfway goes up, and what lies between -0.5 and 0 is -0.
        let down = v.floor();
        let v = if v - down >= 0.5 { down + 1.0 } else { down };
        Ok(Value::number(if v == 0.0 {
            v.copysign(call.number(0))
        } else {
            v
        }))
    }),
    of_number("sign", |call| {
        let v = call.number(0);
        Ok(Value::number(if v == 0.0 || v.is_nan() {
            v
        } else {
            v.signum()
        }))
    }),
    approximate!("sin", math::sin),
    approximate!("sinh", math::sinh),
    of_number("sqrt", |call| Ok(Value::number(call.number(0).sqrt()))),
    approximate!("tan", math::tan),
    approximate!("tanh", math::tanh),
    of_number("trunc", |call| Ok(Value::number(call.number(0).trunc()))),
];

const SAFE: f64 = 9007199254740991.0;

pub const CONSTANTS: &[ConstantOf] = &[
    (
        NumberConstructor,
        "EPSILON",
        Constant::Number(f64::EPSILON),
        0,
    ),
    (
        NumberConstructor,
        "MAX_SAFE_INTEGER",
        Constant::Number(SAFE),
        0,
    ),
    (
        NumberConstructor,
        "MAX_VALUE",
        Constant::Number(f64::MAX),
        0,
    ),
    (
        NumberConstructor,
        "MIN_SAFE_INTEGER",
        Constant::Number(-SAFE),
        0,
    ),
    (NumberConstructor, "MIN_VALUE", Constant::Number(5e-324), 0),
    (NumberConstructor, "NaN", Constant::Number(f64::NAN), 0),
    (
        NumberConstructor,
        "NEGATIVE_INFINITY",
        Constant::Number(f64::NEG_INFINITY),
        0,
    ),
    (
        NumberConstructor,
        "POSITIVE_INFINITY",
        Constant::Number(f64::INFINITY),
        0,
    ),
    (
        NumberConstructor,
        "parseFloat",
        Constant::Same(Global, "parseFloat"),
        HIDDEN,
    ),
    (
        NumberConstructor,
        "parseInt",
        Constant::Same(Global, "parseInt"),
        HIDDEN,
    ),
    (Math, "E", Constant::Number(std::f64::consts::E), 0),
    (Math, "LN10", Constant::Number(std::f64::consts::LN_10), 0),
    (Math, "LN2", Constant::Number(std::f64::consts::LN_2), 0),
    (
        Math,
        "LOG10E",
        Constant::Number(std::f64::consts::LOG10_E),
        0,
    ),
    (Math, "LOG2E", Constant::Number(std::f64::consts::LOG2_E), 0),
    (Math, "PI", Constant::Number(std::f64::consts::PI), 0),
    (
        Math,
        "SQRT1_2",
        Constant::Number(std::f64::consts::FRAC_1_SQRT_2),
        0,
    ),
    (Math, "SQRT2", Constant::Number(std::f64::consts::SQRT_2), 0),
    tag(Math, "Math"),
    tag(BigIntPrototype, "BigInt"),
];

fn is_integer(v: f64) -> bool {
    v.is_finite() && v.trunc() == v
}

fn is_safe(v: f64) -> bool {
    is_integer(v) && v.abs() <= SAFE
}

fn is_quickly(call: &mut Call<'_, '_>, test: fn(f64) -> bool) -> Option<Value> {
    let v = unknown::known(call.mem, call.argument(0))?;
    let is = v.as_number().is_some_and(test);
    call.interpreter.spend(0).then(|| Value::boolean(is))
}

/// §21.1.2.2 Number.isFinite ( number ), §21.1.2.3 isInteger, §21.1.2.4 isNaN and §21.1.2.5 isSafeInteger.
fn is(s: &mut Step<'_, '_>, test: fn(f64) -> bool) -> Next {
    if !need!(may_be_number(s)) {
        return Next::Return(Value::FALSE);
    }
    passes(s, test)
}

/// §19.2.2 isFinite ( number ) and §19.2.3 isNaN ( number ).
fn is_as_number(s: &mut Step<'_, '_>, test: fn(f64) -> bool) -> Next {
    match s.stage() {
        0 => {
            need!(may_be_number(s));
            s.convert(Unary::Number, A, 1)
        }
        _ => passes(s, test),
    }
}

/// Whether the argument is a number, or may be one. Of a value that stands in a JSON text the path is asked that, as by `typeof`.
fn may_be_number(s: &mut Step<'_, '_>) -> Early<bool> {
    let v = s.at(A);
    if spot::of(s.mem, v).is_some() {
        return s.ask_whether(Question::Is(v, Sort::Number));
    }
    Ok(unknown::sort(s.mem, v).is_none_or(|sort| sort == Sort::Number))
}

/// Whether the number in the first cell passes the test. One that stands in a JSON text is finite (RFC 8259 §6 Numbers), and a test that a whole
/// number, a part of one and the greatest pass alike is about nothing else.
fn passes(s: &mut Step<'_, '_>, test: fn(f64) -> bool) -> Next {
    let v = s.at(A);
    let is_it = |v: Value| Value::boolean(v.as_number().is_some_and(test));
    if let Some(v) = unknown::known(s.mem, v) {
        return Next::Return(is_it(v));
    }
    let is_of_json = spot::of(s.mem, v).is_some() && unknown::sort(s.mem, v) == Some(Sort::Number);
    if is_of_json && test(0.0) == test(f64::MAX) && test(0.5) == test(0.0) {
        return Next::Return(Value::boolean(test(0.0)));
    }
    let example = unknown::example(s.mem, v).map_or(Value::HOLE, is_it);
    let is = unknown::derived(s.mem, &[v], example);
    unknown::always(s.mem, is, Sort::Boolean);
    Next::Return(is)
}

fn greatest(call: &Call<'_, '_>, least: f64, beats: fn(f64, f64) -> bool) -> Value {
    let mut most = least;
    for v in call.arguments {
        let v = v.as_number().expect("converted");
        if v.is_nan() {
            return Value::double(v);
        }
        if beats(v, most) {
            most = v;
        }
    }
    Value::number(most)
}

/// §21.1.1.1 Number ( value ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 if s.count() == 0 => s.give(A, Value::int(0), 1),
        0 => {
            if crate::unknown::as_unknown(s.at(A)).is_some() && s.at(NEW_TARGET) == Value::UNDEFINED
            {
                return match s.interpreter.unary(s.mem, Unary::Number, s.frame[A]) {
                    Ok(v) => Next::Return(v),
                    Err(fault) => s.fault(fault),
                };
            }
            s.convert(Unary::Numeric, A, 1)
        }
        1 => {
            if let Kind::BigInt(r) = operate::kind(s.at(A)) {
                let v = bigint::number(s.mem, r);
                s.set_number(A, v);
            }
            if s.at(NEW_TARGET) == Value::UNDEFINED {
                return Next::Return(s.at(A));
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, OWN, 2)
        }
        _ => {
            let above = s.class_above(OWN);
            let own = [s.at(A)];
            let made = s
                .interpreter
                .object_of(s.mem, Class::Primitive, above, &own);
            Next::Return(Value::object(made))
        }
    }
}

/// §21.1.3.7.1 ThisNumberValue ( value ), and the argument as a number, which is 0 where there is none.
fn this_and_digits(call: &mut Call<'_, '_>, method: &str) -> Result<(f64, f64), Stop> {
    let v = this_primitive(call)?;
    let digits = call.argument(0).as_number().unwrap_or(0.0);
    if let Some(v) = v.as_number() {
        return Ok((v, digits));
    }
    let text = format!("Number.prototype.{method} requires that 'this' be a Number");
    Err(call.type_error(&text))
}

fn check_digits(call: &mut Call<'_, '_>, digits: f64, least: f64, what: &str) -> Result<(), Stop> {
    if (least..=100.0).contains(&digits) {
        return Ok(());
    }
    Err(call.range_error(&format!("{what} must be between {least} and 100")))
}

fn this_bigint(
    call: &mut Call<'_, '_>,
    method: &str,
) -> Result<renderer_heap::Ref<bigint::BigInt>, Stop> {
    match operate::kind(this_primitive(call)?) {
        Kind::BigInt(r) => Ok(r),
        _ => {
            let text = format!("BigInt.prototype.{method} requires that 'this' be a BigInt");
            Err(call.type_error(&text))
        }
    }
}

fn wrapped(call: &mut Call<'_, '_>, signed: bool) -> Result<Value, Stop> {
    let bits = call.number(0);
    let Kind::BigInt(r) = operate::kind(call.argument(1)) else {
        unreachable!("it was converted to a BigInt")
    };
    bigint::wrapped(call.mem, r, bits, signed).map_err(|fault| call.fault(fault))
}

/// §19.2.5 parseInt ( string, radix ).
fn parse_int(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let units = text::units(call.interpreter.store, call.mem, call.argument(0));
    let mut units = number::trimmed(&units);
    let negative = units.first() == Some(&u16::from(b'-'));
    if negative || units.first() == Some(&u16::from(b'+')) {
        units = &units[1..];
    }
    let mut radix = operate::int32(call.number(1));
    if radix != 0 && !(2..=36).contains(&radix) {
        return Ok(Value::double(f64::NAN));
    }
    let hex =
        matches!(units, [zero, x, ..] if *zero == u16::from(b'0') && *x | 0x20 == u16::from(b'x'));
    if hex && matches!(radix, 0 | 16) {
        units = &units[2..];
        radix = 16;
    }
    let radix = if radix == 0 { 10 } else { radix as u32 };
    let digit = |unit: &u16| char::from_u32(u32::from(*unit)).and_then(|c| c.to_digit(radix));
    let digits: Vec<u32> = units.iter().map_while(digit).collect();
    if digits.is_empty() {
        return Ok(Value::double(f64::NAN));
    }
    let v = if radix == 10 {
        let mut v = renderer_base::number::Decimal::default();
        digits.iter().for_each(|d| v.digit(*d));
        v.value(0)
    } else if radix.is_power_of_two() {
        let mut v = renderer_base::number::Binary::new(radix);
        digits.iter().for_each(|d| v.digit(*d));
        v.value()
    } else {
        // The standard allows any approximation past 20 digits; this is V8's, which adds parts that fit a word.
        let mut v = 0.0;
        let mut left = digits.as_slice();
        while !left.is_empty() {
            let (mut part, mut scale, mut taken) = (0u32, 1u32, 0);
            while let Some(d) = left.get(taken) {
                match scale.checked_mul(radix).filter(|m| *m <= u32::MAX / 36) {
                    Some(m) => scale = m,
                    None => break,
                }
                part = part * radix + d;
                taken += 1;
            }
            v = v * f64::from(scale) + f64::from(part);
            left = &left[taken..];
        }
        v
    };
    Ok(Value::number(if negative { -v } else { v }))
}

/// The exact decimal digits of a finite number, and how many of them stand before the point.
fn exact(v: f64) -> (Vec<u8>, usize) {
    // A double has at most 1074 digits behind the point.
    let text = format!("{:.1074}", v.abs());
    let (whole, rest) = text.split_once('.').expect("a point");
    let digits = whole
        .bytes()
        .chain(rest.bytes())
        .map(|c| c - b'0')
        .collect();
    (digits, whole.len())
}

/// The first `count` digits, rounded, a half upwards: the digits and whether one more came before them.
fn rounded(digits: &[u8], count: usize) -> (Vec<u8>, bool) {
    let mut kept = digits[..count.min(digits.len())].to_vec();
    kept.resize(count, 0);
    if digits.get(count).is_none_or(|d| *d < 5) {
        return (kept, false);
    }
    for digit in kept.iter_mut().rev() {
        if *digit < 9 {
            *digit += 1;
            return (kept, false);
        }
        *digit = 0;
    }
    kept.insert(0, 1);
    (kept, true)
}

fn written(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}

/// §21.1.3.3 Number.prototype.toFixed ( fractionDigits ), steps 9 to 12.
fn fixed(v: f64, count: usize) -> String {
    let (digits, point) = exact(v);
    let (kept, more) = rounded(&digits, point + count);
    let point = point + usize::from(more);
    let sign = if v < 0.0 { "-" } else { "" };
    let (whole, rest) = kept.split_at(point);
    let dot = if rest.is_empty() { "" } else { "." };
    format!("{sign}{}{dot}{}", written(whole), written(rest))
}

/// §21.1.3.2 Number.prototype.toExponential ( fractionDigits ) with so many digits behind the point.
fn exponential(v: f64, count: usize) -> String {
    let (digits, point) = exact(v);
    let sign = if v < 0.0 { "-" } else { "" };
    let (kept, e) = match digits.iter().position(|d| *d != 0) {
        None => (vec![0; count + 1], 0),
        Some(first) => {
            let (mut kept, more) = rounded(&digits[first..], count + 1);
            kept.truncate(count + 1);
            (kept, point as i32 - first as i32 - 1 + i32::from(more))
        }
    };
    let dot = if count == 0 { "" } else { "." };
    let mark = if e < 0 { "-" } else { "+" };
    format!(
        "{sign}{}{dot}{}e{mark}{}",
        written(&kept[..1]),
        written(&kept[1..]),
        e.abs()
    )
}

/// The same with as many digits as tell the number from every other.
fn shortest_exponential(v: f64) -> String {
    // -0 has no sign.
    let text = number::shortest(v + 0.0);
    if text.contains("e-") {
        text
    } else {
        text.replace('e', "e+")
    }
}

/// §6.1.6.1.20 Number::toString ( x, radix ) for another radix than 10, as V8's DoubleToRadixCString approximates it: digits
/// behind the point until the rest is less than half the way to the next double.
fn in_radix(v: f64, radix: u32) -> String {
    if !v.is_finite() || v == 0.0 {
        return number::text(v);
    }
    let digit = |d: u32| char::from_digit(d, radix).expect("a digit of the radix");
    let (size, by) = (v.abs(), f64::from(radix));
    let mut whole = size.floor();
    let mut rest = size - whole;
    let next = f64::from_bits(size.to_bits() + 1);
    let mut delta = (0.5 * (next - size)).max(f64::from_bits(1));
    let mut behind: Vec<u32> = Vec::new();
    if rest >= delta {
        loop {
            rest *= by;
            delta *= by;
            let d = rest as u32;
            behind.push(d);
            rest -= f64::from(d);
            if (rest > 0.5 || rest == 0.5 && d & 1 == 1) && rest + delta > 1.0 {
                // Rounds up, and carries as far as it goes.
                loop {
                    match behind.pop() {
                        None => {
                            whole += 1.0;
                            break;
                        }
                        Some(d) if d + 1 < radix => {
                            behind.push(d + 1);
                            break;
                        }
                        Some(_) => {}
                    }
                }
                break;
            }
            if rest < delta {
                break;
            }
        }
    }
    let mut before = Vec::new();
    // Past 2^53 the lower digits are unknown and written as zeros.
    while (whole.to_bits() >> 52) as i64 - 1075 > 0 {
        whole /= by;
        before.push('0');
    }
    loop {
        let d = whole % by;
        before.push(digit(d as u32));
        whole = (whole - d) / by;
        if whole <= 0.0 {
            break;
        }
    }
    if v < 0.0 {
        before.push('-');
    }
    let mut out: String = before.into_iter().rev().collect();
    if !behind.is_empty() {
        out.push('.');
        out.extend(behind.into_iter().map(digit));
    }
    out
}

/// The nearest number of 16 bits: §21.3.2.17 Math.f16round ( x ).
pub fn half(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return v;
    }
    let size = v.abs();
    if size >= 65520.0 {
        return f64::INFINITY.copysign(v);
    }
    // One in the last place, of the 11 bits a number has or of the least ones.
    let exponent = ((size.to_bits() >> 52) as i32 - 1023).max(-14);
    let one = math::power_of_two(exponent - 10);
    let whole = (size / one).floor();
    let rest = size / one - whole;
    let up = rest > 0.5 || rest == 0.5 && whole % 2.0 == 1.0;
    ((whole + f64::from(u8::from(up))) * one).copysign(v)
}

/// §19.2.6.5 Encode ( string, extraUnescaped ).
fn encode(call: &mut Call<'_, '_>, stays: &[u8]) -> Result<Value, Stop> {
    let units = text::units(call.interpreter.store, call.mem, call.argument(0));
    let mut out = String::new();
    for c in char::decode_utf16(units) {
        let Ok(c) = c else {
            return Err(call.error(UriErrorPrototype, "URI malformed"));
        };
        if c.is_ascii_alphanumeric() || u8::try_from(c).is_ok_and(|c| stays.contains(&c)) {
            out.push(c);
            continue;
        }
        for byte in c.encode_utf8(&mut [0; 4]).bytes() {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(call.text(&out))
}

/// §19.2.6.6 Decode ( string, preserveEscapeSet ).
fn decode(call: &mut Call<'_, '_>, keeps: &[u8]) -> Result<Value, Stop> {
    let units = text::units(call.interpreter.store, call.mem, call.argument(0));
    match decoded(&units, keeps) {
        Some(out) => Ok(text::of_units(call.mem, &out)),
        None => Err(call.error(UriErrorPrototype, "URI malformed")),
    }
}

/// The units that these spell with escapes, where an escape of one of `keeps` stays as it is written.
fn decoded(units: &[u16], keeps: &[u8]) -> Option<Vec<u16>> {
    let (mut out, mut state, mut begins) = (Vec::with_capacity(units.len()), 0, 0);
    for (i, unit) in units.iter().enumerate() {
        if state == 0 {
            begins = i;
        }
        let (next, character) = decode::step(state, *unit, false)?;
        state = next;
        let Some(c) = character else { continue };
        let is_kept = u8::try_from(c).is_ok_and(|c| keeps.contains(&c));
        if begins < i && is_kept {
            out.extend_from_slice(&units[begins..=i]);
        } else {
            push_character(&mut out, c);
        }
    }
    decode::ends(state).then_some(out)
}

/// §19.2.6.2 decodeURIComponent ( encodedURIComponent ): of an unknown the path is asked whether it spells a text.
fn decode_component(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.text_of(A, 1),
        _ => s.run_last(Machine::Decode, [s.frame[A]]),
    }
}
