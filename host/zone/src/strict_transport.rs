//! RFC 6797 HTTP Strict Transport Security, as net::TransportSecurityState has it (159.0.8154.112): the hosts that are never asked by plain HTTP, since
//! an answer of theirs by `https:` said so, or Chrome's own list has them.

mod listed;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apiclient_net_stack::http::http_util::{NameValuePairsIterator, Quotes, Values, is_token};
use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use public_suffix::registrable_domain;
use url::Url;

const MAGIC: &str = "apiclient-strict-hosts/1";

/// How long a change waits for others before it is written: ImportantFileWriter's kDefaultCommitInterval.
const WRITES: Duration = Duration::from_secs(10);

/// How many hosts of one site are known. What a page has a server state costs its own site no more than that: of more the one goes that ends first.
///
/// A placeholder: how many hosts of a site one person comes to was not measured.
const MOST_OF_SITE: usize = 256;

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
    /// In seconds since 1970, and as the file has it.
    until: u64,
    kept_until: u64,
    has_subdomains: bool,
}

/// Those that a header stated, by their names, in one file of the profile, a line for each. Chrome's list is beside them.
pub struct StrictTransport {
    known: BTreeMap<String, Known>,
    file: StoreFile,
    /// When it is written next, if it says something else than `known`.
    writes_at: Option<Instant>,
}

/// A line of the file: until when, whether those below the host are meant too, and the host.
fn read(line: &str) -> Option<(String, Known)> {
    let mut words = line.split(' ');
    let (until, below, host) = (words.next()?, words.next()?, words.next()?);
    let has_subdomains = match below {
        "+" => true,
        "-" => false,
        _ => return None,
    };
    let until = until.parse().ok()?;
    let known = Known {
        until,
        kept_until: until,
        has_subdomains,
    };
    words.next().is_none().then(|| (host.to_owned(), known))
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
    /// Those kept at `path`, which need not exist yet, but for the ones that are over.
    pub fn at(path: PathBuf, with: With<'_>, now: u64) -> StrictTransport {
        let reads = |text: &str| {
            let mut lines = text.lines();
            lines.next().filter(|first| *first == MAGIC)?;
            lines.map(read).collect::<Option<BTreeMap<_, _>>>()
        };
        let (file, known) = StoreFile::open(path, with, reads);
        let mut known = known.unwrap_or_default();
        known.retain(|_, of| of.until >= now);
        StrictTransport {
            known,
            file,
            writes_at: None,
        }
    }

    /// One that keeps nothing.
    pub fn none() -> StrictTransport {
        StrictTransport {
            known: BTreeMap::new(),
            file: StoreFile::nowhere(),
            writes_at: None,
        }
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    /// Hands the file over where that is due, and says when it is next.
    pub fn settles(&mut self, now: Instant) -> Option<Instant> {
        if self.writes_at.is_some_and(|at| at <= now) {
            self.ends();
        }
        self.writes_at
    }

    /// What was not written is handed over.
    pub fn ends(&mut self) {
        if self.writes_at.take().is_none() {
            return;
        }
        let mut text = format!("{MAGIC}\n");
        for (host, of) in &mut self.known {
            of.kept_until = of.until;
            let below = if of.has_subdomains { '+' } else { '-' };
            text.push_str(&format!("{} {below} {host}\n", of.until));
        }
        self.file.is(text);
    }

    fn is_behind(&mut self) {
        self.writes_at
            .get_or_insert_with(|| Instant::now() + WRITES);
    }

    /// This server answered by `https:` with the header, of several the first: §8.1.
    pub fn states(&mut self, url: &Url, header: &[u8], now: u64) {
        let host = name(url).filter(|_| matches!(url.scheme(), "https" | "wss"));
        let (Some(host), Some(stated)) = (host, parsed(header)) else {
            return;
        };
        if stated.max_age == 0 {
            if self.known.remove(host).is_some() {
                self.is_behind();
            }
            return;
        }
        let (until, has_subdomains) = (now + stated.max_age, stated.has_subdomains);
        if let Some(known) = self.known.get_mut(host) {
            let is_kept = known.has_subdomains == has_subdomains
                && until.abs_diff(known.kept_until) <= stated.max_age / 16;
            (known.until, known.has_subdomains) = (until, has_subdomains);
            // Each answer of a server says it anew: hardly more is no reason to write.
            if is_kept {
                return;
            }
        } else {
            let known = Known {
                until,
                kept_until: 0,
                has_subdomains,
            };
            self.known.insert(host.to_owned(), known);
            self.has_room(host);
        }
        self.is_behind();
    }

    /// See `MOST_OF_SITE`.
    fn has_room(&mut self, host: &str) {
        let site = registrable_domain(host).unwrap_or(host);
        let its = self.known.iter().filter(|(of, _)| is_below(of, site));
        if its.clone().count() > MOST_OF_SITE {
            let first = its.min_by_key(|(_, known)| known.until);
            let first = first.expect("just counted").0.clone();
            self.known.remove(&first);
        }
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
        let was = self.known.len();
        self.known.retain(|of, _| !is_below(of, host));
        if self.known.len() < was {
            self.is_behind();
        }
    }

    /// The person takes away all of them, also what did not open. `keys`: those of the profile.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.known.clear();
        self.writes_at = None;
        self.file.clears(keys);
    }
}

/// Whether it is this host or one below it.
fn is_below(of: &str, host: &str) -> bool {
    let below = of.strip_suffix(host);
    below.is_some_and(|below| below.is_empty() || below.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use apiclient_seal::profile_files::ProfileFiles;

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
        let mut all = StrictTransport::none();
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

    #[test]
    fn the_next_session_knows_them() {
        let dir = std::env::temp_dir().join(format!("strict-hosts-{}", std::process::id()));
        let (path, keys) = (dir.join("Strict Hosts"), Ok(Keys::of_session()));
        let begins = |now| {
            let files = ProfileFiles::start();
            let all = StrictTransport::at(path.clone(), (&files, &keys), now);
            (all, files)
        };
        let is_known = |all: &StrictTransport, of: &str| all.secures(&url(of), 1).is_some();
        let header = b"max-age=100; includeSubDomains";
        let (mut all, mut files) = begins(0);
        all.states(&url("https://a.test/"), header, 0);
        all.states(&url("https://b.test/"), b"max-age=10", 0);
        let due = all.settles(Instant::now()).expect("it is not written yet");
        assert_eq!(all.settles(due), None);
        all.states(&url("https://a.test/"), header, 6);
        assert_eq!(all.settles(due), None, "it is hardly more");
        all.states(&url("https://a.test/"), header, 7);
        assert!(all.settles(due).is_some());
        all.ends();
        files.ends();
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.windows(6).any(|of| of == b"a.test"), "it is sealed");
        let (mut all, mut files) = begins(1);
        for of in ["http://a.test/", "http://x.a.test/", "http://b.test/"] {
            assert!(is_known(&all, of), "{of}");
        }
        assert!(!is_known(&all, "http://x.b.test/"));
        all.forgets("a.test");
        all.ends();
        files.ends();
        let (mut all, mut files) = begins(1);
        assert!(!is_known(&all, "http://a.test/") && is_known(&all, "http://b.test/"));
        all.clears(&keys);
        files.ends();
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_site_has_so_many_and_no_other_pays_for_it() {
        let mut all = StrictTransport::none();
        all.states(&url("https://b.test/"), b"max-age=1", 0);
        for number in 0..=MOST_OF_SITE {
            let host = format!("https://n{number}.a.test/");
            all.states(&url(&host), b"max-age=100", number as u64);
        }
        assert_eq!(all.known.len(), MOST_OF_SITE + 1);
        assert!(all.known.contains_key("b.test") && !all.known.contains_key("n0.a.test"));
    }
}
