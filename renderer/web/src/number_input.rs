//! What a person writes in a field for a number, as Blink's NumberInputType has it: which signs it takes where, and which number they are.
//!
//! Residual. Not covered: the decimal sign and the digits of another language than English, which Chrome takes from its own language. The next
//! diff builds: them from `renderer-locale` by the language of the browser. Absence shows as: "1,5" that is 15 where the browser is German.

fn is_e(c: char) -> bool {
    matches!(c, 'e' | 'E')
}

fn is_sign(c: char) -> bool {
    matches!(c, '+' | '-')
}

/// NormalizeFullWidthNumberChars: what an input method of Japanese writes for a digit, a minus and a point.
fn narrow(c: char) -> char {
    match c {
        '\u{FF10}'..='\u{FF19}' => char::from(b'0' + (u32::from(c) - 0xFF10) as u8),
        '\u{30FC}' | '\u{FF0D}' => '-',
        '\u{FF0E}' => '.',
        c => c,
    }
}

/// FilterBeforeTextInserted: what of a text goes between these two parts of what the field shows. Any other sign is left out, and one of a
/// number where it makes none any more.
pub fn taken(left: &str, right: &str, given: &str) -> String {
    let mut left = left.to_owned();
    let start = left.len();
    let begins_with_sign = right.starts_with(is_sign);
    // Locale::HasSignNotAfterE.
    let has_own_sign = |text: &str| {
        let at = text.find(is_sign);
        at.is_some_and(|at| !text[..at].ends_with(is_e))
    };
    for c in given.chars().map(narrow) {
        let is_refused = match c {
            '.' => {
                left.contains('.')
                    || right.contains('.')
                    || left.contains(is_e)
                    || has_own_sign(right)
            }
            'e' | 'E' => left.contains(is_e) || right.contains(['e', 'E', '.']),
            '+' | '-' => {
                let signs = left.matches(is_sign).count() + right.matches(is_sign).count();
                let has_e = left.contains(is_e) || right.contains(is_e);
                signs > 1
                    || has_e && !(left.is_empty() || left.ends_with(is_e))
                    || begins_with_sign
                    || c == '+' && has_e && left.is_empty()
            }
            '0'..='9' => begins_with_sign && (left.is_empty() || left.ends_with(is_e)),
            _ => true,
        };
        if !is_refused {
            left.push(c);
        }
    }
    left.split_off(start)
}

/// Locale::ConvertFromLocalizedNumber: the text of the number that the field shows, of which a script hears where it is one. A sign of plus and
/// a point behind all digits are no part of it.
pub fn said(shown: &str) -> &str {
    let said = match shown.strip_prefix('+') {
        Some(rest) if !rest.is_empty() => rest,
        _ => shown,
    };
    let digits = said.strip_prefix('-').filter(|_| said == shown);
    let digits = digits.unwrap_or(said);
    if digits.contains(|c: char| c != '.' && !c.is_ascii_digit()) {
        return shown;
    }
    let is_one = said.len() > 1 && digits.matches('.').count() == 1;
    said.strip_suffix('.').filter(|_| is_one).unwrap_or(said)
}
