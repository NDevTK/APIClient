//! Whether a request of a call says of itself where it goes. The method of a general client, called with nothing known, asks for whatever it was given: that is no
//! endpoint of the page's, and the caller that gives it an address is.

use crate::filled::Bases;
use crate::record::{Body, Node, Place, Run, Runs, Value};

/// The text of a run that is no argument of the call: the page's own, or of a source that the page has.
fn known<'r>(run: &'r Run, is_given: &impl Fn(&Place) -> bool) -> Option<&'r str> {
    let is_known = run.from.is_empty() || !run.from.iter().all(is_given);
    run.text.as_deref().filter(|_| is_known)
}

/// Whether the address has a server that is not the page's, or a segment of a path, that nobody gave the call. What the page's own address puts before an
/// address without a server says nothing.
pub(crate) fn has_path(address: &Runs, bases: &Bases, is_given: impl Fn(&Place) -> bool) -> bool {
    let mut is_first = true;
    for run in address {
        let text = known(run, &is_given);
        let is_front = std::mem::replace(&mut is_first, false) && run.from.is_empty();
        let text = match text {
            Some(text) if is_front => bases.behind(text),
            text => text.unwrap_or_default(),
        };
        let end = text.find(['?', '#']);
        let path = &text[..end.unwrap_or(text.len())];
        if path.contains(|c: char| c.is_alphanumeric()) {
            return true;
        }
        if end.is_some() {
            return false;
        }
    }
    false
}

/// Whether nothing else that the call was not given is in the request either: no name of a parameter, and none of a field.
pub(crate) fn says_nothing(address: &Runs, body: Option<&Body>) -> bool {
    let own = |run: &Run| run.text.clone().filter(|_| run.from.is_empty());
    let has_word = |runs: &Runs| {
        let mut all = runs.iter().filter_map(own);
        all.any(|text| text.contains(|c: char| c.is_alphanumeric()))
    };
    let texts: String = address
        .iter()
        .map(|run| own(run).unwrap_or_default())
        .collect();
    let has_query = texts
        .split_once('?')
        .is_some_and(|(_, query)| query.contains(|c: char| c.is_alphanumeric()));
    let is_said = |node: &Node| {
        let has_leaf = matches!(&node.value, Value::Leaf { runs, .. } if has_word(runs));
        has_leaf || node.name.as_ref().is_some_and(has_word)
    };
    let has_body = match body {
        None => false,
        Some(Body::Text { runs, .. }) => has_word(runs),
        Some(Body::Json { nodes, .. }) => nodes.iter().any(is_said),
        Some(Body::Form { entries, .. }) => entries.iter().any(|of| has_word(&of.name)),
        Some(Body::Bytes { .. } | Body::Wire { .. }) => true,
    };
    !has_query && !has_body
}
