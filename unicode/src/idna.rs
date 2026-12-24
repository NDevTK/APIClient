//! UTS #46 Unicode IDNA Compatibility Processing, as URL Standard §3.3 domain parser ToASCII asks for it with `beStrict` false:
//! CheckBidi and CheckJoiners alone are set, so that hyphens, ASCII code points and lengths are not looked at.

use crate::normal::{Form, class, normalized};
use crate::texts::Texts;
use crate::{asked, names};
use std::sync::OnceLock;

/// ICU refuses to encode a longer label, counted in UTF-16 units (its punycode.cpp's ENCODE_MAX_CODE_UNITS), and so does Chrome.
const LONGEST: usize = 1000;

/// §4.2 ToASCII, or none where an error was recorded.
pub fn to_ascii(domain: &str) -> Option<String> {
    let text = normalized(mapped(domain), Form::Nfc);
    let mut labels = Vec::new();
    for label in text.split(|c| *c == u32::from('.')) {
        // §4 Processing, step 4.
        let Some(encoded) = label.strip_prefix(&PREFIX) else {
            labels.push(label.to_vec());
            continue;
        };
        let decoded = punycode::decode(encoded)?;
        if decoded.iter().all(|c| *c < 128) {
            return None;
        }
        labels.push(decoded);
    }
    let is_bidi = labels
        .iter()
        .flatten()
        .any(|c| asked!(names::BIDI_R).has(*c) || asked!(names::BIDI_AN).has(*c));
    let mut out = String::new();
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        if !label.is_empty() && (!is_valid(label) || is_bidi && !keeps_direction(label)) {
            return None;
        }
        if label.iter().all(|c| *c < 128) {
            out.extend(label.iter().map(|c| *c as u8 as char));
            continue;
        }
        let units = label
            .iter()
            .map(|c| 1 + usize::from(*c > 0xFFFF))
            .sum::<usize>();
        if units > LONGEST {
            return None;
        }
        out.push_str("xn--");
        punycode::encode(label, &mut out);
    }
    Some(out)
}

const PREFIX: [u32; 4] = ['x' as u32, 'n' as u32, '-' as u32, '-' as u32];

/// §4 Processing, step 1 Map.
fn mapped(domain: &str) -> impl Iterator<Item = u32> {
    static IDNA: OnceLock<Texts> = OnceLock::new();
    let table = IDNA.get_or_init(|| Texts::new(names::IDNA));
    domain.chars().flat_map(move |c| {
        let c = u32::from(c);
        let to = table.get(c);
        let same = to.is_none().then_some(c);
        same.into_iter().chain(to.into_iter().flatten().copied())
    })
}

/// §4.1 Validity Criteria, but for the direction.
fn is_valid(label: &[u32]) -> bool {
    normalized(label.iter().copied(), Form::Nfc) == label
        && !label.starts_with(&PREFIX)
        && !label.contains(&u32::from('.'))
        && !asked!("M").has(label[0])
        && label.iter().all(|c| is_allowed(*c))
        && (0..label.len()).all(|at| joins(label, at))
}

/// Whether §5 IDNA Mapping Table has the status valid or deviation for it.
fn is_allowed(code_point: u32) -> bool {
    static IDNA: OnceLock<Texts> = OnceLock::new();
    let table = IDNA.get_or_init(|| Texts::new(names::IDNA));
    table.get(code_point).is_none() && !asked!(names::DISALLOWED).has(code_point)
}

/// The rules of RFC 5892, Appendix A.1 ZERO WIDTH NON-JOINER and A.2 ZERO WIDTH JOINER.
fn joins(label: &[u32], at: usize) -> bool {
    const VIRAMA: u8 = 9;
    if !matches!(label[at], 0x200C | 0x200D) {
        return true;
    }
    if at > 0 && class(label[at - 1]) == VIRAMA {
        return true;
    }
    let through = |c: &&u32| !asked!(names::JOINS_THROUGH).has(**c);
    let before = label[..at].iter().rev().find(through);
    let after = label[at + 1..].iter().find(through);
    label[at] == 0x200C
        && before.is_some_and(|c| asked!(names::JOINS_BEFORE).has(*c))
        && after.is_some_and(|c| asked!(names::JOINS_AFTER).has(*c))
}

/// RFC 5893, Section 2: The Bidi Rule.
fn keeps_direction(label: &[u32]) -> bool {
    let is_left = |c: u32| asked!(names::BIDI_L).has(c);
    let is_right = |c: u32| asked!(names::BIDI_R).has(c);
    let is_arabic_number = |c: u32| asked!(names::BIDI_AN).has(c);
    let is_number = |c: u32| asked!(names::BIDI_EN).has(c);
    let is_neutral = |c: u32| asked!(names::BIDI_NEUTRAL).has(c);
    let has = |of: &dyn Fn(u32) -> bool| label.iter().any(|c| of(*c));
    let last = label
        .iter()
        .rev()
        .find(|c| !asked!(names::BIDI_NSM).has(**c));
    let Some(last) = last.copied() else {
        return false;
    };
    if is_right(label[0]) {
        let numbers = has(&is_arabic_number) && has(&is_number);
        let ends = is_right(last) || is_number(last) || is_arabic_number(last);
        let others =
            |c: u32| !(is_right(c) || is_arabic_number(c) || is_number(c) || is_neutral(c));
        return !has(&others) && ends && !numbers;
    }
    let others = |c: u32| !(is_left(c) || is_number(c) || is_neutral(c));
    is_left(label[0]) && !has(&others) && (is_left(last) || is_number(last))
}

/// RFC 3492, Punycode: A Bootstring encoding of Unicode for Internationalized Domain Names in Applications (IDNA).
mod punycode {
    const BASE: u32 = 36;
    const T_MIN: u32 = 1;
    const T_MAX: u32 = 26;

    /// Section 6.1 Bias adaptation function.
    fn adapted(delta: u32, points: u32, first: bool) -> u32 {
        let mut delta = if first { delta / 700 } else { delta / 2 };
        delta += delta / points;
        let mut k = 0;
        while delta > (BASE - T_MIN) * T_MAX / 2 {
            delta /= BASE - T_MIN;
            k += BASE;
        }
        k + (BASE - T_MIN + 1) * delta / (delta + 38)
    }

    fn threshold(k: u32, bias: u32) -> u32 {
        k.saturating_sub(bias).clamp(T_MIN, T_MAX)
    }

    /// Section 6.2 Decoding procedure.
    pub fn decode(text: &[u32]) -> Option<Vec<u32>> {
        if text.iter().any(|c| *c >= 128) {
            return None;
        }
        let hyphen = text.iter().rposition(|c| *c == u32::from('-'));
        let (mut out, digits) = match hyphen {
            Some(at) => (text[..at].to_vec(), &text[at + 1..]),
            None => (Vec::new(), text),
        };
        let mut digits = digits.iter();
        let (mut n, mut i, mut bias) = (128_u32, 0_u32, 72);
        while !digits.as_slice().is_empty() {
            let (old, mut weight) = (i, 1_u32);
            for k in (BASE..).step_by(BASE as usize) {
                let digit = match char::from_u32(*digits.next()?)? {
                    c @ 'a'..='z' => c as u32 - 'a' as u32,
                    c @ 'A'..='Z' => c as u32 - 'A' as u32,
                    c @ '0'..='9' => c as u32 - '0' as u32 + 26,
                    _ => return None,
                };
                i = i.checked_add(digit.checked_mul(weight)?)?;
                let t = threshold(k, bias);
                if digit < t {
                    break;
                }
                weight = weight.checked_mul(BASE - t)?;
            }
            let points = out.len() as u32 + 1;
            bias = adapted(i - old, points, old == 0);
            n = n.checked_add(i / points)?;
            i %= points;
            char::from_u32(n)?;
            out.insert(i as usize, n);
            i += 1;
        }
        Some(out)
    }

    /// Section 6.3 Encoding procedure, of a label of no more than a thousand code points.
    pub fn encode(label: &[u32], out: &mut String) {
        let basic = label.iter().filter(|c| **c < 128);
        out.extend(basic.clone().map(|c| *c as u8 as char));
        let first = basic.count() as u32;
        if first > 0 {
            out.push('-');
        }
        let (mut n, mut delta, mut bias, mut done) = (128, 0_u32, 72, first);
        while (done as usize) < label.len() {
            let next = label.iter().copied().filter(|c| *c >= n).min();
            let next = next.expect("one that is not written yet");
            // Below 2^21 times a thousand and one.
            delta += (next - n) * (done + 1);
            n = next;
            for c in label {
                delta += u32::from(*c < n);
                if *c != n {
                    continue;
                }
                let mut rest = delta;
                for k in (BASE..).step_by(BASE as usize) {
                    let t = threshold(k, bias);
                    if rest < t {
                        break;
                    }
                    out.push(digit(t + (rest - t) % (BASE - t)));
                    rest = (rest - t) / (BASE - t);
                }
                out.push(digit(rest));
                bias = adapted(delta, done + 1, done == first);
                delta = 0;
                done += 1;
            }
            delta += 1;
            n += 1;
        }
    }

    fn digit(of: u32) -> char {
        let of = of as u8;
        char::from(if of < 26 { b'a' + of } else { b'0' + of - 26 })
    }
}
