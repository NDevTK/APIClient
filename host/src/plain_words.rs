//! What the solver panel calls the engine's terms: the one table a person's words come from, so a word means one thing on
//! every tab. The engine's own spelling of a value stands wherever this table does not know it.

use apiclient_view::surface::{
    Assumed, Assumption, Delivery, HeaderDiffers, InputClass, Missing, Over, ParkedSearch,
    Provenance, RequestPart,
};

/// How the solver came to know a record.
pub fn provenance(p: Provenance) -> &'static str {
    match p {
        Provenance::Observed => "the page did it itself on this visit",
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

fn over(o: &[Over]) -> String {
    o.iter()
        .map(|x| match x {
            Over::State => "the app's state",
            Over::Attacker => "an attacker's input",
            Over::Driven => "the input of a function the page did not call",
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// What stopped a search's payloads, for the engine's word (solver/solve.c's search_why); a word this build does not
/// know is shown as it stands.
pub fn stopped(why: &str) -> &str {
    match why {
        "origin-not-ownable" => "the page only takes messages from a site the attacker cannot own",
        "not-clickable" => "the element takes no room on the page, so nobody can click it",
        "scheme-decided" => {
            "the page writes the start of the address, so it cannot become a script"
        }
        "scheme-not-javascript" => {
            "the page begins the address with another scheme than javascript:"
        }
        "script-no-escape" | "no-escape" => {
            "nothing the input can hold leaves the text it is put in"
        }
        "policy" => "the page's own policy refused every payload",
        "page-check" => "a check of the page turned every payload away",
        "not-reached" => "no run carried the input as far as the sink",
        "changed-on-the-way" => "the page changed every payload before the sink",
        "did-not-run" => "payloads arrived whole and none of them ran",
        word => word,
    }
}

/// How a search that has more to try stands, by whether the solver `works`.
pub fn open_search(works: bool) -> &'static str {
    if works {
        "still being tried"
    } else {
        "not finished"
    }
}

/// What stopped search `s` over `sink`, where it says: `stopped`'s words, with the characters the browser encodes named.
pub fn stopped_search(s: &ParkedSearch, sink: &str) -> Option<String> {
    let why = s.why.as_deref().filter(|_| s.missing.is_empty())?;
    if why != "source-encodes" {
        return Some(stopped(why).to_owned());
    }
    // Markup is left through its brackets; another sink's exits differ, so each encoded character is named.
    let markup = sink == "innerHTML";
    let encoded: Vec<char> = s
        .delivery
        .source_encodes
        .iter()
        .flat_map(|e| e.chars())
        .collect();
    let named: Vec<String> = encoded
        .iter()
        .filter(|c| {
            if markup {
                "<>".contains(**c)
            } else {
                **c != ' '
            }
        })
        .map(char::to_string)
        .collect();
    let list = match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => "what a payload needs".to_owned(),
    };
    Some(format!(
        "the browser encodes {list} in this source, and the page does not decode it"
    ))
}

/// How the name of a decision over the order of events begins (flow.h's FLOW_ORDER_NAME).
const ORDER: &str = "the order of events: ";

/// What a payload's run rested on that no attacker's page does (solver/attack.h's attack_missing), in a record of
/// `origin`.
pub fn missing(m: &Missing, origin: &str) -> String {
    let what = source(&m.of.name, origin);
    match m.of.kind.as_str() {
        "state" => {
            let by: Vec<String> = m
                .by
                .iter()
                .map(|w| match (w.as_str(), w.strip_prefix("page:")) {
                    (_, Some(page)) => format!(
                        "{page} stores an attacker's text there, and no run has taken it from that page to this one"
                    ),
                    ("sibling-subdomain", _) => {
                        "a page of another subdomain of the site could set it".to_owned()
                    }
                    ("plain-http", _) => {
                        "whoever controls the network and answers the site's plain HTTP could set it"
                            .to_owned()
                    }
                    (word, _) => word.to_owned(),
                })
                .collect();
            let who = if by.is_empty() {
                "no code seen puts an attacker's text there".to_owned()
            } else {
                by.join(", or ")
            };
            format!("{what} holding the payload already: {who}")
        }
        "typed" => {
            format!("the person typing the attacker's text as {what}, which only attacks themself")
        }
        "caller" => "a call of a function of the page that nothing seen calls".to_owned(),
        "peer" => "another page of the site doing by itself what the solver made it do".to_owned(),
        "address" => format!("a page nobody can open by its address, {}", m.of.name),
        "input-arm" => format!("{what}: no text that passes this test was found"),
        "absent-arm" if !m.of.name.starts_with(ORDER) => {
            format!("{what} to be other than on this visit")
        }
        "environment-arm" => format!("another browser: {what} to be other than here"),
        _ => assumption(&m.of, origin),
    }
}

/// The parts of a request's address by name, None for none.
pub fn parts(parts: &[RequestPart]) -> Option<String> {
    let names: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            RequestPart::Path => Some("path"),
            RequestPart::Query => Some("query"),
            RequestPart::Header(_) => None,
        })
        .collect();
    (!names.is_empty()).then(|| names.join(" and "))
}

/// What no run asked the server, for a finding whose attack opens another address than the page's (solver/attack.h's
/// `notAsked`), or whose request has a header the server answers by otherwise; None where this visit's request was the
/// attack's in all the server was seen to read.
pub fn not_asked(differ: &[RequestPart]) -> Option<String> {
    let headers: Vec<String> = differ
        .iter()
        .filter_map(|p| match p {
            RequestPart::Header(h) => Some(header_differs(h)),
            _ => None,
        })
        .collect();
    let address = parts(differ).map(|p| format!("which has another {p}"));
    let asked = (!headers.is_empty())
        .then(|| format!("asked for from another site, {}", headers.join(", ")));
    let how: Vec<String> = address.into_iter().chain(asked).collect();
    (!how.is_empty()).then(|| {
        format!(
            "whether the server sends this page at the address the proof opens, {}",
            how.join(", and ")
        )
    })
}

/// A header the page was asked for with and the attacker's page sends otherwise.
fn header_differs(d: &HeaderDiffers) -> String {
    if d.name == "Cookie" {
        let names = |v: &Option<String>| -> Vec<String> {
            v.iter()
                .flat_map(|v| v.split("; "))
                .map(str::to_owned)
                .collect()
        };
        let opened = names(&d.opened);
        let mut lost = names(&d.sent);
        lost.retain(|c| !opened.contains(c));
        if !lost.is_empty() {
            return format!("without the cookie {}", lost.join(", "));
        }
    }
    match &d.opened {
        Some(v) => format!("with {} {v}", d.name),
        None => format!("without {}", d.name),
    }
}

/// What one of the ways an attacker makes the page send a request takes, a line each, in a record of `origin`.
pub fn trigger(d: &Delivery, origin: &str) -> Vec<String> {
    let sources: serde_json::Value =
        serde_json::from_str(&d.sources).expect("the zone read the sources as JSON");
    let sources = sources.as_array().expect("the engine lists the sources");
    let mut takes: Vec<String> = sources
        .iter()
        .map(|s| match s["delivery"].as_str() {
            Some("cross-document-message") => "a message from the attacker's page".to_owned(),
            _ => {
                let name = s["source"].as_str().expect("a source has a name");
                format!("a value the attacker puts in {}", source(name, origin))
            }
        })
        .collect();
    takes.dedup();
    if d.victim_act {
        takes.push("an act of the person's on the page".to_owned());
    }
    takes
}

/// A state a path assumed that this visit did not have, in a record of `origin`.
pub fn assumption(a: &Assumption, origin: &str) -> String {
    if a.name.starts_with(ORDER) {
        return "replies, timers and frames come in another order than on this visit".to_owned();
    }
    let what = source(&a.name, origin);
    match a.kind.as_str() {
        "absent-arm" => format!("a check on {what} goes the other way than on this visit"),
        "environment-arm" => format!("a check on the browser, {what}, goes the other way"),
        "held-arm" => format!("{what}, which on this visit was not so"),
        "unread-arm" => format!("{what}, which this visit does not tell"),
        "request-failed" => format!("the request {what}, which was not sent, fails"),
        "request-answered" => format!("the request {what}, which was not sent, is answered"),
        kind => format!("{kind} {what}"),
    }
}

/// One decision a sighting's path took over an input another party sets, in a record of `origin`.
pub fn assumed(x: &Assumed, origin: &str) -> String {
    match x {
        Assumed::Pin {
            source: s,
            value,
            kind,
        } => format!("{} is `{value}` ({kind})", source(s, origin)),
        Assumed::Branch {
            decision,
            taken,
            over: o,
        } => {
            let holds = if *taken { "holds" } else { "does not hold" };
            format!(
                "the check on {} {holds}: {}",
                source(decision, origin),
                over(o)
            )
        }
        Assumed::Outcome {
            decision,
            completion,
            over: o,
        } => format!("{decision} ends in way {completion}: {}", over(o)),
    }
}

/// Why steps have no proof, as the end of a sentence that says nothing has fired: the engine's word for why the verifying
/// run's acts are not a PoC's, `candidate` for a sighting no run verified, or `entry-point`. A word this does not name is
/// said as the engine wrote it.
pub fn no_proof(why: &str) -> String {
    match why {
        "candidate" => "a run reached this by these steps, and none has repeated them".to_owned(),
        "entry-point" => {
            "these steps reach the code that listens, and no run has shown that it does harm"
                .to_owned()
        }
        w => format!("the solver refused the proof ({w})"),
    }
}

/// Why the egress decision sent no request that `signal` read `value` (zone/src/egress_policy.rs's registry).
pub fn refusal(signal: &str, value: &str) -> String {
    match (signal, value) {
        ("method", m) => format!("a {m} may change something there"),
        ("provenance" | "doc-reach", "forced") => {
            "this visit's own page would not send it".to_owned()
        }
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
        _ => format!("{signal} is {value}"),
    }
}

/// `%XX` in `s` decoded, or `s` where that is no UTF-8.
fn percent_decoded(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let Some((&b, tail)) = rest.split_first() {
        let hex = |k: usize| tail.get(k).and_then(|c| char::from(*c).to_digit(16));
        match (b, hex(0), hex(1)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                rest = &tail[2..];
            }
            _ => {
                out.push(b);
                rest = tail;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

/// What a function of the page answered, `f(ob@1#1).a`, and which field of it, less the engine's names of what it was given.
fn called(name: &str) -> Option<String> {
    let (function, rest) = name.split_once('(')?;
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
    if function.is_empty() || !function.chars().all(word) {
        return None;
    }
    let field = rest.rsplit_once(')')?.1.trim_start_matches('.');
    // `f(…).headers(…).Accept`: what is read of the first answer on the way to the last.
    let through = rest.split(").").skip(1).filter_map(|p| p.split_once('('));
    let mut path: Vec<&str> = through.map(|(m, _)| m).collect();
    path.extend((!field.is_empty()).then_some(field));
    let of = format!("what the page's function `{function}` answers");
    Some(if path.is_empty() {
        of
    } else {
        format!("{of}, field {}", path.join("."))
    })
}

/// What the engine's name of a source is, a reply's address shown without `origin` where it is the record's own.
fn base(name: &str, origin: &str) -> String {
    let url = percent_decoded(name);
    if url.starts_with("http://") || url.starts_with("https://") {
        let own = url.strip_prefix(origin).filter(|r| r.starts_with('/'));
        return format!("the reply of {}", own.unwrap_or(&url));
    }
    if let Some(at) = name.strip_prefix("orphan") {
        let hole = at.split_once('.').map_or("", |(_, h)| h);
        let function = "of a function the page defines and did not call";
        return match hole.strip_prefix("arg").and_then(|n| n.parse::<u32>().ok()) {
            Some(n) => format!("argument {} {function}", u64::from(n) + 1),
            None => format!("`{hole}` {function}"),
        };
    }
    if let Some(at) = name.strip_prefix("user-input:") {
        return format!("what a person enters in the field {at}");
    }
    // Each message a run delivers is a source of its own, `message.data:<id>`.
    let name = match name.split_once(':') {
        Some((known @ ("message.data" | "message.origin"), _)) => known,
        _ => name,
    };
    match name {
        "location.hash" => "the text after # in the page's address",
        "location.search" => "the query of the page's address",
        "location.pathname" => "the path of the page's address",
        "location.href" | "document.URL" => "the page's address",
        "document.referrer" => "the address of the page that linked here",
        "document.cookie" => "the page's cookies",
        "window.name" => "the window's name",
        "localStorage" | "sessionStorage" => "what the page saved in the browser",
        "message.data" | "event.data" => "a message another site posts",
        "message.origin" => "the site that posts a message",
        "Date.now" | "Date.now()" => "the current time",
        "Math.random" | "Math.random()" => "a random number",
        _ => return called(name).unwrap_or_else(|| format!("`{name}`")),
    }
    .to_owned()
}

/// Where a source's text enters, without what the page did to it since.
pub fn entrance(shape: &str, origin: &str) -> String {
    let words = source(shape, origin);
    match words.split_once(", after ") {
        Some((from, _)) => from.to_owned(),
        None => words,
    }
}

/// Where the first unknown a spelling holds begins, less the braces of the texts it quotes.
fn unknown_at(shape: &str) -> Option<usize> {
    let (mut quoted, mut escaped) = (false, false);
    shape.char_indices().find_map(|(k, c)| {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => return Some(k),
            _ => {}
        }
        None
    })
}

/// The engine's spelling of an unknown in words: `{location.search}[role]` is a field of the page's query. A spelling of
/// another form stands as it is.
pub fn source(shape: &str, origin: &str) -> String {
    // Several sources, each by its name.
    if shape.contains(" & ") && !shape.contains('"') {
        let each = shape.split(" & ").map(|s| source(s, origin));
        return each.collect::<Vec<_>>().join(", and ");
    }
    let Some(at) = unknown_at(shape) else {
        return base(shape, origin);
    };
    let (before, rest) = (&shape[..at], &shape[at + 1..]);
    let Some((name, tail)) = rest.split_once('}') else {
        return shape.to_owned();
    };
    let from = base(name, origin);
    let tail = tail
        .strip_prefix(".JSON.parse()")
        .or_else(|| tail.strip_prefix(".json()"))
        .unwrap_or(tail);
    if !before.is_empty() {
        return format!("computed from {from}");
    }
    if tail.is_empty() {
        return from;
    }
    // A path of members, `.a.b[c]`, and nothing a call or an operator did.
    if tail.starts_with(['.', '[']) && !tail.contains(['(', '{', ' ', '"']) {
        let field = tail
            .trim_start_matches('.')
            .replace('[', ".")
            .replace(']', "");
        return format!("{from}, field {}", field.trim_start_matches('.'));
    }
    // An algorithm of the engine's own, which it names in words, and a read with another unknown in it say nothing here.
    let engine = |t: &str| {
        ["{", "\u{1f}", "orphan", "ob@", "ar@"]
            .iter()
            .any(|n| t.contains(n))
    };
    if engine(tail) || tail.split('(').next().is_some_and(|t| t.contains(' ')) {
        return format!("computed from {from}");
    }
    format!("{from}, after {}", tail.trim_start_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A decision over a driven call's input reads apart from one over the app's state, and a mixed one names both.
    #[test]
    fn an_assumed_decision_in_words() {
        let branch = |over: Vec<Over>| {
            assumed(
                &Assumed::Branch {
                    decision: "{state}.admin".to_owned(),
                    taken: false,
                    over,
                },
                "",
            )
        };
        assert_eq!(
            branch(vec![Over::State]),
            "the check on `state`, field admin does not hold: the app's state"
        );
        assert_eq!(
            branch(vec![Over::State, Over::Driven]),
            "the check on `state`, field admin does not hold: the app's state and the input of a function the page did not call"
        );
    }

    /// What a fire rested on names who else could set a state, and nobody where the engine knows of none; a finding whose
    /// page no run asked for says which part of the address differs.
    #[test]
    fn what_no_attacker_does_in_words() {
        let state = |by: &[&str]| {
            missing(
                &Missing {
                    of: Assumption {
                        kind: "state".to_owned(),
                        name: "document.cookie".to_owned(),
                    },
                    by: by.iter().map(|&w| w.to_owned()).collect(),
                },
                "",
            )
        };
        assert!(state(&[]).ends_with("no code seen puts an attacker's text there"));
        assert!(
            state(&["sibling-subdomain", "plain-http"])
                .ends_with("another subdomain of the site could set it, or whoever controls the network and answers the site's plain HTTP could set it")
        );
        assert_eq!(not_asked(&[]), None);
        assert!(
            not_asked(&[RequestPart::Path, RequestPart::Query])
                .expect("two parts")
                .ends_with("another path and query")
        );
        let header = |name: &str, sent: Option<&str>, opened: Option<&str>| {
            RequestPart::Header(HeaderDiffers {
                name: name.to_owned(),
                sent: sent.map(str::to_owned),
                opened: opened.map(str::to_owned),
            })
        };
        assert!(
            not_asked(&[header("Cookie", Some("a; sid"), Some("a"))])
                .expect("a header")
                .ends_with("asked for from another site, without the cookie sid")
        );
        assert!(
            not_asked(&[
                RequestPart::Query,
                header("Referer", Some("https://a.test/"), None)
            ])
            .expect("a part and a header")
            .ends_with("another query, and asked for from another site, without Referer")
        );
    }

    #[test]
    fn sources_in_words() {
        for (shape, words) in [
            ("location.hash", "the text after # in the page's address"),
            (
                "{location.search}[role]",
                "the query of the page's address, field role",
            ),
            (
                "{http%3A%2F%2Fa.test%2Fapi%2Forders%3Flimit%3D20}.JSON.parse().user.role",
                "the reply of /api/orders?limit=20, field user.role",
            ),
            (
                "{https%3A%2F%2Fb.test%2Fx}",
                "the reply of https://b.test/x",
            ),
            (
                "{orphand5380f1ece278327.arg0}",
                "argument 1 of a function the page defines and did not call",
            ),
            (
                "{location.hash}.slice(1)",
                "the text after # in the page's address, after slice(1)",
            ),
            (
                "encodeURIComponent({location.hash})",
                "computed from the text after # in the page's address",
            ),
            ("{state}.id", "`state`, field id"),
            (
                "{o(ob@1f#1).headers(ob@1f#2).Accept}",
                "what the page's function `o` answers, field headers.Accept",
            ),
            (
                "{o(ob@1f#1).method}.normalize a method()",
                "computed from what the page's function `o` answers, field method",
            ),
            (
                "{message.data:df8e4bc09b430302}.payload",
                "a message another site posts, field payload",
            ),
            ("{torn", "{torn"),
            (
                "JSON.stringify(\"{\", \"q\", {body(ob@1f#1).q})",
                "computed from what the page's function `body` answers, field q",
            ),
            (
                "body(ob@1f#1).q & location.pathname",
                "what the page's function `body` answers, field q, and the path of the page's address",
            ),
        ] {
            assert_eq!(source(shape, "http://a.test"), words, "{shape}");
        }
    }
}
