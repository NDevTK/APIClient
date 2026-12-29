//! Which forms of an endpoint's request the page asks for by itself, and so which of its records an attacker alone brings about
//! (docs/spec/tool-output.md). It is judged over the records of one page's origin, whichever of them was stated first.
//!
//! Residual: that a number is another than the page's own makes no other form, since a count or a clock gives those too and a record does not say
//! of one that a branch chose it. The next diff has the solver tell a literal's own value from a computed one. Until then a request that a page
//! sends with `"role": 1` by itself, and with `2` for an attacker, has no label.

use std::collections::{BTreeSet, HashSet};

use apiclient_view::body::{LeafKind, NodeValue};
use apiclient_view::surface::{ApiRow, BodyContent, Param};
use apiclient_view::unknown::{Span, Unknown};

use crate::json_fields::{self, Way};

/// Each by where it stands and the names that lead to it there.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Part {
    /// A field of the query or the body is there.
    Has(Way),
    /// An attacker's input decides what stands there.
    Decided(Way),
    /// This text stands there. Of a request that an attacker brings about it is told only of a boolean and where the page's code has the text as a
    /// constant: one of its branches chose it, and no clock, chance or address made it.
    Says(Way, String),
}

/// What of a record its judgement reads.
#[derive(Debug)]
pub struct Form {
    is_default: bool,
    is_persons: bool,
    /// Whether a run had an attacker bring it about, and whether the person did something in it too.
    is_led: bool,
    needs_person: bool,
    parts: BTreeSet<Part>,
}

/// The parts of the requests to one endpoint that the page makes with nothing of an attacker's; none where there is no such request.
#[derive(Debug, Default)]
pub struct Unled<'a> {
    by_default: Option<BTreeSet<&'a Part>>,
    /// Those and the ones that it makes as the person does something there.
    by_person: Option<BTreeSet<&'a Part>>,
}

impl Form {
    pub fn of(a: &ApiRow) -> Form {
        Form {
            is_default: a.is_default,
            is_persons: a.is_persons,
            is_led: a.attacked.is_some(),
            needs_person: a.needs_person(),
            parts: parts(a),
        }
    }

    pub fn is_led(&self) -> bool {
        self.is_led
    }

    /// Whether the page asks for no such request without the attacker: for none to the endpoint, or for none with one of these parts. Where the person
    /// has to do something for the attacker too, what they bring about alone is none of the attacker's.
    pub fn is_reachable(&self, unled: &Unled<'_>) -> bool {
        let (is_own, unled) = match self.needs_person {
            true => (self.is_default || self.is_persons, &unled.by_person),
            false => (self.is_default, &unled.by_default),
        };
        let is_others = |unled: &BTreeSet<&Part>| !self.parts.iter().all(|of| unled.contains(of));
        self.is_led && !is_own && unled.as_ref().is_none_or(is_others)
    }
}

impl<'a> Unled<'a> {
    pub fn add(&mut self, of: &'a Form) {
        if of.is_default {
            self.by_default.get_or_insert_default().extend(&of.parts);
        }
        if of.is_default || of.is_persons {
            self.by_person.get_or_insert_default().extend(&of.parts);
        }
    }
}

struct Parts<'a> {
    all: BTreeSet<Part>,
    /// The texts that count, or none where each does.
    constants: Option<HashSet<&'a str>>,
}

impl Parts<'_> {
    fn field<'u>(
        &mut self,
        way: Way,
        text: Option<String>,
        mut of: impl Iterator<Item = &'u Unknown>,
    ) {
        let counts = |text: &String| match &self.constants {
            Some(constants) => {
                let is_word = constants.contains(&text[..]) && text.parse::<f64>().is_err();
                is_word || matches!(&text[..], "true" | "false")
            }
            None => true,
        };
        if let Some(text) = text.filter(counts) {
            self.all.insert(Part::Says(way.clone(), text));
        }
        if of.any(Unknown::is_attackers) {
            self.all.insert(Part::Decided(way.clone()));
        }
        self.all.insert(Part::Has(way));
    }

    fn param(&mut self, of: &Param) {
        let way = vec!["query".to_owned(), decoded(&of.name)];
        let is_known = of.unknown.is_none() || self.constants.is_none();
        let texts: Vec<String> = of.examples.iter().map(|of| decoded(&of.text)).collect();
        for text in texts.into_iter().filter(|_| is_known) {
            self.field(way.clone(), Some(text), of.unknown.iter());
        }
        self.field(way, None, of.unknown.iter());
    }

    fn leaf(&mut self, way: Way, kind: LeafKind, spans: &[Span]) {
        let unknowns = || spans.iter().filter_map(|of| of.unknown.as_ref());
        let is_text = !matches!(kind, LeafKind::Null | LeafKind::Number);
        let is_known = is_text && unknowns().next().is_none() || self.constants.is_none();
        let text: Option<String> = spans.iter().map(|of| of.text.as_deref()).collect();
        self.field(way, text.filter(|_| is_known), unknowns());
    }
}

/// A name or a value of a query as its reader has it (URL §5.1 application/x-www-form-urlencoded parsing), or as it is written where that is no text.
fn decoded(written: &str) -> String {
    let bytes = url::percent::decode(written.as_bytes(), true);
    String::from_utf8(bytes).unwrap_or_else(|_| written.to_owned())
}

fn parts(a: &ApiRow) -> BTreeSet<Part> {
    let written = || a.written.iter().map(String::as_str).collect();
    let mut parts = Parts {
        all: BTreeSet::new(),
        constants: (!a.is_default && !a.is_persons).then(written),
    };
    // Which segments there are, and their own bytes, the endpoint's template says.
    let holes = a.address.iter().filter_map(|of| of.unknown.as_ref());
    for (at, _) in holes.enumerate().filter(|(_, of)| of.is_attackers()) {
        let way = vec!["path".to_owned(), at.to_string()];
        parts.all.insert(Part::Decided(way));
    }
    a.params.iter().for_each(|of| parts.param(of));
    let Some(body) = &a.body else {
        return parts.all;
    };
    let BodyContent::Composed(body) = &body.content else {
        parts.all.insert(Part::Has(vec!["body".to_owned()]));
        return parts.all;
    };
    for (node, way) in body.nodes.iter().zip(json_fields::ways(&body.nodes)) {
        let way = std::iter::once("body".to_owned()).chain(way).collect();
        match &node.value {
            _ if json_fields::is_unset(node) => {}
            NodeValue::Leaf(leaf) => parts.leaf(way, leaf.kind, &leaf.spans),
            _ => _ = parts.all.insert(Part::Has(way)),
        }
    }
    parts.all
}
