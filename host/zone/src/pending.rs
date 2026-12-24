//! What the engine says it is owed: one line of `qjs_pending` (solver/engine.h's engine_pending_fetches, split
//! as engine_pending_split splits it) and the content `qjs_request` answers for it. The engine is untrusted, so
//! every field is checked against its vocabulary and a line outside the grammar is refused, never believed.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::egress_policy::{Body, Bytes, Driven, Pinned, Reach};

/// The eighteen fields of one line, in the engine's order. `line` is the line verbatim, which `qjs_decline`
/// answers and whose identity fields `qjs_provide` hands back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingLine {
    pub line: String,
    pub method: String,
    /// Fetch §2.2.5 Requests' destination, the empty string included.
    pub destination: String,
    pub parser_inserted: bool,
    pub provenance: Reach,
    pub pinned: Pinned,
    pub driven: Driven,
    /// Fetch §2.2.5's credentials mode: `omit`, `same-origin` or `include`.
    pub credentials: String,
    pub mode: String,
    pub referrer_policy: String,
    /// `no-referrer` or a URL.
    pub referrer: String,
    pub headers_key: String,
    pub body_key: String,
    /// The request's occurrence word: two outstanding requests of one path with the other fields equal are two
    /// requests, told apart by it (solver/pending_index.h's PendRequestKey).
    pub occurrence: String,
    pub address: Bytes,
    /// Fetch §2.2.5 Requests' keepalive, true when any request the line folds has it: the send may outlive its
    /// asking documents (Fetch §2.4 Fetch groups).
    pub keepalive: bool,
    /// The asking flow's reply clock at the ask (solver/engine.h's engine_loop_clock), the earliest of the folded.
    pub asked: u64,
    /// The asking documents, by world name.
    pub askers: Vec<String>,
    pub url: String,
}

/// Fetch §2.2.5 Requests' destinations, the empty string included.
pub const DESTINATIONS: [&str; 23] = [
    "",
    "audio",
    "audioworklet",
    "document",
    "embed",
    "font",
    "frame",
    "iframe",
    "image",
    "json",
    "manifest",
    "object",
    "paintworklet",
    "report",
    "script",
    "serviceworker",
    "sharedworker",
    "style",
    "text",
    "track",
    "video",
    "worker",
    "xslt",
];

const MODES: [&str; 6] = [
    "same-origin",
    "no-cors",
    "cors",
    "navigate",
    "websocket",
    "webtransport",
];
const CREDENTIALS: [&str; 3] = ["omit", "same-origin", "include"];
/// Referrer Policy §3 Referrer Policies, the empty string included.
pub(crate) const REFERRER_POLICIES: [&str; 9] = [
    "",
    "no-referrer",
    "no-referrer-when-downgrade",
    "same-origin",
    "origin",
    "strict-origin",
    "origin-when-cross-origin",
    "strict-origin-when-cross-origin",
    "unsafe-url",
];

/// RFC 9110 §5.6.2 Tokens.
pub fn is_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// solver/pending_index.h's occurrence word: "0", or a decimal numeral with no leading zero below 2^31.
fn occurrence_word(w: &str) -> bool {
    !w.is_empty()
        && w.bytes().all(|b| b.is_ascii_digit())
        && (w == "0" || !w.starts_with('0'))
        && w.parse::<i32>().is_ok()
}

/// A reply clock as the engine states one (solver/engine.h's engine_notice_clock): a decimal count with no leading zero.
pub fn clock_of(w: &str) -> Option<u64> {
    (w == "0" || (!w.starts_with('0') && w.bytes().all(|b| b.is_ascii_digit())))
        .then(|| w.parse().ok())
        .flatten()
}

fn digest_word(w: &str) -> bool {
    w == "-"
        || (w.len() == 64
            && w.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

impl PendingLine {
    /// One line without its newline, or the clause that refuses it.
    pub fn parse(line: &str) -> Result<PendingLine, String> {
        let f: Vec<&str> = line.splitn(18, '\t').collect();
        if f.len() != 18 {
            return Err(format!(
                "a pending line carries {} fields where the grammar has 18",
                f.len()
            ));
        }
        let bad = |what: &str, v: &str| Err(format!("a pending line's {what} is `{v}`"));
        if !is_token(f[0]) {
            return bad("method", f[0]);
        }
        if !DESTINATIONS.contains(&f[1]) {
            return bad("destination", f[1]);
        }
        let parser_inserted = match f[2] {
            "parser" => true,
            "script" => false,
            v => return bad("initiator", v),
        };
        let provenance = match f[3] {
            "observed" => Reach::Observed,
            "derived" => Reach::Derived,
            "forced" => Reach::Forced,
            v => return bad("provenance", v),
        };
        if provenance == Reach::Observed && !parser_inserted {
            return Err(
                "a pending line states `observed` for a request no parser inserted".to_owned(),
            );
        }
        let pinned = match f[4] {
            "pinned" => Pinned::Pinned,
            "unpinned" => Pinned::Unpinned,
            v => return bad("witness mark", v),
        };
        let driven = match f[5] {
            "driven" => Driven::Driven,
            "undriven" => Driven::Undriven,
            v => return bad("drive mark", v),
        };
        if !CREDENTIALS.contains(&f[6]) {
            return bad("credentials mode", f[6]);
        }
        if !MODES.contains(&f[7]) {
            return bad("mode", f[7]);
        }
        if !REFERRER_POLICIES.contains(&f[8]) {
            return bad("referrer policy", f[8]);
        }
        if f[9].is_empty() {
            return bad("referrer", f[9]);
        }
        if !digest_word(f[10]) || !digest_word(f[11]) {
            return Err(
                "a pending line's header list or body digest is not a digest word".to_owned(),
            );
        }
        if !occurrence_word(f[12]) {
            return bad("occurrence", f[12]);
        }
        let address = match f[13] {
            "concrete" => Bytes::Concrete,
            "example" => Bytes::Example,
            v => return bad("address class", v),
        };
        let keepalive = match f[14] {
            "keepalive" => true,
            "-" => false,
            v => return bad("keepalive", v),
        };
        let Some(asked) = clock_of(f[15]) else {
            return bad("asking clock", f[15]);
        };
        let askers: Vec<String> = f[16].split(',').map(str::to_owned).collect();
        if askers.iter().any(String::is_empty) {
            return bad("asking documents", f[16]);
        }
        Ok(PendingLine {
            line: line.to_owned(),
            method: f[0].to_owned(),
            destination: f[1].to_owned(),
            parser_inserted,
            provenance,
            pinned,
            driven,
            credentials: f[6].to_owned(),
            mode: f[7].to_owned(),
            referrer_policy: f[8].to_owned(),
            referrer: f[9].to_owned(),
            headers_key: f[10].to_owned(),
            body_key: f[11].to_owned(),
            occurrence: f[12].to_owned(),
            address,
            keepalive,
            asked,
            askers,
            url: f[17].to_owned(),
        })
    }

    /// Whether the line names content `qjs_request` answers.
    pub fn has_content(&self) -> bool {
        self.headers_key != "-" || self.body_key != "-"
    }
}

/// The page's header list and body for one line (Fetch §2.2.5 Requests), as `qjs_request` states them: each
/// header with the class of its value's bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub headers: Vec<(Vec<u8>, Vec<u8>, Bytes)>,
    pub body: Option<Vec<u8>>,
    pub body_class: Body,
    /// Fetch §2.2.5's integrity metadata, empty for none.
    pub integrity: String,
}

impl Content {
    pub const NONE: Content = Content {
        headers: Vec::new(),
        body: None,
        body_class: Body::None,
        integrity: String::new(),
    };

    /// `qjs_request`'s JSON for `line`, checked against the line's digest words.
    pub fn parse(json: &str, line: &PendingLine) -> Result<Content, String> {
        let v: serde_json::Value = serde_json::from_str(json)
            .map_err(|e| format!("a request's content is not JSON: {e}"))?;
        let mut c = Content::of_record(&v)?;
        let Some(integrity) = v.get("integrity").and_then(|i| i.as_str()) else {
            return Err("a request's content states no integrity metadata".to_owned());
        };
        integrity.clone_into(&mut c.integrity);
        if (c.headers.is_empty() && c.integrity.is_empty()) != (line.headers_key == "-") {
            return Err("a request's content contradicts its header list digest".to_owned());
        }
        if c.body.is_none() != (line.body_key == "-") {
            return Err("a request's content contradicts its body digest".to_owned());
        }
        Ok(c)
    }

    /// The `headers`, `body` and `bodyClass` members of a record that states a request's content: a
    /// `qjs_request` answer, or an `xhr.send` record (xml_http_request.c's xhr_request_op).
    pub fn of_record(v: &serde_json::Value) -> Result<Content, String> {
        let bad = |why: &str| Err(format!("a request's content {why}"));
        let Some(list) = v.get("headers").and_then(|h| h.as_array()) else {
            return bad("holds no header list");
        };
        let mut headers = Vec::with_capacity(list.len());
        for h in list {
            let Some([n, val, class]) = h.as_array().map(Vec::as_slice) else {
                return bad("holds a header that is not [name, value, class]");
            };
            let (Some(n), Some(val), Some(class)) = (n.as_str(), val.as_str(), class.as_str())
            else {
                return bad("holds a header whose parts are not strings");
            };
            let class = match class {
                "concrete" => Bytes::Concrete,
                "example" => Bytes::Example,
                "unknown" => Bytes::Unknown,
                _ => {
                    return bad("holds a header value class outside concrete, example and unknown");
                }
            };
            // A header crosses as text; its bytes are the isomorphic encoding (Fetch §2.2.2 Headers).
            let iso = |s: &str| -> Option<Vec<u8>> {
                s.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect()
            };
            let (Some(n), Some(val)) = (iso(n), iso(val)) else {
                return bad("holds a header outside the isomorphic range");
            };
            headers.push((n, val, class));
        }
        let body_class = match v.get("bodyClass").and_then(|c| c.as_str()) {
            Some("none") => Body::None,
            Some("concrete") => Body::Concrete,
            Some("example") => Body::Example,
            Some("unknown") => Body::Unknown,
            _ => return bad("names no body class"),
        };
        let body = match v.get("body") {
            Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(b)) => Some(
                STANDARD
                    .decode(b)
                    .map_err(|e| format!("a request's body is not base64: {e}"))?,
            ),
            _ => return bad("holds a body that is neither null nor base64 text"),
        };
        if body.is_none() != (body_class == Body::None) {
            return bad("contradicts its body class");
        }
        Ok(Content {
            headers,
            body,
            body_class,
            integrity: String::new(),
        })
    }
}

/// Fetch §2.2.2 Headers: whether (name, value) is a forbidden request-header, which only the user agent sets.
pub fn forbidden_request_header(name: &[u8], value: &[u8]) -> bool {
    const NAMES: [&str; 21] = [
        "accept-charset",
        "accept-encoding",
        "access-control-request-headers",
        "access-control-request-method",
        "connection",
        "content-length",
        "cookie",
        "cookie2",
        "date",
        "dnt",
        "expect",
        "host",
        "keep-alive",
        "origin",
        "referer",
        "set-cookie",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "via",
    ];
    let lower = name.to_ascii_lowercase();
    if NAMES.iter().any(|n| n.as_bytes() == lower.as_slice())
        || lower.starts_with(b"proxy-")
        || lower.starts_with(b"sec-")
    {
        return true;
    }
    if matches!(
        lower.as_slice(),
        b"x-http-method" | b"x-http-method-override" | b"x-method-override"
    ) {
        // Fetch §2.2.1 Methods: a forbidden method is CONNECT, TRACE or TRACK, byte-case-insensitively.
        return value.split(|&b| b == b',').any(|m| {
            let m = m.trim_ascii();
            [b"CONNECT".as_slice(), b"TRACE", b"TRACK"]
                .iter()
                .any(|f| m.eq_ignore_ascii_case(f))
        });
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "GET\tscript\tparser\tobserved\tunpinned\tundriven\tsame-origin\tno-cors\t\
                        strict-origin-when-cross-origin\thttps://a.test/\t-\t-\t0\tconcrete\t-\t250\td1\thttps://a.test/x.js";

    #[test]
    fn a_line_and_its_refusals() {
        let p = PendingLine::parse(LINE).unwrap();
        assert_eq!(p.url, "https://a.test/x.js");
        assert_eq!(p.askers, ["d1"]);
        assert!(!p.keepalive);
        assert!(
            PendingLine::parse(&LINE.replace("\t-\t250", "\tkeepalive\t250"))
                .unwrap()
                .keepalive
        );
        assert!(PendingLine::parse(&LINE.replace("\t-\t250", "\tyes\t250")).is_err());
        assert!(!p.has_content());
        assert!(PendingLine::parse(&LINE.replace("parser", "script")).is_err());
        assert!(PendingLine::parse(&LINE.replace("no-cors", "nope")).is_err());
        assert!(PendingLine::parse("GET\tscript").is_err());
        assert_eq!(p.occurrence, "0");
        assert!(PendingLine::parse(&LINE.replace("\t0\t", "\t01\t")).is_err());
    }

    #[test]
    fn content() {
        let mut p = PendingLine::parse(LINE).unwrap();
        p.headers_key = "a".repeat(64);
        let c = Content::parse(
            r#"{"headers":[["X-A","1","concrete"]],"body":null,"bodyClass":"none","integrity":""}"#,
            &p,
        )
        .unwrap();
        assert_eq!(
            c.headers,
            [(b"X-A".to_vec(), b"1".to_vec(), Bytes::Concrete)]
        );
        assert!(
            Content::parse(
                r#"{"headers":[],"body":null,"bodyClass":"none","integrity":""}"#,
                &p
            )
            .is_err()
        );
        assert!(forbidden_request_header(b"Sec-Fetch-Site", b"x"));
        assert!(forbidden_request_header(
            b"X-HTTP-Method-Override",
            b"get, trace"
        ));
        assert!(!forbidden_request_header(b"X-A", b"1"));
    }
}
