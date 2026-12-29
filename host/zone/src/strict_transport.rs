//! RFC 6797 HTTP Strict Transport Security, as net::TransportSecurityState has it (159.0.8154.112): the hosts that are never asked by plain HTTP, since
//! an answer of theirs by `https:` said so, or Chrome's own list has them.
//!
//! Residual. Not covered: the profile, which has none of what a header stated. The next diff builds: a store that is sealed as the cookies are. Absence shows
//! as: `http:` to a host that stated it before the browser was closed and that Chrome's list has not, which goes out in the clear once more.

mod listed;

use std::collections::BTreeMap;

use apiclient_net_stack::http::http_util::{NameValuePairsIterator, Quotes, Values, is_token};
use url::Url;

/// net::kMaxHSTSAgeSecs: a year.
const LONGEST: u64 = 365 * 24 * 60 * 60;

/// What the header states: §6.1 "Strict-Transport-Security HTTP Response Header Field".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stated {
    /// In seconds.
    max_age: u64,
    has_subdomains: bool,
}

/// net::ParseHSTSHeader: None where one directive is no good, or `max-age` is not there.
fn parsed(value: &[u8]) -> Option<Stated> {
    let mut all = NameValuePairsIterator::with_options(
        value,
        b';',
        Values::NotRequired,
        Quotes::StrictQuotes,
    );
    let (mut max_age, mut has_subdomains) = (None, false);
    while all.get_next() {
        let (name, value) = (all.name(), all.value());
        if name.eq_ignore_ascii_case(b"max-age") {
            let is_number = !value.is_empty() && value.iter().all(u8::is_ascii_digit);
            if max_age.is_some() || !is_number {
                return None;
            }
            let more = |all: u64, digit: &u8| (all * 10 + u64::from(digit - b'0')).min(LONGEST);
            max_age = Some(value.iter().fold(0, more));
        } else if name.eq_ignore_ascii_case(b"includeSubDomains") {
            if has_subdomains || !value.is_empty() || all.value_is_quoted() {
                return None;
            }
            has_subdomains = true;
        } else if !is_token(name) || !value.is_empty() && !all.value_is_quoted() && !is_token(value)
        {
            return None;
        }
    }
    let max_age = max_age.filter(|_| all.valid())?;
    Some(Stated {
        max_age,
        has_subdomains,
    })
}

struct Known {
    /// In seconds since 1970.
    until: u64,
    has_subdomains: bool,
}

/// The hosts by their names.
#[derive(Default)]
pub struct StrictTransport {
    known: BTreeMap<String, Known>,
}

/// The host of an address where it is a name that may have such a rule: neither a number nor this machine.
fn name(url: &Url) -> Option<&str> {
    let host = url.host_str()?;
    let last = host.trim_end_matches('.').rsplit('.').next()?;
    let is_number = host.starts_with('[') || last.bytes().all(|of| of.is_ascii_digit());
    let is_own = last.eq_ignore_ascii_case("localhost");
    (!is_number && !is_own).then(|| host.trim_end_matches('.'))
}

impl StrictTransport {
    /// This server answered by `https:` with the header, of several the first: §8.1.
    pub fn states(&mut self, url: &Url, header: &[u8], now: u64) {
        let host = name(url).filter(|_| matches!(url.scheme(), "https" | "wss"));
        let (Some(host), Some(stated)) = (host, parsed(header)) else {
            return;
        };
        if stated.max_age == 0 {
            self.known.remove(host);
            return;
        }
        let known = Known {
            until: now + stated.max_age,
            has_subdomains: stated.has_subdomains,
        };
        self.known.insert(host.to_owned(), known);
    }

    /// §8.3 "URI Loading and Port Mapping": the address that is asked in place of this one of plain HTTP. An explicit port stays.
    pub fn secures(&self, url: &Url, now: u64) -> Option<Url> {
        let scheme = match url.scheme() {
            "http" => "https",
            "ws" => "wss",
            _ => return None,
        };
        let host = url.host_str()?.trim_end_matches('.');
        let is_known = name(url).is_some_and(|name| self.is_known(name, now));
        if !is_known && !listed::has(host, now) {
            return None;
        }
        let mut to = url.clone();
        to.set_protocol(scheme);
        Some(to)
    }

    /// §8.2 "Known HSTS Host Domain Name Matching".
    fn is_known(&self, host: &str, now: u64) -> bool {
        let above = std::iter::successors(Some(host), |of| Some(of.split_once('.')?.1));
        above.enumerate().any(|(place, of)| {
            let known = self.known.get(of).filter(|known| known.until >= now);
            known.is_some_and(|known| place == 0 || known.has_subdomains)
        })
    }

    /// The person takes away what was kept of this host, and of those below it.
    pub fn forgets(&mut self, host: &str) {
        let is_its = |of: &str| {
            let below = of.strip_suffix(host);
            below.is_some_and(|below| below.is_empty() || below.ends_with('.'))
        };
        self.known.retain(|of, _| !is_its(of));
    }

    pub fn clears(&mut self) {
        self.known.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(of: &str) -> Url {
        Url::parse(of, None).expect("an address")
    }

    /// The cases of http_security_headers_unittest.cc.
    #[test]
    fn a_header_is_read_as_chrome_reads_it() {
        for wrong in [
            "'max-age'=1",
            "\"max-age\"=1",
            "max-age=1; max-age=2",
            "max-age=1; MaX-AgE=2",
            "max-age=1; includeSubDomains; iNcLUdEsUbDoMaInS",
            "max-age=1; \"",
            "max-age=1; \"includeSubdomains",
            "max-age=1; includeSubdomains\"",
            "max-age=1; \"includeSubdomains\"",
            "max-age=1; includeSubdomains; non\"token",
            "max-age=1; includeSubdomains; non@token",
            "max-age=1; =2",
            "max-age=",
            "max-age=1a;",
            "max-age=12\";",
            "max-age=-1;",
            "max-age=+1;",
            "max-age='1';",
            "max-age=1 abc;",
            "max-age=1.5;",
            "max-age=1; includeSubDomains=true",
            "max-age=1; includeSubDomains=\"\"",
            "max-age=1; unknownDirective=non,token",
            "max-age=1; unknownDirective=",
            "",
            "    ",
            "  abc   ",
            "max-age",
            "   max-age  =     ",
            "max-age==3488923",
            "max-age=999999999999999999999999$.&#!",
            "max-age=3488923 includesubdomain=true",
            ";;;; ;;;",
            "   includeSubDomains;  ",
            "max-age; ;",
        ] {
            assert_eq!(parsed(wrong.as_bytes()), None, "{wrong}");
        }
        for (good, max_age, has_subdomains) in [
            ("max-age=243", 243, false),
            ("max-age=3488923;", 3_488_923, false),
            ("  mAx-aGe    = 890      ", 890, false),
            ("max-age=123;incLudesUbdOmains", 123, true),
            (
                "   pumpkin=894; incLudesUbdOmains; max-age=123  ",
                123,
                true,
            ),
            (
                "   pumpkin; incLudesUbdOmains; max-age=\"123\"  ",
                123,
                true,
            ),
            (
                "animal=\"squirrel; distinguished\"; incLudesUbdOmains; max-age=123",
                123,
                true,
            ),
            (
                ";;    ; ; max-age=394082038;;; includeSubdomains     ;;  ;",
                LONGEST,
                true,
            ),
            ("  max-age=0  ;  incLudesUbdOmains   ", 0, true),
            (
                "max-age=999999999999999999999999999999999999999999999",
                LONGEST,
                false,
            ),
        ] {
            let stated = Stated {
                max_age,
                has_subdomains,
            };
            assert_eq!(parsed(good.as_bytes()), Some(stated), "{good}");
        }
    }

    #[test]
    fn a_host_is_asked_securely_until_its_word_is_over() {
        let mut all = StrictTransport::default();
        let secures = |all: &StrictTransport, of: &str, now| {
            all.secures(&url(of), now).map(|of| of.to_string())
        };
        let header = b"max-age=100; includeSubDomains";
        all.states(&url("http://a.test/"), header, 0);
        assert_eq!(
            secures(&all, "http://a.test/", 1),
            None,
            "nobody states it by plain HTTP"
        );
        all.states(&url("https://a.test/"), header, 0);
        assert_eq!(
            secures(&all, "http://a.test/x?y#z", 100).as_deref(),
            Some("https://a.test/x?y#z")
        );
        assert_eq!(
            secures(&all, "http://b.a.test:8080/", 1).as_deref(),
            Some("https://b.a.test:8080/")
        );
        assert_eq!(
            secures(&all, "ws://a.test/", 1).as_deref(),
            Some("wss://a.test/")
        );
        assert_eq!(
            secures(&all, "http://a.test./", 1).as_deref(),
            Some("https://a.test./")
        );
        assert_eq!(secures(&all, "http://a.test/", 101), None);
        for other in ["https://a.test/", "http://ba.test/", "http://test/"] {
            assert_eq!(secures(&all, other, 1), None, "{other}");
        }
        // One of its own says less, and those below the first go by that.
        all.states(&url("https://b.a.test/"), b"max-age=100", 0);
        assert!(secures(&all, "http://c.b.a.test/", 1).is_some());
        all.states(&url("https://a.test/"), b"max-age=0", 0);
        assert_eq!(
            (
                secures(&all, "http://a.test/", 1),
                secures(&all, "http://c.b.a.test/", 1)
            ),
            (None, None)
        );
        assert!(secures(&all, "http://b.a.test/", 1).is_some());
        for own in [
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://x.localhost/",
        ] {
            all.states(&url(own), header, 0);
            assert_eq!(
                secures(&all, &own.replace("https", "http"), 1),
                None,
                "{own}"
            );
        }
        all.forgets("a.test");
        assert_eq!(secures(&all, "http://b.a.test/", 1), None);
    }
}
