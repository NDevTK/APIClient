//! What a row of a request shows at a glance: each part of it that has a name with one value that can be sent there, and what an attacker can
//! do with it. The detail (record_detail.rs) has every value and what each has to be.

use apiclient_view::endpoint::{Basis, GroupRow, ObservedRow};
use apiclient_view::surface::{ApiRow, PartKind, RecordClass};

use crate::panel_state::{Attack, Field};
use crate::plain_words;
use crate::send_form::{self, parts_of, parts_sent};

/// The order that a request is written in.
const PARTS: [&str; 3] = ["path", "query", "body"];

/// Several of one name are one: with the first value that is known, and an attacker's where one is.
fn joined(all: impl Iterator<Item = Field>) -> Vec<Field> {
    let mut one: Vec<Field> = Vec::new();
    for field in all {
        let is_it = |of: &&mut Field| (of.part, &of.name) == (field.part, &field.name);
        match one.iter_mut().find(is_it) {
            None => one.push(field),
            Some(held) => {
                held.is_attackers |= field.is_attackers;
                held.example = held.example.take().or(field.example);
            }
        }
    }
    one.sort_by_key(|field| PARTS.iter().position(|part| *part == field.part));
    one
}

/// What a form has for the parts, and the names of what no text can say.
fn shown((fields, fixed): (Vec<send_form::Field>, Vec<String>)) -> impl Iterator<Item = Field> {
    let filled = fields
        .into_iter()
        .filter(|field| PARTS.contains(&field.part));
    let filled = filled.map(|field| Field {
        part: field.part,
        name: field.name,
        example: field.value,
        is_attackers: field.attacker,
    });
    filled.chain(fixed.into_iter().map(|name| Field {
        part: "body",
        name,
        example: Some("a file or bytes".to_owned()),
        is_attackers: false,
    }))
}

pub fn of(a: &ApiRow) -> Vec<Field> {
    joined(shown(parts_of(a)))
}

pub fn sent(o: &ObservedRow) -> Vec<Field> {
    joined(o.requests.iter().flat_map(|r| shown(parts_sent(r))))
}

/// Those of an endpoint, whose path is that of its template: its records' unknowns stand there in their order.
pub fn endpoint(g: &GroupRow, records: &[&ApiRow], observed: &[&ObservedRow]) -> Vec<Field> {
    let own: Vec<Vec<Field>> = records.iter().map(|a| of(a)).collect();
    let computed: Vec<&str> = {
        let all = g.params.iter().filter(|p| p.basis == Basis::Computed);
        all.map(|p| p.name.as_str()).collect()
    };
    let is_path = |field: &Field| field.part == "path";
    let attackers: Vec<&str> = own
        .iter()
        .flat_map(|fields| fields.iter().filter(|f| is_path(f)).enumerate())
        .filter(|(_, field)| field.is_attackers)
        .filter_map(|(k, _)| computed.get(k).or(computed.last()).copied())
        .collect();
    let path = g.params.iter().map(|p| Field {
        part: "path",
        name: p.name.clone(),
        example: p.values.first().cloned(),
        is_attackers: attackers.contains(&p.name.as_str()),
    });
    // What the page itself sent is the best example of a part.
    let rest = observed.iter().flat_map(|o| sent(o));
    let rest = rest.chain(own.into_iter().flatten());
    joined(path.chain(rest.filter(|field| !is_path(field))))
}

/// `a`, `b` and `c`.
fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// What an attacker can do with a request, and through what: shape parts of it, or make the page send it. That is what the runs of the
/// page's code show, and no attack was run.
pub fn attack(a: &ApiRow) -> Option<Attack> {
    Some(Attack {
        said: said(a)?,
        is_relevant: a.class == RecordClass::SecurityApi,
    })
}

fn said(a: &ApiRow) -> Option<String> {
    let through = |names: &[String]| match names.is_empty() {
        true => String::new(),
        false => format!(", through {}", plain_words::sources(names, &a.partition)),
    };
    if a.part.part == PartKind::Triggered {
        let names = a.input_class.iter().flatten();
        let names: Vec<String> = names.map(|input| input.source.clone()).collect();
        let no_change = match a.safe_method {
            true => ". Its method asks for no change",
            false => "",
        };
        let through = through(&names);
        return Some(format!("An attacker can trigger this{through}{no_change}"));
    }
    let roots = a.attacker.as_ref()?;
    let address = (!roots.address.is_empty()).then(|| "address".to_owned());
    let headers = roots
        .headers
        .iter()
        .map(|(name, _)| format!("header {name}"));
    let body = (!roots.body.is_empty()).then(|| "body".to_owned());
    let parts: Vec<String> = address.into_iter().chain(headers).chain(body).collect();
    let headers = roots.headers.iter().flat_map(|(_, names)| names);
    let names = roots.address.iter().chain(headers).chain(&roots.body);
    let names: Vec<String> = names.cloned().collect();
    let act = match roots.victim_act {
        true => ", once the person acts on the page",
        false => "",
    };
    Some(format!(
        "An attacker can shape its {}{}{act}",
        listed(&parts),
        through(&names)
    ))
}
