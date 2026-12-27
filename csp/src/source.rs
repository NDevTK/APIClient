//! Content Security Policy Level 3 §2.3.1 "Source Lists" and §6.7.2 "URL Matching".

use url::{Host, Url, default_port, percent};

/// A source expression.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Source {
    /// `*` alone.
    Any,
    Scheme(String),
    Host(HostSource),
    Keyword(Keyword),
    Nonce(String),
    /// With the digest in base64, whichever of its two alphabets it was written in.
    Hash(Algorithm, String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HostSource {
    scheme: Option<String>,
    /// In small letters; `*` for any, and with `*.` in front for those below it.
    host: String,
    port: Option<Port>,
    path: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Port {
    Any,
    Is(u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Algorithm {
    Sha256,
    Sha384,
    Sha512,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keyword {
    Own,
    UnsafeInline,
    UnsafeEval,
    StrictDynamic,
    UnsafeHashes,
    ReportSample,
    WasmUnsafeEval,
    TrustedTypesEval,
}

const KEYWORDS: [(&str, Keyword); 8] = [
    ("'self'", Keyword::Own),
    ("'unsafe-inline'", Keyword::UnsafeInline),
    ("'unsafe-eval'", Keyword::UnsafeEval),
    ("'strict-dynamic'", Keyword::StrictDynamic),
    ("'unsafe-hashes'", Keyword::UnsafeHashes),
    ("'report-sample'", Keyword::ReportSample),
    ("'wasm-unsafe-eval'", Keyword::WasmUnsafeEval),
    ("'trusted-types-eval'", Keyword::TrustedTypesEval),
];

/// The words of a directive's value that are source expressions. 'none' is not among them: alone it leaves the list empty, and beside others
/// it says nothing.
pub fn sources(value: &[String]) -> Vec<Source> {
    value.iter().filter_map(|word| source(word)).collect()
}

fn source(word: &str) -> Option<Source> {
    if word == "*" {
        return Some(Source::Any);
    }
    if let Some(quoted) = word.strip_prefix('\'') {
        let mut known = KEYWORDS.iter();
        if let Some((_, keyword)) = known.find(|(of, _)| of.eq_ignore_ascii_case(word)) {
            return Some(Source::Keyword(*keyword));
        }
        let quoted = quoted.strip_suffix('\'')?;
        return match quoted.split_at_checked(6) {
            Some((kind, nonce)) if kind.eq_ignore_ascii_case("nonce-") => {
                is_base64(nonce).then(|| Source::Nonce(nonce.to_owned()))
            }
            _ => hash(quoted),
        };
    }
    match word.strip_suffix(':').filter(|of| is_scheme(of)) {
        Some(scheme) => Some(Source::Scheme(scheme.to_ascii_lowercase())),
        None => host(word).map(Source::Host),
    }
}

/// A digest as Subresource Integrity §3.3.3 "Parse metadata" has it, or none for what is no such.
pub fn integrity(word: &str) -> Option<Source> {
    hash(word.split('?').next().expect("a first part"))
}

fn hash(quoted: &str) -> Option<Source> {
    let (name, digest) = quoted.split_once('-')?;
    let algorithm = match &name.to_ascii_lowercase()[..] {
        "sha256" => Algorithm::Sha256,
        "sha384" => Algorithm::Sha384,
        "sha512" => Algorithm::Sha512,
        _ => return None,
    };
    let digest = is_base64(digest).then(|| digest.replace('-', "+").replace('_', "/"));
    Some(Source::Hash(algorithm, digest?))
}

/// The grammar of `base64-value`.
fn is_base64(text: &str) -> bool {
    let whole = text.trim_end_matches('=');
    let is_one = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'-' | b'_');
    !whole.is_empty() && text.len() - whole.len() <= 2 && whole.bytes().all(is_one)
}

fn is_scheme(text: &str) -> bool {
    let is_part = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.');
    text.starts_with(|c: char| c.is_ascii_alphabetic()) && text.bytes().all(is_part)
}

fn host(word: &str) -> Option<HostSource> {
    let (scheme, rest) = match word.split_once("://") {
        Some((scheme, rest)) => (Some(scheme), rest),
        None => (None, word),
    };
    if !scheme.is_none_or(is_scheme) {
        return None;
    }
    let (front, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (name, port) = match front.split_once(':') {
        None => (front, None),
        Some((name, "*")) => (name, Some(Port::Any)),
        Some((name, port)) => {
            let is_number = port.bytes().all(|b| b.is_ascii_digit());
            let port = port.parse().ok().filter(|_| is_number)?;
            (name, Some(Port::Is(port)))
        }
    };
    let below = name.strip_prefix("*.").unwrap_or(name);
    let is_label = |label: &str| {
        let is_part = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
        !label.is_empty() && label.bytes().all(is_part)
    };
    let whole = below.strip_suffix('.').unwrap_or(below);
    if name != "*" && !whole.split('.').all(is_label) {
        return None;
    }
    // Chrome drops what stands behind a path, where the grammar has no such source.
    let path = path.split(['?', '#']).next().expect("a first part");
    Some(HostSource {
        scheme: scheme.map(str::to_ascii_lowercase),
        host: name.to_ascii_lowercase(),
        port,
        path: path.to_owned(),
    })
}

/// §6.7.2.7 "Does url match source list in origin with redirect count?".
pub fn matches(list: &[Source], url: &Url, own: Option<&Url>, redirects: u32) -> bool {
    let is_one = |source: &Source| match source {
        Source::Any => {
            let is_network = matches!(url.scheme(), "http" | "https" | "ws" | "wss");
            is_network || own.is_some_and(|own| own.scheme() == url.scheme())
        }
        Source::Scheme(scheme) => is_scheme_of(scheme, url.scheme()),
        Source::Host(of) => of.matches(url, own, redirects),
        Source::Keyword(Keyword::Own) => own.is_some_and(|own| is_own(url, own)),
        Source::Keyword(_) | Source::Nonce(_) | Source::Hash(..) => false,
    };
    list.iter().any(is_one)
}

/// §6.7.2.9 "scheme-part matching".
fn is_scheme_of(a: &str, b: &str) -> bool {
    a == b
        || match a {
            "http" => b == "https",
            "ws" => matches!(b, "wss" | "http" | "https"),
            "wss" => b == "https",
            _ => false,
        }
}

/// §6.7.2.8 "Does url match expression in origin with redirect count?", of the keyword 'self'.
fn is_own(url: &Url, own: &Url) -> bool {
    if url.scheme() == "blob" {
        return false;
    }
    if own.origin().is_same(&url.origin()) {
        return true;
    }
    own.host_str().is_some()
        && own.host_str() == url.host_str()
        && own.port() == url.port()
        && match url.scheme() {
            "https" | "wss" => true,
            "http" | "ws" => own.scheme() == "http",
            _ => false,
        }
}

impl HostSource {
    fn matches(&self, url: &Url, own: Option<&Url>, redirects: u32) -> bool {
        let is_scheme = match (&self.scheme, own) {
            (Some(stated), _) => is_scheme_of(stated, url.scheme()),
            (None, Some(own)) => is_scheme_of(own.scheme(), url.scheme()),
            (None, None) => false,
        };
        is_scheme
            && self.has_host(url)
            && self.has_port(url)
            && (redirects > 0 || is_path_of(&self.path, url.path()))
    }

    /// §6.7.2.10 "host-part matching".
    fn has_host(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        if self.host == "*" {
            return true;
        }
        match self.host.strip_prefix('*') {
            Some(below) => matches!(url.host(), Some(Host::Domain(_))) && host.ends_with(below),
            None => self.host == host,
        }
    }

    /// §6.7.2.11 "port-part matching".
    fn has_port(&self, url: &Url) -> bool {
        let port = url.port_or_default();
        match self.port {
            Some(Port::Any) => true,
            Some(Port::Is(stated)) => Some(stated) == port,
            None => port == default_port(url.scheme()),
        }
    }
}

/// §6.7.2.12 "path-part matching".
fn is_path_of(a: &str, b: &str) -> bool {
    if a.is_empty() || a == "/" && b.is_empty() {
        return true;
    }
    let decoded = |piece: &str| percent::decode(piece.as_bytes(), false);
    let mut pieces: Vec<&str> = a.split('/').collect();
    let others: Vec<&str> = b.split('/').collect();
    let is_exact = !a.ends_with('/');
    if pieces.len() > others.len() || is_exact && pieces.len() != others.len() {
        return false;
    }
    if !is_exact {
        pieces.pop();
    }
    let mut pairs = pieces.iter().zip(&others);
    pairs.all(|(a, b)| decoded(a) == decoded(b))
}
