//! css-syntax-3 §6 The An+B microsyntax.

use crate::parser::Text;
use crate::token::{Kind, Token, flag};
use crate::unit::{Unit, is_digit, lower};

const PLUS: u8 = b'+';
const MINUS: u16 = b'-' as u16;

/// §6.2 The `<an+b>` type, at the token `at`: A, B and the index behind it. A and B stop at the ends of 32 bits, as Chrome 159's do.
pub fn an_plus_b<U: Unit>(text: Text<'_, U>, at: u32) -> Option<(i32, i32, u32)> {
    let token = text.get(at)?;
    let source = text.source;
    match token.kind {
        Kind::Number if token.has(flag::INTEGER) => Some((0, source.number(token) as i32, at + 1)),
        Kind::Ident if source.is(token, "even") => Some((2, 0, at + 1)),
        Kind::Ident if source.is(token, "odd") => Some((2, 1, at + 1)),
        Kind::Dimension if token.has(flag::INTEGER) => {
            behind_n(text, source.number(token) as i32, &source.name(token), at)
        }
        Kind::Ident => match source.name(token).as_slice() {
            [MINUS, rest @ ..] => behind_n(text, -1, rest, at),
            name => behind_n(text, 1, name, at),
        },
        Kind::Delim if source.is_delim(token, PLUS) => {
            let next = text.get(at + 1).filter(|t| t.kind == Kind::Ident)?;
            behind_n(text, 1, &source.name(next), at + 1)
        }
        _ => None,
    }
}

/// The rest of it, where `name` is what stands behind A in the token `at`: `n`, `n-` or `n-` and digits.
fn behind_n<U: Unit>(text: Text<'_, U>, a: i32, name: &[u16], at: u32) -> Option<(i32, i32, u32)> {
    let rest = name.strip_prefix(&[u16::from(b'n')]);
    let rest = rest.or_else(|| name.strip_prefix(&[u16::from(b'N')]))?;
    debug_assert!(lower(name[0]) == u16::from(b'n'));
    let unsigned = |at: u32| {
        let token = text.get(at)?;
        let integer = token.kind == Kind::Number && token.has(flag::INTEGER);
        (integer && !token.has(flag::SIGNED)).then(|| text.source.number(token))
    };
    let next = text.skip_spaces(at + 1);
    if let [MINUS, digits @ ..] = rest {
        if digits.is_empty() {
            return Some((a, -unsigned(next)? as i32, next + 1));
        }
        let number = digits.iter().try_fold(0i32, |all, digit| {
            let digit = is_digit(*digit).then(|| i32::from(digit - 0x30))?;
            Some(all.saturating_mul(10).saturating_sub(digit))
        });
        return Some((a, number?, at + 1));
    }
    if !rest.is_empty() {
        return None;
    }
    let is_sign = |t: &Token, sign| text.source.is_delim(*t, sign);
    match text.get(next) {
        Some(t) if t.kind == Kind::Number && t.has(flag::SIGNED) => {
            let b = t.has(flag::INTEGER).then(|| text.source.number(t))?;
            Some((a, b as i32, next + 1))
        }
        Some(t) if is_sign(&t, PLUS) || is_sign(&t, b'-') => {
            let number = text.skip_spaces(next + 1);
            let b = unsigned(number)?;
            let b = if is_sign(&t, PLUS) { b } else { -b };
            Some((a, b as i32, number + 1))
        }
        _ => Some((a, 0, at + 1)),
    }
}
