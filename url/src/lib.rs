//! The URL Standard (https://url.spec.whatwg.org/): addresses, their parser and serializer, percent-encoding, and
//! application/x-www-form-urlencoded. The zone, the host and the renderer read every address with it, so that who decides over a
//! request and who sends it read the same.
//!
//! Where Chrome 159 differs in an address that a page can write, it is followed, and the place says so. Residual: ../wpt.mjs's KEPT
//! names the kinds of address where the parser keeps to the standard: file addresses and the schemes of Chrome's own. The diff
//! that opens files and those schemes follows Chrome there; until then such an address is another text than in Chrome.
#![forbid(unsafe_code)]

pub mod form;
mod host;
mod parser;
pub mod pattern;
pub mod percent;
mod places;
mod record;

pub use host::Host;
pub use places::{Placed, places};

use encoding::Encoding;
use parser::Parser;
use record::{Path, Record};
use std::fmt;
use std::hash::{Hash, Hasher};

/// §4.1 URL representation: a serialized address, all ASCII, and the places of its parts.
#[derive(Clone)]
pub struct Url {
    href: String,
    /// What ends the scheme with its colon, the username and the host, and where the host begins.
    scheme: u32,
    username: u32,
    host: u32,
    host_end: u32,
    /// What ends the port, and where the path begins: a `/.` may stand between.
    front: u32,
    path: u32,
    /// The place of the `?`, or of what follows the path, and that of the `#`, or the end.
    query: u32,
    fragment: u32,
    is_opaque: bool,
}

/// §4.7 Origin. It has no `==`, because no two that are opaque are the same: see `is_same`.
#[derive(Clone, Debug)]
pub enum Origin {
    /// The port is none where it is the scheme's default.
    Tuple {
        scheme: String,
        host: String,
        port: Option<u16>,
    },
    /// The standard leaves that of a file address to the reader. Chrome 159 serializes it as `file://`, whatever the host is.
    File,
    Opaque,
}

impl Origin {
    /// HTML §7.1.1 Origins: "same origin".
    pub fn is_same(&self, other: &Origin) -> bool {
        match (self, other) {
            (
                Origin::Tuple { scheme, host, port },
                Origin::Tuple {
                    scheme: s,
                    host: h,
                    port: p,
                },
            ) => (scheme, host, port) == (s, h, p),
            _ => false,
        }
    }
}

/// HTML §7.1.1 Origins: the serialization of an origin.
impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Tuple { scheme, host, port } => {
                write!(f, "{scheme}://{host}")?;
                port.map_or(Ok(()), |port| write!(f, ":{port}"))
            }
            Origin::File => f.write_str("file://"),
            Origin::Opaque => f.write_str("null"),
        }
    }
}

/// §4.2 URL miscellaneous: the default port of a special scheme.
pub fn default_port(scheme: &str) -> Option<u16> {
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

/// What stands before the path of a serialized address, with places in it as in [`Url`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Front<'a> {
    pub text: &'a str,
    pub scheme: u32,
    pub username: u32,
    pub host: u32,
    pub host_end: u32,
}

impl<'a> Front<'a> {
    /// That of a serialized front alone (§4.5 URL serializing): neither a user nor a password has a `:` or an `@` that is not encoded. A text
    /// that is no front has places as well, all of them in it.
    pub fn of(text: &'a str) -> Front<'a> {
        let scheme = text.find(':').map_or(text.len(), |colon| colon + 1);
        let [mut username, mut host, mut host_end] = [scheme; 3];
        if let Some(rest) = text[scheme..].strip_prefix("//") {
            let begin = scheme + 2;
            let user = rest.find('@').unwrap_or(0);
            username = begin + rest[..user].find(':').unwrap_or(user);
            host = begin + rest.find('@').map_or(0, |at| at + 1);
            // The colons of an IPv6 address stand in its brackets.
            let name = text[host..].rfind(']').map_or(host, |end| host + end);
            host_end = text[name..]
                .find(':')
                .map_or(text.len(), |port| name + port);
        }
        let place = |place: usize| u32::try_from(place).expect("an address of less than 4 GB");
        Front {
            text,
            scheme: place(scheme),
            username: place(username),
            host: place(host),
            host_end: place(host_end),
        }
    }

    fn between(self, from: u32, to: u32) -> &'a str {
        &self.text[from as usize..to as usize]
    }

    pub fn protocol(self) -> &'a str {
        self.between(0, self.scheme)
    }

    pub fn username(self) -> &'a str {
        // None stands where the address has no host, nor the slashes before it.
        self.between((self.scheme + 2).min(self.username), self.username)
    }

    pub fn password(self) -> &'a str {
        let between = self.between(self.username, self.host);
        between.trim_start_matches(':').trim_end_matches('@')
    }

    /// The host with its port.
    pub fn host(self) -> &'a str {
        &self.text[self.host as usize..]
    }

    pub fn host_name(self) -> &'a str {
        self.between(self.host, self.host_end)
    }

    pub fn port(self) -> &'a str {
        self.text[self.host_end as usize..].trim_start_matches(':')
    }
}

impl Url {
    /// §4.4 URL parsing: the basic URL parser, against a base if there is one.
    pub fn parse(text: &str, base: Option<&Url>) -> Option<Url> {
        Url::parse_in(text, base, Encoding::UTF_8)
    }

    /// The same of a document that was read in this encoding.
    pub fn parse_in(text: &str, base: Option<&Url>, encoding: Encoding) -> Option<Url> {
        let base = base.map(Url::record);
        let mut parser = Parser::new(text, base.as_ref());
        parser.asks_in(encoding);
        parser.ends().then(|| Url::of(&parser.url()))
    }

    /// §4.5 URL serializing.
    fn of(record: &Record) -> Url {
        let mut href = format!("{}:", record.scheme);
        let scheme = href.len();
        let [mut username, mut host, mut host_end] = [scheme; 3];
        if let Some(of) = &record.host {
            href.push_str("//");
            href.push_str(&record.username);
            username = href.len();
            if !record.password.is_empty() {
                href.push(':');
                href.push_str(&record.password);
            }
            if record.has_credentials() {
                href.push('@');
            }
            host = href.len();
            href.push_str(&of.to_string());
            host_end = href.len();
            if let Some(port) = record.port {
                href.push_str(&format!(":{port}"));
            }
        }
        let front = href.len();
        let mut path = front;
        match &record.path {
            Path::Opaque(path) => href.push_str(path),
            Path::List(list) => {
                if record.host.is_none() && list.len() > 1 && list[0].is_empty() {
                    href.push_str("/.");
                    path = href.len();
                }
                for segment in list {
                    href.push('/');
                    href.push_str(segment);
                }
            }
        }
        let query = href.len();
        if let Some(part) = &record.query {
            href.push('?');
            href.push_str(part);
        }
        let fragment = href.len();
        if let Some(part) = &record.fragment {
            href.push('#');
            href.push_str(part);
        }
        let place = |place: usize| u32::try_from(place).expect("an address of less than 4 GB");
        Url {
            scheme: place(scheme),
            username: place(username),
            host: place(host),
            host_end: place(host_end),
            front: place(front),
            path: place(path),
            query: place(query),
            fragment: place(fragment),
            is_opaque: matches!(record.path, Path::Opaque(_)),
            href,
        }
    }

    fn record(&self) -> Record {
        let front = self.front();
        let path = self.path();
        Record {
            scheme: self.scheme().to_owned(),
            username: front.username().to_owned(),
            password: front.password().to_owned(),
            host: self.host(),
            port: front.port().parse().ok(),
            path: match path.strip_prefix('/') {
                _ if self.is_opaque => Path::Opaque(path.to_owned()),
                None => Path::default(),
                Some(path) => Path::List(path.split('/').map(str::to_owned).collect()),
            },
            query: self.query().map(str::to_owned),
            fragment: self.fragment().map(str::to_owned),
        }
    }

    fn between(&self, from: u32, to: u32) -> &str {
        &self.href[from as usize..to as usize]
    }

    /// The address as a text.
    pub fn as_str(&self) -> &str {
        &self.href
    }

    /// The address with the fragment excluded, as a text.
    pub fn without_fragment(&self) -> &str {
        self.between(0, self.fragment)
    }

    pub fn front(&self) -> Front<'_> {
        Front {
            text: self.between(0, self.front),
            scheme: self.scheme,
            username: self.username,
            host: self.host,
            host_end: self.host_end,
        }
    }

    /// The address that has this before its path.
    pub fn of_parts(
        front: Front<'_>,
        path: &str,
        is_opaque: bool,
        query: Option<&str>,
        fragment: Option<&str>,
    ) -> Url {
        let is_dotted =
            !is_opaque && front.text.len() == front.scheme as usize && path.starts_with("//");
        let mut href = [front.text, if is_dotted { "/." } else { "" }].concat();
        let mut place = |mark: &str, part: Option<&str>| {
            let at = href.len() as u32;
            if let Some(part) = part {
                href.push_str(mark);
                href.push_str(part);
            }
            at
        };
        let (path, query) = (place("", Some(path)), place("?", query));
        let fragment = place("#", fragment);
        Url {
            scheme: front.scheme,
            username: front.username,
            host: front.host,
            host_end: front.host_end,
            front: front.text.len() as u32,
            path,
            query,
            fragment,
            is_opaque,
            href,
        }
    }

    pub fn scheme(&self) -> &str {
        self.between(0, self.scheme).trim_end_matches(':')
    }

    pub fn username(&self) -> &str {
        self.front().username()
    }

    pub fn password(&self) -> &str {
        self.front().password()
    }

    /// The host as a text, or none where the address has none.
    pub fn host_str(&self) -> Option<&str> {
        (self.front > self.scheme).then(|| self.front().host_name())
    }

    pub fn host(&self) -> Option<Host> {
        self.host_str()
            .map(|text| Host::of_serialized(text, self.is_special()))
    }

    /// None where it is the scheme's default.
    pub fn port(&self) -> Option<u16> {
        self.front().port().parse().ok()
    }

    /// The port, or the scheme's default one.
    pub fn port_or_default(&self) -> Option<u16> {
        self.port().or_else(|| default_port(self.scheme()))
    }

    /// The URL path serializer.
    pub fn path(&self) -> &str {
        self.between(self.path, self.query)
    }

    /// The path and the query: RFC 9110 §7.1 Determining the Target Resource's "origin-form".
    pub fn target(&self) -> &str {
        self.between(self.path, self.fragment)
    }

    pub fn has_opaque_path(&self) -> bool {
        self.is_opaque
    }

    pub fn query(&self) -> Option<&str> {
        self.between(self.query, self.fragment).strip_prefix('?')
    }

    pub fn fragment(&self) -> Option<&str> {
        self.href[self.fragment as usize..].strip_prefix('#')
    }

    pub fn is_special(&self) -> bool {
        is_special(self.scheme())
    }

    /// §4.7 Origin. A blob URL's entry is not looked for.
    pub fn origin(&self) -> Origin {
        match self.scheme() {
            scheme @ ("ftp" | "http" | "https" | "ws" | "wss") => Origin::Tuple {
                scheme: scheme.to_owned(),
                host: self.front().host_name().to_owned(),
                port: self.port(),
            },
            "file" => Origin::File,
            // The standard asks for a path that is an http, an https or a file URL. Chrome 159 takes every origin that is a tuple.
            "blob" => match Url::parse(self.path(), None) {
                Some(inner) if inner.scheme() != "blob" => inner.origin(),
                _ => Origin::Opaque,
            },
            _ => Origin::Opaque,
        }
    }
}

/// §6.1 URL class: the setters, each of which may leave the address as it is.
impl Url {
    fn change(&mut self, change: impl FnOnce(&mut Record)) {
        let mut record = self.record();
        change(&mut record);
        *self = Url::of(&record);
    }

    /// The standard keeps the scheme where one of the two is special and the other is not. Chrome 159 reads the address anew with a
    /// special one in the place of another.
    pub fn set_protocol(&mut self, value: &str) {
        let scheme = value
            .split(':')
            .next()
            .unwrap_or(value)
            .to_ascii_lowercase();
        if is_special(&scheme) && !self.is_special() {
            let new = [&scheme, &self.href[self.scheme as usize - 1..]].concat();
            if let Some(new) = Url::parse(&new, None) {
                *self = new;
            }
            return;
        }
        self.change(|url| url.set_protocol(value));
    }

    pub fn set_username(&mut self, value: &str) {
        self.change(|url| url.set_username(value));
    }

    pub fn set_password(&mut self, value: &str) {
        self.change(|url| url.set_password(value));
    }

    pub fn set_host(&mut self, value: &str) {
        self.change(|url| url.set_host(value));
    }

    pub fn set_hostname(&mut self, value: &str) {
        self.change(|url| url.set_hostname(value));
    }

    pub fn set_port(&mut self, value: &str) {
        self.change(|url| url.set_port(value));
    }

    pub fn set_pathname(&mut self, value: &str) {
        self.change(|url| url.set_pathname(value));
    }

    pub fn set_search(&mut self, value: &str) {
        self.change(|url| url.set_search(value));
    }

    pub fn set_hash(&mut self, value: &str) {
        self.change(|url| url.set_hash(value));
    }
}

impl Url {
    /// The address with a fragment that was serialized, or none.
    pub fn set_fragment(&mut self, fragment: Option<&str>) {
        self.href.truncate(self.fragment as usize);
        if let Some(fragment) = fragment {
            self.href.push('#');
            self.href.push_str(fragment);
        }
    }
}

/// Two addresses are the same where their texts are: URL §4.6 URL equivalence.
impl PartialEq for Url {
    fn eq(&self, other: &Url) -> bool {
        self.href == other.href
    }
}

impl Eq for Url {}

impl Hash for Url {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.href.hash(state);
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.href)
    }
}

impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Url({:?})", self.href)
    }
}

/// What the addresses of a document or of a sheet are relative to, and the encoding in which they write a query.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Base {
    pub url: Url,
    pub encoding: Encoding,
}

impl Base {
    /// An address in UTF-8 as the base, with an encoding for what is relative to it.
    pub fn of(address: &str, encoding: Encoding) -> Option<Base> {
        let url = Url::parse(address, None)?;
        Some(Base { url, encoding })
    }

    /// HTML §2.4.2 "encoding-parse a URL".
    pub fn parse(&self, text: &str) -> Option<Url> {
        Url::parse_in(text, Some(&self.url), self.encoding)
    }
}

#[cfg(test)]
mod tests;
