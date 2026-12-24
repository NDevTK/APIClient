//! The parser of addresses that the zone judges a request with (url/) and the one the network stack sends it with (the port of
//! Chrome's in host/net_stack/src/url), over the same addresses: WPT's url/resources/urltestdata.json, each of the first 256
//! characters in each part of an address, and addresses put together at random of what a parser looks at. For an address that is
//! sent, an http, https, ws, wss or ftp one, any difference in what it reads fails.
//!
//! The random addresses are the same ones at each run: a failure names its row.

use apiclient_net_stack::url::gurl::Gurl;
use serde_json::Value;
use url::Url;

const RANDOM: usize = 24_000;

/// Marsaglia's xorshift.
struct Random(u32);

impl Random {
    fn below(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % below
    }

    fn one(&mut self, of: &[&str]) -> String {
        of[self.below(of.len())].to_owned()
    }

    fn some(&mut self, of: &[&str], most: usize) -> String {
        (0..self.below(most + 1)).map(|_| self.one(of)).collect()
    }
}

const SCHEMES: &[&str] = &[
    "http:", "https:", "HTTP:", "ws:", "wss:", "ftp:", "h\tttp:", "web+x:", ":", "",
];
const MARKS: &[&str] = &[
    "/", "/", "//", "\\\\", "///", "/\\", "", "?", "#", " ", "\t",
];
const HOSTS: &[&str] = &[
    "a",
    "b.c",
    "example",
    ".",
    "..",
    "-",
    "_",
    "%41",
    "%2e",
    "%",
    "%25",
    "%2541",
    "%5B",
    "[::1]",
    "[1:2::3]",
    "[::%31]",
    "[::1.2.3.04]",
    "[1::0x1.2.3.4]",
    "[1:",
    "::",
    ":2",
    ":0x1.02.",
    "3.4]",
    "]",
    "1",
    "0x7f",
    "127.0.0.1",
    "256",
    "09",
    "1e2",
    "\u{ad}",
    "\u{3002}",
    "\u{fc}",
    "\u{df}",
    "\u{ff05}",
    "\u{ff14}\u{ff11}",
    "\u{ff21}",
    "\u{226e}",
    "\u{2260}",
    "<",
    ">",
    "\u{338}",
    "\u{200d}",
    "\u{5d0}",
    "xn--",
    "xn--tda",
    "xn--a",
    "%c3%bc",
    "%ff",
    "%00",
    "%0a",
    "%20",
    " ",
    "*",
    "'",
    "\"",
    "|",
    "^",
    "`",
    "{",
    "}",
    "~",
    "!",
    "$",
    "&",
    "(",
    ",",
    ";",
    "=",
    "+",
    "\u{1f600}",
    "\u{660}",
    "\u{2488}",
    "\u{fffd}",
];
const PARTS: &[&str] = &[
    "/", "//", "\\", "..", ".", "%2e%2e", "/../", "/./", "x", ":", "@", "\t", "\n", "C:", "c|",
    "%zz", "\u{a0}", "\u{85}", "\u{2028}", "'", "^", "|", "*", "\u{fc}", "%c3",
];
const PORTS: &[&str] = &[
    "", "", ":", ":80", ":443", ":0", ":00080", ":65535", ":65536", ":8x", ": 8", ":\t81", ":-1",
];
const CREDENTIALS: &[&str] = &[
    "", "", "u@", "u:p@", ":@", "@", "u:@", "a@b@", "%40:%3a@", "u's:p[]@", "\u{fc}@", "a/b@",
    "a\\b@",
];
const BASES: &[Option<&str>] = &[
    None,
    Some("http://b/c/d?e#f"),
    Some("https://u:p@b:8/c/../d"),
    Some("web+x://b/c/d?e"),
    Some("blob:https://b/c"),
    Some("about:blank"),
];

fn random(r: &mut Random) -> (String, Option<String>) {
    let input = match r.below(4) {
        0 => r.some(MARKS, 2) + &r.some(PARTS, 4),
        _ => [
            r.one(SCHEMES),
            r.one(MARKS),
            r.one(CREDENTIALS),
            r.some(HOSTS, 3),
            r.one(PORTS),
            r.one(MARKS),
            r.some(PARTS, 3),
            r.one(&["", "", "?", "#"]),
            r.some(PARTS, 2),
            r.one(&["", "#"]),
            r.some(PARTS, 1),
        ]
        .concat(),
    };
    (input, BASES[r.below(BASES.len())].map(str::to_owned))
}

fn rows() -> Vec<(String, Option<String>)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/url/testdata/urltestdata.json"
    );
    let text = std::fs::read(path).expect("the corpus is in the tree");
    let corpus: Vec<Value> = serde_json::from_slice(&text).expect("the corpus is JSON");
    let mut rows = Vec::new();
    for row in corpus.iter().filter(|row| row.is_object()) {
        let input = row["input"].as_str().expect("a row has an input");
        rows.push((input.to_owned(), row["base"].as_str().map(str::to_owned)));
    }
    assert!(rows.len() > 800, "the corpus lost its rows: {}", rows.len());
    for c in '\0'..'\u{100}' {
        for at in [
            format!("http://u{c}s:p{c}s@h/"),
            format!("http://h{c}h/"),
            format!("http://h/p{c}p"),
            format!("http://h/?q{c}q"),
            format!("http://h/#f{c}f"),
            format!("http:p{c}p"),
            format!("{c}http://h"),
            format!("x{c}y"),
        ] {
            rows.push((at, Some("http://b/c/d?e".to_owned())));
        }
    }
    let mut r = Random(0x2545_F491);
    rows.extend((0..RANDOM).map(|_| random(&mut r)));
    rows
}

/// The scheme, user name, password, host, port, path, query and fragment of an address that is sent.
type Parts = [String; 8];

fn is_sent(scheme: &str) -> bool {
    matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp")
}

fn zone(input: &str, base: Option<&str>) -> Option<Parts> {
    let base = match base {
        Some(base) => Some(Url::parse(base, None)?),
        None => None,
    };
    let u = Url::parse(input, base.as_ref())?;
    is_sent(u.scheme()).then(|| {
        [
            u.scheme().to_owned(),
            u.username().to_owned(),
            u.password().to_owned(),
            u.host_str().unwrap_or("").to_owned(),
            u.port().map_or(String::new(), |port| port.to_string()),
            u.path().to_owned(),
            format!("{:?}", u.query()),
            format!("{:?}", u.fragment()),
        ]
    })
}

fn stack(input: &str, base: Option<&str>) -> Option<Parts> {
    let u = match base.map(Gurl::new) {
        Some(base) if !base.is_valid() => return None,
        Some(base) => base.resolve(input),
        None => Gurl::new(input),
    };
    let some = |has: bool, part: &str| format!("{:?}", has.then_some(part));
    (u.is_valid() && is_sent(u.scheme())).then(|| {
        [
            u.scheme().to_owned(),
            u.username().to_owned(),
            u.password().to_owned(),
            u.host().to_owned(),
            u.port().to_owned(),
            u.path().to_owned(),
            some(u.has_query(), u.query()),
            some(u.has_ref(), u.r#ref()),
        ]
    })
}

#[test]
fn an_address_is_judged_as_it_is_sent() {
    let (mut sent, mut wrong) = (0, Vec::new());
    let rows = rows();
    for (input, base) in &rows {
        let (judged, read) = (zone(input, base.as_deref()), stack(input, base.as_deref()));
        sent += usize::from(judged.is_some());
        if judged != read {
            wrong.push(format!(
                "{input:?} against {base:?}: judged as {judged:?}, sent as {read:?}"
            ));
        }
    }
    assert!(
        sent > rows.len() / 8,
        "{sent} of {} rows are addresses that are sent",
        rows.len()
    );
    assert!(
        wrong.is_empty(),
        "{} of {} rows:\n{}",
        wrong.len(),
        rows.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
    println!(
        "{} rows, {sent} of them addresses that are sent",
        rows.len()
    );
}

/// What the test would say of a parser that reads another host.
#[test]
fn another_host_is_told_apart() {
    assert_ne!(zone("http://a.test/", None), stack("http://b.test/", None));
    assert_eq!(zone("http://a.test/", None), stack("http://a.test/", None));
}
