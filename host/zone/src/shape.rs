//! The engine's spelling of a text that holds unknowns (solver/concolic.h's shape), read into the page's own bytes and the
//! unknowns between them. The spelling is a label: `OAuth {f.arg0}` is the page's `OAuth ` and what the function's first
//! argument is.

use apiclient_view::body::{Span, Unknown};
use apiclient_view::surface::Root;

/// The end of the bracket that opens at `s[at]`, past its match; the end of `s` where it has none. Quotes hide brackets.
fn past_bracket(s: &str, at: usize) -> usize {
    let (mut depth, mut quote, mut escaped) = (0usize, false, false);
    for (k, c) in s[at..].char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quote => escaped = true,
            '"' => quote = !quote,
            _ if quote => {}
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + k + c.len_utf8();
                }
            }
            _ => {}
        }
    }
    s.len()
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The end of what is read of the unknown that ends at `at`: members, items and calls.
fn past_reads(s: &str, mut at: usize) -> usize {
    loop {
        let rest = &s[at..];
        at = match rest.chars().next() {
            Some('(' | '[') => past_bracket(s, at),
            Some('.') if rest[1..].starts_with(|c: char| word(c) || c == '[') => {
                let name = rest[1..].find(|c| !word(c)).unwrap_or(rest.len() - 1);
                at + 1 + name
            }
            _ => return at,
        };
    }
}

/// `shape` as spans, an unknown's with no text. A text that is JSON holds braces of its own and no unknown.
pub fn spans(shape: &str) -> Vec<Span> {
    let known = |t: &str| Span {
        text: Some(t.to_owned()),
        unknown: None,
    };
    if !shape.contains('{') || serde_json::from_str::<serde_json::Value>(shape).is_ok() {
        return vec![known(shape)];
    }
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(k) = shape[from..].find('{') {
        // A call around the unknown, `btoa({x})`, is one unknown with it.
        let mut at = from + k;
        while shape[from..at].ends_with('(') {
            let name = shape[from..at - 1].rfind(|c| !word(c) && c != '.');
            at = name.map_or(from, |n| {
                let n = from + n;
                n + shape[n..].chars().next().map_or(0, char::len_utf8)
            });
        }
        let open = at + shape[at..].find(['{', '(']).unwrap_or(0);
        let end = past_reads(shape, past_bracket(shape, open));
        if at > from {
            out.push(known(&shape[from..at]));
        }
        let own = &shape[at..end];
        out.push(Span {
            text: None,
            unknown: Some(Unknown {
                root: Root::Other(own.to_owned()),
                shape: own.to_owned(),
            }),
        });
        from = end;
    }
    if from < shape.len() {
        out.push(known(&shape[from..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unknown is spelled in brackets, and what the engine reads of it stands behind them.
    #[test]
    fn a_shape_is_the_pages_bytes_and_its_unknowns() {
        for (shape, parts) in [
            ("application/json", &["=application/json"][..]),
            ("OAuth {f.arg0}", &["=OAuth ", "?{f.arg0}"]),
            ("{a.this}.sdkKey", &["?{a.this}.sdkKey"]),
            ("Bearer {a}.b[0]; v=1", &["=Bearer ", "?{a}.b[0]", "=; v=1"]),
            ("Basic btoa({u}:{p})", &["=Basic ", "?btoa({u}:{p})"]),
            (
                "{o(ob@1#1).headers(ob@1#2).Accept}",
                &["?{o(ob@1#1).headers(ob@1#2).Accept}"],
            ),
            (
                "{a}.get({a}.c).headers.[[Keys]]#0()",
                &["?{a}.get({a}.c).headers.[[Keys]]", "=#0()"],
            ),
            (r#"{"app":"web"}"#, &[r#"={"app":"web"}"#]),
            ("{\"a\":", &["?{\"a\":"]),
            ("", &["="]),
        ] {
            let read = spans(shape).into_iter().map(|s| match (s.text, s.unknown) {
                (Some(t), None) => format!("={t}"),
                (None, Some(u)) => format!("?{}", u.shape),
                other => panic!("{other:?}"),
            });
            assert_eq!(read.collect::<Vec<_>>(), parts, "{shape}");
        }
    }
}
