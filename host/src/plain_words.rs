//! What the solver panel calls the engine's terms: the one table a person's words come from, so a word means one thing on
//! every tab. The renderer's own name of a source stands wherever this table does not know it.

use std::collections::HashSet;

use apiclient_view::surface::{InputClass, Provenance, RequestPart};
use apiclient_view::unknown::{CHOSEN, How, PARAMETER, STATUS, Span, Stands, TYPED, Unknown, Why};

/// How the solver came to know a record.
pub fn provenance(p: Provenance) -> &'static str {
    match p {
        Provenance::Observed => {
            "the page's code comes to it with nothing forced, which is no word that it was sent"
        }
        Provenance::Derived => "computed by running the page's code",
        Provenance::Forced => "computed on a path this visit's checks turned away from",
    }
}

/// What an attacker source's value has to be for the path that reaches a record.
pub fn input(c: InputClass) -> &'static str {
    match c {
        InputClass::Any => "any value",
        InputClass::Type => "any value of one type",
        InputClass::Domain => "a value that passes the page's checks",
        InputClass::Exact => "one exact value",
    }
}

/// What no run asked the server, for a finding whose attack opens another address than the page's: the parts of the address that
/// differ. None where none does.
pub fn not_asked(differ: &[RequestPart]) -> Option<String> {
    let names = differ.iter().filter_map(|part| match part {
        RequestPart::Path => Some("path"),
        RequestPart::Query => Some("query"),
        RequestPart::Site => None,
    });
    let names: Vec<&str> = names.collect();
    let address = (!names.is_empty()).then(|| {
        format!(
            "whether the server sends this page at the address the proof opens, which has another {}",
            names.join(" and ")
        )
    });
    // Residual. Not covered: "Open it" asks the server just this, and where the same bytes come the page keeps its solver, whose row says it still. The next
    // diff builds: such a visit takes the statement from the rows of that page. Absence shows as: a finding that was opened and whose dialog came up,
    // and that says all the same that the server was not asked.
    let site = differ.contains(&RequestPart::Site).then(|| {
        "whether the server sends this page to who comes from another site, whose request has no SameSite=Strict cookies, as that of this visit had, \
         or says so in Sec-Fetch-Site, by which the answer varies"
            .to_owned()
    });
    let all: Vec<String> = address.into_iter().chain(site).collect();
    (!all.is_empty()).then(|| all.join("; and "))
}

/// Why the egress decision sent no request that `signal` read `value` (zone/src/egress_policy.rs's registry).
pub fn refusal(signal: &str, value: &str) -> String {
    match (signal, value) {
        ("method", "OPTIONS") => "it has to be asked for first, with an OPTIONS request".to_owned(),
        ("method", m) => format!("a {m} may change something there"),
        ("provenance" | "doc-reach", "forced") => {
            "this visit's own page would not send it".to_owned()
        }
        ("provenance" | "doc-reach", "derived") => {
            "what the solver learned from a reply leads to it".to_owned()
        }
        ("destination", "program") => "it asks for code to run".to_owned(),
        ("destination", "subresource") => "it asks for a part of a page".to_owned(),
        ("destination", _) => "it asks for data".to_owned(),
        ("actor", "drive") => "the solver ran the code that sends it, not the page".to_owned(),
        ("actor", _) => "the solver composed it, not the page".to_owned(),
        ("cookies", "yes") => "it would spend your session".to_owned(),
        ("header-authority", _) => "a header may carry a key".to_owned(),
        ("url-authority", "present") => "its address carries a key".to_owned(),
        ("url-authority", _) => "its address may carry a key".to_owned(),
        ("lineage", _) => "it may be built from a reply only you can read".to_owned(),
        ("witness", _) => "it rests on a value the solver chose".to_owned(),
        ("bytes", "unknown") => "a part of it has no known value".to_owned(),
        ("bytes", _) => "it holds an example value".to_owned(),
        ("reaches", _) => "it goes to someone else's server".to_owned(),
        _ => format!("no permission names {signal} {value}"),
    }
}

/// What the name of the arguments of a function that nothing was seen to call has before the function and its place.
const ARGUMENTS: &str = "arguments of ";

/// The same, of the arguments and all that is around a function which nobody made.
const SCOPE: &str = "scope of ";

/// The function without its place.
fn called(function: &str) -> &str {
    function.split(" at ").next().unwrap_or(function)
}

/// The method and the address of the request that a source of this name is the reply to.
fn replied(name: &str) -> Option<(&str, &str)> {
    let (_, request) = name.strip_prefix("reply ")?.split_once(" to ")?;
    request.split_once(' ')
}

/// Which part of a notification that its service worker hears of this is.
fn shown(name: &str) -> Option<&str> {
    let (_, part) = name.strip_prefix("shown ")?.split_once(' ')?;
    Some(part)
}

/// What the renderer's name of a source is, a reply's address shown without `origin` where it is the record's own.
pub fn source(name: &str, origin: &str) -> String {
    if let Some(reply) = name.strip_prefix(STATUS) {
        return format!("the status of {}", source(reply, origin));
    }
    if let Some((method, address)) = replied(name) {
        let own = address.strip_prefix(origin).filter(|r| r.starts_with('/'));
        let address = own.unwrap_or(address);
        return match method {
            "GET" => format!("the reply of {address}"),
            _ => format!("the reply of {method} {address}"),
        };
    }
    if let Some(number) = name.strip_prefix("message ") {
        return match number.ends_with(" origin") {
            true => "the site that posts a message",
            false => "a message another site posts",
        }
        .to_owned();
    }
    if let Some(asked) = name.strip_prefix("request ") {
        return match asked.ends_with(" query") {
            true => "the query of a request that the site's service worker hears",
            false => "the path of a request that the site's service worker hears",
        }
        .to_owned();
    }
    if name.starts_with("posted ") {
        return "a message that the site posts to its service worker".to_owned();
    }
    if name.starts_with("pushed ") {
        return "what the site's server pushes to its service worker".to_owned();
    }
    if let Some(part) = shown(name) {
        return match part {
            "action" => "which button of a notification a person clicks".to_owned(),
            part => format!("the {part} of a notification of the site"),
        };
    }
    if name.ends_with(" of the push subscription") {
        return format!("the {name}");
    }
    if let Some(function) = name.strip_prefix(ARGUMENTS) {
        return format!("what `{}` is called with", called(function));
    }
    if let Some(function) = name.strip_prefix(SCOPE) {
        return format!(
            "a variable of `{}`, which no path of the page came to",
            called(function)
        );
    }
    if let Some(field) = name.strip_prefix(TYPED) {
        return format!("what a person types in {field}");
    }
    if let Some(field) = name.strip_prefix(CHOSEN) {
        return format!("what a person chooses in {field}");
    }
    let saved = ["localStorage.", "sessionStorage."];
    if let Some(key) = saved.iter().find_map(|area| name.strip_prefix(area)) {
        return format!("what the page saved in the browser as `{key}`");
    }
    if let Some(parameter) = name.strip_prefix(PARAMETER) {
        return format!("`{parameter}` in the query of the page's address");
    }
    match name {
        "location.hash" => "the text after # in the page's address",
        "location.search" => "the query of the page's address",
        "location.pathname" => "the path of the page's address",
        name if name.starts_with("location.") => "the page's address",
        "document.referrer" => "the address of the page that linked here",
        "document.cookie" => "the page's cookies",
        "window.name" => "the window's name",
        "permission to show notifications" | "answer to the question for notifications" => {
            "whether the person allows notifications"
        }
        "whether there is a push subscription" => "whether the site has a push subscription",
        _ => return format!("`{name}`"),
    }
    .to_owned()
}

/// The same in a word or two, for a list that is read at a glance.
pub fn short_source(name: &str, origin: &str) -> String {
    if let Some(reply) = name.strip_prefix(STATUS) {
        return format!("status of {}", short_source(reply, origin));
    }
    if let Some((_, address)) = replied(name) {
        let own = address.strip_prefix(origin).filter(|r| r.starts_with('/'));
        let path = own.unwrap_or(address).split('?').next();
        return format!("reply of {}", path.expect("a first part"));
    }
    if let Some(number) = name.strip_prefix("message ") {
        let is_origin = number.ends_with(" origin");
        return if is_origin {
            "message origin"
        } else {
            "message"
        }
        .to_owned();
    }
    if let Some(asked) = name.strip_prefix("request ") {
        let is_query = asked.ends_with(" query");
        return if is_query {
            "request query"
        } else {
            "request path"
        }
        .to_owned();
    }
    if name.starts_with("posted ") {
        return "message of the site".to_owned();
    }
    if name.starts_with("pushed ") {
        return "push of the site".to_owned();
    }
    if let Some(part) = shown(name) {
        return format!("notification's {part}");
    }
    if let Some(function) = name.strip_prefix(ARGUMENTS) {
        return format!("argument of `{}`", called(function));
    }
    if let Some(function) = name.strip_prefix(SCOPE) {
        return format!("variable of `{}`", called(function));
    }
    let filled = [TYPED, CHOSEN];
    if let Some(field) = filled.iter().find_map(|how| name.strip_prefix(how)) {
        return format!("field {field}");
    }
    let saved = ["localStorage.", "sessionStorage."];
    if let Some(key) = saved.iter().find_map(|area| name.strip_prefix(area)) {
        return format!("saved `{key}`");
    }
    if let Some(parameter) = name.strip_prefix(PARAMETER) {
        return format!("?{parameter}=");
    }
    match name {
        "location.hash" => "# text",
        "location.search" => "?query",
        "location.pathname" => "path",
        name if name.starts_with("location.") => "address",
        "document.referrer" => "referrer",
        "document.cookie" => "cookies",
        "window.name" => "window name",
        _ => return format!("`{name}`"),
    }
    .to_owned()
}

/// Several sources by their names, each once.
pub fn sources(names: &[String], origin: &str) -> String {
    let mut all: Vec<String> = Vec::new();
    for said in names.iter().map(|name| source(name, origin)) {
        if !all.contains(&said) {
            all.push(said);
        }
    }
    all.join(", and ")
}

/// What an attacker put into the source of this name, in a word or two and as they wrote it: a part of an address says by itself where it stands.
pub fn put_in(name: &str, text: &str, origin: &str) -> String {
    /// How much of it is read at a glance.
    const SAID: usize = 80;
    let is_long = text.chars().count() > SAID;
    let end = if is_long { "\u{2026}" } else { "" };
    let text: String = text.chars().take(SAID).collect();
    match name {
        "location.search" | "location.hash" => format!("{text}{end}"),
        _ => format!("{} {text}{end}", short_source(name, origin)),
    }
}

/// The sources of an attacker's that a value is made of, in a word or two each, with the parameter or the field of it. None where it has nothing of theirs.
pub fn attackers(of: &Unknown, origin: &str) -> Option<String> {
    let mut all: Vec<String> = Vec::new();
    for read in of.reads.iter().filter(|read| read.is_attackers) {
        let said = match (&read.source[..], &read.path[..]) {
            ("location.search", [parameter]) => format!("?{parameter}="),
            (name, []) => short_source(name, origin),
            (name, path) => format!("{} {}", short_source(name, origin), path.join(".")),
        };
        if !all.contains(&said) {
            all.push(said);
        }
    }
    (!all.is_empty()).then(|| all.join(", "))
}

/// What was read from the source of this name, at this way into it where it is JSON.
pub fn read(name: &str, path: &[String], how: How, origin: &str) -> String {
    let from = source(name, origin);
    let from = match (name, path) {
        (_, []) => from,
        ("document.cookie", [cookie]) => format!("the page's cookie `{cookie}`"),
        ("location.search", [parameter]) => source(&format!("{PARAMETER}{parameter}"), origin),
        _ => format!("{from}, field {}", path.join(".")),
    };
    match how {
        How::Same | How::Decoded => from,
        How::Made => format!("computed from {from}"),
    }
}

/// What an unknown was read from: a field of a reply, or what the page computed from it.
pub fn unknown(of: &Unknown, origin: &str) -> String {
    let each = of.reads.iter();
    let each = each.map(|of| read(&of.source, &of.path, of.how, origin));
    let mut had = HashSet::new();
    let all: Vec<String> = each.filter(|said| had.insert(said.clone())).collect();
    match all.is_empty() {
        true => "computed by the page's code".to_owned(),
        false => all.join(", and "),
    }
}

/// Why a value stands for one that is not known.
fn stands(why: &Why) -> String {
    match why {
        Why::Elsewhere(said) => format!("as in {said}"),
        Why::Asked => "the page compares it with this".to_owned(),
        Why::Page(place) => format!("the page's code has it at {place}"),
        Why::Server(None) => "it stands for an identifier that the server gives".to_owned(),
        Why::Server(Some(lists)) => {
            format!("it stands for an identifier that the server gives: {lists} lists them")
        }
        Why::Made => "made up, to be replaced".to_owned(),
    }
}

/// What is known of an object that the page's code is given whole.
pub const OPEN: &str = "an object that the caller makes; its fields are not known";
/// The same of one of which some fields are known.
pub const MORE: &str = "and more that the caller makes";

/// A name or a value of a query as a person reads it (URL §5.1 application/x-www-form-urlencoded parsing), or as it is written where that is no
/// text.
pub fn decoded(written: &str) -> String {
    let bytes = url::percent::decode(written.as_bytes(), true);
    String::from_utf8(bytes).unwrap_or_else(|_| written.to_owned())
}

/// What becomes of a parameter that the page sends only where it has one.
pub const LEFT_OUT: &str = "left out, as by the page where it has none";

/// Where a value comes from, and why that stands for it where it is not known.
pub fn from_and_why(from: String, spans: &[Span]) -> String {
    with_why(from, spans.iter().find_map(|of| of.stands.as_ref()))
}

pub fn with_why(from: String, of: Option<&Stands>) -> String {
    match of {
        Some(of) => format!("{from}; {}", stands(&of.why)),
        None => from,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::unknown::Read;

    #[test]
    fn sources_in_words() {
        for (name, words) in [
            ("location.hash", "the text after # in the page's address"),
            (
                "reply 7 to GET http://a.test/api/orders?limit=20",
                "the reply of /api/orders?limit=20",
            ),
            (
                "reply 2 to POST https://b.test/x",
                "the reply of POST https://b.test/x",
            ),
            (
                "status of reply 7 to GET http://a.test/api/me",
                "the status of the reply of /api/me",
            ),
            (
                "arguments of getUser at 3:17 of script 4",
                "what `getUser` is called with",
            ),
            (
                "scope of save at 3:17 of script 4",
                "a variable of `save`, which no path of the page came to",
            ),
            ("message 1", "a message another site posts"),
            ("message 1 origin", "the site that posts a message"),
            (
                "posted 1",
                "a message that the site posts to its service worker",
            ),
            (
                "request 1 query",
                "the query of a request that the site's service worker hears",
            ),
            (
                "pushed 1",
                "what the site's server pushes to its service worker",
            ),
            (
                "shown 1 action",
                "which button of a notification a person clicks",
            ),
            ("shown 1 data", "the data of a notification of the site"),
            (
                "address of the push subscription",
                "the address of the push subscription",
            ),
            (
                "localStorage.token",
                "what the page saved in the browser as `token`",
            ),
            ("typed in mail", "what a person types in mail"),
            ("chosen in role", "what a person chooses in role"),
            ("something.new", "`something.new`"),
        ] {
            assert_eq!(source(name, "http://a.test"), words, "{name}");
        }
        let two = ["message 1", "message 2", "location.search"].map(str::to_owned);
        assert_eq!(
            sources(&two, ""),
            "a message another site posts, and the query of the page's address"
        );
    }

    #[test]
    fn unknowns_in_words() {
        let read = |source: &str, path: &[&str], how| Read {
            source: source.to_owned(),
            is_attackers: false,
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            how,
        };
        let of = |reads| unknown(&Unknown { reads }, "http://a.test");
        let user = read(
            "reply 1 to GET http://a.test/me",
            &["user", "role"],
            How::Same,
        );
        let query = read("location.search", &[], How::Made);
        assert_eq!(of(vec![user.clone()]), "the reply of /me, field user.role");
        let cookie = read("document.cookie", &["xsrf"], How::Same);
        assert_eq!(of(vec![cookie]), "the page's cookie `xsrf`");
        assert_eq!(
            of(vec![user, query]),
            "the reply of /me, field user.role, and computed from the query of the page's address"
        );
        assert_eq!(of(Vec::new()), "computed by the page's code");
    }
}
