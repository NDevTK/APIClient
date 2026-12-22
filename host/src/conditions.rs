//! What it takes for the page to send a request, as what a person does or has: which page is open, what their browser has
//! stored. The engine states each check as the shape of the value it read (solver/concolic.h) and which way it went; a
//! check that goes the way it does for every new visitor asks nothing of anyone, and one the code makes of its own state
//! is nothing a person can meet.

use apiclient_view::surface::{Assumed, Assumption};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Condition {
    /// Every new visitor meets it.
    Met,
    /// What a person does or has.
    Person(String),
    /// The code's own business, or a check of the page's address this has no words for: the engine's record lists it.
    Inside,
}

/// What a check found of the value it read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Found<'a> {
    Absent,
    Present,
    Is(&'a str),
    Holds(&'a str),
    Lacks(&'a str),
    Begins(&'a str),
}

/// `shape` as what a call of `method` with one quoted text is of, and the text.
fn call<'a>(shape: &'a str, method: &str) -> Option<(&'a str, &'a str)> {
    let inner = shape.strip_suffix("\")")?;
    let at = inner.rfind(&format!(".{method}(\""))?;
    let text = &inner[at + method.len() + 3..];
    (!text.contains('"')).then_some((&inner[..at], text))
}

/// The value `shape` reads and what a test of it that came out as `holds` found.
fn test(shape: &str, holds: bool) -> (&str, Found<'_>) {
    if let Some(rest) = shape.strip_prefix('!') {
        return test(rest, !holds);
    }
    let at = |s, t, held: bool| {
        (
            s,
            if held {
                Found::Holds(t)
            } else {
                Found::Lacks(t)
            },
        )
    };
    let none = shape.strip_prefix("-1===");
    if let Some((s, t)) = none.and_then(|s| call(s, "indexOf")) {
        return at(s, t, !holds);
    }
    let some = [">-1", ">=0"].iter().find_map(|e| shape.strip_suffix(e));
    if let Some((s, t)) = some.and_then(|s| call(s, "indexOf")) {
        return at(s, t, holds);
    }
    if let Some((s, t)) = call(shape, "includes") {
        return at(s, t, holds);
    }
    if let Some((s, t)) = call(shape, "startsWith") {
        return (
            s,
            if holds {
                Found::Begins(t)
            } else {
                Found::Lacks(t)
            },
        );
    }
    (shape, if holds { Found::Present } else { Found::Absent })
}

fn found(x: &Assumed) -> Option<(&str, Found<'_>)> {
    match x {
        Assumed::Pin {
            source,
            value,
            kind,
        } => Some(match (call(source, "indexOf"), &value[..], &kind[..]) {
            (Some((s, t)), "-1", _) => (s, Found::Lacks(t)),
            (Some((s, t)), _, _) => (s, Found::Holds(t)),
            (None, _, "null" | "undefined") => (source, Found::Absent),
            (None, "true" | "false", "boolean") => test(source, value == "true"),
            (None, v, _) => (source, Found::Is(v)),
        }),
        Assumed::Branch {
            decision, taken, ..
        } => Some(test(decision, *taken)),
        Assumed::Outcome { .. } => None,
    }
}

/// The key a shape that reads one stored value whole reads, and whether it does.
fn stored(shape: &str) -> Option<(&str, bool)> {
    let bare = shape.trim_start_matches('{');
    let rest = ["localStorage[\"", "sessionStorage[\""]
        .iter()
        .find_map(|s| bare.strip_prefix(s))?;
    let (key, rest) = rest.split_once("\"]")?;
    Some((key, rest.is_empty() || rest == "}"))
}

fn person(what: String) -> Condition {
    Condition::Person(what)
}

/// What `found` of the value `shape` reads asks of a person, for a page of `origin`.
fn asks(shape: &str, found: Found<'_>, origin: &str) -> Condition {
    use Found::{Absent, Begins, Holds, Is, Lacks, Present};
    if let Some((key, whole)) = stored(shape) {
        let under = |what: String| {
            person(format!(
                "this browser has stored {what} under `{key}` for the site"
            ))
        };
        return match (whole, found) {
            (_, Absent | Lacks(_)) => Condition::Met,
            (true, Is(v)) => under(format!("`{v}`")),
            (true, Holds(t)) => under(format!("a value with `{t}` in it")),
            (true, Begins(t)) => under(format!("a value that begins with `{t}`")),
            (true, Present) => under("something".to_owned()),
            _ => under("a value its code accepts".to_owned()),
        };
    }
    let (name, rest) = match shape.strip_prefix('{').and_then(|s| s.split_once('}')) {
        Some(x) => x,
        None => (shape, ""),
    };
    // A read past a path's first `/`.
    let below = matches!(rest, ".substr(1)" | ".slice(1)" | ".substring(1)");
    match (name, found) {
        ("document.cookie", Absent | Lacks(_)) => Condition::Met,
        ("document.cookie", Holds(t)) => person(format!(
            "this browser has a cookie of the site with `{t}` in it"
        )),
        ("document.cookie", _) => person("this browser has a cookie of the site".to_owned()),
        ("location.pathname", Is(v)) if below => person(format!("the page open is {origin}/{v}")),
        ("location.pathname", Is(v)) if rest.is_empty() => {
            person(format!("the page open is {origin}{v}"))
        }
        ("location.pathname", Begins(v)) if below => person(format!(
            "the page open has an address that begins with {origin}/{v}"
        )),
        ("location.pathname", Begins(v)) if rest.is_empty() => person(format!(
            "the page open has an address that begins with {origin}{v}"
        )),
        ("location.search" | "location.hash", Absent | Is("") | Lacks(_)) => Condition::Met,
        ("location.search", Holds(t)) if rest.is_empty() => {
            person(format!("the page's address has `{t}` after its ?"))
        }
        ("location.hash", Holds(t) | Begins(t)) if rest.is_empty() => {
            person(format!("the page's address has `{t}` after its #"))
        }
        ("document.referrer", Absent | Is("") | Lacks(_)) => Condition::Met,
        ("document.referrer", Present | Is(_) | Holds(_) | Begins(_)) => {
            person("the page was opened from a link on another page".to_owned())
        }
        _ => Condition::Inside,
    }
}

/// What the check `x` of a path asks, for a page of `origin`.
pub fn of(x: &Assumed, origin: &str) -> Condition {
    found(x).map_or(Condition::Inside, |(shape, f)| asks(shape, f, origin))
}

/// What the state `a` a path took for present, which this visit did not have, asks.
pub fn of_state(a: &Assumption, origin: &str) -> Condition {
    match a.kind.as_str() {
        "environment-arm" => person(format!(
            "a browser or a device whose `{}` is not this one's",
            a.name
        )),
        _ => asks(&a.name, Found::Present, origin),
    }
}

/// `conditions` as a reader is shown them: what a person does or has, each once, and how many are the code's own.
pub fn said(conditions: Vec<Condition>) -> (Vec<String>, usize) {
    let mut lines: Vec<String> = Vec::new();
    let mut inside = 0;
    for c in conditions {
        match c {
            Condition::Met => {}
            Condition::Inside => inside += 1,
            Condition::Person(p) if lines.contains(&p) => {}
            Condition::Person(p) => lines.push(p),
        }
    }
    (lines, inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COOKIE: &str = "{document.cookie}id={cookieStore[id; Domain=a.test; Path=/]}";

    fn pin(source: &str, value: &str, kind: &str) -> Condition {
        let x = Assumed::Pin {
            source: source.to_owned(),
            value: value.to_owned(),
            kind: kind.to_owned(),
        };
        of(&x, "https://a.test")
    }

    fn branch(decision: &str, taken: bool) -> Condition {
        let x = Assumed::Branch {
            decision: decision.to_owned(),
            taken,
            over: vec![],
        };
        of(&x, "https://a.test")
    }

    /// A check that goes as it does for a new visitor asks nothing: nothing stored, no cookie, no query, no link.
    #[test]
    fn a_new_visitor_meets_it() {
        for met in [
            pin("localStorage[\"theme\"]", "null", "null"),
            pin(&format!("{COOKIE}.indexOf(\"auth\")"), "-1", "number"),
            branch(&format!("-1==={COOKIE}.indexOf(\"auth\")"), true),
            branch(&format!("{COOKIE}.includes(\"auth\")"), false),
            branch("{location.hash}", false),
            branch("!{location.hash}", true),
            pin("{document.referrer}.replace(/#.*$/, \"\")", "", "string"),
        ] {
            assert_eq!(met, Condition::Met);
        }
    }

    #[test]
    fn a_condition_is_what_a_person_does_or_has() {
        let said = |c| match c {
            Condition::Person(p) => p,
            other => panic!("{other:?}"),
        };
        for (c, words) in [
            (
                pin("location.pathname", "/ibai", "string"),
                "the page open is https://a.test/ibai",
            ),
            (
                pin("{location.pathname}.substr(1)", "store", "string"),
                "the page open is https://a.test/store",
            ),
            (
                branch(
                    "{location.pathname}.substr(1).startsWith(\"videos/\")",
                    true,
                ),
                "the page open has an address that begins with https://a.test/videos/",
            ),
            (
                branch(&format!("-1==={COOKIE}.indexOf(\"auth\")"), false),
                "this browser has a cookie of the site with `auth` in it",
            ),
            (
                branch("{document.cookie}.indexOf(\"loggedIn=1\")>-1", true),
                "this browser has a cookie of the site with `loggedIn=1` in it",
            ),
            (
                pin("localStorage[\"theme\"]", "1", "string"),
                "this browser has stored `1` under `theme` for the site",
            ),
        ] {
            assert_eq!(said(c), words);
        }
    }

    /// What no person can meet by a sentence is counted and not told, and what one can is told once.
    #[test]
    fn what_no_person_can_meet_is_counted() {
        let split = "LengthOfArrayLike>1({location.pathname}.split(\"/\"))";
        let page = || pin("location.pathname", "/x", "string");
        let own = |d| branch(d, true);
        let all = vec![
            own("{dataLayer}"),
            page(),
            own("null=={f.arg1}"),
            own(split),
            page(),
        ];
        let (lines, inside) = super::said(all);
        assert_eq!(lines, ["the page open is https://a.test/x"]);
        assert_eq!(inside, 3);
    }
}
