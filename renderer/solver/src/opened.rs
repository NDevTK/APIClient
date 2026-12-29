//! What a function that nobody called sends where the page did not set a value yet: an empty text, or the text that a script gives for `undefined`. The
//! path has the text, and nobody has the value. So the record has a part there that is not known, for which what the run knows under that name
//! may stand: docs/spec/tool-output.md.

use crate::record::{Body, Record, Run, Runs, Value};
use std::collections::HashMap;

/// What stood in such a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Was {
    Empty,
    /// The text of a value that is none.
    NoValue,
}

fn was(text: &str) -> Option<Was> {
    match text {
        "" => Some(Was::Empty),
        "undefined" | "NaN" | "[object Object]" | "[object%20Object]" | "%5Bobject%20Object%5D" => {
            Some(Was::NoValue)
        }
        _ => None,
    }
}

/// A part that is not known.
fn part() -> Run {
    Run {
        text: None,
        from: Vec::new(),
    }
}

/// What the runs are of, if all of it is the page's own and says nothing.
fn says_nothing(runs: &Runs) -> Option<Was> {
    let own = runs.iter().map(|run| match &run.text {
        Some(text) if run.from.is_empty() => Some(&text[..]),
        _ => None,
    });
    was(&own.collect::<Option<String>>()?)
}

/// Parts each such value of the query from what stands around it, and says of each new run by its number what stood there.
fn parts_query(address: &mut Runs) -> Vec<(usize, Was)> {
    let (mut found, mut all) = (Vec::new(), Runs::new());
    // Whether the query began, and whether a pair does here.
    let (mut is_query, mut begins) = (false, false);
    let count = address.len();
    let next_begins = |at: usize| match address.get(at + 1) {
        Some(run) => {
            let text = run.text.as_deref().filter(|_| run.from.is_empty());
            text.is_some_and(|text| text.starts_with(['&', '#']))
        }
        None => true,
    };
    for (at, run) in address.iter().enumerate() {
        let own = run.text.as_deref().filter(|_| run.from.is_empty());
        let Some(own) = own else {
            begins = false;
            all.push(run.clone());
            continue;
        };
        let mut from = match (is_query, own.find(['?', '#'])) {
            (true, _) => 0,
            (false, Some(at)) if own[at..].starts_with('#') => return found,
            (false, Some(at)) => {
                (is_query, begins) = (true, true);
                at + 1
            }
            (false, None) => own.len(),
        };
        let mut said = 0;
        while is_query && from <= own.len() {
            let rest = &own[from..];
            let end = rest.find(['&', '#']);
            let is_whole = begins && (end.is_some() || next_begins(at));
            let pair = &rest[..end.unwrap_or(rest.len())];
            let value = pair.split_once('=').filter(|_| is_whole);
            if let Some((name, value)) = value
                && let Some(was) = was(value)
            {
                let before = from + name.len() + 1;
                all.push(Run {
                    text: Some(own[said..before].to_owned()),
                    from: Vec::new(),
                });
                found.push((all.len(), was));
                all.push(part());
                said = before + value.len();
            }
            let Some(end) = end else {
                begins = false;
                break;
            };
            from += end + 1;
            begins = true;
            if rest[end..].starts_with('#') {
                // A fragment has no parameters.
                all.push(Run {
                    text: Some(own[said..].to_owned()),
                    from: Vec::new(),
                });
                all.extend(address[at + 1..count].iter().cloned());
                *address = all;
                return found;
            }
        }
        if said < own.len() {
            all.push(Run {
                text: Some(own[said..].to_owned()),
                from: Vec::new(),
            });
        }
    }
    *address = all;
    found
}

/// Parts each such value of the request from the rest, and says of each new run by its number in [`Record::runs`] what stood there.
pub(crate) fn opens(record: &mut Record) -> HashMap<u32, Was> {
    let mut found = HashMap::new();
    let mut at = record.method.len();
    for (run, was) in parts_query(&mut record.address) {
        found.insert((at + run) as u32, was);
    }
    at += record.address.len();
    for (_, runs) in &mut record.headers {
        if let Some(was) = says_nothing(runs) {
            *runs = vec![part()];
            found.insert(at as u32, was);
        } else if let [scheme] = &mut runs[..]
            && let Some(text) = scheme.text.as_mut().filter(|_| scheme.from.is_empty())
            && matches!(&text[..], "Bearer" | "Basic" | "Token")
        {
            // RFC 9110 §11.4 Credentials: a scheme has something behind it.
            text.push(' ');
            runs.push(part());
            found.insert(at as u32 + 1, Was::Empty);
        }
        at += runs.len();
    }
    match &mut record.body {
        Some(Body::Json { nodes, .. }) => {
            for node in nodes {
                at += node.name.as_ref().map_or(0, Vec::len);
                let is_member = node.name.is_some();
                let Value::Leaf { kind, runs } = &mut node.value else {
                    continue;
                };
                let is_text = *kind == Some(crate::record::Kind::Text);
                if let Some(was) = says_nothing(runs).filter(|_| is_text && is_member) {
                    (*kind, *runs) = (None, vec![part()]);
                    found.insert(at as u32, was);
                }
                at += runs.len();
            }
        }
        Some(Body::Form { entries, .. }) => {
            for entry in entries {
                at += entry.name.len();
                if let Some(was) = says_nothing(&entry.value).filter(|_| entry.file.is_none()) {
                    entry.value = vec![part()];
                    found.insert(at as u32, was);
                }
                at += entry.value.len() + entry.file.as_ref().map_or(0, Vec::len);
            }
        }
        _ => {}
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Was, parts_query};
    use crate::record::Run;

    #[test]
    fn a_parameter_that_says_nothing_is_a_part_of_its_own() {
        let own = |text: &str| Run {
            text: Some(text.to_owned()),
            from: Vec::new(),
        };
        let open = || Run {
            text: None,
            from: Vec::new(),
        };
        let parts = |all: &[Run]| {
            let mut all = all.to_vec();
            let found = parts_query(&mut all);
            let text = all.iter().map(|run| run.text.as_deref().unwrap_or("{}"));
            (text.collect::<Vec<_>>().join("|"), found)
        };
        let (empty, none) = (Was::Empty, Was::NoValue);
        assert_eq!(
            parts(&[own("https://a.test/b?aid=&c=1&d=undefined#e=")]),
            (
                "https://a.test/b?aid=|{}|&c=1&d=|{}|#e=".to_owned(),
                vec![(1, empty), (3, none)]
            )
        );
        assert_eq!(
            parts(&[own("/b?a="), open(), own("&c=")]),
            ("/b?a=|{}|&c=|{}".to_owned(), vec![(3, empty)])
        );
        assert_eq!(parts(&[own("/b?a&=1")]), ("/b?a&=1".to_owned(), vec![]));
        assert_eq!(parts(&[own("/b=")]), ("/b=".to_owned(), vec![]));
    }
}
