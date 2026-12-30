//! What a record has of the attacker's site. A path has that where the page asks who opened it or what its address holds, and goes on with it: it is the
//! solver's own example and nobody's value, so the record says that this part is not known.

use crate::record::{Body, Record, Run, Runs, Value};
use renderer_page::source::ATTACKER;

/// The bytes of the first address of the attacker's site in the text, as it is or escaped as a part of another.
fn address_in(text: &str) -> Option<(usize, usize)> {
    let host = text.find(ATTACKER)?;
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let before = &text[..host];
    let begins = ["https://", "http://", "https%3A%2F%2F", "http%3A%2F%2F"];
    let begin = begins.iter().filter_map(|scheme| {
        let at = before.rfind(scheme)?;
        let between = &before[at + scheme.len()..];
        between.chars().all(is_name).then_some(at)
    });
    let ends = |c: char| c.is_whitespace() || matches!(c, '&' | '"' | '\'' | '<' | '>' | '\\');
    let behind = &text[host..];
    let end = behind.find(ends).unwrap_or(behind.len());
    Some((begin.min().unwrap_or(host), host + end))
}

fn left_out(runs: &mut Runs) {
    let has_one = |run: &Run| {
        run.text
            .as_ref()
            .is_some_and(|text| text.contains(ATTACKER))
    };
    if !runs.iter().any(has_one) {
        return;
    }
    let mut all = Runs::new();
    for run in std::mem::take(runs) {
        let Run { text, from } = run;
        let Some(text) = text else {
            all.push(Run { text, from });
            continue;
        };
        let mut rest = &text[..];
        while let Some((begin, end)) = address_in(rest) {
            let own = |text: &str| Run {
                text: Some(text.to_owned()),
                from: from.clone(),
            };
            all.extend((begin > 0).then(|| own(&rest[..begin])));
            all.push(Run {
                text: None,
                from: from.clone(),
            });
            rest = &rest[end..];
        }
        if !rest.is_empty() || all.is_empty() {
            all.push(Run {
                text: Some(rest.to_owned()),
                from,
            });
        }
    }
    *runs = all;
}

impl Record {
    /// Residual. Not covered: a message of Protocol Buffers. The next diff builds: the same for the fields of a `Wire`. Absence shows as: a field of
    /// such a body with the attacker's address as its example.
    pub(crate) fn leaves_out_attackers(&mut self) {
        left_out(&mut self.address);
        self.headers.iter_mut().for_each(|(_, runs)| left_out(runs));
        match &mut self.body {
            Some(Body::Text { runs, .. }) => left_out(runs),
            Some(Body::Json { nodes, .. }) => {
                for node in nodes {
                    if let Value::Leaf { runs, .. } = &mut node.value {
                        left_out(runs);
                    }
                }
            }
            Some(Body::Form { entries, .. }) => {
                entries.iter_mut().for_each(|of| left_out(&mut of.value));
            }
            Some(Body::Bytes { .. } | Body::Wire { .. }) | None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::left_out;
    use crate::record::Run;

    #[test]
    fn an_address_of_the_attackers_is_no_part_of_a_text() {
        for (text, parts) in [
            ("https://attacker.test/", &[None][..]),
            (
                "a=https%3A%2F%2Fx.attacker.test%2Fp&b=2",
                &[Some("a="), None, Some("&b=2")],
            ),
            ("https://a.test/", &[Some("https://a.test/")]),
            ("", &[Some("")]),
        ] {
            let mut runs = vec![Run {
                text: Some(text.to_owned()),
                from: Vec::new(),
            }];
            left_out(&mut runs);
            let found: Vec<Option<&str>> = runs.iter().map(|run| run.text.as_deref()).collect();
            assert_eq!(found, parts, "{text}");
        }
    }
}
