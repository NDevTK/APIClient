//! Which units of a text an address that was parsed from it has, and where: for who has to say of an address what it was made of.

use crate::Url;
use crate::parser::{cleaned, dots};
use crate::percent::{self, C0_CONTROL, EncodeSet, FRAGMENT, PATH, SPECIAL_QUERY};
use encoding::Encoding;
use std::ops::Range;

/// A stretch of an address and the units of the text that it was made of, in UTF-16.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Placed {
    /// In the address, which is ASCII.
    pub at: Range<u32>,
    pub from: Range<u32>,
    /// Whether they are these units themselves. Else they were escaped, or made of all of these together.
    pub is_same: bool,
}

/// A character of the text and where it stands there.
type Char = (u32, char);

struct Places<'u> {
    url: &'u Url,
    all: Vec<Placed>,
}

impl Places<'_> {
    fn add(&mut self, at: Range<u32>, from: Range<u32>, is_same: bool) {
        match self.all.last_mut() {
            Some(last)
                if last.is_same
                    && is_same
                    && (last.at.end, last.from.end) == (at.start, from.start) =>
            {
                (last.at.end, last.from.end) = (at.end, from.end);
            }
            _ => self.all.push(Placed { at, from, is_same }),
        }
    }

    /// The characters as they stand in the address from `at` on, each escaped where the set has it.
    fn escaped(&mut self, chars: &[Char], set: EncodeSet, mut at: u32) {
        for (from, c) in chars {
            let mut spelled = String::new();
            percent::encode(*c, set, &mut spelled);
            let to = at + spelled.len() as u32;
            let is_same = spelled.chars().eq([*c]);
            debug_assert_eq!(self.url.between(at, to), spelled, "the parser escapes so");
            self.add(at..to, *from..*from + c.len_utf16() as u32, is_same);
            at = to;
        }
    }

    /// What stands before the path from `at` on, where the text says it: as it is there, or as one stretch.
    fn front(&mut self, chars: &[Char], at: u32) {
        let (Some(first), Some(last)) = (chars.first(), chars.last()) else {
            return;
        };
        let front = self.url.between(at, self.url.front);
        if !front
            .chars()
            .eq(chars.iter().map(|(_, c)| c.to_ascii_lowercase()))
        {
            let all = first.0..last.0 + last.1.len_utf16() as u32;
            return self.add(at..self.url.front, all, false);
        }
        for (at, (from, c)) in (at..).zip(chars) {
            self.add(at..at + 1, *from..from + 1, !c.is_ascii_uppercase());
        }
    }

    /// The segments of the path from the last on, as far as none of the text's took another away.
    fn segments(&mut self, chars: &[Char], is_slash: impl Fn(char) -> bool) {
        let mut to = self.url.query;
        let mut found = Vec::new();
        let mut of = self.url.path().rsplit('/').peekable();
        for segment in chars.rsplit(|(_, c)| is_slash(*c)) {
            let mut spelled = String::new();
            for (_, c) in segment {
                percent::encode(*c, PATH, &mut spelled);
            }
            // The first of the address's is what stands before its first slash, and none of the path.
            let is_it = of.next() == Some(&spelled) && of.peek().is_some();
            if !is_it || dots(&spelled) > 0 {
                break;
            }
            let at = to - spelled.len() as u32;
            found.push((segment, at));
            to = at.saturating_sub(1);
        }
        for (segment, at) in found.into_iter().rev() {
            self.escaped(segment, PATH, at);
        }
    }
}

/// What of the address `url` was made of which units of the text that it was parsed from. All else is its base's, or the parser's
/// own.
///
/// Residual: segments of a path that stand before a `.` or a `..` of the text are not said. They come with a parser that keeps the
/// place of each; until then such an address says of a part from outside before `..` that it is the page's own.
///
/// `encoding`: of the document that asks, as `Url::parse_in` had it. The bytes of a query in another than UTF-8 are said as one stretch.
pub fn places(text: &str, url: &Url, encoding: Encoding) -> Vec<Placed> {
    let mut places = Places {
        url,
        all: Vec::new(),
    };
    let chars: Vec<Char> = cleaned(text, true).collect();
    let find = |chars: &[Char], c: char| chars.iter().position(|(_, of)| *of == c);
    let (before, fragment) = match find(&chars, '#') {
        Some(at) => (&chars[..at], &chars[at..]),
        None => (&chars[..], &[][..]),
    };
    let (before, query) = match find(before, '?') {
        Some(at) => (&before[..at], &before[at..]),
        None => (before, &[][..]),
    };
    let special = url.is_special();
    let is_slash = |c: char| c == '/' || special && c == '\\';
    let of_scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    let scheme = before.iter().take_while(|(_, c)| of_scheme(*c)).count();
    let begins = before.first().is_some_and(|(_, c)| c.is_ascii_alphabetic());
    let has_scheme = begins && before.get(scheme).is_some_and(|(_, c)| *c == ':');
    let behind = if has_scheme { scheme + 1 } else { 0 };
    if url.has_opaque_path() {
        if has_scheme {
            places.front(&before[..behind], 0);
            places.escaped(&before[behind..], C0_CONTROL, url.path);
        }
    } else {
        let slashes = before[behind..]
            .iter()
            .take_while(|(_, c)| is_slash(*c))
            .count();
        let path = if slashes >= 2 {
            let host = &before[behind + slashes..];
            let host = host.iter().take_while(|(_, c)| !is_slash(*c)).count();
            behind + slashes + host
        } else {
            behind
        };
        if path > behind && has_scheme {
            places.front(&before[..path], 0);
        } else if path > behind {
            // The scheme is the base's.
            places.front(&before[..path], url.scheme);
        } else if has_scheme {
            // Without slashes the rest is a host or a path, as the base's scheme is.
            places.front(before, 0);
        }
        places.segments(&before[path..], is_slash);
    }
    if let [_, query @ ..] = query {
        let is_ascii = query.iter().all(|(_, c)| c.is_ascii() && !c.is_control());
        if is_ascii || encoding.output() == Encoding::UTF_8 || url.has_opaque_path() {
            places.escaped(query, SPECIAL_QUERY, url.query + 1);
        } else if let (Some(first), Some(last)) = (query.first(), query.last()) {
            let all = first.0..last.0 + last.1.len_utf16() as u32;
            places.add(url.query + 1..url.fragment, all, false);
        }
    }
    if let [_, fragment @ ..] = fragment {
        places.escaped(fragment, FRAGMENT, url.fragment + 1);
    }
    places.all
}

#[cfg(test)]
mod tests {
    use super::places;
    use crate::Url;
    use encoding::Encoding;

    /// The address with what was made of the text in braces, where it is not these units behind a `!`.
    fn told(text: &str, base: Option<&str>) -> String {
        let base = base.map(|base| Url::parse(base, None).expect("a base"));
        let url = Url::parse(text, base.as_ref()).expect("an address");
        let units: Vec<u16> = text.encode_utf16().collect();
        let (mut out, mut at) = (String::new(), 0);
        for of in places(text, &url, Encoding::UTF_8) {
            assert!(at <= of.at.start as usize, "in order: {text}");
            out += &url.as_str()[at..of.at.start as usize];
            at = of.at.end as usize;
            let is = &url.as_str()[of.at.start as usize..at];
            let from =
                String::from_utf16_lossy(&units[of.from.start as usize..of.from.end as usize]);
            if of.is_same {
                assert_eq!(is, from, "{text}");
                out += &format!("{{{is}}}");
            } else {
                out += &format!("{{{is}!{from}}}");
            }
        }
        out + &url.as_str()[at..]
    }

    #[test]
    fn an_address_says_what_it_was_made_of() {
        let base = Some("https://a.test/p/q?r");
        for (text, base, expected) in [
            ("x/y?z=1#f", base, "https://a.test/p/{x}/{y}?{z=1}#{f}"),
            ("https://b.test/x", base, "{https://b.test}/{x}"),
            ("//b.test/x", base, "https:{//b.test}/{x}"),
            (" /a/../b c?'", base, "https://a.test/{b}{%20! }{c}?{%27!'}"),
            ("?\u{E9}\tx", base, "https://a.test/p/q?{%C3%A9!\u{E9}}{x}"),
            (
                "HTTPS://b.test:443\\x",
                None,
                "{https://b.test!HTTPS://b.test:443}/{x}",
            ),
            ("Http://b", None, "{h!H}{ttp://b}/"),
            ("", base, "https://a.test/p/q?r"),
            ("#", base, "https://a.test/p/q?r#"),
            ("https:g/h", None, "{https://g!https:g/h}/{h}"),
            ("javascript:a('\t')", None, "{javascript:a('}{')}"),
        ] {
            assert_eq!(told(text, base), expected, "{text}");
        }
    }
}
