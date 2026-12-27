//! ECMAScript §6.1.6.2 The BigInt Type: a sign and digits of 32 bits, the lowest first and the highest not zero.
//!
//! Residual: an operation takes one step however long its numbers are. The diff that charges and rests inside of a product
//! and a quotient is due once a page has numbers of thousands of digits.

use crate::number;
use crate::object::tag;
use crate::operate::{self, Fault, Kind};
use crate::store::Store;
use crate::text;
use math::power_of_two;
use renderer_content::code::Math;
use renderer_heap::{List, Mem, Ref, Value, record};
use std::cmp::Ordering;

record! {
    pub struct BigInt = 31 {
        negative: u16,
        gap: u32,
        digits: List<u32>,
    }
}

/// Digits past which Chromium throws "Maximum BigInt size exceeded": V8's BigInt::kMaxLengthBits, 2^30 bits.
const MOST: usize = 1 << 25;
const TOO_BIG: Fault = Fault::Range("Maximum BigInt size exceeded");

/// A number while it is computed with.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Big {
    negative: bool,
    digits: Vec<u32>,
}

fn trim(digits: &mut Vec<u32>) {
    while digits.last() == Some(&0) {
        digits.pop();
    }
}

fn read(mem: &Mem, r: Ref<BigInt>) -> Big {
    let of = mem.get(r);
    let (negative, list) = (of.negative != 0, *of.digits);
    let digits = (0..list.len()).filter_map(|i| list.get(mem, i)).collect();
    Big { negative, digits }
}

fn write(mem: &mut Mem, mut v: Big) -> Result<Value, Fault> {
    trim(&mut v.digits);
    if v.digits.len() > MOST {
        return Err(TOO_BIG);
    }
    let list = List::with_room(mem, v.digits.len() as u32).extend(mem, v.digits.iter().copied());
    let (r, new) = mem.make::<BigInt>(0);
    (new.negative, new.digits) = (u16::from(v.negative && !v.digits.is_empty()), list);
    Ok(Value::handle::<{ tag::BIGINT }, _>(r))
}

fn compare_digits(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() < b.len() { (b, a) } else { (a, b) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0;
    for (i, digit) in long.iter().enumerate() {
        let sum = u64::from(*digit) + u64::from(short.get(i).copied().unwrap_or(0)) + carry;
        out.push(sum as u32);
        carry = sum >> 32;
    }
    out.push(carry as u32);
    trim(&mut out);
    out
}

/// `a - b`, where `a` is not less.
fn sub_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0;
    for (i, digit) in a.iter().enumerate() {
        let less = i64::from(*digit) - i64::from(b.get(i).copied().unwrap_or(0)) - borrow;
        borrow = i64::from(less < 0);
        out.push(less as u32);
    }
    debug_assert!(borrow == 0, "the greater one is taken from");
    trim(&mut out);
    out
}

fn mul_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut carry = 0;
        for (j, y) in b.iter().enumerate() {
            let sum = u64::from(*x) * u64::from(*y) + u64::from(out[i + j]) + carry;
            out[i + j] = sum as u32;
            carry = sum >> 32;
        }
        out[i + b.len()] = carry as u32;
    }
    trim(&mut out);
    out
}

/// Divides by one digit, and leaves the remainder.
fn div_small(a: &mut Vec<u32>, by: u32) -> u32 {
    let mut rest = 0u64;
    for digit in a.iter_mut().rev() {
        let v = rest << 32 | u64::from(*digit);
        *digit = (v / u64::from(by)) as u32;
        rest = v % u64::from(by);
    }
    trim(a);
    rest as u32
}

fn shift_left(a: &[u32], by: usize) -> Vec<u32> {
    let (whole, bits) = (by / 32, by % 32);
    let mut out = vec![0; whole];
    let mut carry = 0;
    for digit in a {
        let v = u64::from(*digit) << bits | carry;
        out.push(v as u32);
        carry = v >> 32;
    }
    out.push(carry as u32);
    trim(&mut out);
    out
}

fn shift_right(a: &[u32], by: usize) -> Vec<u32> {
    let (whole, bits) = (by / 32, by % 32);
    let of = a.get(whole..).unwrap_or(&[]);
    let digit = |i: usize| of.get(i).copied().unwrap_or(0);
    let at = |i: usize| ((u64::from(digit(i + 1)) << 32 | u64::from(digit(i))) >> bits) as u32;
    let mut out = (0..of.len()).map(at).collect();
    trim(&mut out);
    out
}

/// The quotient and the remainder: Knuth's algorithm D (The Art of Computer Programming, volume 2, 4.3.1).
fn div_digits(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if compare_digits(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if let [by] = b {
        let mut quotient = a.to_vec();
        let rest = div_small(&mut quotient, *by);
        return (quotient, if rest == 0 { Vec::new() } else { vec![rest] });
    }
    let shift = b[b.len() - 1].leading_zeros() as usize;
    let divisor = shift_left(b, shift);
    let mut rest = shift_left(a, shift);
    rest.resize(a.len() + 1, 0);
    let n = divisor.len();
    let mut quotient = vec![0; rest.len() - n];
    let top = u64::from(divisor[n - 1]);
    for j in (0..quotient.len()).rev() {
        let head = u64::from(rest[j + n]) << 32 | u64::from(rest[j + n - 1]);
        let (mut guess, mut left) = (head / top, head % top);
        while guess >> 32 != 0
            || guess * u64::from(divisor[n - 2]) > (left << 32 | u64::from(rest[j + n - 2]))
        {
            guess -= 1;
            left += top;
            if left >> 32 != 0 {
                break;
            }
        }
        let (mut borrow, mut carry) = (0i64, 0u64);
        for i in 0..=n {
            let product = guess * u64::from(divisor.get(i).copied().unwrap_or(0)) + carry;
            carry = product >> 32;
            let less = i64::from(rest[i + j]) - i64::from(product as u32) - borrow;
            borrow = i64::from(less < 0);
            rest[i + j] = less as u32;
        }
        if borrow != 0 {
            guess -= 1;
            let mut carry = 0;
            for i in 0..=n {
                let sum = u64::from(rest[i + j])
                    + u64::from(divisor.get(i).copied().unwrap_or(0))
                    + carry;
                rest[i + j] = sum as u32;
                carry = sum >> 32;
            }
        }
        quotient[j] = guess as u32;
    }
    trim(&mut quotient);
    trim(&mut rest);
    (quotient, shift_right(&rest, shift))
}

impl Big {
    fn of(negative: bool, digits: Vec<u32>) -> Big {
        Big { negative, digits }
    }

    fn add(self, other: Big) -> Big {
        if self.negative == other.negative {
            return Big::of(self.negative, add_digits(&self.digits, &other.digits));
        }
        match compare_digits(&self.digits, &other.digits) {
            Ordering::Less => Big::of(other.negative, sub_digits(&other.digits, &self.digits)),
            _ => Big::of(self.negative, sub_digits(&self.digits, &other.digits)),
        }
    }

    fn negated(mut self) -> Big {
        self.negative = !self.negative && !self.digits.is_empty();
        self
    }

    /// The digits of two's complement, as many as asked for.
    fn complement(&self, count: usize) -> Vec<u32> {
        let mut out: Vec<u32> = self.digits.clone();
        out.resize(count, 0);
        if self.negative {
            let mut carry = true;
            for digit in &mut out {
                let (v, more) = (!*digit).overflowing_add(u32::from(carry));
                (*digit, carry) = (v, more);
            }
        }
        out
    }

    fn of_complement(mut digits: Vec<u32>) -> Big {
        let negative = digits.last().is_some_and(|digit| digit >> 31 == 1);
        if negative {
            let mut carry = true;
            for digit in &mut digits {
                let (v, more) = (!*digit).overflowing_add(u32::from(carry));
                (*digit, carry) = (v, more);
            }
        }
        trim(&mut digits);
        Big::of(negative, digits)
    }

    fn bitwise(&self, other: &Big, operation: impl Fn(u32, u32) -> u32) -> Big {
        let count = self.digits.len().max(other.digits.len()) + 1;
        let (a, b) = (self.complement(count), other.complement(count));
        Big::of_complement(a.iter().zip(&b).map(|(a, b)| operation(*a, *b)).collect())
    }

    /// ECMAScript §6.1.6.2.9 BigInt::leftShift ( x, y ), to the right where `by` is negative.
    fn shifted(&self, by: &Big) -> Result<Big, Fault> {
        let count = match by.digits.as_slice() {
            [] => return Ok(self.clone()),
            [count] => *count as usize,
            _ => usize::MAX,
        };
        if self.digits.is_empty() {
            return Ok(Big::default());
        }
        if !by.negative {
            if count > MOST * 32 {
                return Err(TOO_BIG);
            }
            return Ok(Big::of(self.negative, shift_left(&self.digits, count)));
        }
        if count >= self.digits.len() * 32 {
            return Ok(if self.negative {
                Big::of(true, vec![1])
            } else {
                Big::default()
            });
        }
        let out = shift_right(&self.digits, count);
        // Downwards, so that a negative one goes on from zero where a bit was lost.
        if self.negative && shift_left(&out, count) != self.digits {
            return Ok(Big::of(true, add_digits(&out, &[1])));
        }
        Ok(Big::of(self.negative, out))
    }

    fn power(&self, by: &Big) -> Result<Big, Fault> {
        if by.negative {
            return Err(Fault::Range("Exponent must be non-negative"));
        }
        if by.digits.is_empty() {
            return Ok(Big::of(false, vec![1]));
        }
        if self.digits.is_empty() || self.digits == [1] {
            let odd = by.digits[0] & 1 == 1;
            return Ok(Big::of(self.negative && odd, self.digits.clone()));
        }
        let [mut left] = *by.digits.as_slice() else {
            return Err(TOO_BIG);
        };
        let bits =
            self.digits.len() * 32 - self.digits[self.digits.len() - 1].leading_zeros() as usize;
        if (bits - 1).saturating_mul(left as usize) > MOST * 32 {
            return Err(TOO_BIG);
        }
        let negative = self.negative && left & 1 == 1;
        let (mut out, mut base) = (vec![1], self.digits.clone());
        while left != 0 {
            if left & 1 == 1 {
                out = mul_digits(&out, &base);
            }
            left >>= 1;
            if left != 0 {
                base = mul_digits(&base, &base);
            }
        }
        Ok(Big::of(negative, out))
    }

    fn of_number(v: f64) -> Big {
        let bits = v.abs().to_bits();
        let exponent = (bits >> 52) as i64 - 1075;
        let mantissa = bits & ((1 << 52) - 1) | 1 << 52;
        let mut digits = vec![mantissa as u32, (mantissa >> 32) as u32];
        trim(&mut digits);
        if v.abs() < 1.0 {
            return Big::default();
        }
        let digits = if exponent >= 0 {
            shift_left(&digits, exponent as usize)
        } else {
            shift_right(&digits, (-exponent) as usize)
        };
        Big::of(v < 0.0, digits)
    }

    /// ECMAScript §21.1.1.1 Number ( value ), step 3.b: the nearest double, the even one of two.
    fn number(&self) -> f64 {
        let bits = self.digits.len() * 32;
        let Some(top) = self.digits.last() else {
            return 0.0;
        };
        let bits = bits - top.leading_zeros() as usize;
        let shift = bits.saturating_sub(64);
        let head = shift_right(&self.digits, shift);
        let digit = |i: usize| u64::from(head.get(i).copied().unwrap_or(0));
        let mut value = digit(1) << 32 | digit(0);
        // The last of 64 bits lies far below a double's 53 and stands for all that was cut off.
        if shift > 0 && shift_left(&head, shift) != self.digits {
            value |= 1;
        }
        let v = value as f64 * power_of_two(shift.min(2000) as i32);
        if self.negative { -v } else { v }
    }

    fn text(&self, radix: u32) -> String {
        if self.digits.is_empty() {
            return "0".to_owned();
        }
        // As many digits of the radix at a time as fit one of 32 bits.
        let mut each = 1;
        let mut by = radix;
        while let Some(more) = by.checked_mul(radix) {
            by = more;
            each += 1;
        }
        let mut digits = self.digits.clone();
        let mut out = Vec::new();
        while !digits.is_empty() {
            let mut rest = div_small(&mut digits, by);
            for _ in 0..each {
                out.push(char::from_digit(rest % radix, radix).expect("a digit") as u8);
                rest /= radix;
            }
        }
        while out.last() == Some(&b'0') {
            out.pop();
        }
        if self.negative {
            out.push(b'-');
        }
        out.reverse();
        String::from_utf8(out).expect("digits")
    }

    /// The number of these digits, none where one is no digit of the radix.
    fn read(units: impl Iterator<Item = u16>, radix: u32) -> Option<Big> {
        let mut digits: Vec<u32> = Vec::new();
        for unit in units {
            let mut carry = u64::from(char::from_u32(u32::from(unit))?.to_digit(radix)?);
            for digit in &mut digits {
                let v = u64::from(*digit) * u64::from(radix) + carry;
                *digit = v as u32;
                carry = v >> 32;
            }
            if carry != 0 {
                digits.push(carry as u32);
            }
        }
        Some(Big::of(false, digits))
    }

    fn order(&self, other: &Big) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => compare_digits(&self.digits, &other.digits),
            (true, true) => compare_digits(&other.digits, &self.digits),
        }
    }

    /// The lowest bits, as a number that is negative or not.
    fn wrapped(&self, bits: usize, signed: bool) -> Big {
        if bits == 0 {
            return Big::default();
        }
        let count = bits.div_ceil(32);
        let mut digits = self.complement(count);
        let spare = count * 32 - bits;
        let last = digits.last_mut().expect("one digit at least");
        if signed {
            *last = ((*last << spare) as i32 >> spare) as u32;
            return Big::of_complement(digits);
        }
        *last = *last << spare >> spare;
        trim(&mut digits);
        Big::of(false, digits)
    }
}

/// ECMAScript §7.1.14 StringToBigInt ( str ): none where the text is no numeral.
fn of_units(units: &[u16]) -> Option<Big> {
    let units = number::trimmed(units);
    let prefix = |i: usize| {
        units
            .get(i)
            .and_then(|u| u8::try_from(*u).ok())
            .unwrap_or(0)
    };
    let radix = match (prefix(0), prefix(1).to_ascii_lowercase()) {
        (b'0', b'x') => 16,
        (b'0', b'o') => 8,
        (b'0', b'b') => 2,
        _ => 0,
    };
    if radix != 0 {
        if units.len() == 2 {
            return None;
        }
        return Big::read(units[2..].iter().copied(), radix);
    }
    let signed = matches!(prefix(0), b'-' | b'+');
    let digits = &units[usize::from(signed)..];
    if signed && digits.is_empty() {
        return None;
    }
    let mut v = Big::read(digits.iter().copied(), 10)?;
    v.negative = prefix(0) == b'-' && !v.digits.is_empty();
    Some(v)
}

/// The value of a BigInt literal, which the lexer has read: its digits without separators and without the `n`.
pub fn of_literal(store: &Store, mem: &mut Mem, name: crate::store::Name) -> Value {
    let units: Vec<u16> = store.text(name).units().collect();
    let v = of_units(&units).expect("a literal that was read");
    write(mem, v).expect("a literal has fewer than 2^30 bits")
}

/// From what `text` writes with the radix 16.
pub fn of_hex(mem: &mut Mem, digits: &str) -> Value {
    let (negative, digits) = match digits.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, digits),
    };
    let mut v = Big::read(digits.encode_utf16(), 16).expect("hexadecimal digits");
    v.negative = negative;
    write(mem, v).expect("it was a BigInt before")
}

pub fn of_int(mem: &mut Mem, v: i64) -> Value {
    let size = v.unsigned_abs();
    let v = Big::of(v < 0, vec![size as u32, (size >> 32) as u32]);
    write(mem, v).expect("two digits")
}

pub fn of_unsigned(mem: &mut Mem, v: u64) -> Value {
    write(mem, Big::of(false, vec![v as u32, (v >> 32) as u32])).expect("two digits")
}

/// A number of 128 bits.
pub fn of_wide(mem: &mut Mem, v: i128) -> Value {
    let size = v.unsigned_abs();
    let digits = (0..4).map(|i| (size >> (32 * i)) as u32).collect();
    write(mem, Big::of(v < 0, digits)).expect("four digits at most")
}

/// The number, where it has so many bits.
pub fn wide(mem: &Mem, r: Ref<BigInt>) -> Option<i128> {
    let v = read(mem, r);
    let mut digits = v.digits.iter().rev();
    let size = digits.try_fold(0_i128, |all, digit| {
        all.checked_mul(1 << 32)?.checked_add(i128::from(*digit))
    })?;
    Some(if v.negative { -size } else { size })
}

/// ECMAScript §7.1.15 ToBigInt64 ( argument ) and §7.1.16 ToBigUint64: the lowest 64 bits.
pub fn low_bits(mem: &Mem, r: Ref<BigInt>) -> u64 {
    let digits = read(mem, r).complement(2);
    u64::from(digits[1]) << 32 | u64::from(digits[0])
}

/// ECMAScript §7.1.13 ToBigInt ( argument ).
pub fn of_value(store: &Store, mem: &mut Mem, v: Value) -> Result<Value, Fault> {
    match operate::kind(v) {
        Kind::BigInt(_) => Ok(v),
        Kind::Boolean(v) => Ok(of_int(mem, i64::from(v))),
        Kind::Text(v) => {
            let units = text::units(store, mem, v);
            let big = of_units(&units).ok_or(Fault::NoBigInt(v))?;
            write(mem, big)
        }
        Kind::Undefined | Kind::Null | Kind::Number(_) | Kind::Symbol(_) => Err(Fault::NoBigInt(v)),
        Kind::Object(_) => Err(Fault::Object),
        Kind::Unknown(_) => Err(Fault::Unknown),
    }
}

/// ECMAScript §21.2.1.1.1 NumberToBigInt ( number ).
pub fn of_number(mem: &mut Mem, v: f64) -> Result<Value, Fault> {
    if !v.is_finite() || v.trunc() != v {
        return Err(Fault::Fraction(v));
    }
    write(mem, Big::of_number(v))
}

pub fn number(mem: &Mem, r: Ref<BigInt>) -> f64 {
    read(mem, r).number()
}

pub fn text(mem: &Mem, r: Ref<BigInt>, radix: u32) -> String {
    read(mem, r).text(radix)
}

pub fn is_zero(mem: &Mem, r: Ref<BigInt>) -> bool {
    mem.get(r).digits.is_empty()
}

pub fn order(mem: &Mem, a: Ref<BigInt>, b: Ref<BigInt>) -> Ordering {
    read(mem, a).order(&read(mem, b))
}

/// How a BigInt stands to another primitive value: none where that is NaN or no numeral.
pub fn order_with(store: &Store, mem: &Mem, a: Ref<BigInt>, v: Value) -> Option<Ordering> {
    let a = read(mem, a);
    let v = match operate::kind(v) {
        Kind::BigInt(b) => return Some(a.order(&read(mem, b))),
        Kind::Text(v) => return Some(a.order(&of_units(&text::units(store, mem, v))?)),
        Kind::Undefined => return None,
        _ => operate::number(store, mem, v).ok()?,
    };
    if v.is_nan() {
        return None;
    }
    if v.is_infinite() {
        return Some(if v > 0.0 {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    }
    let whole = a.order(&Big::of_number(v));
    // What stands behind the point decides between equal ones.
    let rest = if v.fract() > 0.0 {
        Ordering::Less
    } else if v.fract() < 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    };
    Some(whole.then(rest))
}

pub fn negated(mem: &mut Mem, r: Ref<BigInt>) -> Value {
    let v = read(mem, r).negated();
    write(mem, v).expect("as long as it was")
}

/// ECMAScript §6.1.6.2.2 BigInt::bitwiseNOT ( x ): -x - 1.
pub fn inverted(mem: &mut Mem, r: Ref<BigInt>) -> Value {
    let v = read(mem, r).negated().add(Big::of(true, vec![1]));
    write(mem, v).expect("a digit more than it was")
}

/// ECMAScript §21.2.2.1 BigInt.asIntN ( bits, bigint ) and §21.2.2.2 asUintN.
pub fn wrapped(mem: &mut Mem, r: Ref<BigInt>, bits: f64, signed: bool) -> Result<Value, Fault> {
    let v = read(mem, r);
    let own = v.digits.len() * 32;
    if bits > own as f64 && (signed || !v.negative) {
        return write(mem, v);
    }
    if bits > (MOST * 32) as f64 {
        return Err(TOO_BIG);
    }
    write(mem, v.wrapped(bits as usize, signed))
}

/// The operators on two of them: ECMAScript §6.1.6.2 The BigInt Type.
pub fn math(mem: &mut Mem, math: Math, a: Ref<BigInt>, b: Ref<BigInt>) -> Result<Value, Fault> {
    let (a, b) = (read(mem, a), read(mem, b));
    let divides = matches!(math, Math::Div | Math::Mod);
    if divides && b.digits.is_empty() {
        return Err(Fault::Range("Division by zero"));
    }
    let v = match math {
        Math::Add => a.add(b),
        Math::Sub => a.add(b.negated()),
        Math::Mul => {
            if a.digits.len() + b.digits.len() > MOST + 1 {
                return Err(TOO_BIG);
            }
            Big::of(a.negative != b.negative, mul_digits(&a.digits, &b.digits))
        }
        Math::Div => Big::of(a.negative != b.negative, div_digits(&a.digits, &b.digits).0),
        Math::Mod => Big::of(a.negative, div_digits(&a.digits, &b.digits).1),
        Math::Exp => a.power(&b)?,
        Math::And => a.bitwise(&b, |a, b| a & b),
        Math::Or => a.bitwise(&b, |a, b| a | b),
        Math::Xor => a.bitwise(&b, |a, b| a ^ b),
        Math::Shl => a.shifted(&b)?,
        Math::Sar => a.shifted(&b.negated())?,
        Math::Shr => {
            return Err(Fault::Type(
                "BigInts have no unsigned right shift, use >> instead",
            ));
        }
    };
    write(mem, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(text: &str) -> Big {
        of_units(&text.encode_utf16().collect::<Vec<_>>()).expect("a numeral")
    }

    #[test]
    fn a_quotient_times_the_divisor_and_the_rest_is_the_dividend() {
        let mut state = 1u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            // Digits at the ends of their range are where the guess of a quotient's digit is wrong.
            match state >> 61 {
                0 => 0,
                1 => u32::MAX,
                2 => 1 << 31,
                _ => (state >> 32) as u32,
            }
        };
        for round in 0..20_000 {
            let mut a: Vec<u32> = (0..round % 9).map(|_| next()).collect();
            let mut b: Vec<u32> = (0..1 + round % 5).map(|_| next()).collect();
            trim(&mut a);
            trim(&mut b);
            if b.is_empty() {
                continue;
            }
            let (quotient, rest) = div_digits(&a, &b);
            assert_eq!(compare_digits(&rest, &b), Ordering::Less);
            assert_eq!(add_digits(&mul_digits(&quotient, &b), &rest), a);
        }
    }

    #[test]
    fn numbers_are_written_read_shifted_and_rounded() {
        let long = "-123456789012345678901234567890123456789";
        assert_eq!(big(long).text(10), long);
        assert_eq!(
            big("0xffffffffffffffffffff").text(16),
            "ffffffffffffffffffff"
        );
        assert_eq!(big("-5").shifted(&big("-1")).expect("small").text(10), "-3");
        assert_eq!(
            big("-1").shifted(&big("-100")).expect("small").text(10),
            "-1"
        );
        assert_eq!(big("9007199254740993").number(), 9007199254740992.0);
        assert_eq!(big("9007199254740995").number(), 9007199254740996.0);
        assert_eq!(Big::of_number(-1e21).text(10), "-1000000000000000000000");
        assert_eq!(
            big("-1").wrapped(64, false).text(10),
            "18446744073709551615"
        );
        assert_eq!(big("18446744073709551615").wrapped(64, true).text(10), "-1");
        assert_eq!(big("-8").bitwise(&big("5"), |a, b| a | b).text(10), "-3");
        assert_eq!(
            big("3").power(&big("40")).expect("small").text(10),
            "12157665459056928801"
        );
    }
}
