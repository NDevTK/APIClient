//! What the solver panel calls the engine's terms: the one table a person's words come from, so a word means one thing on
//! every tab. The engine's own spelling of a value stands wherever this table does not know it.

use apiclient_view::surface::{Assumed, Assumption, InputClass, Over, Provenance};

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

/// A state a path assumed that this visit did not have, in a record of `origin`.
pub fn assumption(a: &Assumption, origin: &str) -> String {
    let what = source(&a.name, origin);
    match a.kind.as_str() {
        "absent-read" => format!("{what} is present, which this visit did not have"),
        "absent-arm" => format!("a check on {what} goes the other way than on this visit"),
        "environment-arm" => format!("a check on the browser, {what}, goes the other way"),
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
        } => format!("{} is {value} ({kind})", source(s, origin)),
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
    match name {
        "location.hash" => "the text after # in the page's address",
        "location.search" => "the query of the page's address",
        "location.pathname" => "the path of the page's address",
        "location.href" | "document.URL" => "the page's address",
        "document.referrer" => "the address of the page that linked here",
        "document.cookie" => "the page's cookies",
        "window.name" => "the window's name",
        "localStorage" | "sessionStorage" => "what the page saved in the browser",
        "message.data" | "event.data" => "a message another window sends",
        "Date.now" | "Date.now()" => "the current time",
        "Math.random" | "Math.random()" => "a random number",
        _ => return format!("`{name}`"),
    }
    .to_owned()
}

/// The engine's spelling of an unknown in words: `{location.search}[role]` is a field of the page's query. A spelling of
/// another form stands as it is.
pub fn source(shape: &str, origin: &str) -> String {
    let Some((before, rest)) = shape.split_once('{') else {
        return base(shape, origin);
    };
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
            ("{torn", "{torn"),
        ] {
            assert_eq!(source(shape, "http://a.test"), words, "{shape}");
        }
    }
}
