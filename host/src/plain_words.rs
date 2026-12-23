//! What the solver panel calls the engine's terms: the one table a person's words come from, so a word means one thing on
//! every tab. The engine's own spelling of a value stands wherever this table does not know it.

use apiclient_view::surface::{Assumed, Assumption, InputClass, Over, ParkedSearch, Provenance};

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
        "state-not-stated" => "it ran only with something set in the browser that no step sets",
        "input-not-stated" => "it ran only with another input set in a way no step sets",
        "address-not-openable" => "it ran in a page nobody can open by its address",
        word => word,
    }
}

/// What stopped search `s` over `sink`, where it says: `stopped`'s words, with the characters the browser encodes named.
pub fn stopped_search(s: &ParkedSearch, sink: &str) -> Option<String> {
    let why = s.why.as_deref()?;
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

/// Who, but the site itself, can put a state step's value there (solver/attack.h's `by`).
pub fn state_setters(by: &[&str]) -> String {
    let who: Vec<&str> = by
        .iter()
        .map(|w| match *w {
            "sibling-subdomain" => "a page of another subdomain of the site can set it",
            "plain-http" => "whoever answers the site's plain HTTP can set it",
            word => word,
        })
        .collect();
    if who.is_empty() {
        "nobody we know of but the site itself can set it".to_owned()
    } else {
        who.join(", or ")
    }
}

/// One row of an open step's `answeredTo` (solver/attack.h's attack_set_seen): a header field the page was asked for with and
/// the attacker's page sends otherwise.
pub fn answered_to(d: &serde_json::Value) -> String {
    let said = |key: &str| d.get(key).and_then(serde_json::Value::as_str);
    let name = said("name").unwrap_or_default();
    if name == "Cookie" {
        let names = |key: &str| -> Vec<&str> {
            said(key).map_or_else(Vec::new, |v| v.split("; ").collect())
        };
        let (sent, opened) = (names("sent"), names("opened"));
        let lost: Vec<&str> = sent.into_iter().filter(|c| !opened.contains(c)).collect();
        if !lost.is_empty() {
            return format!(
                "it does so without the cookie {}, which went with your request and does not go with one from another site",
                lost.join(", ")
            );
        }
    }
    let with = |key: &str| said(key).map_or(format!("no {name}"), |v| format!("{name}: {v}"));
    format!(
        "the server says its answer may change with {name}: your request had {}, the attacker's has {}",
        with("sent"),
        with("opened")
    )
}

/// A state a path assumed that this visit did not have, in a record of `origin`.
pub fn assumption(a: &Assumption, origin: &str) -> String {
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
