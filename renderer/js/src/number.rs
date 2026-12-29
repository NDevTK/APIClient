//! Numbers written as texts and read from them: ECMAScript §7.1.4.1 ToNumber Applied to the String Type and §6.1.6.1.20
//! Number::toString.

use crate::store::Store;
use crate::text;
use renderer_base::number::{Binary, Decimal, Exponent};
use renderer_heap::{Mem, Value};

/// ECMAScript §12.2 White Space and §12.3 Line Terminators.
pub fn is_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0D | 0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

fn digit(unit: u16, radix: u32) -> Option<u32> {
    char::from_u32(u32::from(unit)).and_then(|c| c.to_digit(radix))
}

/// The text without the white space at its ends.
pub fn trimmed(units: &[u16]) -> &[u16] {
    let start = units
        .iter()
        .position(|u| !is_space(*u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|u| !is_space(*u))
        .map_or(start, |i| i + 1);
    &units[start..end]
}

/// The longest prefix that is a StrDecimalLiteral, and its value: none where the text begins with no numeral.
pub fn decimal(units: &[u16]) -> Option<(f64, usize)> {
    const INFINITY: &[u8] = b"Infinity";
    let is = |i: usize, c: u8| units.get(i) == Some(&u16::from(c));
    let mut at = usize::from(is(0, b'+') || is(0, b'-'));
    let sign = if is(0, b'-') { -1.0 } else { 1.0 };
    if (0..INFINITY.len()).all(|i| is(at + i, INFINITY[i])) {
        return Some((sign * f64::INFINITY, at + INFINITY.len()));
    }
    let mut value = Decimal::default();
    let (mut any, mut point) = (false, false);
    loop {
        match units.get(at).and_then(|u| digit(*u, 10)) {
            Some(d) => {
                value.digit(d);
                any = true;
            }
            None if is(at, b'.') && !point => {
                // A point alone is no numeral, and one behind digits belongs to them.
                if !any && units.get(at + 1).and_then(|u| digit(*u, 10)).is_none() {
                    break;
                }
                point = true;
                value.point();
            }
            None => break,
        }
        at += 1;
    }
    if !any {
        return None;
    }
    let mut exponent = Exponent::default();
    if is(at, b'e') || is(at, b'E') {
        let signed = is(at + 1, b'+') || is(at + 1, b'-');
        exponent.negative = is(at + 1, b'-');
        let mut end = at + 1 + usize::from(signed);
        let first = end;
        while let Some(d) = units.get(end).and_then(|u| digit(*u, 10)) {
            exponent.digit(d);
            end += 1;
        }
        if end > first {
            at = end;
        } else {
            exponent = Exponent::default();
        }
    }
    Some((sign * value.value(exponent.value()), at))
}

/// ECMAScript §7.1.4.1.1 StringToNumber ( str ).
pub fn of_units(units: &[u16]) -> f64 {
    let units = trimmed(units);
    if units.is_empty() {
        return 0.0;
    }
    if units.len() > 2 && units[0] == u16::from(b'0') {
        let radix = match u8::try_from(units[1]).unwrap_or(0).to_ascii_lowercase() {
            b'x' => 16,
            b'o' => 8,
            b'b' => 2,
            _ => 0,
        };
        if radix != 0 {
            let mut value = Binary::new(radix);
            for unit in &units[2..] {
                match digit(*unit, radix) {
                    Some(d) => value.digit(d),
                    None => return f64::NAN,
                }
            }
            return value.value();
        }
    }
    match decimal(units) {
        Some((value, end)) if end == units.len() => value,
        _ => f64::NAN,
    }
}

/// Residual: a text of a million units is read in one step. The diff that keeps a `Decimal` in a record reads it in
/// pieces; until then such a conversion holds the thread for as long.
pub fn of_text(store: &Store, mem: &Mem, v: Value) -> f64 {
    let len = text::len(store, mem, v) as usize;
    if len <= text::PIECE {
        let mut units = [0; text::PIECE];
        text::read(store, mem, v, 0, &mut units[..len]);
        return of_units(&units[..len]);
    }
    of_units(&text::units(store, mem, v))
}

/// The shortest digits that read back as the number, with an exponent, and of two such that are as near the even one: ECMAScript
/// §6.1.6.1.20 Number::toString ( x, radix ), step 5 and note 2.
pub fn shortest(v: f64) -> String {
    let text = format!("{v:e}");
    let digits = text.bytes().take_while(|b| *b != b'e');
    let behind = digits.filter(u8::is_ascii_digit).count() - 1;
    // Rust takes the greater of the two. No number stands halfway between shorter ones that read back as it.
    if behind < 15 {
        return text;
    }
    let even = format!("{v:.behind$e}");
    if even.parse() == Ok(v) { even } else { text }
}

/// ECMAScript §6.1.6.1.20 Number::toString ( x, radix ) for radix 10: the form follows from where the point is.
pub fn text(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    // Each integer below is a number of its own, whose digits are the shortest.
    if v.fract() == 0.0 && v.abs() < 9007199254740992.0 {
        return (v as i64).to_string();
    }
    let text = shortest(v.abs());
    let (digits, exponent) = text.split_once('e').expect("Rust writes an exponent");
    let digits = digits.replace('.', "");
    let (k, n) = (
        digits.len() as i32,
        exponent.parse::<i32>().expect("an exponent") + 1,
    );
    let sign = if v < 0.0 { "-" } else { "" };
    if k <= n && n <= 21 {
        format!("{sign}{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{sign}{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(-n as usize))
    } else {
        let e = n - 1;
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        format!(
            "{sign}{first}{point}{rest}e{}{}",
            if e < 0 { '-' } else { '+' },
            e.abs()
        )
    }
}
