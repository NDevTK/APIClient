//! A pattern whose groups are wildcards alone, matched without a machine for regular expressions: §1.4 "match" for who runs no scripts. It holds the
//! places of the pattern that a text may have come to, each once, so a text costs no more than its length times that of the pattern.

use super::parts::{self, Kind, Modifier, Options, Part};
use super::{COMPONENTS, OF_HOSTNAME, OF_PATHNAME, PLAIN, SPECIAL, Wrong, texts_of};
use crate::Url;

/// What stands at a place of a pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum At {
    Byte(u8),
    /// Any but this one.
    Any(Option<u8>),
    /// It goes on at each of these.
    Both(u32, u32),
    End,
}

/// The place that is not known yet.
const LATER: u32 = u32::MAX;

struct Component {
    all: Vec<At>,
    ignores_case: bool,
}

/// How much is left to be done. What is asked of a pattern beyond that has no answer.
pub struct Budget(pub u64);

impl Component {
    fn new(parts: &[Part], options: Options, ignores_case: bool) -> Component {
        let mut new = Component {
            all: Vec::new(),
            ignores_case,
        };
        for part in parts {
            new.adds(part, options);
        }
        new.all.push(At::End);
        new
    }

    fn here(&self) -> u32 {
        u32::try_from(self.all.len()).expect("a pattern is shorter")
    }

    /// The body may be left out, and comes again, as this says of it.
    fn repeats(
        &mut self,
        (is_optional, is_again): (bool, bool),
        body: impl FnOnce(&mut Component),
    ) {
        let first = self.here();
        if is_optional {
            self.all.push(At::Both(first + 1, LATER));
        }
        body(self);
        if is_again {
            let next = self.here() + 1;
            let to = if is_optional { first } else { next };
            self.all.push(At::Both(first, to));
        }
        if is_optional {
            self.all[first as usize] = At::Both(first + 1, self.here());
        }
    }

    fn adds(&mut self, part: &Part, options: Options) {
        let text = |of: &mut Component, text: &str| {
            of.all.extend(text.bytes().map(At::Byte));
        };
        let repeats = match part.modifier {
            Modifier::None => (false, false),
            Modifier::Optional => (true, false),
            Modifier::ZeroOrMore => (true, true),
            Modifier::OneOrMore => (false, true),
        };
        self.repeats(repeats, |of| {
            text(of, &part.prefix);
            match part.kind {
                Kind::SegmentWildcard => {
                    let delimiter = options.delimiter.map(|of| of as u8);
                    of.repeats((false, true), |of| of.all.push(At::Any(delimiter)));
                }
                Kind::FullWildcard => of.repeats((true, true), |of| of.all.push(At::Any(None))),
                Kind::FixedText => text(of, &part.value),
                Kind::Regexp => unreachable!("`Plain::new` has none"),
            }
            text(of, &part.suffix);
        });
    }

    /// Whether it matches the whole text, or none where that takes more than the budget has.
    fn matches(&self, text: &str, budget: &mut Budget) -> Option<bool> {
        let mut seen = vec![usize::MAX; self.all.len()];
        let (mut now, mut then) = (Vec::new(), Vec::new());
        let mut goes = |to: &mut Vec<u32>, first: u32, turn: usize| {
            let mut open = vec![first];
            while let Some(place) = open.pop() {
                if std::mem::replace(&mut seen[place as usize], turn) == turn {
                    continue;
                }
                match self.all[place as usize] {
                    At::Both(a, b) => open.extend([a, b]),
                    _ => to.push(place),
                }
            }
        };
        goes(&mut now, 0, 0);
        for (turn, byte) in text.bytes().enumerate() {
            budget.0 = budget.0.checked_sub(1 + now.len() as u64)?;
            for place in now.drain(..) {
                let is_it = match self.all[place as usize] {
                    At::Byte(own) if self.ignores_case => own.eq_ignore_ascii_case(&byte),
                    At::Byte(own) => own == byte,
                    At::Any(but) => but != Some(byte),
                    At::Both(..) | At::End => false,
                };
                if is_it {
                    goes(&mut then, place + 1, turn + 1);
                }
            }
            std::mem::swap(&mut now, &mut then);
            if now.is_empty() {
                return Some(false);
            }
        }
        let is_end = |place: &u32| self.all[*place as usize] == At::End;
        Some(now.iter().any(is_end))
    }
}

pub struct Plain([Component; 8]);

impl Plain {
    /// The pattern whose parts have these pattern strings, as `Component::pattern` has them, or none where one of them is none, or has a regular
    /// expression.
    pub fn new(patterns: [&str; 8], ignores_case: bool) -> Option<Plain> {
        let as_is = |text: &str| -> Result<String, Wrong> { Ok(text.to_owned()) };
        let component = |part: usize, options: Options| {
            let parts = parts::parse(patterns[part], options, &as_is).ok()?;
            let is_plain = |part: &Part| part.kind != Kind::Regexp;
            // The path, the query and the fragment.
            let ignores_case = ignores_case && part >= super::PATHNAME;
            let all = parts.iter().all(is_plain);
            all.then(|| Component::new(&parts, options, ignores_case))
        };
        let protocol = component(super::PROTOCOL, PLAIN)?;
        let mut budget = Budget(u64::MAX);
        let mut schemes = SPECIAL.iter();
        let is_of_special = schemes.any(|of| protocol.matches(of, &mut budget) == Some(true));
        let mut all = Vec::with_capacity(COMPONENTS.len());
        for part in 0..COMPONENTS.len() {
            let options = match part {
                super::HOSTNAME => OF_HOSTNAME,
                super::PATHNAME if is_of_special => OF_PATHNAME,
                _ => PLAIN,
            };
            all.push(component(part, options)?);
        }
        all.try_into().ok().map(Plain)
    }

    /// Whether it matches the address, or none where that takes more than the budget has.
    pub fn matches(&self, url: &Url, budget: &mut Budget) -> Option<bool> {
        for (part, text) in self.0.iter().zip(texts_of(url)) {
            if !part.matches(&text, budget)? {
                return Some(false);
            }
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Input, Pattern, Stop, create};
    use super::*;

    const ANY: Budget = Budget(u64::MAX);

    /// As `new URLPattern(text, 'http://a.test/sw.js')` makes one, whose protocol is none that a script has to be asked of.
    fn made(text: &str) -> Pattern {
        let text = Input::Text(text.to_owned());
        let made = create(&text, Some("http://a.test/sw.js"), false, Some(true));
        made.unwrap_or_else(|stop: Stop| panic!("{text:?} is a pattern: {stop:?}"))
    }

    fn plain(of: &Pattern) -> Option<Plain> {
        let patterns = of.parts.each_ref().map(|part| &part.pattern[..]);
        Plain::new(patterns, of.ignores_case)
    }

    fn matches(of: &Pattern, address: &str) -> bool {
        let plain = plain(of).expect("it has no regular expression");
        let url = Url::parse(address, None).expect("an address");
        plain.matches(&url, &mut { ANY }).expect("no budget ends")
    }

    /// What Chrome 159 has the static routes of a service worker do with them (testing/wire_routes_native.mjs), and by the standard's regular
    /// expressions.
    #[test]
    fn a_pattern_without_regular_expressions_is_matched_as_they_are() {
        for (pattern, yes, no) in [
            (
                "/x",
                &["/x", "/x?a", "/x#a"][..],
                &["/x/", "/X", "/xx", "/"][..],
            ),
            ("/h#x", &["/h#x"], &["/h", "/h#y"]),
            ("/q?b", &["/q?b", "/q?b#a"], &["/q?b=1", "/q?", "/q"]),
            ("/w/*", &["/w/", "/w/a/b"], &["/w", "/v/"]),
            ("/u/:name", &["/u/a"], &["/u/a/b", "/u/", "/u"]),
            ("/opt{ional}?", &["/opt", "/optional"], &["/option"]),
            ("/r/:a+", &["/r/a", "/r/a/b/c"], &["/r", "/r/", "/r/a//b"]),
            ("/r/:a*", &["/r", "/r/a/b"], &["/r/", "/r/a/"]),
            ("/{a:b.}+z", &["/a1.z", "/a1.a2.z"], &["/z", "/a1.az"]),
            ("/*.png", &["/a/b.png", "/.png.png"], &["/a.pngs"]),
            (
                "http://*.b.test/*",
                &["http://c.b.test/x"],
                &["http://b.test/x"],
            ),
        ] {
            let of = made(pattern);
            let is_it = |address: &&str| {
                let address = match address.starts_with('/') {
                    true => format!("http://a.test{address}"),
                    false => (*address).to_owned(),
                };
                matches(&of, &address)
            };
            assert!(yes.iter().all(is_it), "{pattern} matches {yes:?}");
            assert!(!no.iter().any(is_it), "{pattern} matches none of {no:?}");
        }
        let mut of = made("/low/:a");
        of.ignores_case = true;
        assert!(matches(&of, "http://a.test/LOW/x"));
    }

    #[test]
    fn a_pattern_with_a_regular_expression_is_not_plain() {
        assert!(plain(&made("/(a|b)")).is_none());
        assert!(Plain::new(["*", "*", "*", "*", "*", "/{", "*", "*"], false).is_none());
    }

    /// One that goes back and forth has no more work than the text times the pattern, and what is behind the budget has no answer.
    #[test]
    fn no_text_takes_long() {
        let of = plain(&made("/{*a}+b")).expect("it has none");
        let long = format!("http://a.test/{}", "a".repeat(100_000));
        let url = Url::parse(&long, None).expect("an address");
        let mut budget = Budget(2_000_000);
        assert_eq!(of.matches(&url, &mut budget), Some(false));
        assert_eq!(of.matches(&url, &mut Budget(1000)), None);
    }
}
