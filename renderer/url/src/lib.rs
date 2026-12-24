//! The URL Standard (https://url.spec.whatwg.org/): addresses, their parser and serializer, percent-encoding, and
//! application/x-www-form-urlencoded. It knows neither the heap nor script.
//!
//! Where Chrome 159 differs in the addresses that pages use, it is followed, and the place says so. Residual: ../wpt.mjs's KEPT
//! names the kinds of address where the parser keeps to the standard: file addresses, the schemes of Chrome's own, a protocol
//! set to one of the other sort. The diff that opens files and those schemes follows Chrome there; until then such an address
//! is another text than in Chrome.
#![forbid(unsafe_code)]

pub mod form;
mod host;
mod parser;
pub mod percent;

pub use host::Host;
pub use parser::Parser;

use parser::State;
use percent::USERINFO;
use renderer_base::{Text, Work};

/// §4.1 URL representation. All that it holds is ASCII.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Url {
    scheme: String,
    username: String,
    password: String,
    host: Option<Host>,
    port: Option<u16>,
    path: Path,
    query: Option<String>,
    fragment: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Path {
    Opaque(String),
    List(Vec<String>),
}

impl Default for Path {
    fn default() -> Path {
        Path::List(Vec::new())
    }
}

/// §4.2 URL miscellaneous: the default port of a special scheme.
fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "ftp" => Some(21),
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        _ => None,
    }
}

/// Whether it is a special scheme.
fn is_special(scheme: &str) -> bool {
    matches!(scheme, "ftp" | "file" | "http" | "https" | "ws" | "wss")
}

impl Url {
    /// §4.4 URL parsing: the basic URL parser, run to its end.
    pub fn parse(text: &Text, base: Option<&Url>) -> Option<Url> {
        let mut parser = Parser::new(text, base);
        ended(&mut parser).then(|| parser.url())
    }

    /// §4.5 URL serializing.
    pub fn href(&self) -> String {
        self.written(true)
    }

    /// `href` with the fragment excluded.
    pub fn without_fragment(&self) -> String {
        self.written(false)
    }

    fn written(&self, has_fragment: bool) -> String {
        let mut out = format!("{}:", self.scheme);
        if let Some(host) = &self.host {
            out.push_str("//");
            if self.has_credentials() {
                out.push_str(&self.username);
                if !self.password.is_empty() {
                    out.push(':');
                    out.push_str(&self.password);
                }
                out.push('@');
            }
            out.push_str(&host.to_string());
            if let Some(port) = self.port {
                out.push_str(&format!(":{port}"));
            }
        } else if let Path::List(path) = &self.path
            && path.len() > 1
            && path[0].is_empty()
        {
            out.push_str("/.");
        }
        self.write_path(&mut out);
        let fragment = self.fragment.as_ref().filter(|_| has_fragment);
        for (mark, part) in [('?', self.query.as_ref()), ('#', fragment)] {
            if let Some(part) = part {
                out.push(mark);
                out.push_str(part);
            }
        }
        out
    }

    fn write_path(&self, out: &mut String) {
        match &self.path {
            Path::Opaque(path) => out.push_str(path),
            Path::List(path) => {
                for segment in path {
                    out.push('/');
                    out.push_str(segment);
                }
            }
        }
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn host(&self) -> Option<&Host> {
        self.host.as_ref()
    }

    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The URL path serializer.
    pub fn path(&self) -> String {
        let mut out = String::new();
        self.write_path(&mut out);
        out
    }

    pub fn has_opaque_path(&self) -> bool {
        matches!(self.path, Path::Opaque(_))
    }

    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    pub fn fragment(&self) -> Option<&str> {
        self.fragment.as_deref()
    }

    pub fn is_special(&self) -> bool {
        is_special(&self.scheme)
    }

    fn has_credentials(&self) -> bool {
        !self.username.is_empty() || !self.password.is_empty()
    }

    /// Cannot have a username/password/port.
    fn has_no_authority(&self) -> bool {
        matches!(self.host, None | Some(Host::Empty)) || self.scheme == "file"
    }

    /// §4.7 Origin, serialized (HTML §7.1.1 Origins): `null` for one that is opaque. A blob URL's entry is not looked for.
    pub fn origin(&self) -> String {
        if self.scheme != "blob" {
            return self.tuple_origin();
        }
        // The standard asks for a path that is an http, an https or a file URL. Chrome 159 takes every origin that is a tuple.
        let inner = Url::parse(&Text::from(&self.path()[..]), None);
        inner.map_or("null".to_owned(), |url| url.tuple_origin())
    }

    fn tuple_origin(&self) -> String {
        match &self.scheme[..] {
            "ftp" | "http" | "https" | "ws" | "wss" => {
                let host = self.host.as_ref().expect("a special address has a host");
                let port = self.port.map_or(String::new(), |port| format!(":{port}"));
                format!("{}://{host}{port}", self.scheme)
            }
            // The standard leaves it to the reader. Chrome 159 gives this whatever the host is.
            "file" => "file://".to_owned(),
            _ => "null".to_owned(),
        }
    }

    /// Shorten a url's path.
    fn shorten(&mut self) {
        let is_file = self.scheme == "file";
        let path = self.segments();
        let is_drive = |segment: &String| matches!(segment.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic());
        if !(is_file && path.len() == 1 && is_drive(&path[0])) {
            path.pop();
        }
    }

    fn segments(&mut self) -> &mut Vec<String> {
        match &mut self.path {
            Path::List(path) => path,
            Path::Opaque(_) => unreachable!("only asked of an address with a list"),
        }
    }

    fn opaque_path(&mut self) -> &mut String {
        match &mut self.path {
            Path::Opaque(path) => path,
            Path::List(_) => unreachable!("only asked of an address with an opaque path"),
        }
    }
}

/// §6.1 URL class: the setters, each of which may leave the address as it is.
impl Url {
    pub fn set_protocol(&mut self, value: &Text) {
        let mut units: Vec<u16> = value.units().collect();
        units.push(u16::from(b':'));
        self.reparse(&Text::from_units(&units), State::SchemeStart);
    }

    pub fn set_username(&mut self, value: &Text) {
        if !self.has_no_authority() {
            self.username.clear();
            percent::encode_all(&value.to_string(), USERINFO, &mut self.username);
        }
    }

    pub fn set_password(&mut self, value: &Text) {
        if !self.has_no_authority() {
            self.password.clear();
            percent::encode_all(&value.to_string(), USERINFO, &mut self.password);
        }
    }

    pub fn set_host(&mut self, value: &Text) {
        if !self.has_opaque_path() {
            self.reparse(value, State::Host);
        }
    }

    pub fn set_hostname(&mut self, value: &Text) {
        if !self.has_opaque_path() {
            self.reparse(value, State::Hostname);
        }
    }

    pub fn set_port(&mut self, value: &Text) {
        if self.has_no_authority() {
            return;
        }
        if value.is_empty() {
            self.port = None;
        } else {
            self.reparse(value, State::Port);
        }
    }

    pub fn set_pathname(&mut self, value: &Text) {
        if !self.has_opaque_path() {
            self.path = Path::default();
            self.reparse(value, State::PathStart);
        }
    }

    pub fn set_search(&mut self, value: &Text) {
        // The standard leaves an empty query for a lone `?`, and Chrome 159 none.
        let part = part(value, b'?').filter(|part| !part.is_empty());
        self.query = part.as_ref().map(|_| String::new());
        if let Some(part) = part {
            self.reparse(&part, State::Query);
        }
    }

    pub fn set_hash(&mut self, value: &Text) {
        let part = part(value, b'#');
        self.fragment = part.as_ref().map(|_| String::new());
        if let Some(part) = part {
            self.reparse(&part, State::Fragment);
        }
    }

    /// The query as a list of tuples was serialized, or none.
    pub fn set_query(&mut self, query: Option<String>) {
        self.query = query;
    }

    /// The basic URL parser with this as `url` and a state override.
    fn reparse(&mut self, text: &Text, state: State) {
        let mut parser = Parser::over(text, std::mem::take(self), state);
        ended(&mut parser);
        *self = parser.url();
    }
}

/// A value without the mark it may begin with; none where it is empty.
fn part(value: &Text, mark: u8) -> Option<Text> {
    if value.is_empty() {
        return None;
    }
    let begins = value.unit(0) == Some(u16::from(mark));
    let units: Vec<u16> = value.units().skip(usize::from(begins)).collect();
    Some(Text::from_units(&units))
}

fn ended(parser: &mut Parser<'_>) -> bool {
    loop {
        if let Some(is_one) = parser.run(&mut Work::new(u32::MAX)) {
            return is_one;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Url;
    use renderer_base::{Text, Work};

    fn href(input: &str, base: Option<&str>) -> Option<String> {
        let base = base.map(|base| Url::parse(&Text::from(base), None).expect("a base"));
        Url::parse(&Text::from(input), base.as_ref()).map(|url| url.href())
    }

    /// The whole of the web platform tests' addresses is ../wpt.mjs's.
    #[test]
    fn an_address_is_parsed_as_chrome_does() {
        let base = Some("http://a/b/c/d;p?q#f");
        for (input, base, expected) in [
            (
                "  HTTP://User:Pa ss@EXAMPLE.com:80/%7Efoo/../bar|baz?a b'c#d`e  ",
                None,
                Some("http://User:Pa%20ss@example.com/bar%7Cbaz?a%20b%27c#d%60e"),
            ),
            ("//x\\y", base, Some("http://x/y")),
            ("g;x=1/../y", base, Some("http://a/b/c/y")),
            ("../../../g", base, Some("http://a/g")),
            ("?y", base, Some("http://a/b/c/d;p?y")),
            ("#s", base, Some("http://a/b/c/d;p?q#s")),
            ("", base, Some("http://a/b/c/d;p?q")),
            ("http:g", base, Some("http://a/b/c/g")),
            ("https:g", base, Some("https://g/")),
            ("/a/%2e%2E/./b/.", base, Some("http://a/b/")),
            ("ht\ntp://a\t/", None, Some("http://a/")),
            (
                "http://b\u{FC}cher.de",
                None,
                Some("http://xn--bcher-kva.de/"),
            ),
            ("http://\u{5D0}a", None, None),
            ("http://0x7f.1", None, Some("http://127.0.0.1/")),
            ("http://256.256.256.256", None, None),
            ("http://[1:0:0:2::]", None, Some("http://[1:0:0:2::]/")),
            (
                "http://[::ffff:1.2.3.4]:443",
                None,
                Some("http://[::ffff:102:304]:443/"),
            ),
            ("https://a:443/", None, Some("https://a/")),
            ("http://a:65536/", None, None),
            ("web+x:/.//not", None, Some("web+x:/.//not")),
            ("data:text/html,<p> x", None, Some("data:text/html,<p> x")),
            ("javascript:alert('1')", None, Some("javascript:alert('1')")),
            ("mailto:a", base, Some("mailto:a")),
            ("x", None, None),
            ("x", Some("data:y"), None),
            ("#x", Some("data:y"), Some("data:y#x")),
        ] {
            assert_eq!(href(input, base).as_deref(), expected, "{input}");
        }
    }

    #[test]
    fn a_parser_rests_and_goes_on() {
        let text = Text::from("https://u:p@example.com:81/a/b/../c?d=\u{E9}#e f");
        let mut parser = super::Parser::new(&text, None);
        let mut rests = 0;
        while parser.run(&mut Work::new(1)).is_none() {
            rests += 1;
        }
        assert!(rests > 30, "{rests}");
        assert_eq!(
            parser.url().href(),
            "https://u:p@example.com:81/a/c?d=%C3%A9#e%20f"
        );
    }
}
